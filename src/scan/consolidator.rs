use std::collections::{BTreeMap, HashMap, HashSet};

use crate::commit_record::CommitRecord;
use crate::identity::ResolvedIdentities;
use crate::issue_record::IssueRecord;
use crate::pull_request_record::PullRequestRecord;
use crate::scan::raw_collection::{CollectedCommits, RawCollection};
use crate::scan::scan_data::ScanData;

/// What changed between the previous data and the consolidated data.
pub(crate) struct ConsolidationReport {
    pub(crate) issues_fetched: usize,
    pub(crate) pull_requests_fetched: usize,
    pub(crate) commits_added: usize,
    pub(crate) commits_dropped: usize,
}

/// Merge a collection into the previous data.
///
/// Fetched records replace stored ones, other stored records are kept, and the commit
/// history is reconciled with what is actually reachable from the collected tip,
/// which drops commits removed by a history rewrite.
pub(crate) fn consolidate(
    previous: Option<&ScanData>,
    raw: RawCollection,
    users: &ResolvedIdentities,
    started_at: &str,
) -> Result<(ScanData, ConsolidationReport), String> {
    let (stored_issues, stored_pulls, stored_commits) = match previous {
        Some(data) => (
            data.issues().to_vec(),
            data.pull_requests().to_vec(),
            data.commits().to_vec(),
        ),
        None => Default::default(),
    };

    let mut issues = stored_issues
        .into_iter()
        .map(|issue| (issue.metadata().number(), issue))
        .collect::<BTreeMap<_, _>>();
    for meta in &raw.issues {
        issues.insert(meta.number, IssueRecord::from_raw(meta, users)?);
    }

    let mut pulls = stored_pulls
        .into_iter()
        .map(|pr| (pr.metadata().number(), pr))
        .collect::<BTreeMap<_, _>>();
    for pull in &raw.pull_requests {
        let commits = match &pull.commits {
            CollectedCommits::Fetched(commits) => Some(
                commits
                    .iter()
                    .map(|commit| CommitRecord::from_raw(commit, users))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            CollectedCommits::Reuse => Some(
                pulls
                    .get(&pull.raw.meta.number)
                    .map(|stored| stored.commits().to_vec())
                    .ok_or_else(|| {
                        format!(
                            "Pull request #{} has no stored commits to reuse.",
                            pull.raw.meta.number
                        )
                    })?,
            ),
            CollectedCommits::Unavailable => None,
        };
        pulls.insert(
            pull.raw.meta.number,
            PullRequestRecord::from_raw(&pull.raw, commits, users)?,
        );
    }

    let stored_count = stored_commits.len();
    let mut commits_by_sha = stored_commits
        .into_iter()
        .map(|commit| (commit.sha().to_string(), commit))
        .collect::<HashMap<_, _>>();
    for commit in &raw.commits {
        commits_by_sha.insert(commit.sha.clone(), CommitRecord::from_raw(commit, users)?);
    }
    let commits = reachable_commits(commits_by_sha, raw.tip.as_deref())?;
    let commits_added = raw.commits.len();
    let commits_dropped = (stored_count + commits_added).saturating_sub(commits.len());

    let report = ConsolidationReport {
        issues_fetched: raw.issues.len(),
        pull_requests_fetched: raw.pull_requests.len(),
        commits_added,
        commits_dropped,
    };
    let data = ScanData::new(
        issues.into_values().collect(),
        pulls.into_values().collect(),
        commits,
        started_at,
    );

    Ok((data, report))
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
