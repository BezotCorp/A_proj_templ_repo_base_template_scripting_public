mod config;
mod error;
mod gitea;
mod github;
mod http;
mod model;
mod wire;

use std::ops::ControlFlow;

pub(crate) use config::{ForgeConfig, ForgeKind};
pub(crate) use error::ForgeError;
pub(crate) use model::{PullScope, RawCommit, RawIssue, RawItemMeta, RawPullRequest, RepoInfo};

use crate::identity::{ExternalUserId, ProviderKey};

/// Operations the collection logic needs from a forge.
///
/// Every difference between GitHub and Gitea (authentication, pagination, query
/// parameters, payload quirks, rate limiting) stays behind this interface.
pub(crate) trait Forge {
    /// Namespace of the account identifiers returned by this forge.
    fn provider(&self) -> ProviderKey;

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError>;

    /// Issues *and* pull requests created or updated since `since` (all when `None`).
    /// The forge may return a superset: callers must treat the result as idempotent upserts.
    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError>;

    fn pull_requests(
        &self,
        repo: &str,
        scope: PullScope,
    ) -> Result<Vec<RawPullRequest>, ForgeError>;

    fn pull_request(&self, repo: &str, number: u64) -> Result<RawPullRequest, ForgeError>;

    /// Commits of a pull request, or `None` when the forge can no longer provide them
    /// (for example a Gitea pull request whose `refs/pull/N/head` is gone).
    fn pull_request_commits(
        &self,
        repo: &str,
        number: u64,
    ) -> Result<Option<Vec<RawCommit>>, ForgeError>;

    /// Walk the history reachable from `branch`, newest first, one page at a time.
    /// The walk ends when `visit` breaks or the history is exhausted.
    fn walk_commits(
        &self,
        repo: &str,
        branch: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError>;

    /// Resolve a login to the numeric identifier of its account.
    fn resolve_login(&self, login: &str) -> Result<ExternalUserId, ForgeError>;
}

pub(crate) fn connect(config: &ForgeConfig) -> Result<Box<dyn Forge>, ForgeError> {
    Ok(match config.kind() {
        ForgeKind::Github => Box::new(github::GithubForge::new(config)?),
        ForgeKind::Gitea => Box::new(gitea::GiteaForge::new(config)?),
    })
}

/// Validate `owner/name` and return it as a URL path (`owner/name`).
fn repository_path(repo: &str) -> Result<String, ForgeError> {
    let valid_segment = |segment: &str| {
        !segment.is_empty()
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };

    match repo.split_once('/') {
        Some((owner, name)) if valid_segment(owner) && valid_segment(name) => Ok(repo.to_string()),
        _ => Err(ForgeError::InvalidRepository(repo.to_string())),
    }
}
