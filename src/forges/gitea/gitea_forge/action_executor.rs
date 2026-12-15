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
            Action::CloseMilestone { number, id } => {
                return crate::forges::MilestoneClosure::execute(
                    crate::forges::ManagedCommentClient::comment_transport(self),
                    repo,
                    *number,
                    *id,
                    false,
                )
                .map_err(|error| format!("Failed to reconcile milestone #{number}: {error}"));
            }
            Action::TransitionHierarchyIssue {
                number,
                open,
                relationships,
                requirements,
            } => {
                return crate::forges::HierarchyMutation::execute(
                    &self.transport,
                    repo,
                    *number,
                    *open,
                    relationships,
                    requirements,
                )
                .map_err(|error| {
                    format!("Failed to update Gitea hierarchy issue #{number}: {error}")
                });
            }
            Action::LinkIssueParent { .. } => {
                return Err(
                    "Native parent linking is unsupported by this Gitea integration.".to_string(),
                );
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
                let title = if *allow_to_merge
                    || title
                        .get(..4)
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("WIP:"))
                {
                    title.to_string()
                } else {
                    format!("WIP: {title}")
                };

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
            Action::MarkPullRequestReady {
                number,
                expected_head,
            } => {
                return self.mark_pull_request_ready(repo, *number, expected_head);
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
            Action::UpdateExistingIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::update_existing(self, repo, *number, marker, body).map_err(
                    |error| {
                        format!("Failed to update existing Gitea comment on #{number}: {error}")
                    },
                )?;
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
                return self
                    .remove_label_by_name(repo, *number, label)
                    .map_err(|error| {
                        format!("Failed to remove a label from Gitea issue #{number}: {error}")
                    });
            }
        }

        Ok(ActionOutcome::Completed)
    }
}

impl GiteaForge {
    fn mark_pull_request_ready(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let current = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect Gitea PR #{number}: {error}"))?;

        if current.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed."));
        }

        if current.get("merged").and_then(Value::as_bool) == Some(true)
            || current.get("state").and_then(Value::as_str) != Some("open")
        {
            return Err(format!("Gitea PR #{number} is not open."));
        }

        if current.get("draft").and_then(Value::as_bool) != Some(true) {
            return Ok(ActionOutcome::Completed);
        }

        let title = current
            .get("title")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| format!("Gitea PR #{number} has no title."))?;

        let prefix = title
            .get(..4)
            .filter(|prefix| prefix.eq_ignore_ascii_case("WIP:"))
            .ok_or_else(|| {
                format!("Gitea PR #{number} is a draft but is not an automation WIP pull request.")
            })?;

        let ready_title = title[prefix.len()..].trim_start();

        if ready_title.is_empty() {
            return Err(format!(
                "Gitea PR #{number} has no title after its WIP prefix."
            ));
        }

        self.transport
            .patch(&path, &json!({ "title": ready_title }))
            .map_err(|error| format!("Failed to mark Gitea PR #{number} ready: {error}"))?;

        let refreshed = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to verify Gitea PR #{number}: {error}"))?;

        if refreshed.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!(
                "Gitea PR #{number} head changed while becoming ready."
            ));
        }

        if refreshed.get("draft").and_then(Value::as_bool) == Some(true) {
            return Err(format!(
                "Gitea did not confirm that PR #{number} became ready."
            ));
        }

        Ok(ActionOutcome::Completed)
    }

    fn merge_pull_request(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let current = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect Gitea PR #{number}: {error}"))?;

        if current.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed."));
        }

        if current.get("merged").and_then(Value::as_bool) == Some(true) {
            return Ok(ActionOutcome::PullRequestMerged);
        }

        if current.get("state").and_then(Value::as_str) != Some("open") {
            return Err(format!("Gitea PR #{number} is not open."));
        }

        if current.get("draft").and_then(Value::as_bool) == Some(true) {
            return Err(format!("Gitea PR #{number} is a draft."));
        }

        if current.get("mergeable").and_then(Value::as_bool) == Some(false) {
            return Err(format!("Gitea PR #{number} has merge conflicts."));
        }

        if current
            .get("merge_scheduled")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty())
        {
            return Ok(ActionOutcome::PullRequestMergeScheduled);
        }

        self.transport
            .post(
                &format!("{path}/merge"),
                &json!({
                    "Do": "merge",
                    "head_commit_id": expected_head,
                    "merge_when_checks_succeed": true,
                    "delete_branch_after_merge": false,
                    "force_merge": false
                }),
            )
            .map_err(|error| format!("Failed to request merge of Gitea PR #{number}: {error}"))?;

        let refreshed = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to verify Gitea PR #{number} merge: {error}"))?;

        if refreshed.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed during merge."));
        }

        if refreshed.get("merged").and_then(Value::as_bool) == Some(true) {
            return Ok(ActionOutcome::PullRequestMerged);
        }

        if refreshed.get("state").and_then(Value::as_str) == Some("open")
            && refreshed.get("merge_scheduled").is_some_and(|value| {
                value.as_bool() == Some(true) || value.as_str().is_some_and(|text| !text.is_empty())
            })
        {
            return Ok(ActionOutcome::PullRequestMergeScheduled);
        }

        Err(format!(
            "Gitea accepted the request but did not confirm a merge or scheduled merge for PR #{number}."
        ))
    }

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

    fn remove_label_by_name(
        &self,
        repo: &str,
        number: u64,
        label: &str,
    ) -> Result<ActionOutcome, ForgeError> {
        if label.trim().is_empty() {
            return Err(ForgeError::malformed("Empty Gitea label name"));
        }

        let path = format!("repos/{repo}/issues/{number}/labels");

        let Some(id) = self.issue_label_id(&path, label)? else {
            return Ok(ActionOutcome::IssueLabelAlreadyAbsent);
        };

        match self.transport.delete(&format!("{path}/{id}")) {
            Ok(()) => Ok(ActionOutcome::Completed),
            Err(error) if error.is_not_found() => {
                if self.issue_label_id(&path, label)?.is_none() {
                    return Ok(ActionOutcome::IssueLabelAlreadyAbsent);
                }

                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    fn issue_label_id(&self, path: &str, label: &str) -> Result<Option<u64>, ForgeError> {
        let listing = format!("{path}?limit={DEFAULT_PER_PAGE}");
        let mut target = None;

        self.transport.pages(&listing, &mut |page| {
            for candidate in page {
                let name = candidate
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| ForgeError::malformed("Gitea label without a name"))?;

                if name != label {
                    continue;
                }

                target = Some(Self::positive_id(&candidate, "Gitea label")?);

                return Ok(ControlFlow::Break(()));
            }

            Ok(ControlFlow::Continue(()))
        })?;

        Ok(target)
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
