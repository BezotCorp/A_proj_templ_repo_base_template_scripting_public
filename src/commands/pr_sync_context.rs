use crate::commands::{CommandArgs, GitCli, GitHubCli, PullRequestCommit, ReferenceKind};

#[allow(dead_code)]
pub(crate) struct PrSyncContext {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
    pub(crate) trigger_kind: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) commits: Vec<PullRequestCommit>,
    pub(crate) worktree: String,
}

impl PrSyncContext {
    pub(crate) fn collect(
        args: &CommandArgs,
        github: &GitHubCli,
        git: &GitCli,
    ) -> Result<Self, String> {
        let repo = args.resolve_repo()?;
        let pr = args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
            .ok_or_else(|| "Invalid or missing pr.".to_string())?;
        let pr_number = pr.as_string();
        let mut target_branch = args.extract_flag_value_or("--base", "").to_string();
        let mut origin_branch = args.extract_flag_value_or("--head", "").to_string();
        let worktree = args.extract_flag_value_or("--worktree", ".").to_string();
        let trigger_kind = args
            .extract_flag_value_or("--trigger-kind", "manual")
            .to_string();

        if target_branch.is_empty() {
            target_branch = github.read_pull_request_field(&repo, &pr_number, "baseRefName")?;
        }
        if origin_branch.is_empty() {
            origin_branch = github.read_pull_request_field(&repo, &pr_number, "headRefName")?;
        }

        if target_branch.is_empty() || origin_branch.is_empty() {
            return Err(format!(
                "Unable to resolve base/head refs for PR #{}.",
                pr_number
            ));
        }

        let _ = git.fetch_branches(&worktree, &target_branch, &origin_branch);

        let title = github.read_pull_request_field(&repo, &pr_number, "title")?;
        let body = github.read_pull_request_field(&repo, &pr_number, "body")?;
        let commits = github.read_pull_request_commits(&repo, &pr_number)?;

        Ok(Self {
            repo,
            pr_number,
            origin_branch,
            target_branch,
            trigger_kind,
            title,
            body,
            commits,
            worktree,
        })
    }

    pub(crate) fn commit_messages_text(&self) -> String {
        self.commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    }

    pub(crate) fn payload(&self) -> String {
        let commit_messages = self.commit_messages_text();

        crate::commands::ReferenceText::build_payload(&[
            self.title.as_str(),
            self.body.as_str(),
            &commit_messages,
        ])
    }

    pub(crate) fn body_and_commit_payload(&self) -> String {
        let commit_messages = self.commit_messages_text();

        crate::commands::ReferenceText::build_payload(&[self.body.as_str(), &commit_messages])
    }
}
