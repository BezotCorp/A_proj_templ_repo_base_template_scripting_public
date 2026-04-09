use crate::commands::{
    CommandArgs, GitCli, GitHubCli, PrSyncContext, ReferenceNumber, ReferenceText,
};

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

        if context.target_branch != "dev" {
            println!(
                "PR #{} does not target dev; nothing to do.",
                context.pr_number
            );
            return Ok(());
        }

        let label_exists = self.github.label_exists(&repo, &label)?;

        for issue in self.read_reopen_issue_numbers(&context) {
            let issue_number = issue.as_string();
            let issue_details = match self.github.read_issue_details(&repo, &issue_number)? {
                Some(details) => details,
                None => continue,
            };

            if issue_details.state == "CLOSED" {
                self.github.reopen_issue(&repo, &issue_number)?;
                println!("Issue {}: reopened.", issue.show_number());
            } else {
                println!("Issue {}: already open.", issue.show_number());
            }

            if label_exists && self.github.issue_has_label(&repo, &issue_number, &label)? {
                self.github
                    .remove_issue_label(&repo, &issue_number, &label)?;
                println!("Issue {}: removed '{}'.", issue.show_number(), label);
            }
        }

        Ok(())
    }

    fn read_reopen_issue_numbers(&self, context: &PrSyncContext) -> Vec<ReferenceNumber> {
        let commit_messages = context
            .commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>();

        ReferenceText::collect_issue_references(
            context
                .title
                .lines()
                .chain(context.body.lines())
                .chain(commit_messages),
            |line| line.to_ascii_lowercase().contains("reopen"),
        )
    }
}
