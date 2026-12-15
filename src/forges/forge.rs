use std::ops::ControlFlow;

use crate::forges::{
    ForgeError, PullScope, RawCommit, RawIssue, RawPullCommits, RawPullRequest, RepoInfo,
};
use crate::identity::{ExternalUserId, ProviderKey};
use crate::storage::GitRemote;

/// Operations the collection logic needs from a forge.
///
/// Every difference between GitHub and Gitea (authentication, pagination, query
/// parameters, payload quirks, rate limiting) stays behind this interface.
pub(crate) trait Forge {
    /// Namespace of the account identifiers returned by this forge.
    fn provider(&self) -> ProviderKey;

    /// Git remote of `repo`, with credentials appropriate for this forge.
    fn git_remote(&self, repo: &str) -> Result<GitRemote, ForgeError>;

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError>;

    fn completed_milestones(&self, _repo: &str) -> Result<Vec<(u64, u64)>, ForgeError> {
        Err(ForgeError::malformed(
            "Milestone closure is unavailable for this provider",
        ))
    }

    fn native_hierarchy(
        &self,
        _repo: &str,
    ) -> Result<Option<crate::forges::NativeHierarchy>, ForgeError> {
        Ok(None)
    }

    /// Confirm the availability of a missing local issue when supported.
    fn issue_availability(
        &self,
        _repo: &str,
        _number: u64,
    ) -> Result<crate::forges::IssueAvailability, ForgeError> {
        Ok(crate::forges::IssueAvailability::Unsupported)
    }

    /// Issues *and* pull requests created or updated since `since` (all when `None`).
    /// The forge may return a superset: callers must treat the result as idempotent upserts.
    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError>;

    fn pull_requests(
        &self,
        repo: &str,
        scope: PullScope,
    ) -> Result<Vec<RawPullRequest>, ForgeError>;

    fn pull_request(&self, repo: &str, number: u64) -> Result<RawPullRequest, ForgeError>;

    /// Commits of a pull request, saying whether the list can be trusted to be complete.
    fn pull_request_commits(&self, repo: &str, number: u64) -> Result<RawPullCommits, ForgeError>;

    /// Commit the branch points to right now; `None` when it does not exist (empty repository).
    fn branch_tip(&self, repo: &str, branch: &str) -> Result<Option<String>, ForgeError>;

    /// Walk the history reachable from the commit `tip`, newest first, one page at a time.
    /// Walking from a fixed commit (not a branch name) keeps pagination stable while the
    /// branch moves. The walk ends when `visit` breaks or the history is exhausted.
    fn walk_commits(
        &self,
        repo: &str,
        tip: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError>;

    /// Resolve a login to the numeric identifier of its account.
    fn resolve_login(&self, login: &str) -> Result<ExternalUserId, ForgeError>;
}
