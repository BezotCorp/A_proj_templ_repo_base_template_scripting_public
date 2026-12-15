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

    pub(crate) fn merge_pull_request(
        &mut self,
        number: u64,
        expected_head: &str,
    ) -> Result<(), String> {
        if number == 0 {
            return Err("Invalid pull request number.".to_string());
        }

        if !matches!(expected_head.len(), 40 | 64)
            || !expected_head.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Invalid expected pull request head.".to_string());
        }

        if self.actions.iter().any(|action| {
            matches!(
                action,
                Action::MergePullRequest { number: existing, .. }
                    if *existing == number
            )
        }) {
            return Err(format!(
                "A merge is already scheduled for pull request #{number}."
            ));
        }

        self.actions.push(Action::MergePullRequest {
            number,
            expected_head: expected_head.to_string(),
        });

        Ok(())
    }

    pub(crate) fn create_pull_request(
        &mut self,
        title: &str,
        base: &str,
        head: &str,
        body: &str,
    ) -> Result<(), String> {
        if title.trim().is_empty()
            || base.trim().is_empty()
            || head.trim().is_empty()
            || body.trim().is_empty()
        {
            return Err("Pull request creation requires a title, branches and body.".to_string());
        }

        if base == head {
            return Err("Pull request branches must be different.".to_string());
        }

        self.actions.push(Action::CreatePullRequest {
            title: title.to_string(),
            base: base.to_string(),
            head: head.to_string(),
            body: body.to_string(),
        });

        Ok(())
    }

    pub(crate) fn ensure_issue_labels(
        &mut self,
        number: u64,
        current: &[String],
        required: &[&str],
    ) {
        for label in required {
            if current.iter().any(|existing| existing == *label) {
                continue;
            }

            let scheduled = self.actions.iter().any(|action| {
                matches!(
                    action,
                    Action::AddIssueLabel {
                        number: target,
                        label: planned,
                    } if *target == number && planned == *label
                )
            });

            if !scheduled {
                self.add_issue_label(number, label);
            }
        }
    }

    pub(crate) fn add_issue_label(&mut self, number: u64, label: &str) {
        self.actions.push(Action::AddIssueLabel {
            number,
            label: label.to_string(),
        });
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

    pub(crate) fn update_existing_issue_comment(&mut self, number: u64, marker: &str, body: &str) {
        self.actions.push(Action::UpdateExistingIssueComment {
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
        for action in &self.actions {
            match action {
                Action::CreatePullRequest { body, .. }
                | Action::UpdatePullRequestBody { body, .. } => {
                    crate::automation::PullRequestBodyBudget::validate(body)?;
                }
                _ => {}
            }
        }

        let mut report = ActionReport::default();
        let mut deleted_issues = std::collections::BTreeSet::new();

        for action in &self.actions {
            let position = report.processed() + 1;

            let issue_number = match action {
                Action::AddIssueLabel { number, .. }
                | Action::RemoveIssueLabel { number, .. }
                | Action::ReopenIssue { number } => Some(*number),
                _ => None,
            };

            if let Some(number) = issue_number
                && deleted_issues.contains(&number)
            {
                report.record(
                    action,
                    crate::actions::ActionOutcome::IssueDeleted { number },
                )?;

                continue;
            }

            let outcome = executor.execute(repo, action).map_err(|error| {
                format!(
                    "Action {position}/{} failed after {} successful action(s): {error}",
                    self.actions.len(),
                    report.processed(),
                )
            })?;

            if let crate::actions::ActionOutcome::IssueDeleted { number } = outcome {
                deleted_issues.insert(number);

                eprintln!(
                    "Issue #{number} was deleted during execution. Skipping its remaining lifecycle actions."
                );
            }

            report.record(action, outcome).map_err(|error| {
                format!(
                    "Action {position}/{} returned an invalid result: {error}",
                    self.actions.len(),
                )
            })?;
        }

        Ok(report)
    }
}
