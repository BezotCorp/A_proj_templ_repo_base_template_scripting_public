use std::collections::{BTreeMap, HashMap, HashSet};

use crate::forges::{RawPullCommits, RawPullRequest};
use crate::identity::ResolvedIdentities;
use crate::records::{CommitRecord, IssueRecord, PullRequestRecord};
use crate::scan::{BranchHead, CollectedCommits, ConsolidationReport, RawCollection, ScanData};

/// Merges a collection into the previous data.
///
/// Fetched records replace stored ones, other stored records are kept, and the commit
/// history is reconciled with what is actually reachable from the collected tip, which
/// drops commits removed by a history rewrite. The previous data is consumed and moved,
/// never copied. When nothing changed, the previous `synced_at` is kept so that the
/// published files stay byte-identical.
pub(crate) struct Consolidator<'a> {
    users: &'a ResolvedIdentities,
    started_at: &'a str,
}

impl<'a> Consolidator<'a> {
    pub(crate) fn new(users: &'a ResolvedIdentities, started_at: &'a str) -> Self {
        Self { users, started_at }
    }

    pub(crate) fn consolidate(
        &self,
        previous: Option<ScanData>,
        raw: &RawCollection,
    ) -> Result<(ScanData, ConsolidationReport), String> {
        let head = BranchHead::new(raw.branch(), raw.tip());
        let mut changed = previous.is_none();
        let (stored_issues, stored_pulls, stored_commits, previous_sync) = match previous {
            Some(data) => {
                changed |= data.head() != &head;
                let (issues, pulls, commits, sync) = data.into_parts();
                (issues, pulls, commits, Some(sync))
            }
            None => Default::default(),
        };

        let mut issues = stored_issues
            .into_iter()
            .map(|issue| (issue.metadata().number(), issue))
            .collect::<BTreeMap<_, _>>();
        for meta in raw.issues() {
            let fresh = IssueRecord::from_raw(meta, self.users)?;
            changed |= issues.get(&meta.number()) != Some(&fresh);
            issues.insert(meta.number(), fresh);
        }

        let mut pulls = stored_pulls
            .into_iter()
            .map(|pr| (pr.metadata().number(), pr))
            .collect::<BTreeMap<_, _>>();
        for pull in raw.pull_requests() {
            let number = pull.raw().meta().number();
            let (record, pull_changed) = match pull.commits() {
                CollectedCommits::Reuse => pulls
                    .remove(&number)
                    .ok_or_else(|| {
                        format!("Pull request #{number} has no stored commits to reuse.")
                    })?
                    .refresh(pull.raw(), self.users)?,
                CollectedCommits::Fetched(fetched) => {
                    let mut fresh = self.pull_record(pull.raw(), fetched)?;
                    fresh.refresh_directive_conflicts(pulls.get(&number), &issues)?;
                    let differs = pulls.get(&number) != Some(&fresh);
                    (fresh, differs)
                }
            };
            changed |= pull_changed;
            pulls.insert(number, record);
        }

        let stored_count = stored_commits.len();
        let mut commits_by_sha = stored_commits
            .into_iter()
            .map(|commit| (commit.sha().to_string(), commit))
            .collect::<HashMap<_, _>>();
        for commit in raw.commits() {
            commits_by_sha.insert(
                commit.sha().to_string(),
                CommitRecord::from_raw(commit, self.users)?,
            );
        }
        let commits = Self::reachable_commits(commits_by_sha, raw.tip())?;
        let commits_added = raw.commits().len();
        let commits_dropped = (stored_count + commits_added).saturating_sub(commits.len());
        changed |= commits_added > 0 || commits_dropped > 0;

        let synced_at = match previous_sync {
            Some(previous) if !changed => previous,
            _ => self.started_at.to_string(),
        };
        let data = ScanData::new(
            issues.into_values().collect(),
            pulls.into_values().collect(),
            commits,
            head,
            &synced_at,
        )?;
        let report = ConsolidationReport::new(
            raw.issues().len(),
            raw.pull_requests().len(),
            commits_added,
            commits_dropped,
        );

        Ok((data, report))
    }

    fn pull_record(
        &self,
        raw: &RawPullRequest,
        fetched: &RawPullCommits,
    ) -> Result<PullRequestRecord, String> {
        let commits = fetched
            .commits()
            .iter()
            .map(|commit| CommitRecord::from_raw(commit, self.users))
            .collect::<Result<Vec<_>, _>>()?;

        PullRequestRecord::from_raw(raw, commits, fetched.is_complete(), self.users)
    }

    /// Keep exactly the commits reachable from `tip`. A parent missing from `commits`
    /// means the stored history is inconsistent: nothing must be published from it.
    fn reachable_commits(
        mut commits: HashMap<String, CommitRecord>,
        tip: Option<&str>,
    ) -> Result<Vec<CommitRecord>, String> {
        let mut reachable = Vec::new();
        let mut visited = HashSet::new();
        let mut pending = tip.map(ToString::to_string).into_iter().collect::<Vec<_>>();

        while let Some(sha) = pending.pop() {
            if !visited.insert(sha.clone()) {
                continue;
            }
            let Some(commit) = commits.remove(&sha) else {
                return Err(format!(
                    "Commit {sha} is reachable from the branch tip but missing from the collected data. \
                     Rebuild the data with `automation scan --full`."
                ));
            };

            pending.extend(commit.parents().iter().cloned());
            reachable.push(commit);
        }

        Ok(reachable)
    }
}
