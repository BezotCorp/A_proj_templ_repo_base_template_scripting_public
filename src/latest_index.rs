use std::collections::BTreeSet;

use crate::commit_record::CommitRecord;
use crate::constants::{PATH_ISSUES, PATH_PRS};
use crate::issue_record::IssueRecord;
use crate::latest_entry::LatestEntry;
use crate::pull_request_record::PullRequestRecord;
use serde::{Deserialize, Serialize};

/// Format of the collected files. Bump it whenever the persisted shape changes.
pub(crate) const SCAN_SCHEMA_VERSION: u32 = 1;

/// `scan/latest.ron`, computed purely from the consolidated data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LatestIndex {
    schema_version: u32,
    /// Start time of the collection that last changed the data. The next incremental
    /// collection asks the forge for everything updated since then.
    synced_at: String,
    issue: Option<LatestEntry>,
    pull_request: Option<LatestEntry>,
    commit: Option<LatestEntry>,
}

impl LatestIndex {
    pub(crate) fn new(
        synced_at: &str,
        issues: &[IssueRecord],
        prs: &[PullRequestRecord],
        commits: &[CommitRecord],
    ) -> Self {
        // Never rely on the order the forge returned items in.
        let latest_issue = issues
            .iter()
            .max_by_key(|issue| (issue.metadata().created_at(), issue.metadata().number()));
        let latest_pr = prs
            .iter()
            .max_by_key(|pr| (pr.metadata().created_at(), pr.metadata().number()));

        Self {
            schema_version: SCAN_SCHEMA_VERSION,
            synced_at: synced_at.to_owned(),
            issue: latest_issue
                .map(|issue| LatestEntry::from_metadata(issue.metadata(), PATH_ISSUES)),
            pull_request: latest_pr.map(|pr| LatestEntry::from_metadata(pr.metadata(), PATH_PRS)),
            commit: Self::tip(commits).map(LatestEntry::from_commit),
        }
    }

    pub(crate) fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub(crate) fn synced_at(&self) -> &str {
        &self.synced_at
    }

    /// The tip of the collected history: the commit that no other commit has as parent.
    /// Should the data hold several such heads, the most recent one wins.
    fn tip(commits: &[CommitRecord]) -> Option<&CommitRecord> {
        let parents = commits
            .iter()
            .flat_map(|commit| commit.parents().iter().map(String::as_str))
            .collect::<BTreeSet<_>>();

        commits
            .iter()
            .filter(|commit| !parents.contains(commit.sha()))
            .max_by_key(|commit| (commit.committed_at(), commit.sha()))
    }
}
