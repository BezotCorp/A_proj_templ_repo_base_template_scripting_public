use crate::actions::{Action, ActionOutcome};

/// Successfully processed actions and their returned identifiers.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionReport {
    created_pull_requests: Vec<u64>,
    ready_pull_requests: usize,
    merged_pull_requests: Vec<u64>,
    scheduled_pull_requests: Vec<u64>,
    added_labels: usize,
    pull_request_bodies: usize,
    issue_comments: usize,
    reopened_issues: usize,
    removed_labels: usize,
    deleted_issue_actions: usize,
    already_absent_labels: usize,
    linked_parents: usize,
    closed_milestones: usize,
    preserved_milestones: usize,
    existing_parents: usize,
    hierarchy_closed: usize,
    hierarchy_reopened: usize,
    hierarchy_unchanged: usize,
}

impl ActionReport {
    pub(crate) fn record(&mut self, action: &Action, outcome: ActionOutcome) -> Result<(), String> {
        match (action, outcome) {
            (Action::CloseMilestone { .. }, ActionOutcome::MilestoneClosed) => {
                self.closed_milestones += 1;
            }
            (Action::CloseMilestone { .. }, ActionOutcome::MilestonePreserved) => {
                self.preserved_milestones += 1;
            }
            (
                Action::TransitionHierarchyIssue { open: false, .. },
                ActionOutcome::HierarchyIssueClosed,
            ) => {
                self.hierarchy_closed += 1;
            }
            (
                Action::TransitionHierarchyIssue { open: true, .. },
                ActionOutcome::HierarchyIssueReopened,
            ) => {
                self.hierarchy_reopened += 1;
            }
            (
                Action::TransitionHierarchyIssue { .. },
                ActionOutcome::HierarchyIssueAlreadySynchronized,
            ) => {
                self.hierarchy_unchanged += 1;
            }
            (Action::LinkIssueParent { .. }, ActionOutcome::IssueParentLinked) => {
                self.linked_parents += 1;
            }
            (Action::LinkIssueParent { .. }, ActionOutcome::IssueParentAlreadyLinked) => {
                self.existing_parents += 1;
            }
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
            (Action::MarkPullRequestReady { .. }, ActionOutcome::Completed) => {
                self.ready_pull_requests += 1;
            }
            (
                Action::AddIssueLabel { number, .. }
                | Action::RemoveIssueLabel { number, .. }
                | Action::ReopenIssue { number },
                ActionOutcome::IssueDeleted { number: deleted },
            ) if *number == deleted && deleted > 0 => {
                self.deleted_issue_actions += 1;
            }
            (Action::RemoveIssueLabel { .. }, ActionOutcome::IssueLabelAlreadyAbsent) => {
                self.already_absent_labels += 1;
            }
            (Action::AddIssueLabel { .. }, ActionOutcome::Completed) => {
                self.added_labels += 1;
            }
            (Action::UpdatePullRequestBody { .. }, ActionOutcome::Completed) => {
                self.pull_request_bodies += 1;
            }
            (
                Action::UpsertIssueComment { .. } | Action::UpdateExistingIssueComment { .. },
                ActionOutcome::Completed,
            ) => {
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

    pub(crate) fn deleted_issue_actions(&self) -> usize {
        self.deleted_issue_actions
    }

    pub(crate) fn already_absent_labels(&self) -> usize {
        self.already_absent_labels
    }

    pub(crate) fn linked_parents(&self) -> usize {
        self.linked_parents
    }

    pub(crate) fn existing_parents(&self) -> usize {
        self.existing_parents
    }

    pub(crate) fn hierarchy_closed(&self) -> usize {
        self.hierarchy_closed
    }

    pub(crate) fn hierarchy_reopened(&self) -> usize {
        self.hierarchy_reopened
    }

    pub(crate) fn closed_milestones(&self) -> usize {
        self.closed_milestones
    }

    pub(crate) fn preserved_milestones(&self) -> usize {
        self.preserved_milestones
    }

    pub(crate) fn processed(&self) -> usize {
        self.created_pull_requests.len()
            + self.ready_pull_requests
            + self.merged_pull_requests.len()
            + self.scheduled_pull_requests.len()
            + self.added_labels
            + self.pull_request_bodies
            + self.issue_comments
            + self.reopened_issues
            + self.removed_labels
            + self.deleted_issue_actions
            + self.already_absent_labels
            + self.linked_parents
            + self.existing_parents
            + self.closed_milestones
            + self.preserved_milestones
            + self.hierarchy_closed
            + self.hierarchy_reopened
            + self.hierarchy_unchanged
    }
}
