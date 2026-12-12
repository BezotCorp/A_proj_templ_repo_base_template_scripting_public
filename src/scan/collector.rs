use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::ControlFlow;

use crate::defaults::SINCE_OVERLAP_MINUTES;
use crate::forge::{Forge, PullScope, RawCommit, RawPullRequest};
use crate::format::Timestamp;
use crate::pull_request_record::PullRequestRecord;
use crate::scan::raw_collection::{CollectedCommits, CollectedPull, RawCollection};
use crate::scan::scan_data::ScanData;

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
        let since = previous
            .map(|data| Timestamp::minus_minutes(data.synced_at(), SINCE_OVERLAP_MINUTES))
            .transpose()?;

        let changed = self
            .forge
            .changed_items(self.repo, since.as_deref())
            .map_err(|error| format!("Failed to fetch issues: {error}"))?;
        let changed_pulls = changed
            .iter()
            .filter(|item| item.is_pull_request)
            .map(|item| item.meta.number)
            .collect::<BTreeSet<_>>();
        let issues = changed
            .into_iter()
            .filter(|item| !item.is_pull_request)
            .map(|item| item.meta)
            .collect();

        let pull_requests = self.collect_pull_requests(previous, &changed_pulls)?;
        let (commits, tip) = self.collect_commits(previous, branch)?;

        Ok(RawCollection {
            issues,
            pull_requests,
            commits,
            tip,
        })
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
                        .map(|pull| pull.meta.number)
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

        pulls
            .into_iter()
            .map(|raw| {
                let reusable = previous
                    .and_then(|data| data.pull_request(raw.meta.number))
                    .is_some_and(|stored| Self::commits_still_valid(stored, &raw));
                let commits = if reusable {
                    CollectedCommits::Reuse
                } else {
                    match self
                        .forge
                        .pull_request_commits(self.repo, raw.meta.number)
                        .map_err(|error| {
                            format!(
                                "Failed to fetch commits of pull request #{}: {error}",
                                raw.meta.number
                            )
                        })? {
                        Some(commits) => CollectedCommits::Fetched(commits),
                        None => CollectedCommits::Unavailable,
                    }
                };
                Ok(CollectedPull { raw, commits })
            })
            .collect()
    }

    /// Stored commits of a pull request stay valid while its head and base are unchanged.
    /// A pull request whose commits were unavailable is asked again.
    fn commits_still_valid(stored: &PullRequestRecord, current: &RawPullRequest) -> bool {
        stored.commits_available()
            && stored.head_sha() == current.head_sha
            && stored.base_branch() == current.base_branch
    }

    fn list_pull_requests(&self, scope: PullScope) -> Result<Vec<RawPullRequest>, String> {
        self.forge
            .pull_requests(self.repo, scope)
            .map_err(|error| format!("Failed to fetch pull requests: {error}"))
    }

    /// Walk the branch history, newest first, until every parent of every collected
    /// commit is either collected or already stored. A stored commit has all its
    /// ancestors stored (commits are immutable), so the walk then provably saw all
    /// missing commits, whatever order the forge lists them in.
    fn collect_commits(
        &self,
        previous: Option<&ScanData>,
        branch: &str,
    ) -> Result<(Vec<RawCommit>, Option<String>), String> {
        let known = previous
            .map(|data| {
                data.commits()
                    .iter()
                    .map(|commit| commit.sha())
                    .collect::<HashSet<_>>()
            })
            .unwrap_or_default();

        let mut tip: Option<String> = None;
        let mut collected: BTreeMap<String, RawCommit> = BTreeMap::new();
        let mut frontier: BTreeSet<String> = BTreeSet::new();

        self.forge
            .walk_commits(self.repo, branch, &mut |page| {
                for commit in page {
                    tip.get_or_insert_with(|| commit.sha.clone());
                    if known.contains(commit.sha.as_str()) || collected.contains_key(&commit.sha) {
                        continue;
                    }

                    frontier.remove(&commit.sha);
                    for parent in &commit.parents {
                        if !known.contains(parent.as_str()) && !collected.contains_key(parent) {
                            frontier.insert(parent.clone());
                        }
                    }
                    collected.insert(commit.sha.clone(), commit);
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

        Ok((collected.into_values().collect(), tip))
    }
}
