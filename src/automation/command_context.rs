use crate::actions::{ActionPlan, ActionReport};
use crate::cli::CommandArgs;
use crate::commands::GitCli;
use crate::forges::ForgeConfig;

pub(crate) struct CommandContext {
    args: CommandArgs,
    git: GitCli,
}

impl CommandContext {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            git: GitCli::new(),
        }
    }

    pub(crate) fn args(&self) -> &CommandArgs {
        &self.args
    }

    pub(crate) fn git(&self) -> &GitCli {
        &self.git
    }

    pub(crate) fn apply(&self, repo: &str, plan: &ActionPlan) -> Result<ActionReport, String> {
        if plan.is_empty() {
            return Ok(ActionReport::default());
        }

        let config = ForgeConfig::from_args(&self.args)?;

        self.apply_with_config(&config, repo, plan)
    }

    pub(crate) fn apply_with_config(
        &self,
        config: &ForgeConfig,
        repo: &str,
        plan: &ActionPlan,
    ) -> Result<ActionReport, String> {
        if plan.is_empty() {
            return Ok(ActionReport::default());
        }

        let executor = config.action_executor()?;

        plan.apply(executor.as_ref(), repo)
    }
}
