use crate::constants::{PATH_ISSUES, PATH_PRS, SCAN_SCHEMA_VERSION};
use crate::records::CommitRecord;
use crate::records::IssueRecord;
use crate::records::PullRequestRecord;
use crate::scan::BranchHead;
use crate::scan::LatestEntry;
use serde::{Deserialize, Serialize};

/// `scan/latest.ron`, computed purely from the consolidated data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LatestIndex {
    schema_version: u32,
    /// Start time of the collection that last changed the data. The next incremental
    /// collection asks the forge for everything updated since then.
    synced_at: String,
    /// The collected branch and the commit it pointed to.
    head: BranchHead,
    issue: Option<LatestEntry>,
    pull_request: Option<LatestEntry>,
    commit: Option<LatestEntry>,
}

impl LatestIndex {
    pub(crate) fn new(
        synced_at: &str,
        head: &BranchHead,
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
        // The latest commit is the recorded tip of the branch, not the newest by date.
        let tip = head
            .tip()
            .and_then(|tip| commits.iter().find(|commit| commit.sha() == tip));

        Self {
            schema_version: SCAN_SCHEMA_VERSION,
            synced_at: synced_at.to_owned(),
            head: head.clone(),
            issue: latest_issue
                .map(|issue| LatestEntry::from_metadata(issue.metadata(), PATH_ISSUES)),
            pull_request: latest_pr.map(|pr| LatestEntry::from_metadata(pr.metadata(), PATH_PRS)),
            commit: tip.map(LatestEntry::from_commit),
        }
    }

    pub(crate) fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub(crate) fn synced_at(&self) -> &str {
        &self.synced_at
    }

    pub(crate) fn head(&self) -> &BranchHead {
        &self.head
    }
}
