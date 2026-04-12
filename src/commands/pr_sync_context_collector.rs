use crate::commands::{GitCli, GitHubCli, PrSyncContext, PrSyncRefs, PrSyncScanCollector};

pub(crate) struct PrSyncContextCollector;

impl PrSyncContextCollector {
    pub(crate) fn collect_for_pr(
        github: &GitHubCli,
        git: &GitCli,
        refs: PrSyncRefs,
        worktree: String,
        trigger_kind: String,
    ) -> Result<PrSyncContext, String> {
        let _ = git.fetch_branches(&worktree, &refs.target_branch, &refs.origin_branch);

        let pr_details = github.read_pull_request_details(&refs.repo, &refs.pr_number)?;
        let title = pr_details.title;
        let body = pr_details.body;
        let state = pr_details.state;
        let author_login = pr_details.author_login;
        let commits = github.read_pull_request_commits(&refs.repo, &refs.pr_number)?;
        let (commits, scan) =
            PrSyncScanCollector::collect(github, &refs.repo, &title, &body, commits)?;

        Ok(PrSyncContext {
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
            scan,
        })
    }
}
