use crate::actions::{Action, ActionOutcome};

/// Successfully processed actions and their returned identifiers.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionReport {
    created_pull_requests: Vec<u64>,
    merged_pull_requests: Vec<u64>,
    scheduled_pull_requests: Vec<u64>,
    added_labels: usize,
    pull_request_bodies: usize,
    issue_comments: usize,
    reopened_issues: usize,
    removed_labels: usize,
}

impl ActionReport {
    pub(crate) fn record(&mut self, action: &Action, outcome: ActionOutcome) -> Result<(), String> {
        match (action, outcome) {
            (Action::MergePullRequest { number, .. }, ActionOutcome::PullRequestMerged) => {
                self.merged_pull_requests.push(*number);
            }
            (Action::MergePullRequest { number, .. }, ActionOutcome::PullRequestMergeScheduled) => {
                self.scheduled_pull_requests.push(*number);
            }
            (Action::CreatePullRequest { .. }, ActionOutcome::PullRequestCreated { number })
                if number > 0 =>
            {
                self.created_pull_requests.push(number);
            }
            (Action::AddIssueLabel { .. }, ActionOutcome::Completed) => {
                self.added_labels += 1;
            }
            (Action::UpdatePullRequestBody { .. }, ActionOutcome::Completed) => {
                self.pull_request_bodies += 1;
            }
            (Action::UpsertIssueComment { .. }, ActionOutcome::Completed) => {
                self.issue_comments += 1;
            }
            (Action::ReopenIssue { .. }, ActionOutcome::Completed) => {
                self.reopened_issues += 1;
            }
            (Action::RemoveIssueLabel { .. }, ActionOutcome::Completed) => {
                self.removed_labels += 1;
            }
            _ => {
                return Err("The forge returned an incompatible action outcome.".to_string());
            }
        }

        Ok(())
    }

    pub(crate) fn merged_pull_requests(&self) -> &[u64] {
        &self.merged_pull_requests
    }

    pub(crate) fn scheduled_pull_requests(&self) -> &[u64] {
        &self.scheduled_pull_requests
    }

    pub(crate) fn created_pull_requests(&self) -> &[u64] {
        &self.created_pull_requests
    }

    pub(crate) fn reopened_issues(&self) -> usize {
        self.reopened_issues
    }

    pub(crate) fn removed_labels(&self) -> usize {
        self.removed_labels
    }

    pub(crate) fn processed(&self) -> usize {
        self.created_pull_requests.len()
            + self.merged_pull_requests.len()
            + self.scheduled_pull_requests.len()
            + self.added_labels
            + self.pull_request_bodies
            + self.issue_comments
            + self.reopened_issues
            + self.removed_labels
    }
}
