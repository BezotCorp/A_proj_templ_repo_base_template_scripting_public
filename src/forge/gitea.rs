use std::ops::ControlFlow;

use reqwest::StatusCode;
use reqwest::blocking::Client;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::Value;

use crate::constants::GITEA_USER_AGENT;
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forge::config::ForgeConfig;
use crate::forge::error::ForgeError;
use crate::forge::http::Transport;
use crate::forge::model::{PullScope, RawCommit, RawIssue, RawPullRequest, RepoInfo};
use crate::forge::wire::{self, required_str};
use crate::forge::{Forge, repository_path};
use crate::format::Url;
use crate::identity::{ExternalUserId, ProviderKey};

/// Query switches that skip data we do not collect (diff stats, signatures, file lists).
const COMMIT_LIGHT: &str = "stat=false&verification=false&files=false";

pub(crate) struct GiteaForge {
    transport: Transport,
    instance: String,
}

impl GiteaForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("token {}", config.token()))?,
        );
        headers.insert(
            header::USER_AGENT,
            HeaderValue::from_static(GITEA_USER_AGENT),
        );
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        let client = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(ForgeError::Http)?;

        Ok(Self {
            transport: Transport::new(client, config.api_url(), Self::is_rate_limited),
            instance: config.web_url().to_string(),
        })
    }

    /// Gitea only throttles with 429 (when its optional rate limiter is enabled).
    fn is_rate_limited(status: StatusCode, _headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
    }

    /// Gitea account identifiers are positive; zero or negative values denote
    /// the deleted-user placeholder (-1) and system users such as Actions (-2).
    fn user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
        let id = value
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ForgeError::malformed("Gitea user without numeric `id`"))?;

        Ok(u64::try_from(id)
            .ok()
            .filter(|id| *id > 0)
            .map(ExternalUserId::new))
    }

    fn parse_all<T>(
        values: Vec<Value>,
        parse: impl Fn(&Value) -> Result<T, ForgeError>,
    ) -> Result<Vec<T>, ForgeError> {
        values.iter().map(parse).collect()
    }
}

impl Forge for GiteaForge {
    fn provider(&self) -> ProviderKey {
        ProviderKey::Gitea {
            instance: self.instance.clone(),
        }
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
        // Without `type`, Gitea lists issues and pull requests (flagged by `pull_request`).
        // The endpoint offers no sort order, so every page must be read.
        let mut path = format!(
            "repos/{}/issues?state=all&limit={DEFAULT_PER_PAGE}",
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
            "repos/{}/pulls?state={state}&limit={DEFAULT_PER_PAGE}",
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
        let path = format!(
            "repos/{}/pulls/{number}/commits?verification=false&files=false&limit={DEFAULT_PER_PAGE}",
            repository_path(repo)?
        );

        // The pull request itself was just read, so a 404 here means its Git ref
        // (`refs/pull/N/head`) no longer exists: the commits are unavailable.
        match self.transport.all(&path) {
            Ok(values) => {
                Self::parse_all(values, |value| wire::parse_commit(value, Self::user)).map(Some)
            }
            Err(ForgeError::Api { status: 404, .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn walk_commits(
        &self,
        repo: &str,
        branch: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError> {
        let path = format!(
            "repos/{}/commits?sha={}&{COMMIT_LIGHT}&limit={DEFAULT_PER_PAGE}",
            repository_path(repo)?,
            Url::encode_component(branch)
        );

        let result = self.transport.pages(&path, &mut |page| {
            visit(Self::parse_all(page, |value| {
                wire::parse_commit(value, Self::user)
            })?)
        });

        match result {
            // 409: the repository is empty, there is simply no commit.
            Err(ForgeError::Api { status: 409, .. }) => Ok(()),
            other => other,
        }
    }

    fn resolve_login(&self, login: &str) -> Result<ExternalUserId, ForgeError> {
        let value = self
            .transport
            .get(&format!("users/{}", Url::encode_component(login)))?;
        Self::user(&value)?.ok_or_else(|| {
            ForgeError::malformed("the login designates a Gitea placeholder or system account")
        })
    }
}
