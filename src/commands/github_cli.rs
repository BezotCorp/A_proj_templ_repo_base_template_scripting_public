use std::env;

use reqwest::blocking::Client;
use reqwest::header;
use serde::Deserialize;
use serde_json::json;

pub(crate) struct GithubCli;

impl GithubCli {
    pub(crate) fn update_pull_request_body(
        &self,
        repo: &str,
        pull_request_number: u64,
        body: &str,
    ) -> Result<(), String> {
        let url = format!("https://api.github.com/repos/{repo}/pulls/{pull_request_number}");
        let response = self
            .client()?
            .patch(url)
            .json(&json!({ "body": body }))
            .send()
            .map_err(|error| format!("Failed to update PR #{pull_request_number} body: {error}"))?;

        if response.status().is_success() {
            return Ok(());
        }

        Err(format!(
            "Failed to update PR #{pull_request_number} body: GitHub API returned {}: {}",
            response.status(),
            response
                .text()
                .unwrap_or_else(|_| "(unreadable body)".to_string())
        ))
    }

    pub(crate) fn upsert_issue_comment_by_marker(
        &self,
        repo: &str,
        issue_number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), String> {
        let client = self.client()?;
        let existing = self
            .read_issue_comments(&client, repo, issue_number)?
            .into_iter()
            .find(|comment| comment.body.contains(marker));

        if let Some(comment) = existing {
            let url = format!(
                "https://api.github.com/repos/{repo}/issues/comments/{}",
                comment.id
            );
            let response = client
                .patch(url)
                .json(&json!({ "body": body }))
                .send()
                .map_err(|error| format!("Failed to update PR #{issue_number} comment: {error}"))?;

            if response.status().is_success() {
                return Ok(());
            }

            return Err(format!(
                "Failed to update PR #{issue_number} comment: GitHub API returned {}: {}",
                response.status(),
                response
                    .text()
                    .unwrap_or_else(|_| "(unreadable body)".to_string())
            ));
        }

        let url = format!("https://api.github.com/repos/{repo}/issues/{issue_number}/comments");
        let response = client
            .post(url)
            .json(&json!({ "body": body }))
            .send()
            .map_err(|error| format!("Failed to create PR #{issue_number} comment: {error}"))?;

        if response.status().is_success() {
            return Ok(());
        }

        Err(format!(
            "Failed to create PR #{issue_number} comment: GitHub API returned {}: {}",
            response.status(),
            response
                .text()
                .unwrap_or_else(|_| "(unreadable body)".to_string())
        ))
    }

    pub(crate) fn reopen_issue(&self, repo: &str, issue_number: u64) -> Result<(), String> {
        let url = format!("https://api.github.com/repos/{repo}/issues/{issue_number}");
        let response = self
            .client()?
            .patch(url)
            .json(&json!({ "state": "open" }))
            .send()
            .map_err(|error| format!("Failed to reopen issue #{issue_number}: {error}"))?;

        if response.status().is_success() {
            return Ok(());
        }

        Err(format!(
            "Failed to reopen issue #{issue_number}: GitHub API returned {}: {}",
            response.status(),
            response
                .text()
                .unwrap_or_else(|_| "(unreadable body)".to_string())
        ))
    }

    pub(crate) fn remove_issue_label(
        &self,
        repo: &str,
        issue_number: u64,
        label: &str,
    ) -> Result<(), String> {
        let label = encode_path_segment(label);
        let url =
            format!("https://api.github.com/repos/{repo}/issues/{issue_number}/labels/{label}");
        let response = self.client()?.delete(url).send().map_err(|error| {
            format!("Failed to remove label from issue #{issue_number}: {error}")
        })?;

        if response.status().is_success() || response.status().as_u16() == 404 {
            return Ok(());
        }

        Err(format!(
            "Failed to remove label from issue #{issue_number}: GitHub API returned {}: {}",
            response.status(),
            response
                .text()
                .unwrap_or_else(|_| "(unreadable body)".to_string())
        ))
    }

    fn client(&self) -> Result<Client, String> {
        let token = env::var("APP_GH_TOKEN")
            .or_else(|_| env::var("GH_TOKEN"))
            .map_err(|_| "Missing APP_GH_TOKEN or GH_TOKEN environment variable.".to_string())?;

        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|error| format!("Invalid GitHub token header: {error}"))?,
        );
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static("repo-base-template-scripting"),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "X-GitHub-Api-Version",
            header::HeaderValue::from_static("2022-11-28"),
        );

        Client::builder()
            .default_headers(headers)
            .build()
            .map_err(|error| format!("Failed to build GitHub client: {error}"))
    }

    fn read_issue_comments(
        &self,
        client: &Client,
        repo: &str,
        issue_number: u64,
    ) -> Result<Vec<IssueComment>, String> {
        let url = format!(
            "https://api.github.com/repos/{repo}/issues/{issue_number}/comments?per_page=100"
        );
        let response = client
            .get(url)
            .send()
            .map_err(|error| format!("Failed to list PR #{issue_number} comments: {error}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to list PR #{issue_number} comments: GitHub API returned {}: {}",
                response.status(),
                response
                    .text()
                    .unwrap_or_else(|_| "(unreadable body)".to_string())
            ));
        }

        response
            .json::<Vec<IssueComment>>()
            .map_err(|error| format!("Failed to parse PR #{issue_number} comments: {error}"))
    }
}

#[derive(Deserialize)]
struct IssueComment {
    id: u64,
    body: String,
}

fn encode_path_segment(value: &str) -> String {
    let mut encoded = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}
