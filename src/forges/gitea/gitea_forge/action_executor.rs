use std::ops::ControlFlow;

use serde_json::{Value, json};

use crate::actions::{Action, ActionExecutor, ActionOutcome};
use crate::constants::FORGE_STATE_OPEN;
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::CreatedPullRequest;
use crate::forges::{
    ForgeError, GiteaForge, IssueComment, ManagedCommentClient, RepoPath, Transport,
};

impl ActionExecutor for GiteaForge {
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::CreatePullRequest {
                title,
                base,
                head,
                body,
            } => {
                let response = self
                    .transport
                    .post_json(
                        &format!("repos/{repo}/pulls"),
                        &json!({
                            "title": title,
                            "base": base,
                            "head": head,
                            "body": body,
                        }),
                    )
                    .map_err(|error| {
                        format!("Failed to create Gitea pull request or read its response: {error}")
                    })?;

                let created = CreatedPullRequest::from_json(&response)
                    .map_err(|error| format!("Invalid Gitea creation response: {error}"))?;

                return Ok(ActionOutcome::PullRequestCreated {
                    number: created.number(),
                });
            }
            Action::AddIssueLabel { number, label } => {
                self.add_label_by_name(repo, *number, label)
                    .map_err(|error| format!("Failed to label Gitea issue #{number}: {error}"))?;
            }
            Action::UpdatePullRequestBody { number, body } => {
                self.transport
                    .patch(
                        &format!("repos/{repo}/pulls/{number}"),
                        &json!({ "body": body }),
                    )
                    .map_err(|error| {
                        format!("Failed to update Gitea PR #{number} body: {error}")
                    })?;
            }
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => {
                self.upsert_managed_comment(repo, *number, marker, body)
                    .map_err(|error| {
                        format!("Failed to synchronize Gitea comment on #{number}: {error}")
                    })?;
            }
            Action::ReopenIssue { number } => {
                self.transport
                    .patch(
                        &format!("repos/{repo}/issues/{number}"),
                        &json!({ "state": FORGE_STATE_OPEN }),
                    )
                    .map_err(|error| format!("Failed to reopen Gitea issue #{number}: {error}"))?;
            }
            Action::RemoveIssueLabel { number, label } => {
                self.remove_label_by_name(repo, *number, label)
                    .map_err(|error| {
                        format!("Failed to remove a label from Gitea issue #{number}: {error}")
                    })?;
            }
        }

        Ok(ActionOutcome::Completed)
    }
}

impl GiteaForge {
    fn authenticated_account_id(&self) -> Result<u64, ForgeError> {
        if let Some(id) = self.authenticated_user_id.get() {
            return Ok(*id);
        }

        let account = self.transport.get("user")?;

        let id = Self::positive_id(&account, "authenticated Gitea account")?;

        Ok(*self.authenticated_user_id.get_or_init(|| id))
    }

    fn positive_id(value: &Value, resource: &str) -> Result<u64, ForgeError> {
        value
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| {
                ForgeError::malformed(format!("{resource} without a positive numeric id"))
            })
    }

    fn upsert_managed_comment(
        &self,
        repo: &str,
        number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), ForgeError> {
        IssueComment::synchronize(self, repo, number, marker, body)
    }

    fn add_label_by_name(&self, repo: &str, number: u64, label: &str) -> Result<(), ForgeError> {
        if label.trim().is_empty() {
            return Err(ForgeError::malformed("Empty Gitea label name"));
        }

        let listing = format!("repos/{repo}/labels?limit={DEFAULT_PER_PAGE}");
        let mut target = None;

        self.transport.pages(&listing, &mut |page| {
            for candidate in page {
                let name = candidate
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ForgeError::malformed("Gitea label without a name"))?;

                if name == label {
                    target = Some(Self::positive_id(&candidate, "Gitea label")?);

                    return Ok(ControlFlow::Break(()));
                }
            }

            Ok(ControlFlow::Continue(()))
        })?;

        let id = target.ok_or_else(|| {
            ForgeError::malformed(format!(
                "Required label '{label}' does not exist in repository '{repo}'"
            ))
        })?;

        self.transport.post(
            &format!("repos/{repo}/issues/{number}/labels"),
            &json!({ "labels": [id] }),
        )
    }

    fn remove_label_by_name(&self, repo: &str, number: u64, label: &str) -> Result<(), ForgeError> {
        if label.trim().is_empty() {
            return Err(ForgeError::malformed("Empty Gitea label name"));
        }

        let path = format!("repos/{repo}/issues/{number}/labels");
        let listing = format!("{path}?limit={DEFAULT_PER_PAGE}");

        let mut target = None;

        self.transport.pages(&listing, &mut |page| {
            for candidate in page {
                let name = candidate
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ForgeError::malformed("Gitea label without a name"))?;

                if name != label {
                    continue;
                }

                target = Some(Self::positive_id(&candidate, "Gitea label")?);

                return Ok(ControlFlow::Break(()));
            }

            Ok(ControlFlow::Continue(()))
        })?;

        if let Some(id) = target {
            self.transport
                .delete_allow_not_found(&format!("{path}/{id}"))?;
        }

        Ok(())
    }
}

impl ManagedCommentClient for GiteaForge {
    fn comment_transport(&self) -> &Transport {
        &self.transport
    }

    fn comment_listing(&self, repo: &str, number: u64) -> String {
        format!("repos/{repo}/issues/{number}/comments?limit={DEFAULT_PER_PAGE}")
    }

    fn owns_comment(&self, author: &Value) -> Result<bool, ForgeError> {
        let id = author
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ForgeError::malformed("Gitea comment author without a numeric id"))?;

        let Ok(id) = u64::try_from(id) else {
            return Ok(false);
        };

        if id == 0 {
            return Ok(false);
        }

        Ok(id == self.authenticated_account_id()?)
    }
}
