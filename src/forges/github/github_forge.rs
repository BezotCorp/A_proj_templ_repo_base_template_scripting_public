use std::ops::ControlFlow;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::Value;

use crate::constants::{
    GITHUB_ACCEPT, GITHUB_API_VERSION, GITHUB_API_VERSION_HEADER, GITHUB_AUTH_SCHEME,
    GITHUB_GHOST_ID, GITHUB_GHOST_LOGIN, GITHUB_GIT_BASIC_AUTH_USER, GITHUB_PR_COMMITS_LIMIT,
    GITHUB_SCANNER_USER_AGENT, HTTP_RATE_LIMIT_REMAINING_HEADER, HTTP_RETRY_AFTER_HEADER,
};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::{
    Forge, ForgeAccess, ForgeConfig, ForgeError, PullScope, RawCommit, RawIssue, RawPullCommits,
    RawPullRequest, RepoInfo, RepoPath, Transport,
};
use crate::format::Url;
use crate::identity::{ExternalUserId, ProviderKey};
use crate::storage::GitRemote;

pub(crate) struct GithubForge {
    transport: Transport,
    access: ForgeAccess,
}

impl GithubForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let headers = Self::api_headers(config.token(), GITHUB_SCANNER_USER_AGENT)?;

        Ok(Self {
            transport: Transport::new(headers, config.api_url(), Self::is_rate_limited)?,
            access: ForgeAccess::new(config.web_url().clone(), config.token()),
        })
    }

    /// Headers every GitHub REST call carries; only the user agent differs per caller.
    pub(crate) fn api_headers(
        token: &str,
        user_agent: &'static str,
    ) -> Result<HeaderMap, header::InvalidHeaderValue> {
        let mut authorization = HeaderValue::from_str(&format!("{GITHUB_AUTH_SCHEME} {token}"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(header::USER_AGENT, HeaderValue::from_static(user_agent));
        headers.insert(header::ACCEPT, HeaderValue::from_static(GITHUB_ACCEPT));
        headers.insert(
            GITHUB_API_VERSION_HEADER,
            HeaderValue::from_static(GITHUB_API_VERSION),
        );
        Ok(headers)
    }

    /// GitHub signals rate limits with 429, or with 403 plus either an exhausted
    /// quota (primary limit) or a `Retry-After` header (secondary limit).
    pub(crate) fn is_rate_limited(status: StatusCode, headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
            || (status == StatusCode::FORBIDDEN
                && (Transport::header_u64(headers, HTTP_RATE_LIMIT_REMAINING_HEADER) == Some(0)
                    || headers.contains_key(HTTP_RETRY_AFTER_HEADER)))
    }

    fn user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
        let id = value
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed("GitHub user without numeric `id`"))?;

        if id == GITHUB_GHOST_ID
            && value.get("login").and_then(Value::as_str) == Some(GITHUB_GHOST_LOGIN)
        {
            return Ok(None);
        }

        Ok(Some(ExternalUserId::new(id)))
    }
}

impl Forge for GithubForge {
    fn completed_milestones(&self, repo: &str) -> Result<Vec<(u64, u64)>, ForgeError> {
        crate::forges::MilestoneClosure::candidates(&self.transport, repo, true)
    }

    fn provider(&self) -> ProviderKey {
        ProviderKey::github(self.access.instance().clone())
    }

    fn git_remote(&self, repo: &str) -> Result<GitRemote, ForgeError> {
        let repo = RepoPath::parse(repo)?;

        Ok(self.access.git_remote(&repo, GITHUB_GIT_BASIC_AUTH_USER))
    }

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        RepoInfo::from_json(&self.transport.get(&format!("repos/{}", repo.as_str()))?)
    }

    fn native_hierarchy(
        &self,
        repo: &str,
    ) -> Result<Option<crate::forges::NativeHierarchy>, ForgeError> {
        crate::forges::github::GithubHierarchy::collect(&self.transport, repo).map(Some)
    }

    fn issue_availability(
        &self,
        repo: &str,
        number: u64,
    ) -> Result<crate::forges::IssueAvailability, ForgeError> {
        use crate::forges::IssueAvailability;

        if number == 0 {
            return Err(ForgeError::malformed("Invalid issue number"));
        }

        let repo = RepoPath::parse(repo)?;
        let path = format!("repos/{}/issues/{number}", repo.as_str());

        let issue = match self.transport.get(&path) {
            Ok(issue) => issue,
            Err(error) if error.is_gone() => {
                return Ok(IssueAvailability::Deleted);
            }
            Err(error) if error.is_not_found() => {
                return Ok(IssueAvailability::Unavailable);
            }
            Err(error) => return Err(error),
        };

        if issue.get("number").and_then(Value::as_u64) != Some(number) {
            return Err(ForgeError::malformed(
                "Unexpected issue number during availability verification",
            ));
        }

        if issue
            .get("pull_request")
            .is_some_and(|value| !value.is_null())
        {
            return Ok(IssueAvailability::Unavailable);
        }

        Ok(IssueAvailability::Present)
    }

    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError> {
        // The issues endpoint also lists pull requests (flagged by `pull_request`).
        // Ascending `updated` order makes concurrent edits land on later pages.
        let repo = RepoPath::parse(repo)?;
        let mut path = format!(
            "repos/{}/issues?state=all&sort=updated&direction=asc&per_page={DEFAULT_PER_PAGE}",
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
            "repos/{}/pulls?state={}&sort=updated&direction=desc&per_page={DEFAULT_PER_PAGE}",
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
            "repos/{}/pulls/{number}/commits?per_page={DEFAULT_PER_PAGE}",
            repo.as_str()
        );
        let commits = self
            .transport
            .all(&path)?
            .iter()
            .map(|value| RawCommit::from_json(value, Self::user))
            .collect::<Result<Vec<_>, _>>()?;

        // GitHub never returns more than 250 commits for a pull request, and does not
        // say when it cut the list: a full-size answer cannot be trusted to be complete.
        Ok(RawPullCommits::from_capped_listing(
            commits,
            GITHUB_PR_COMMITS_LIMIT,
        ))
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
                .pointer("/commit/sha")
                .and_then(Value::as_str)
                .map(|sha| Some(sha.to_string()))
                .ok_or_else(|| ForgeError::malformed("branch without `commit.sha`")),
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
            "repos/{}/commits?sha={}&per_page={DEFAULT_PER_PAGE}",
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
            ForgeError::malformed("the login designates GitHub's placeholder for deleted accounts")
        })
    }
}
