use crate::actions::{Action, ActionExecutor, ActionOutcome};
use crate::forges::{GithubApi, RepoPath};

impl ActionExecutor for GithubApi {
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::MergePullRequest {
                number,
                expected_head,
            } => {
                return self.merge_pull_request(repo, *number, expected_head);
            }
            Action::CreatePullRequest {
                title,
                base,
                head,
                body,
            } => {
                let created = self.create_pull_request(repo, title, base, head, body)?;

                return Ok(ActionOutcome::PullRequestCreated {
                    number: created.number(),
                });
            }
            Action::AddIssueLabel { number, label } => {
                self.add_issue_label(repo, *number, label)?;
            }
            Action::UpdatePullRequestBody { number, body } => {
                self.update_pull_request_body(repo, *number, body)?;
            }
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => {
                self.upsert_issue_comment_by_marker(repo, *number, marker, body)?;
            }
            Action::ReopenIssue { number } => {
                self.reopen_issue(repo, *number)?;
            }
            Action::RemoveIssueLabel { number, label } => {
                self.remove_issue_label(repo, *number, label)?;
            }
        }

        Ok(ActionOutcome::Completed)
    }
}
