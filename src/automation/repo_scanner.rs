use crate::automation::CommandContext;
use crate::automation::{IssueEvent, PendingHierarchy};
use crate::commands::Command;
use crate::constants::{
    FLAG_FULL, FLAG_STRICT_IDENTITIES, MAX_PUBLISH_ATTEMPTS, SCAN_COMMIT_MESSAGE, SCAN_PATHS,
};
use crate::defaults::{AUTOMATION_BRANCH, REPO_SCANNER_HELP};
use crate::forges::ForgeConfig;
use crate::format::Timestamp;
use crate::git::GitStore;
use crate::identity::{IdentityResolver, IdentityStore, ResolutionMode};
use crate::scan::{Collector, Consolidator, RelationshipInventory, ScanData};
use crate::storage::PublishOutcome;

pub(crate) struct RepoScanner<'a> {
    context: &'a CommandContext,
}

impl<'a> RepoScanner<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl RepoScanner<'_> {
    pub(crate) fn register_reopenings(
        &self,
        numbers: &std::collections::BTreeSet<u64>,
    ) -> Result<PendingHierarchy, String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let info = forge.repository(&repo).map_err(|error| error.to_string())?;

        if !info.full_name().eq_ignore_ascii_case(&repo) {
            return Err("Repository identity changed before reopening.".to_string());
        }

        for attempt in 1..=MAX_PUBLISH_ATTEMPTS {
            let remote = forge.git_remote(&repo).map_err(|error| error.to_string())?;
            let store = GitStore::open(remote)?;
            let snapshot = store.snapshot(AUTOMATION_BRANCH, &[PendingHierarchy::PATH])?;
            let mut pending = PendingHierarchy::load(snapshot.file(PendingHierarchy::PATH))?;

            if numbers.is_empty() {
                return Ok(pending);
            }

            let generation = format!(
                "{}:{}:{attempt}",
                snapshot.revision().unwrap_or("initial"),
                Timestamp::now()?,
            );

            for number in numbers {
                pending.register(
                    *number,
                    std::collections::BTreeSet::new(),
                    IssueEvent::Reopened,
                    &generation,
                )?;
            }

            let files = std::collections::BTreeMap::from([(
                PendingHierarchy::PATH.to_string(),
                pending.render()?,
            )]);

            match store.publish(
                AUTOMATION_BRANCH,
                snapshot.revision(),
                &files,
                "chore: record pending hierarchy propagation",
            )? {
                PublishOutcome::Published(_) | PublishOutcome::Unchanged => {
                    return Ok(pending);
                }
                PublishOutcome::Conflict => continue,
            }
        }

        Err("Concurrent changes prevented reopening registration.".to_string())
    }

    pub(crate) fn acknowledge_hierarchy(&self, completed: &PendingHierarchy) -> Result<(), String> {
        if completed.is_empty() {
            return Ok(());
        }

        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let info = forge.repository(&repo).map_err(|error| error.to_string())?;

        if !info.full_name().eq_ignore_ascii_case(&repo) {
            return Err("Repository identity changed during hierarchy recovery.".to_string());
        }

        for _ in 1..=MAX_PUBLISH_ATTEMPTS {
            let remote = forge.git_remote(&repo).map_err(|error| error.to_string())?;
            let store = GitStore::open(remote)?;
            let snapshot = store.snapshot(AUTOMATION_BRANCH, &[PendingHierarchy::PATH])?;

            let mut current = PendingHierarchy::load(snapshot.file(PendingHierarchy::PATH))?;

            if current.acknowledge(completed) == 0 {
                return Ok(());
            }

            let files = std::collections::BTreeMap::from([(
                PendingHierarchy::PATH.to_string(),
                current.render()?,
            )]);

            match store.publish(
                AUTOMATION_BRANCH,
                snapshot.revision(),
                &files,
                "chore: acknowledge completed hierarchy reconciliation",
            )? {
                PublishOutcome::Published(_) | PublishOutcome::Unchanged => {
                    return Ok(());
                }
                PublishOutcome::Conflict => continue,
            }
        }

        Err("Concurrent changes prevented hierarchy acknowledgement.".to_string())
    }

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
        changed: Option<(u64, IssueEvent)>,
    ) -> Result<(ScanData, PendingHierarchy), String> {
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
            let mut paths = SCAN_PATHS.to_vec();
            paths.push(PendingHierarchy::PATH);

            let snapshot = store.snapshot(AUTOMATION_BRANCH, &paths)?;
            let mut pending = PendingHierarchy::load(snapshot.file(PendingHierarchy::PATH))?;
            let existing = match ScanData::from_snapshot(&snapshot) {
                Ok(existing) => existing,
                Err(error) if rebuild => {
                    eprintln!("Ignoring unreadable existing data (rebuild): {error}");
                    None
                }
                Err(error) => return Err(error),
            };
            if let Some((number, event)) = changed {
                let previous = existing
                    .as_ref()
                    .map(|data| PendingHierarchy::previous_owners(data, number))
                    .unwrap_or_default();

                let generation = format!(
                    "{}:{started_at}:{attempt}",
                    snapshot.revision().unwrap_or("initial"),
                );

                pending.register(number, previous, event, &generation)?;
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

            let mut files = data.render()?;

            if changed.is_some() {
                files.insert(PendingHierarchy::PATH.to_string(), pending.render()?);
            }

            let outcome = store.publish(
                AUTOMATION_BRANCH,
                snapshot.revision(),
                &files,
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
                    return Ok((data, pending));
                }
                PublishOutcome::Unchanged => {
                    println!("Scan complete: no change, nothing published to {AUTOMATION_BRANCH}.");
                    return Ok((data, pending));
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
