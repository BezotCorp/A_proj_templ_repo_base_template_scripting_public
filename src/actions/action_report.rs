use crate::actions::Action;

/// Successfully processed actions within one execution.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionReport {
    pull_request_bodies: usize,
    issue_comments: usize,
    reopened_issues: usize,
    removed_labels: usize,
}

impl ActionReport {
    pub(crate) fn record(&mut self, action: &Action) {
        match action {
            Action::UpdatePullRequestBody { .. } => self.pull_request_bodies += 1,
            Action::UpsertIssueComment { .. } => self.issue_comments += 1,
            Action::ReopenIssue { .. } => self.reopened_issues += 1,
            Action::RemoveIssueLabel { .. } => self.removed_labels += 1,
        }
    }

    pub(crate) fn reopened_issues(&self) -> usize {
        self.reopened_issues
    }

    pub(crate) fn removed_labels(&self) -> usize {
        self.removed_labels
    }

    pub(crate) fn processed(&self) -> usize {
        self.pull_request_bodies + self.issue_comments + self.reopened_issues + self.removed_labels
    }
}
