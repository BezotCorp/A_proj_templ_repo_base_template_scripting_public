use crate::constants::{
    GITHUB_ACCEPT, GITHUB_API_ERROR, GITHUB_API_URL, GITHUB_API_VERSION, GITHUB_API_VERSION_HEADER,
    GITHUB_AUTH_SCHEME, GITHUB_CLI_USER_AGENT, GITHUB_ENV_APP_TOKEN, GITHUB_ENV_OUTPUT,
    GITHUB_ENV_TOKEN, GITHUB_MISSING_TOKEN, GITHUB_STATE_OPEN, GITHUB_UNREADABLE_BODY,
};
use crate::defaults::DEFAULT_PER_PAGE;

use std::{env, fmt, fs::OpenOptions, io::Write};

use crate::commands::IssueComment;
use reqwest::blocking::{Client, Response};
use reqwest::header;
use serde_json::json;

pub(crate) struct GithubCli;

impl GithubCli {
    pub(crate) fn new() -> Self {
        Self
    }

    pub(crate) fn update_pull_request_body(
        &self,
        repo: &str,
        pull_request_number: u64,
        body: &str,
    ) -> Result<(), String> {
        let url = format!("{GITHUB_API_URL}/repos/{repo}/pulls/{pull_request_number}");
        let response = self
            .client()?
            .patch(url)
            .json(&json!({ "body": body }))
            .send();

        Self::check_response(
            response,
            format_args!("Failed to update PR #{pull_request_number} body"),
        )
        .map(|_| ())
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
            .find(|comment| comment.contains_marker(marker));

        if let Some(comment) = existing {
            let url = format!(
                "{GITHUB_API_URL}/repos/{repo}/issues/comments/{}",
                comment.id()
            );
            let response = client.patch(url).json(&json!({ "body": body })).send();

            return Self::check_response(
                response,
                format_args!("Failed to update PR #{issue_number} comment"),
            )
            .map(|_| ());
        }

        let url = format!("{GITHUB_API_URL}/repos/{repo}/issues/{issue_number}/comments");
        let response = client.post(url).json(&json!({ "body": body })).send();

        Self::check_response(
            response,
            format_args!("Failed to create PR #{issue_number} comment"),
        )
        .map(|_| ())
    }

    pub(crate) fn reopen_issue(&self, repo: &str, issue_number: u64) -> Result<(), String> {
        let url = format!("{GITHUB_API_URL}/repos/{repo}/issues/{issue_number}");
        let response = self
            .client()?
            .patch(url)
            .json(&json!({ "state": GITHUB_STATE_OPEN }))
            .send();

        Self::check_response(
            response,
            format_args!("Failed to reopen issue #{issue_number}"),
        )
        .map(|_| ())
    }

    pub(crate) fn remove_issue_label(
        &self,
        repo: &str,
        issue_number: u64,
        label: &str,
    ) -> Result<(), String> {
        let label = Self::encode_path_segment(label);
        let url = format!("{GITHUB_API_URL}/repos/{repo}/issues/{issue_number}/labels/{label}");
        let response = self.client()?.delete(url).send();

        if response
            .as_ref()
            .is_ok_and(|r| r.status() == reqwest::StatusCode::NOT_FOUND)
        {
            return Ok(());
        }
        Self::check_response(
            response,
            format_args!("Failed to remove label from issue #{issue_number}"),
        )
        .map(|_| ())
    }

    fn check_response(
        result: Result<Response, reqwest::Error>,
        operation: fmt::Arguments<'_>,
    ) -> Result<Response, String> {
        let response = result.map_err(|error| format!("{operation}: {error}"))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }

        let body = response
            .text()
            .unwrap_or_else(|_| GITHUB_UNREADABLE_BODY.to_string());
        Err(format!("{operation}: {GITHUB_API_ERROR} {status}: {body}"))
    }

    fn client(&self) -> Result<Client, String> {
        let token = env::var(GITHUB_ENV_APP_TOKEN)
            .or_else(|_| env::var(GITHUB_ENV_TOKEN))
            .map_err(|_| GITHUB_MISSING_TOKEN.to_string())?;

        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("{GITHUB_AUTH_SCHEME} {token}"))
                .map_err(|error| format!("Invalid GitHub token header: {error}"))?,
        );
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static(GITHUB_CLI_USER_AGENT),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static(GITHUB_ACCEPT),
        );
        headers.insert(
            GITHUB_API_VERSION_HEADER,
            header::HeaderValue::from_static(GITHUB_API_VERSION),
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
            "{GITHUB_API_URL}/repos/{repo}/issues/{issue_number}/comments?per_page={DEFAULT_PER_PAGE}"
        );
        let response = client.get(url).send();

        let response = Self::check_response(
            response,
            format_args!("Failed to list PR #{issue_number} comments"),
        )?;

        response
            .json::<Vec<IssueComment>>()
            .map_err(|error| format!("Failed to parse PR #{issue_number} comments: {error}"))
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

    pub(crate) fn write_output(key: &str, value: &str) -> Result<(), String> {
        if let Ok(path) = env::var(GITHUB_ENV_OUTPUT) {
            let mut file = OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)
                .map_err(|error| format!("Failed to open GITHUB_OUTPUT at {path}: {error}"))?;
            writeln!(file, "{key}={value}")
                .map_err(|error| format!("Failed to write GITHUB_OUTPUT: {error}"))?;
        } else {
            println!("{key}={value}");
        }

        Ok(())
    }
}
