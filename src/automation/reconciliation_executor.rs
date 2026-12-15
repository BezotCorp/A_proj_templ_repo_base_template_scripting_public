use crate::actions::ActionPlan;
use crate::automation::{CommandContext, RepoScanner};

pub(crate) struct ReconciliationExecutor<'a> {
    context: &'a CommandContext,
}

impl<'a> ReconciliationExecutor<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    pub(crate) fn execute(&self, repo: &str, plan: &ActionPlan) -> Result<usize, String> {
        self.execute_with_inventory(repo, plan)
            .map(|(processed, _)| processed)
    }

    pub(crate) fn execute_with_inventory(
        &self,
        repo: &str,
        plan: &ActionPlan,
    ) -> Result<(usize, Option<crate::scan::ScanData>), String> {
        if plan.is_empty() {
            return Ok((0, None));
        }

        let execution = self.context.apply(repo, plan);
        let scanner = RepoScanner::new(self.context);

        match execution {
            Ok(report) => {
                let processed = report.processed();

                if report.hierarchy_closed() > 0 || report.hierarchy_reopened() > 0 {
                    println!(
                        "Hierarchy: {} issue(s) closed, {} issue(s) reopened.",
                        report.hierarchy_closed(),
                        report.hierarchy_reopened(),
                    );
                }

                let deleted = report.deleted_issue_actions();

                if deleted > 0 {
                    eprintln!(
                        "{deleted} action(s) skipped because their target issues were deleted."
                    );
                }

                if !plan.changes_inventory() {
                    return Ok((processed, None));
                }

                let inventory = scanner.collect_with_rebuild(deleted > 0).map_err(|error| {
                    format!(
                        "{processed} action(s) processed, but repository refresh failed: {error}"
                    )
                })?;

                Ok((processed, Some(inventory)))
            }
            Err(error) => {
                if plan.changes_inventory()
                    && let Err(refresh_error) = scanner.collect()
                {
                    return Err(format!(
                        "{error}\nPost-failure repository refresh also failed: {refresh_error}"
                    ));
                }

                Err(error)
            }
        }
    }
}
