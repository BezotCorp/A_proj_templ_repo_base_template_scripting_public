use crate::commit_record::CommitRecord;
use crate::constants::{PATH_ISSUES, PATH_PRS};
use crate::issue_record::IssueRecord;
use crate::latest_entry::LatestEntry;
use crate::pull_request_record::PullRequestRecord;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LatestIndex {
    issue: Option<LatestEntry>,
    pull_request: Option<LatestEntry>,
    commit: Option<LatestEntry>,
}

impl LatestIndex {
    pub(crate) fn new(
        issues: &[IssueRecord],
        prs: &[PullRequestRecord],
        commits: &[CommitRecord],
    ) -> Self {
        Self {
            issue: issues
                .first()
                .map(|issue| LatestEntry::from_metadata(issue.metadata(), PATH_ISSUES)),
            pull_request: prs
                .first()
                .map(|pr| LatestEntry::from_metadata(pr.metadata(), PATH_PRS)),
            commit: commits.first().map(LatestEntry::from_commit),
        }
    }
}
