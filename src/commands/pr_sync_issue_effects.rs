use crate::commands::{PrSyncAutoCloses, PrSyncContext, PrSyncPlan, ReferenceNumber};

pub(crate) struct PrSyncIssueEffects;

impl PrSyncIssueEffects {
    pub(crate) fn build_auto_closes_enrichment_plan(
        context: &PrSyncContext,
    ) -> Result<PrSyncPlan, String> {
        PrSyncAutoCloses::build_plan(context)
    }

    pub(crate) fn collect_part_of_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.part_of_refs().to_vec()
    }

    pub(crate) fn collect_closes_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.closing_refs().to_vec()
    }

    pub(crate) fn collect_reopen_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.reopening_refs().to_vec()
    }

    pub(crate) fn build_done_in_dev_plan(
        context: &PrSyncContext,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        let mut plan = PrSyncPlan::new();

        for issue in Self::collect_closes_issue_numbers(context) {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };

            if !snapshot.is_open() || snapshot.has_label(label) {
                continue;
            }

            plan = plan.with_issue_label_to_add(issue_number, label);
        }

        Ok(plan)
    }

    pub(crate) fn build_reopen_issues_on_dev_plan(
        context: &PrSyncContext,
        label_exists: bool,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        let mut plan = PrSyncPlan::new();

        for issue in Self::collect_reopen_issue_numbers(context) {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };

            if snapshot.is_closed() {
                plan = plan.with_issue_to_reopen(issue_number.clone());
            }

            if label_exists && snapshot.has_label(label) {
                plan = plan.with_issue_label_to_remove(issue_number, label);
            }
        }

        Ok(plan)
    }
}
