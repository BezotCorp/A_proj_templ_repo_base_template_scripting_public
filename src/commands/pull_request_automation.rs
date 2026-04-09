use crate::{
    commands::{
        CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine, pr_sync_context,
    },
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
            .extract_flag_value(defaults::FLAG_GH_BASE)
            .map_err(|_| "Missing required flag --base".to_string())?;
        let head_ref = self
            .args
            .extract_flag_value(defaults::FLAG_GH_HEAD)
            .map_err(|_| "Missing required flag --head".to_string())?;
        let title = self
            .args
            .extract_flag_value(defaults::FLAG_GH_TITLE)
            .map_err(|_| "Missing required flag --title".to_string())?;
        let worktree = self
            .args
            .extract_flag_value_or(defaults::FLAG_GH_WORKTREE, ".");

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

        let context = PrSyncContext::collect_for_pr(
            &self.github,
            &self.git,
            pr_sync_context::PrSyncRefs {
                repo: repo.clone(),
                pr_number: pr_number.clone(),
                origin_branch: head_ref.clone(),
                target_branch: base_ref.clone(),
            },
            worktree.to_string(),
            "manual".to_string(),
        )?;
        let plan = PrSyncEngine::build_pull_request_automation_plan(&context, &self.git)?;
        PrSyncApply::apply(&self.github, &context, &plan)?;

        println!(
            "Pull request synchronized for {}{}.",
            defaults::PREFIX_ISSUE_AND_PR,
            pr_number
        );

        Ok(())
    }
}
