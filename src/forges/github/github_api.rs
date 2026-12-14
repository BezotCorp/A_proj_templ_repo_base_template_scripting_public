use serde_json::json;

use crate::constants::{GITHUB_API_USER_AGENT, GITHUB_STATE_OPEN};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::{ForgeConfig, ForgeKind, GithubForge, IssueComment, Transport};

pub(crate) struct GithubApi {
    transport: Transport,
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

        Ok(Self { transport })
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
        let existing = self
            .read_issue_comments(repo, issue_number)?
            .into_iter()
            .find(|comment| comment.contains_marker(marker));

        if let Some(comment) = existing {
            if comment.body() == body {
                return Ok(());
            }

            return self
                .transport
                .patch(
                    &format!("repos/{repo}/issues/comments/{}", comment.id()),
                    &json!({ "body": body }),
                )
                .map_err(|error| format!("Failed to update PR #{issue_number} comment: {error}"));
        }

        self.transport
            .post(
                &format!("repos/{repo}/issues/{issue_number}/comments"),
                &json!({ "body": body }),
            )
            .map_err(|error| format!("Failed to create PR #{issue_number} comment: {error}"))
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

    fn read_issue_comments(
        &self,
        repo: &str,
        issue_number: u64,
    ) -> Result<Vec<IssueComment>, String> {
        self.transport
            .all(&format!(
                "repos/{repo}/issues/{issue_number}/comments?per_page={DEFAULT_PER_PAGE}"
            ))
            .map_err(|error| format!("Failed to list PR #{issue_number} comments: {error}"))?
            .into_iter()
            .map(|value| {
                serde_json::from_value::<IssueComment>(value)
                    .map_err(|error| format!("Failed to parse PR #{issue_number} comment: {error}"))
            })
            .collect()
    }
}
