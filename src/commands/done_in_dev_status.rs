use crate::{
    commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine},
    defaults,
};

pub(crate) struct DoneInDevStatus {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl DoneInDevStatus {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn run(&self) -> Result<(), String> {
        let repo = self.args.resolve_repo()?;
        let label = self
            .args
            .extract_flag_value_or(defaults::FLAG_GH_LABEL, defaults::DONE_IN_DEV_LABEL);

        if !self.github.label_exists(&repo, label)? {
            println!("Label '{label}' does not exist in {repo}; skipping.");
            return Ok(());
        }

        match self.resolve_mode()?.as_str() {
            "on-dev-merge" => self.on_dev_merge(label),
            "on-issue-closed" => self.on_issue_closed(&repo, label),
            other => Err(format!(
                "Unsupported --mode '{other}'. Expected on-dev-merge or on-issue-closed."
            )),
        }
    }

    fn on_dev_merge(&self, label: &str) -> Result<(), String> {
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;

        if !context.is_merged() {
            println!("PR #{} is not merged; nothing to do.", context.pr_number);
            return Ok(());
        }

        let plan = PrSyncEngine::build_done_in_dev_plan(&context, label)?;
        PrSyncApply::apply(&self.github, &context, &plan)?;

        Ok(())
    }

    fn on_issue_closed(&self, repo: &str, label: &str) -> Result<(), String> {
        let issue = self.args.resolve_issue_number(defaults::FLAG_GH_ISSUE)?;
        let issue_number = issue.as_string();

        let issue_details = self
            .github
            .read_issue_details(repo, &issue_number)?
            .ok_or_else(|| format!("Issue {} was not found.", issue.show_number()))?;

        if issue_details.state != "CLOSED" {
            println!(
                "Issue {} is not closed; nothing to do.",
                issue.show_number()
            );
            return Ok(());
        }

        if self.github.issue_has_label(repo, &issue_number, label)? {
            self.github.remove_issue_label(repo, &issue_number, label)?;
            println!("Issue {}: removed '{}'.", issue.show_number(), label);
        } else {
            println!("Issue {} has no '{}' label.", issue.show_number(), label);
        }

        Ok(())
    }

    fn resolve_mode(&self) -> Result<String, String> {
        self.args
            .extract_flag_value(defaults::FLAG_GH_MODE)
            .map_err(|error| error.to_string())
    }
}
