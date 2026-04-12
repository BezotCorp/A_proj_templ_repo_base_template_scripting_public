use crate::commands::pr_sync_context::PrSyncContext;
use crate::commands::pr_sync_plan::PrSyncPlan;
use crate::commands::validation_gate_status::ValidationGateState;
use crate::commands::{
    BreakingChangeAnalysis, GitCli, GitHubCli, PrSyncBodySections, PrSyncClosureNeutralizer,
    PrSyncDirectiveReport, PrSyncIssueEffects,
};
use crate::defaults;

pub(crate) struct PrSyncEngine;

impl PrSyncEngine {
    pub(crate) fn build_auto_closes_enrichment_plan(
        context: &PrSyncContext,
        _github: &GitHubCli,
    ) -> Result<PrSyncPlan, String> {
        PrSyncIssueEffects::build_auto_closes_enrichment_plan(context)
    }

    pub(crate) fn build_directive_conflict_guard_plan(
        context: &PrSyncContext,
    ) -> Result<PrSyncPlan, String> {
        let report = Self::build_directive_report(context)?;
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

    pub(crate) fn build_closure_neutralizer_plan(
        context: &PrSyncContext,
    ) -> Result<PrSyncPlan, String> {
        PrSyncClosureNeutralizer::build_plan(context)
    }

    pub(crate) fn build_pull_request_automation_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        Self::build_contract_plan(context, git).map(|plan| plan.with_label_to_add("pull-request"))
    }

    pub(crate) fn build_sync_pull_request_label_plan() -> PrSyncPlan {
        PrSyncPlan::new().with_labels_to_add(["automation", "pull-request"])
    }

    pub(crate) fn build_done_in_dev_plan(
        context: &PrSyncContext,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        PrSyncIssueEffects::build_done_in_dev_plan(context, label)
    }

    pub(crate) fn build_reopen_issues_on_dev_plan(
        context: &PrSyncContext,
        label_exists: bool,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        PrSyncIssueEffects::build_reopen_issues_on_dev_plan(context, label_exists, label)
    }

    pub(crate) fn build_contract_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        let breaking_change = BreakingChangeAnalysis::analyze(
            git,
            &context.worktree,
            &context.target_branch,
            &context.origin_branch,
        )?;
        let issue_outcomes = PrSyncBodySections::build_issue_outcomes_section(context)?;
        let key_changes = PrSyncBodySections::build_key_changes_section(&context.commits);
        let change_footprint = PrSyncBodySections::build_change_footprint_section(context, git)?;
        let validation_gate = ValidationGateState::new(breaking_change).render_section();

        let body = format!(
            "### Description\n\nThis pull request merges the `{}` branch into `{}` and summarizes merged pull requests and resolved issues.\n\n{}\n\n### Issue Outcomes\n\n{}\n\n### Key Changes\n\n{}\n\n#### Change Footprint\n\n{}",
            context.origin_branch,
            context.target_branch,
            validation_gate,
            issue_outcomes,
            key_changes,
            change_footprint
        );

        Ok(PrSyncPlan::new().with_body(body))
    }

    pub(crate) fn build_validation_gate_refresh_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        let breaking_change = BreakingChangeAnalysis::analyze(
            git,
            &context.worktree,
            &context.target_branch,
            &context.origin_branch,
        )?;
        let body = ValidationGateState::new(breaking_change).replace_in_body(&context.body);

        Ok(PrSyncPlan::new().with_body(body))
    }

    fn build_directive_report(context: &PrSyncContext) -> Result<PrSyncDirectiveReport, String> {
        PrSyncDirectiveReport::build(context)
    }
}
