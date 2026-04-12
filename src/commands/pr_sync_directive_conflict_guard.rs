use crate::commands::{PrSyncContext, PrSyncDirectiveReport, PrSyncPlan};
use crate::defaults;

pub(crate) struct PrSyncDirectiveConflictGuard;

impl PrSyncDirectiveConflictGuard {
    pub(crate) fn build_plan(context: &PrSyncContext) -> Result<PrSyncPlan, String> {
        let report = PrSyncDirectiveReport::build(context)?;
        let updated_body = report.update_body(&context.body);
        let marker = format!(
            "{} directive-conflict-guard:{} {}",
            defaults::BEGIN_MARKER_COMMENT,
            context.pr_number,
            defaults::END_MARKER_COMMENT
        );

        let mut plan = PrSyncPlan::new().with_body(updated_body);

        if !report.unresolved.is_empty() {
            plan = plan
                .with_comment_upsert(
                    marker.clone(),
                    format!(
                        "{marker}\n{}{}\n### Directive Conflict Guard\n\n❌ Unresolved Closes/Reopen conflicts detected. Add explicit directive decisions in PR body.",
                        defaults::DIRECTIVE_CONFLICT_GUARD_EVALUATED,
                        context.pr_number
                    ),
                )
                .with_guard_error(format!(
                    "Unresolved directive conflicts detected for PR #{}.",
                    context.pr_number
                ));
        } else if !report.resolved.is_empty() {
            plan = plan.with_comment_upsert(
                marker.clone(),
                format!(
                    "{marker}\n{}{}\n### Directive Conflict Guard\n\n✅ Directive conflicts resolved via explicit decisions.",
                    defaults::DIRECTIVE_CONFLICT_GUARD_EVALUATED,
                    context.pr_number
                ),
            );
        }

        Ok(plan)
    }
}
