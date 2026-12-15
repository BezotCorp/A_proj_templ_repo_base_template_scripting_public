use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::ControlFlow;

use crate::constants::SINCE_OVERLAP_MINUTES;
use crate::forges::{
    Forge, ForgeError, PullScope, RawCommit, RawIssue, RawItemMeta, RawPullCommits, RawPullRequest,
};
use crate::format::Timestamp;
use crate::scan::{CollectedCommits, CollectedPull, PullCommitFallback, RawCollection, ScanData};

/// Fetches from the forge what is needed to bring `previous` up to date
/// (or everything, when there is no previous data).
pub(crate) struct Collector<'a> {
    forge: &'a dyn Forge,
    repo: &'a str,
}

impl<'a> Collector<'a> {
    pub(crate) fn new(forge: &'a dyn Forge, repo: &'a str) -> Self {
        Self { forge, repo }
    }

    pub(crate) fn collect(
        &self,
        previous: Option<&ScanData>,
        branch: &str,
    ) -> Result<RawCollection, String> {
        let tip = self
            .forge
            .branch_tip(self.repo, branch)
            .map_err(|error| format!("Failed to read branch {branch}: {error}"))?;

        let since = previous
            .map(|data| Timestamp::minus_minutes(data.synced_at(), SINCE_OVERLAP_MINUTES))
            .transpose()?;
        let changed = self
            .forge
            .changed_items(self.repo, since.as_deref())
            .map_err(|error| format!("Failed to fetch issues: {error}"))?;

        let (changed_pulls, changed_issues): (Vec<_>, Vec<_>) =
            changed.into_iter().partition(RawIssue::is_pull_request);
        let changed_pulls = changed_pulls
            .iter()
            .map(|item| item.meta().number())
            .collect::<BTreeSet<_>>();
        let issues = changed_issues
            .into_iter()
            .map(RawIssue::into_meta)
            .collect::<Vec<RawItemMeta>>();

        let pull_requests = self.collect_pull_requests(previous, &changed_pulls)?;
        let commits = match &tip {
            Some(tip) => self.collect_commits(previous, branch, tip)?,
            None => Vec::new(),
        };

        Ok(RawCollection::new(
            branch,
            issues,
            pull_requests,
            commits,
            tip,
        ))
    }

    fn collect_pull_requests(
        &self,
        previous: Option<&ScanData>,
        changed: &BTreeSet<u64>,
    ) -> Result<Vec<CollectedPull>, String> {
        let pulls =
            match previous {
                None => self.list_pull_requests(PullScope::All)?,
                Some(data) => {
                    // Open pull requests are always refreshed: pushes to their branch are not
                    // guaranteed to move any timestamp. Every other pull request is fetched
                    // only if it changed, or if it was open and is not anymore.
                    let mut pulls = self.list_pull_requests(PullScope::Open)?;
                    let open = pulls
                        .iter()
                        .map(|pull| pull.meta().number())
                        .collect::<BTreeSet<_>>();

                    let stale = changed
                        .iter()
                        .copied()
                        .chain(data.open_pull_requests().map(|pr| pr.metadata().number()))
                        .filter(|number| !open.contains(number))
                        .collect::<BTreeSet<_>>();
                    for number in stale {
                        pulls.push(self.forge.pull_request(self.repo, number).map_err(
                            |error| format!("Failed to fetch pull request #{number}: {error}"),
                        )?);
                    }
                    pulls
                }
            };

        let mut fallback = PullCommitFallback::new(self.forge, self.repo);

        pulls
            .into_iter()
            .map(|raw| {
                let number = raw.meta().number();
                let reusable = previous
                    .and_then(|data| data.pull_request(number))
                    .is_some_and(|stored| stored.commits_reusable_for(&raw));
                let commits = if reusable {
                    CollectedCommits::Reuse
                } else {
                    let listing = self.pull_commits(number)?;
                    let previous_pull = previous.and_then(|data| data.pull_request(number));

                    let recover_merged = raw.is_merged()
                        && previous_pull.is_some_and(|stored| {
                            !stored.is_merged()
                                && !stored.base_sha().is_empty()
                                && !stored.head_sha().is_empty()
                                && stored.base_sha() == raw.base_sha()
                                && stored.head_sha() == raw.head_sha()
                        });

                    let commits = if recover_merged && !listing.is_complete() {
                        fallback.recover_merged(&raw, listing)?
                    } else {
                        fallback.complete(&raw, listing)?
                    };
                    CollectedCommits::Fetched(commits)
                };
                Ok(CollectedPull::new(raw, commits))
            })
            .collect()
    }

    fn pull_commits(&self, number: u64) -> Result<RawPullCommits, String> {
        self.forge
            .pull_request_commits(self.repo, number)
            .map_err(|error| format!("Failed to fetch commits of pull request #{number}: {error}"))
    }

    fn list_pull_requests(&self, scope: PullScope) -> Result<Vec<RawPullRequest>, String> {
        self.forge
            .pull_requests(self.repo, scope)
            .map_err(|error| format!("Failed to fetch pull requests: {error}"))
    }

    /// Walk the history from `tip`, newest first, until every parent of every collected
    /// commit is either collected or already stored. A stored commit has all its
    /// ancestors stored (commits are immutable), so the walk then provably saw all
    /// missing commits, whatever order the forge lists them in.
    fn collect_commits(
        &self,
        previous: Option<&ScanData>,
        branch: &str,
        tip: &str,
    ) -> Result<Vec<RawCommit>, String> {
        let known = previous
            .map(|data| {
                data.commits()
                    .iter()
                    .map(|commit| commit.sha())
                    .collect::<HashSet<_>>()
            })
            .unwrap_or_default();

        let mut first = true;
        let mut collected: BTreeMap<String, RawCommit> = BTreeMap::new();
        let mut frontier: BTreeSet<String> = BTreeSet::new();

        self.forge
            .walk_commits(self.repo, tip, &mut |page| {
                for commit in page {
                    // The listing starts at the commit it was asked to start from.
                    if std::mem::take(&mut first) && commit.sha() != tip {
                        return Err(ForgeError::malformed(format!(
                            "the history of {tip} starts with {}",
                            commit.sha()
                        )));
                    }
                    if known.contains(commit.sha()) || collected.contains_key(commit.sha()) {
                        continue;
                    }

                    frontier.remove(commit.sha());
                    for parent in commit.parents() {
                        if !known.contains(parent.as_str()) && !collected.contains_key(parent) {
                            frontier.insert(parent.clone());
                        }
                    }
                    collected.insert(commit.sha().to_string(), commit);
                }

                Ok(if frontier.is_empty() {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                })
            })
            .map_err(|error| format!("Failed to fetch commits: {error}"))?;

        if !frontier.is_empty() {
            return Err(format!(
                "The forge history of '{branch}' is incomplete: {} parent commit(s) were never listed.",
                frontier.len()
            ));
        }

        Ok(collected.into_values().collect())
    }
}
