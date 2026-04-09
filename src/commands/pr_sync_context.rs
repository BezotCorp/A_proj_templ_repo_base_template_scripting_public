use crate::commands::{CommandArgs, GitCli, GitHubCli, PullRequestCommit, ReferenceKind};

#[allow(dead_code)]
pub(crate) struct PrSyncRefs {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
}

#[allow(dead_code)]
pub(crate) struct PrSyncContext {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
    pub(crate) trigger_kind: String,
    pub(crate) state: String,
    pub(crate) author_login: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) commits: Vec<PullRequestCommit>,
    pub(crate) worktree: String,
}

impl PrSyncContext {
    fn read_pr_refs(
        github: &GitHubCli,
        repo: &str,
        pr_number: &str,
    ) -> Result<(String, String), String> {
        let target_branch = github.read_pull_request_field(repo, pr_number, "baseRefName")?;
        let origin_branch = github.read_pull_request_field(repo, pr_number, "headRefName")?;
        Ok((target_branch, origin_branch))
    }

    pub(crate) fn resolve_refs(
        args: &CommandArgs,
        github: &GitHubCli,
    ) -> Result<PrSyncRefs, String> {
        let repo = args.resolve_repo()?;
        let pr = args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
            .ok_or_else(|| "Invalid or missing pr.".to_string())?;
        let pr_number = pr.as_string();
        let mut target_branch = args.extract_flag_value_or("--base", "").to_string();
        let mut origin_branch = args.extract_flag_value_or("--head", "").to_string();

        if target_branch.is_empty() || origin_branch.is_empty() {
            let (resolved_target_branch, resolved_origin_branch) =
                Self::read_pr_refs(github, &repo, &pr_number)?;
            if target_branch.is_empty() {
                target_branch = resolved_target_branch;
            }
            if origin_branch.is_empty() {
                origin_branch = resolved_origin_branch;
            }
        }

        if target_branch.is_empty() || origin_branch.is_empty() {
            return Err(format!(
                "Unable to resolve base/head refs for PR #{}.",
                pr_number
            ));
        }

        Ok(PrSyncRefs {
            repo,
            pr_number,
            origin_branch,
            target_branch,
        })
    }

    pub(crate) fn collect_for_pr(
        github: &GitHubCli,
        git: &GitCli,
        refs: PrSyncRefs,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let _ = git.fetch_branches(&worktree, &refs.target_branch, &refs.origin_branch);

        let title = github.read_pull_request_field(&refs.repo, &refs.pr_number, "title")?;
        let body = github.read_pull_request_field(&refs.repo, &refs.pr_number, "body")?;
        let state = github.read_pull_request_field(&refs.repo, &refs.pr_number, "state")?;
        let author_login = github.read_pull_request_author_login(&refs.repo, &refs.pr_number)?;
        let commits = github.read_pull_request_commits(&refs.repo, &refs.pr_number)?;

        Ok(Self {
            repo: refs.repo,
            pr_number: refs.pr_number,
            origin_branch: refs.origin_branch,
            target_branch: refs.target_branch,
            trigger_kind,
            state,
            author_login,
            title,
            body,
            commits,
            worktree,
        })
    }

    pub(crate) fn collect_for_existing_pr(
        github: &GitHubCli,
        git: &GitCli,
        repo: String,
        pr_number: String,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let (target_branch, origin_branch) = Self::read_pr_refs(github, &repo, &pr_number)?;

        Self::collect_for_pr(
            github,
            git,
            PrSyncRefs {
                repo,
                pr_number,
                origin_branch,
                target_branch,
            },
            worktree,
            trigger_kind,
        )
    }

    pub(crate) fn collect(
        args: &CommandArgs,
        github: &GitHubCli,
        git: &GitCli,
    ) -> Result<Self, String> {
        let refs = Self::resolve_refs(args, github)?;
        let worktree = args.extract_flag_value_or("--worktree", ".").to_string();
        let trigger_kind = args
            .extract_flag_value_or("--trigger-kind", "manual")
            .to_string();

        Self::collect_for_pr(github, git, refs, worktree, trigger_kind)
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

    pub(crate) fn targets_branch(&self, branch: &str) -> bool {
        self.target_branch == branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_branch("dev")
    }

    pub(crate) fn is_open(&self) -> bool {
        self.state == "OPEN"
    }

    pub(crate) fn is_merged(&self) -> bool {
        self.state == "MERGED"
    }
}
