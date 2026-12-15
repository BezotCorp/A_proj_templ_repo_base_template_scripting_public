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
        if plan.is_empty() {
            return Ok(0);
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

                scanner.collect_with_rebuild(deleted > 0).map_err(|error| {
                    format!(
                        "{processed} action(s) processed, but repository refresh failed: {error}"
                    )
                })?;

                Ok(processed)
            }
            Err(error) => {
                if let Err(refresh_error) = scanner.collect() {
                    return Err(format!(
                        "{error}\nPost-failure repository refresh also failed: {refresh_error}"
                    ));
                }

                Err(error)
            }
        }
    }
}
