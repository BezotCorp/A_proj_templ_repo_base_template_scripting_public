use std::ops::ControlFlow;

use serde_json::{Value, json};

use crate::actions::{Action, ActionExecutor};
use crate::constants::FORGE_STATE_OPEN;
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::{
    ForgeError, GiteaForge, IssueComment, ManagedCommentClient, RepoPath, Transport,
};

impl ActionExecutor for GiteaForge {
    fn execute(&self, repo: &str, action: &Action) -> Result<(), String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::UpdatePullRequestBody { number, body } => self
                .transport
                .patch(
                    &format!("repos/{repo}/pulls/{number}"),
                    &json!({ "body": body }),
                )
                .map_err(|error| format!("Failed to update Gitea PR #{number} body: {error}")),
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => self
                .upsert_managed_comment(repo, *number, marker, body)
                .map_err(|error| {
                    format!("Failed to synchronize Gitea comment on #{number}: {error}")
                }),
            Action::ReopenIssue { number } => self
                .transport
                .patch(
                    &format!("repos/{repo}/issues/{number}"),
                    &json!({ "state": FORGE_STATE_OPEN }),
                )
                .map_err(|error| format!("Failed to reopen Gitea issue #{number}: {error}")),
            Action::RemoveIssueLabel { number, label } => self
                .remove_label_by_name(repo, *number, label)
                .map_err(|error| {
                    format!("Failed to remove a label from Gitea issue #{number}: {error}")
                }),
        }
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
