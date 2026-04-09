use crate::commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine};

pub(crate) struct PrValidationRefresh {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl PrValidationRefresh {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn refresh(&self) -> Result<(), String> {
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;
        let plan = PrSyncEngine::build_validation_gate_refresh_plan(&context, &self.git)?;
        let new_body = plan
            .next_body
            .clone()
            .ok_or_else(|| "PR sync plan did not produce a body.".to_string())?;

        if new_body == context.body {
            println!("PR unchanged: #{}", context.pr_number);
            return Ok(());
        }

        PrSyncApply::apply(&self.github, &context, &plan)?;
        println!("PR updated: #{}", context.pr_number);
        Ok(())
    }
}
