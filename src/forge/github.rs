use std::ops::ControlFlow;

use reqwest::StatusCode;
use reqwest::blocking::Client;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::Value;

use crate::constants::{
    GITHUB_ACCEPT, GITHUB_API_VERSION, GITHUB_API_VERSION_HEADER, GITHUB_AUTH_SCHEME,
    GITHUB_RATE_REMAINING_HEADER, GITHUB_RETRY_AFTER_HEADER, GITHUB_SCANNER_USER_AGENT,
};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forge::config::ForgeConfig;
use crate::forge::error::ForgeError;
use crate::forge::http::Transport;
use crate::forge::model::{PullScope, RawCommit, RawIssue, RawPullRequest, RepoInfo};
use crate::forge::wire::{self, required_str};
use crate::forge::{Forge, repository_path};
use crate::format::Url;
use crate::identity::{ExternalUserId, ProviderKey};

/// GitHub's well-known placeholder for deleted accounts.
const GHOST_LOGIN: &str = "ghost";
const GHOST_ID: u64 = 10137;

pub(crate) struct GithubForge {
    transport: Transport,
}

impl GithubForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("{GITHUB_AUTH_SCHEME} {}", config.token()))?,
        );
        headers.insert(
            header::USER_AGENT,
            HeaderValue::from_static(GITHUB_SCANNER_USER_AGENT),
        );
        headers.insert(header::ACCEPT, HeaderValue::from_static(GITHUB_ACCEPT));
        headers.insert(
            GITHUB_API_VERSION_HEADER,
            HeaderValue::from_static(GITHUB_API_VERSION),
        );

        let client = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(ForgeError::Http)?;

        Ok(Self {
            transport: Transport::new(client, config.api_url(), Self::is_rate_limited),
        })
    }

    /// GitHub signals rate limits with 429, or with 403 plus either an exhausted
    /// quota (primary limit) or a `Retry-After` header (secondary limit).
    fn is_rate_limited(status: StatusCode, headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
            || (status == StatusCode::FORBIDDEN
                && (Transport::header_u64(headers, GITHUB_RATE_REMAINING_HEADER) == Some(0)
                    || headers.contains_key(GITHUB_RETRY_AFTER_HEADER)))
    }

    fn user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
        let id = value
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed("GitHub user without numeric `id`"))?;

        if id == GHOST_ID && value.get("login").and_then(Value::as_str) == Some(GHOST_LOGIN) {
            return Ok(None);
        }

        Ok(Some(ExternalUserId::new(id)))
    }

    fn parse_all<T>(
        values: Vec<Value>,
        parse: impl Fn(&Value) -> Result<T, ForgeError>,
    ) -> Result<Vec<T>, ForgeError> {
        values.iter().map(parse).collect()
    }
}

impl Forge for GithubForge {
    fn provider(&self) -> ProviderKey {
        ProviderKey::Github
    }

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError> {
        let value = self
            .transport
            .get(&format!("repos/{}", repository_path(repo)?))?;
        Ok(RepoInfo {
            full_name: required_str(&value, &["full_name"])?,
            default_branch: required_str(&value, &["default_branch"])?,
        })
    }

    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError> {
        // The issues endpoint also lists pull requests (flagged by `pull_request`).
        // Ascending `updated` order makes concurrent edits land on later pages.
        let mut path = format!(
            "repos/{}/issues?state=all&sort=updated&direction=asc&per_page={DEFAULT_PER_PAGE}",
            repository_path(repo)?
        );
        if let Some(since) = since {
            path.push_str(&format!("&since={since}"));
        }

        Self::parse_all(self.transport.all(&path)?, |value| {
            wire::parse_issue(value, Self::user)
        })
    }

    fn pull_requests(
        &self,
        repo: &str,
        scope: PullScope,
    ) -> Result<Vec<RawPullRequest>, ForgeError> {
        let state = match scope {
            PullScope::Open => "open",
            PullScope::All => "all",
        };
        let path = format!(
            "repos/{}/pulls?state={state}&sort=updated&direction=desc&per_page={DEFAULT_PER_PAGE}",
            repository_path(repo)?
        );

        Self::parse_all(self.transport.all(&path)?, |value| {
            wire::parse_pull_request(value, Self::user)
        })
    }

    fn pull_request(&self, repo: &str, number: u64) -> Result<RawPullRequest, ForgeError> {
        let value = self
            .transport
            .get(&format!("repos/{}/pulls/{number}", repository_path(repo)?))?;
        wire::parse_pull_request(&value, Self::user)
    }

    fn pull_request_commits(
        &self,
        repo: &str,
        number: u64,
    ) -> Result<Option<Vec<RawCommit>>, ForgeError> {
        // GitHub exposes at most 250 commits per pull request through this endpoint.
        let path = format!(
            "repos/{}/pulls/{number}/commits?per_page={DEFAULT_PER_PAGE}",
            repository_path(repo)?
        );

        Self::parse_all(self.transport.all(&path)?, |value| {
            wire::parse_commit(value, Self::user)
        })
        .map(Some)
    }

    fn walk_commits(
        &self,
        repo: &str,
        branch: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError> {
        let path = format!(
            "repos/{}/commits?sha={}&per_page={DEFAULT_PER_PAGE}",
            repository_path(repo)?,
            Url::encode_component(branch)
        );

        let result = self.transport.pages(&path, &mut |page| {
            visit(Self::parse_all(page, |value| {
                wire::parse_commit(value, Self::user)
            })?)
        });

        match result {
            // 409 "Git Repository is empty": there is simply no commit.
            Err(ForgeError::Api { status: 409, .. }) => Ok(()),
            other => other,
        }
    }

    fn resolve_login(&self, login: &str) -> Result<ExternalUserId, ForgeError> {
        let value = self
            .transport
            .get(&format!("users/{}", Url::encode_component(login)))?;
        Self::user(&value)?.ok_or_else(|| {
            ForgeError::malformed("the login designates GitHub's placeholder for deleted accounts")
        })
    }
}
