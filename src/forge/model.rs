//! Forge-neutral data as returned by a forge, before identities are resolved.
//! Contributors are still identified by their external (forge) identifier here.

use crate::identity::ExternalUserId;

#[derive(Debug, Clone)]
pub(crate) struct RawItemMeta {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) author: Option<ExternalUserId>,
    pub(crate) labels: Vec<String>,
    pub(crate) assignees: Vec<ExternalUserId>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) closed_at: Option<String>,
    pub(crate) url: String,
    pub(crate) is_open: bool,
}

/// An entry of the forge issue listing, which also contains pull requests.
#[derive(Debug, Clone)]
pub(crate) struct RawIssue {
    pub(crate) meta: RawItemMeta,
    pub(crate) is_pull_request: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct RawPullRequest {
    pub(crate) meta: RawItemMeta,
    pub(crate) body: String,
    pub(crate) base_branch: String,
    pub(crate) head_branch: String,
    pub(crate) head_sha: String,
    pub(crate) merged_at: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RawCommit {
    pub(crate) sha: String,
    pub(crate) message: String,
    /// Account the forge associates with the commit *author* (not the committer).
    pub(crate) author: Option<ExternalUserId>,
    pub(crate) authored_at: String,
    pub(crate) committed_at: String,
    pub(crate) url: String,
    pub(crate) parents: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RepoInfo {
    pub(crate) full_name: String,
    pub(crate) default_branch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PullScope {
    Open,
    All,
}
