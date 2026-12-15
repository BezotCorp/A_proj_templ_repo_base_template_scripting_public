mod action_executor;

use std::ops::ControlFlow;
use std::sync::OnceLock;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::Value;

use crate::constants::{GITEA_COMMIT_LIGHT_QUERY, GITEA_USER_AGENT};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::Transport;
use crate::forges::{
    Forge, ForgeAccess, ForgeConfig, ForgeError, PullScope, RawCommit, RawIssue, RawPullCommits,
    RawPullRequest, RepoInfo, RepoPath,
};
use crate::format::Url;
use crate::identity::{ExternalUserId, ProviderKey};
use crate::storage::GitRemote;

pub(crate) struct GiteaForge {
    transport: Transport,
    access: ForgeAccess,
    authenticated_user_id: OnceLock<u64>,
}

impl GiteaForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let mut authorization = HeaderValue::from_str(&format!("token {}", config.token()))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(
            header::USER_AGENT,
            HeaderValue::from_static(GITEA_USER_AGENT),
        );
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        Ok(Self {
            transport: Transport::new(headers, config.api_url(), Self::is_rate_limited)?,
            access: ForgeAccess::new(config.web_url().clone(), config.token()),
            authenticated_user_id: OnceLock::new(),
        })
    }

    /// Gitea only throttles with 429 (when its optional rate limiter is enabled).
    fn is_rate_limited(status: StatusCode, _headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
    }

    fn authenticated_login(&self) -> Result<String, ForgeError> {
        self.transport
            .get("user")?
            .get("login")
            .and_then(Value::as_str)
            .filter(|login| !login.is_empty())
            .map(str::to_string)
            .ok_or_else(|| ForgeError::malformed("authenticated Gitea user without `login`"))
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
}

impl Forge for GiteaForge {
    fn completed_milestones(&self, repo: &str) -> Result<Vec<(u64, u64)>, ForgeError> {
        crate::forges::MilestoneClosure::candidates(&self.transport, repo, false)
    }

    fn provider(&self) -> ProviderKey {
        ProviderKey::gitea(self.access.instance().clone())
    }

    fn git_remote(&self, repo: &str) -> Result<GitRemote, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let username = self.authenticated_login()?;

        Ok(self.access.git_remote(&repo, &username))
    }

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        RepoInfo::from_json(&self.transport.get(&format!("repos/{}", repo.as_str()))?)
    }

    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError> {
        // Without `type`, Gitea lists issues and pull requests (flagged by `pull_request`).
        // The endpoint offers no sort order, so every page must be read.
        let repo = RepoPath::parse(repo)?;
        let mut path = format!(
            "repos/{}/issues?state=all&limit={DEFAULT_PER_PAGE}",
            repo.as_str()
        );
        if let Some(since) = since {
            path.push_str(&format!("&since={since}"));
        }

        self.transport
            .all(&path)?
            .iter()
            .map(|value| RawIssue::from_json(value, Self::user))
            .collect()
    }

    fn pull_requests(
        &self,
        repo: &str,
        scope: PullScope,
    ) -> Result<Vec<RawPullRequest>, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/pulls?state={}&limit={DEFAULT_PER_PAGE}",
            repo.as_str(),
            scope.state()
        );

        self.transport
            .all(&path)?
            .iter()
            .map(|value| RawPullRequest::from_json(value, Self::user))
            .collect()
    }

    fn pull_request(&self, repo: &str, number: u64) -> Result<RawPullRequest, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let value = self
            .transport
            .get(&format!("repos/{}/pulls/{number}", repo.as_str()))?;
        RawPullRequest::from_json(&value, Self::user)
    }

    fn pull_request_commits(&self, repo: &str, number: u64) -> Result<RawPullCommits, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/pulls/{number}/commits?verification=false&files=false&limit={DEFAULT_PER_PAGE}",
            repo.as_str()
        );

        // The pull request itself was just read, so a 404 here means its Git ref
        // (`refs/pull/N/head`) no longer exists: the commits are unavailable.
        match self.transport.all(&path) {
            Ok(values) => Ok(RawPullCommits::Complete(
                values
                    .iter()
                    .map(|value| RawCommit::from_json(value, Self::user))
                    .collect::<Result<Vec<_>, _>>()?,
            )),
            Err(error) if error.is_not_found() => Ok(RawPullCommits::Unavailable),
            Err(error) => Err(error),
        }
    }

    fn branch_tip(&self, repo: &str, branch: &str) -> Result<Option<String>, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/branches/{}",
            repo.as_str(),
            Url::encode_component(branch)
        );

        match self.transport.get(&path) {
            Ok(value) => value
                .pointer("/commit/id")
                .and_then(Value::as_str)
                .map(|sha| Some(sha.to_string()))
                .ok_or_else(|| ForgeError::malformed("branch without `commit.id`")),
            // The default branch of an empty repository does not exist yet.
            Err(error) if error.is_not_found() => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn walk_commits(
        &self,
        repo: &str,
        tip: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/commits?sha={}&{GITEA_COMMIT_LIGHT_QUERY}&limit={DEFAULT_PER_PAGE}",
            repo.as_str(),
            Url::encode_component(tip)
        );

        self.transport.pages(&path, &mut |page| {
            let commits = page
                .iter()
                .map(|value| RawCommit::from_json(value, Self::user))
                .collect::<Result<Vec<_>, _>>()?;
            visit(commits)
        })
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
