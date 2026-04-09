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
        let pr = match self
            .args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
        {
            Some(pr) => pr,
            None => {
                println!("No pull request linked to this event; skipping.");
                self.github_actions.write_output("skip", "true")?;
                return Ok(());
            }
        };

        let repo = self.args.resolve_repo()?;
        let pr_number = pr.as_string();
        let mut base_ref = self.args.extract_flag_value_or("--base", "");
        let mut head_ref = self.args.extract_flag_value_or("--head", "");

        if base_ref.is_empty() {
            base_ref = self
                .github
                .read_pull_request_field(&repo, &pr_number, "baseRefName")?;
        }
        if head_ref.is_empty() {
            head_ref = self
                .github
                .read_pull_request_field(&repo, &pr_number, "headRefName")?;
        }

        if base_ref.is_empty() || head_ref.is_empty() {
            return Err(format!(
                "Unable to resolve base/head refs for PR {}.",
                pr.show_number()
            ));
        }

        self.github_actions.write_output("pr_number", &pr_number)?;
        self.github_actions.write_output("base_ref", &base_ref)?;
        self.github_actions.write_output("head_ref", &head_ref)?;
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

    pub(crate) fn generate_and_write_for(
        &self,
        repo: &str,
        pr_number: &str,
        base_ref: &str,
        head_ref: &str,
        worktree: &str,
    ) -> Result<(), String> {
        let args = CommandArgs::new(vec![
            "automation".to_string(),
            "generate-pr-description".to_string(),
            "--repo".to_string(),
            repo.to_string(),
            "--pr".to_string(),
            pr_number.to_string(),
            "--base".to_string(),
            base_ref.to_string(),
            "--head".to_string(),
            head_ref.to_string(),
            "--worktree".to_string(),
            worktree.to_string(),
            "--trigger-kind".to_string(),
            "manual".to_string(),
        ]);
        let context = PrSyncContext::collect(&args, &self.github, &self.git)?;
        let plan = PrSyncEngine::build_contract_plan(&context, &self.git)?;
        PrSyncApply::apply(&self.github, &context, &plan)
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
