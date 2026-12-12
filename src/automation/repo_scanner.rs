use crate::automation::Command;
use crate::automation::CommandContext;
use crate::constants::{
    FLAG_FULL, FLAG_STRICT_IDENTITIES, MAX_PUBLISH_ATTEMPTS, SCAN_COMMIT_MESSAGE, SCAN_PATHS,
};
use crate::defaults::{AUTOMATION_BRANCH, REPO_SCANNER_HELP};
use crate::forges::ForgeConfig;
use crate::format::Timestamp;
use crate::identity::{IdentityResolver, IdentityStore, ResolutionMode};
use crate::scan::{Collector, Consolidator, ScanData};
use crate::storage::{GitStore, PublishOutcome};

pub(crate) struct RepoScanner<'a> {
    context: &'a CommandContext,
}

impl<'a> RepoScanner<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl<'a> Command for RepoScanner<'a> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let mode = if args.has_flag(FLAG_STRICT_IDENTITIES) {
            ResolutionMode::Strict
        } else {
            ResolutionMode::Discover
        };
        // Strict mode must meet every contributor, historical ones included, so it never
        // trusts previously collected data: it rebuilds everything from the forge.
        let rebuild = args.has_flag(FLAG_FULL) || mode == ResolutionMode::Strict;

        let config = ForgeConfig::from_args(args)?;
        let forge = config
            .connect()
            .map_err(|error| format!("Failed to initialize forge: {error}"))?;
        let resolver = IdentityResolver::new(IdentityStore::from_env()?);

        // The collected repository is the one the data is published to: make sure the
        // forge does not silently serve a different (renamed, redirected) repository.
        let info = forge
            .repository(&repo)
            .map_err(|error| format!("Failed to read repository {repo}: {error}"))?;
        if !info.full_name().eq_ignore_ascii_case(&repo) {
            return Err(format!(
                "Repository mismatch: requested {repo} but the forge serves {}.",
                info.full_name()
            ));
        }

        for attempt in 1..=MAX_PUBLISH_ATTEMPTS {
            let started_at = Timestamp::now()?;

            // One consistent read of the data branch: everything below derives from it.
            let store = GitStore::open(config.git_remote(&repo)?)?;
            let snapshot = store.snapshot(AUTOMATION_BRANCH, &SCAN_PATHS)?;
            let existing = match ScanData::from_snapshot(&snapshot) {
                Ok(existing) => existing,
                Err(error) if rebuild => {
                    eprintln!("Ignoring unreadable existing data (rebuild): {error}");
                    None
                }
                Err(error) => return Err(error),
            };
            let incremental = !rebuild && existing.is_some();

            let raw = Collector::new(forge.as_ref(), &repo).collect(
                existing.as_ref().filter(|_| incremental),
                info.default_branch(),
            )?;

            // Identities are published to the central registry before any data using them.
            let users = resolver.resolve(&forge.provider(), &raw.external_users(), mode)?;

            let (data, report) = Consolidator::new(&users, &started_at)
                .consolidate(if incremental { existing } else { None }, &raw)?;
            let data = match (incremental, ScanData::from_snapshot(&snapshot)) {
                // A rebuild that finds the same data keeps the previous sync time.
                (false, Ok(Some(existing))) => data.keep_sync_time_if_unchanged(&existing)?,
                _ => data,
            };

            let outcome = store.publish(
                AUTOMATION_BRANCH,
                snapshot.revision(),
                &data.render()?,
                SCAN_COMMIT_MESSAGE,
            )?;

            match outcome {
                PublishOutcome::Published(revision) => {
                    println!(
                        "Scan complete ({}): {} issues, {} PRs, {} commits; fetched {} issues, {} PRs, +{} / -{} commits; published {} to {AUTOMATION_BRANCH}.",
                        if incremental { "incremental" } else { "full" },
                        data.issues().len(),
                        data.pull_requests().len(),
                        data.commits().len(),
                        report.issues_fetched(),
                        report.pull_requests_fetched(),
                        report.commits_added(),
                        report.commits_dropped(),
                        &revision[..7.min(revision.len())],
                    );
                    return Ok(());
                }
                PublishOutcome::Unchanged => {
                    println!("Scan complete: no change, nothing published to {AUTOMATION_BRANCH}.");
                    return Ok(());
                }
                PublishOutcome::Conflict => {
                    eprintln!(
                        "{AUTOMATION_BRANCH} changed during the collection (attempt {attempt}/{MAX_PUBLISH_ATTEMPTS}); recomputing from the new data."
                    );
                }
            }
        }

        Err(format!(
            "{AUTOMATION_BRANCH} kept changing: gave up after {MAX_PUBLISH_ATTEMPTS} attempts. Nothing was published."
        ))
    }

    fn help(&self) -> &'static str {
        REPO_SCANNER_HELP
    }
}
