use crate::commands::{
    CommandArgs, GitCli, GitHubActions, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine,
    ReferenceKind,
};

pub(crate) struct PrBodyContractSync {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
    github_actions: GitHubActions,
}

impl PrBodyContractSync {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
            github_actions: GitHubActions,
        }
    }

    pub(crate) fn resolve_context_to_github_output(&self) -> Result<(), String> {
        match self
            .args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
        {
            Some(_) => {}
            None => {
                println!("No pull request linked to this event; skipping.");
                self.github_actions.write_output("skip", "true")?;
                return Ok(());
            }
        }

        let refs = PrSyncContext::resolve_refs(&self.args, &self.github)?;

        self.github_actions
            .write_output("pr_number", &refs.pr_number)?;
        self.github_actions
            .write_output("base_ref", &refs.target_branch)?;
        self.github_actions
            .write_output("head_ref", &refs.origin_branch)?;
        self.github_actions.write_output("skip", "false")?;
        Ok(())
    }

    pub(crate) fn generate_and_optionally_write(&self) -> Result<(), String> {
        let context = self.resolve_sync_context()?;
        let plan = PrSyncEngine::build_contract_plan(&context, &self.git)?;
        let generated_body = plan
            .next_body
            .clone()
            .ok_or_else(|| "PR sync plan did not produce a body.".to_string())?;

        if self.args.has_flag("--write-pr") {
            if generated_body != context.body {
                PrSyncApply::apply(&self.github, &context, &plan)?;
                println!("Updated PR body: #{}", context.pr_number);
            } else {
                println!("PR body already up-to-date: #{}", context.pr_number);
            }
        } else {
            println!("{generated_body}");
        }

        Ok(())
    }

    pub(crate) fn guard_contract(&self) -> Result<(), String> {
        let context = self.resolve_sync_context()?;
        let plan = PrSyncEngine::build_contract_plan(&context, &self.git)?;
        let expected = plan
            .next_body
            .clone()
            .ok_or_else(|| "PR sync plan did not produce a body.".to_string())?;
        let current = context.body.clone();

        if expected != current {
            return Err("PR body contract mismatch after auto-sync.".to_string());
        }

        Ok(())
    }

    fn resolve_sync_context(&self) -> Result<PrSyncContext, String> {
        if self
            .args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
            .is_none()
        {
            return Err("Invalid or missing pr.".to_string());
        }

        PrSyncContext::collect(&self.args, &self.github, &self.git)
    }
}
