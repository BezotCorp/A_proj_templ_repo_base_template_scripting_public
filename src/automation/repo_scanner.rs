use crate::automation::{Command, CommandContext};
use crate::constants::{
    FLAG_FULL, FLAG_STRICT_IDENTITIES, MAX_PUBLISH_ATTEMPTS, SCAN_COMMIT_MESSAGE, SCAN_PATHS,
};
use crate::defaults::{AUTOMATION_BRANCH, REPO_SCANNER_HELP};
use crate::forges::ForgeConfig;
use crate::format::Timestamp;
use crate::identity::{IdentityResolver, IdentityStore, ResolutionMode};
use crate::scan::{Collector, Consolidator, RelationshipInventory, ScanData};
use crate::storage::{GitStore, PublishOutcome};

pub(crate) struct RepoScanner<'a> {
    context: &'a CommandContext,
}

impl<'a> RepoScanner<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl RepoScanner<'_> {
    pub(crate) fn collect(&self) -> Result<ScanData, String> {
        self.collect_with_rebuild(false)
    }

    pub(crate) fn collect_with_rebuild(&self, force_rebuild: bool) -> Result<ScanData, String> {
        self.collect_for_issue(force_rebuild, None)
            .map(|(data, _)| data)
    }

    pub(crate) fn collect_for_issue(
        &self,
        force_rebuild: bool,
        changed: Option<u64>,
    ) -> Result<(ScanData, std::collections::BTreeSet<u64>), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let mode = ResolutionMode::from_strict_flag(args.has_flag(FLAG_STRICT_IDENTITIES));
        let rebuild = force_rebuild || args.has_flag(FLAG_FULL) || mode.requires_full_rebuild();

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
            let remote = forge
                .git_remote(&repo)
                .map_err(|error| format!("Failed to configure Git access to {repo}: {error}"))?;
            let store = GitStore::open(remote)?;
            let snapshot = store.snapshot(AUTOMATION_BRANCH, &SCAN_PATHS)?;
            let existing = match ScanData::from_snapshot(&snapshot) {
                Ok(existing) => existing,
                Err(error) if rebuild => {
                    eprintln!("Ignoring unreadable existing data (rebuild): {error}");
                    None
                }
                Err(error) => return Err(error),
            };
            let mut previous = std::collections::BTreeSet::new();

            if let (Some(data), Some(number)) = (existing.as_ref(), changed) {
                for issue in data.issues() {
                    let owner = issue.metadata().number();
                    let relationships = issue.relationships();

                    if owner == number {
                        if let Some(parent) = relationships.active_parent() {
                            previous.insert(parent);
                        }

                        if relationships.active_tasks().next().is_some() {
                            previous.insert(owner);
                        }
                    }

                    if relationships.active_parent() == Some(number) {
                        previous.insert(number);
                    }

                    if relationships.active_tasks().any(|target| target == number) {
                        previous.insert(owner);
                    }
                }
            }

            let known_deletions = existing
                .as_ref()
                .map(ScanData::confirmed_deleted_references)
                .unwrap_or_default();

            let missing_relationships = existing.as_ref().is_some_and(|data| {
                data.issues()
                    .iter()
                    .any(|issue| issue.relationships().requires_refresh())
            });

            if missing_relationships && !rebuild {
                println!("Refreshing repository inventory to collect issue relationships.");
            }

            let incremental = !rebuild && !missing_relationships && existing.is_some();

            let raw = Collector::new(forge.as_ref(), &repo).collect(
                existing.as_ref().filter(|_| incremental),
                info.default_branch(),
            )?;

            // Identities are published to the central registry before any data using them.
            let users = resolver.resolve(&forge.provider(), &raw.external_users(), mode)?;

            let (mut data, report) = Consolidator::new(&users, &started_at)
                .consolidate(if incremental { existing } else { None }, &raw)?;
            let inventory =
                RelationshipInventory::collect(data.issues(), &known_deletions, |number| {
                    forge.issue_availability(&repo, number).map_err(|error| {
                        format!("Failed to verify missing hierarchy reference #{number}: {error}")
                    })
                })?;

            data.refresh_deleted_references(inventory.confirmed());

            if !inventory.confirmed().is_empty()
                || !inventory.unavailable().is_empty()
                || !inventory.recovered().is_empty()
            {
                println!(
                    "Hierarchy: {} confirmed deletion(s), {} unavailable reference(s), {} accessible issue(s) missing from the inventory, {} targeted check(s).",
                    inventory.confirmed().len(),
                    inventory.unavailable().len(),
                    inventory.recovered().len(),
                    inventory.checks(),
                );
            }

            let data = match (incremental, ScanData::from_snapshot(&snapshot)) {
                // A rebuild that finds the same data keeps the previous sync time.
                (false, Ok(Some(existing))) => {
                    data.retain_conflict_baselines(&existing);
                    data.keep_sync_time_if_unchanged(&existing)?
                }
                _ => data,
            };

            let outcome = store.publish(
                AUTOMATION_BRANCH,
                snapshot.revision(),
                &data.render()?,
                SCAN_COMMIT_MESSAGE,
            )?;

            match &outcome {
                PublishOutcome::Published(_) => {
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
                        outcome.short_revision().unwrap_or_default(),
                    );
                    return Ok((data, previous));
                }
                PublishOutcome::Unchanged => {
                    println!("Scan complete: no change, nothing published to {AUTOMATION_BRANCH}.");
                    return Ok((data, previous));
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
}

impl<'a> Command for RepoScanner<'a> {
    fn run(&self) -> Result<(), String> {
        self.collect().map(|_| ())
    }

    fn help(&self) -> &'static str {
        REPO_SCANNER_HELP
    }
}
