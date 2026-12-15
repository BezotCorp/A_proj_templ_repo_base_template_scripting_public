use crate::actions::{Action, ActionExecutor, ActionOutcome};
use crate::forges::{GithubApi, IssueComment, RepoPath};

impl ActionExecutor for GithubApi {
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::CloseMilestone { number, id } => {
                return crate::forges::MilestoneClosure::execute(
                    crate::forges::ManagedCommentClient::comment_transport(self),
                    repo,
                    *number,
                    *id,
                    true,
                )
                .map_err(|error| format!("Failed to reconcile milestone #{number}: {error}"));
            }
            Action::TransitionHierarchyIssue {
                number,
                open,
                relationships,
                requirements,
            } => {
                return self.transition_hierarchy_issue(
                    repo,
                    *number,
                    *open,
                    relationships,
                    requirements,
                );
            }
            Action::LinkIssueParent {
                child,
                parent,
                child_id,
                parent_id,
            } => {
                return self.link_issue_parent(repo, *child, *parent, child_id, parent_id);
            }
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
                allow_to_merge,
            } => {
                let created =
                    self.create_pull_request(repo, title, base, head, body, *allow_to_merge)?;

                return Ok(ActionOutcome::PullRequestCreated {
                    number: created.number(),
                });
            }
            Action::MarkPullRequestReady {
                number,
                expected_head,
            } => {
                return self.mark_pull_request_ready(repo, *number, expected_head);
            }
            Action::AddIssueLabel { number, label } => {
                return self.add_issue_label(repo, *number, label);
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
            Action::UpdateExistingIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::update_existing(self, repo, *number, marker, body).map_err(
                    |error| {
                        format!("Failed to update existing GitHub comment on #{number}: {error}")
                    },
                )?;
            }
            Action::ReopenIssue { number } => {
                return self.reopen_issue(repo, *number);
            }
            Action::RemoveIssueLabel { number, label } => {
                return self.remove_issue_label(repo, *number, label);
            }
        }

        Ok(ActionOutcome::Completed)
    }
}
