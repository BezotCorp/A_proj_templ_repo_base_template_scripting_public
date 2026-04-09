use crate::commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine};

pub(crate) struct PrDirectiveConflictGuard {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl PrDirectiveConflictGuard {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn run(&self) -> Result<(), String> {
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;
        let plan = PrSyncEngine::build_directive_conflict_guard_plan(&context)?;

        PrSyncApply::apply(&self.github, &context, &plan)?;

        println!(
            "Directive conflict guard evaluated for PR #{}.",
            context.pr_number
        );
        Ok(())
    }
}
