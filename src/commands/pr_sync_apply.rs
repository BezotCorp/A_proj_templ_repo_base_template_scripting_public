use crate::commands::{GitHubCli, PrSyncContext, PrSyncPlan};

pub(crate) struct PrSyncApply;

impl PrSyncApply {
    pub(crate) fn apply(
        github: &GitHubCli,
        context: &PrSyncContext,
        plan: &PrSyncPlan,
    ) -> Result<(), String> {
        if let Some(body) = &plan.next_body
            && body != &context.body
        {
            github.update_pull_request_body(&context.repo, &context.pr_number, body)?;
        }

        if !plan.labels_to_add.is_empty() {
            let labels = plan
                .labels_to_add
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            github.add_pull_request_labels(&context.repo, &context.pr_number, &labels)?;
        }

        for comment in &plan.comments_to_upsert {
            github.upsert_issue_comment_by_marker(
                &context.repo,
                &context.pr_number,
                &comment.marker,
                &comment.body,
            )?;
        }

        for issue_number in &plan.issues_to_reopen {
            github.reopen_issue(&context.repo, issue_number)?;
        }

        for issue_label in &plan.issue_labels {
            if issue_label.remove {
                github.remove_issue_label(
                    &context.repo,
                    &issue_label.issue_number,
                    &issue_label.label,
                )?;
            } else {
                github.add_issue_label(
                    &context.repo,
                    &issue_label.issue_number,
                    &issue_label.label,
                )?;
            }
        }

        if let Some(error) = plan.guard_errors.first() {
            return Err(error.clone());
        }

        Ok(())
    }
}
