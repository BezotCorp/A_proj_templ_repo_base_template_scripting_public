use crate::commands::pr_sync_context::PrSyncContext;
use crate::commands::pr_sync_plan::PrSyncPlan;
use crate::commands::validation_gate_status::ValidationGateState;
use crate::commands::{BreakingChangeAnalysis, GitCli, PrSyncBodySections};

pub(crate) struct PrSyncContract;

impl PrSyncContract {
    pub(crate) fn build_plan(context: &PrSyncContext, git: &GitCli) -> Result<PrSyncPlan, String> {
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
}
