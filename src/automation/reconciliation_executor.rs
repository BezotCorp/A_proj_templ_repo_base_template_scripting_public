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

                scanner.collect().map_err(|error| {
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
