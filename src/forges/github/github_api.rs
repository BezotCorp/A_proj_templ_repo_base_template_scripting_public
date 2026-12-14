use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::constants::{GITHUB_API_USER_AGENT, GITHUB_STATE_OPEN};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::CreatedPullRequest;
use crate::forges::github::GithubCommentIdentity;
use crate::forges::{
    ForgeConfig, ForgeError, ForgeKind, GithubForge, IssueComment, ManagedCommentClient, Transport,
};

pub(crate) struct GithubApi {
    transport: Transport,
    comment_identity: OnceLock<GithubCommentIdentity>,
}

impl GithubApi {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, String> {
        if config.kind() != ForgeKind::Github {
            return Err(format!(
                "GitHub API operations require a GitHub forge, not {}.",
                config.kind().label()
            ));
        }

        let headers = GithubForge::api_headers(config.token(), GITHUB_API_USER_AGENT)
            .map_err(|error| format!("Invalid GitHub token header: {error}"))?;

        let transport = Transport::new(headers, config.api_url(), GithubForge::is_rate_limited)
            .map_err(|error| format!("Failed to initialize GitHub API transport: {error}"))?;

        Ok(Self {
            transport,
            comment_identity: OnceLock::new(),
        })
    }

    pub(crate) fn create_pull_request(
        &self,
        repo: &str,
        title: &str,
        base: &str,
        head: &str,
        body: &str,
    ) -> Result<CreatedPullRequest, String> {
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
                format!("Failed to create GitHub pull request or read its response: {error}")
            })?;

        CreatedPullRequest::from_json(&response)
            .map_err(|error| format!("Invalid GitHub creation response: {error}"))
    }

    pub(crate) fn add_issue_label(
        &self,
        repo: &str,
        number: u64,
        label: &str,
    ) -> Result<(), String> {
        self.transport
            .post(
                &format!("repos/{repo}/issues/{number}/labels"),
                &json!({ "labels": [label] }),
            )
            .map_err(|error| format!("Failed to label GitHub issue #{number}: {error}"))
    }

    pub(crate) fn update_pull_request_body(
        &self,
        repo: &str,
        pull_request_number: u64,
        body: &str,
    ) -> Result<(), String> {
        self.transport
            .patch(
                &format!("repos/{repo}/pulls/{pull_request_number}"),
                &json!({ "body": body }),
            )
            .map_err(|error| format!("Failed to update PR #{pull_request_number} body: {error}"))
    }

    pub(crate) fn upsert_issue_comment_by_marker(
        &self,
        repo: &str,
        issue_number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), String> {
        IssueComment::synchronize(self, repo, issue_number, marker, body).map_err(|error| {
            format!("Failed to synchronize GitHub comment on #{issue_number}: {error}")
        })
    }

    pub(crate) fn reopen_issue(&self, repo: &str, issue_number: u64) -> Result<(), String> {
        self.transport
            .patch(
                &format!("repos/{repo}/issues/{issue_number}"),
                &json!({ "state": GITHUB_STATE_OPEN }),
            )
            .map_err(|error| format!("Failed to reopen issue #{issue_number}: {error}"))
    }

    pub(crate) fn remove_issue_label(
        &self,
        repo: &str,
        issue_number: u64,
        label: &str,
    ) -> Result<(), String> {
        let label = crate::format::Url::encode_component(label);

        self.transport
            .delete_allow_not_found(&format!(
                "repos/{repo}/issues/{issue_number}/labels/{label}"
            ))
            .map_err(|error| format!("Failed to remove label from issue #{issue_number}: {error}"))
    }
}

impl ManagedCommentClient for GithubApi {
    fn comment_transport(&self) -> &Transport {
        &self.transport
    }

    fn comment_listing(&self, repo: &str, number: u64) -> String {
        format!("repos/{repo}/issues/{number}/comments?per_page={DEFAULT_PER_PAGE}")
    }

    fn owns_comment(&self, author: &Value) -> Result<bool, ForgeError> {
        let id = author
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| ForgeError::malformed("GitHub comment author without a positive id"))?;

        let identity = match self.comment_identity.get() {
            Some(identity) => identity,
            None => {
                let identity = GithubCommentIdentity::resolve(&self.transport)?;

                self.comment_identity.get_or_init(|| identity)
            }
        };

        Ok(identity.matches(id, author.get("type").and_then(Value::as_str)))
    }
}
