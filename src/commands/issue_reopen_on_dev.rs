use crate::commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine};

pub(crate) struct IssueReopenOnDev {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl IssueReopenOnDev {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn run(&self) -> Result<(), String> {
        let repo = self.args.resolve_repo()?;
        let label = self.args.extract_flag_value_or("--label", "done-in-dev");
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;

        if !context.targets_dev() {
            println!(
                "PR #{} does not target dev; nothing to do.",
                context.pr_number
            );
            return Ok(());
        }

        let label_exists = self.github.label_exists(&repo, label)?;
        let plan = PrSyncEngine::build_reopen_issues_on_dev_plan(
            &context,
            &self.github,
            label_exists,
            label,
        )?;
        PrSyncApply::apply(&self.github, &context, &plan)?;

        Ok(())
    }
}
