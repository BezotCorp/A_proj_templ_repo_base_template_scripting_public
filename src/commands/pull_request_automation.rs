use crate::{
    commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine},
    defaults,
};

pub(crate) struct PullRequestAutomation {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl PullRequestAutomation {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn create_or_update_pull_request(&self) -> Result<(), String> {
        let repo = self.args.resolve_repo()?;
        let base_ref = self
            .args
            .extract_flag_value("--base")
            .map_err(|_| "Missing required flag --base".to_string())?;
        let head_ref = self
            .args
            .extract_flag_value("--head")
            .map_err(|_| "Missing required flag --head".to_string())?;
        let title = self
            .args
            .extract_flag_value("--title")
            .map_err(|_| "Missing required flag --title".to_string())?;
        let worktree = self.args.extract_flag_value_or("--worktree", ".");

        let pr_number = if let Some(existing_pr) = self
            .github
            .find_open_pull_request(&repo, &head_ref, &base_ref)?
        {
            println!("Pull request already exists: {}", existing_pr.show_number());
            existing_pr.as_string()
        } else {
            self.github.create_pull_request(
                &repo,
                &head_ref,
                &base_ref,
                &title,
                "Preparing pull request body through automation.",
            )?;

            self.github
                .find_open_pull_request(&repo, &head_ref, &base_ref)?
                .ok_or_else(|| "Failed to resolve the created pull request.".to_string())?
                .as_string()
        };

        let args = CommandArgs::new(vec![
            "automation".to_string(),
            "generate-pr-description".to_string(),
            "--repo".to_string(),
            repo.clone(),
            "--pr".to_string(),
            pr_number.clone(),
            "--base".to_string(),
            base_ref.clone(),
            "--head".to_string(),
            head_ref.clone(),
            "--worktree".to_string(),
            worktree.to_string(),
            "--trigger-kind".to_string(),
            "manual".to_string(),
        ]);
        let context = PrSyncContext::collect(&args, &self.github, &self.git)?;
        let plan = PrSyncEngine::build_contract_plan(&context, &self.git)?
            .with_label_to_add("pull-request");
        PrSyncApply::apply(&self.github, &context, &plan)?;

        println!(
            "Pull request synchronized for {}{}.",
            defaults::PREFIX_ISSUE_AND_PR,
            pr_number
        );

        Ok(())
    }
}
