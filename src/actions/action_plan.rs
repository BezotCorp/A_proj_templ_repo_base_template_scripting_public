use crate::actions::{Action, ActionExecutor, ActionReport};

/// Ordered repository mutations produced by business rules.
///
/// Planning performs no network access. Execution stops at the first
/// failure and preserves the order of the requested mutations.
#[derive(Debug, Default)]
pub(crate) struct ActionPlan {
    actions: Vec<Action>,
}

impl ActionPlan {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    pub(crate) fn update_pull_request_body(&mut self, number: u64, current: &str, desired: &str) {
        if current == desired {
            return;
        }

        self.actions.push(Action::UpdatePullRequestBody {
            number,
            body: desired.to_string(),
        });
    }

    pub(crate) fn upsert_issue_comment(&mut self, number: u64, marker: &str, body: &str) {
        self.actions.push(Action::UpsertIssueComment {
            number,
            marker: marker.to_string(),
            body: body.to_string(),
        });
    }

    pub(crate) fn reopen_issue(&mut self, number: u64) {
        self.actions.push(Action::ReopenIssue { number });
    }

    pub(crate) fn remove_issue_label(&mut self, number: u64, label: &str) {
        self.actions.push(Action::RemoveIssueLabel {
            number,
            label: label.to_string(),
        });
    }

    pub(crate) fn apply(
        &self,
        executor: &dyn ActionExecutor,
        repo: &str,
    ) -> Result<ActionReport, String> {
        let mut report = ActionReport::default();

        for action in &self.actions {
            executor.execute(repo, action).map_err(|error| {
                format!(
                    "Action {}/{} failed after {} successful action(s): {error}",
                    report.processed() + 1,
                    self.actions.len(),
                    report.processed(),
                )
            })?;

            report.record(action);
        }

        Ok(report)
    }
}
