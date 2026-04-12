use crate::commands::pr_sync_context::PrSyncContext;
use crate::commands::pr_sync_plan::PrSyncPlan;
use crate::commands::{
    GitCli, GitHubCli, PrSyncClosureNeutralizer, PrSyncContract, PrSyncDirectiveConflictGuard,
    PrSyncIssueEffects,
};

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
        PrSyncDirectiveConflictGuard::build_plan(context)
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
        PrSyncContract::build_plan(context, git)
    }

    pub(crate) fn build_validation_gate_refresh_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        PrSyncContract::build_validation_gate_refresh_plan(context, git)
    }
}
