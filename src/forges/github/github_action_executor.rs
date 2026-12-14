use crate::actions::{Action, ActionExecutor};
use crate::forges::{GithubApi, RepoPath};

impl ActionExecutor for GithubApi {
    fn execute(&self, repo: &str, action: &Action) -> Result<(), String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::UpdatePullRequestBody { number, body } => {
                self.update_pull_request_body(repo, *number, body)
            }
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => self.upsert_issue_comment_by_marker(repo, *number, marker, body),
            Action::ReopenIssue { number } => self.reopen_issue(repo, *number),
            Action::RemoveIssueLabel { number, label } => {
                self.remove_issue_label(repo, *number, label)
            }
        }
    }
}
