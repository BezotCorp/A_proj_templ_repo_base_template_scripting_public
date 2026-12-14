use crate::forges::RawCommit;
use crate::identity::{InternalUserId, ResolvedIdentities};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CommitRecord {
    sha: String,
    short_sha: String,
    message: String,
    /// Account the forge associates with the commit author. `None` when the forge
    /// cannot associate one: identities are never inferred from Git metadata.
    author: Option<InternalUserId>,
    authored_at: String,
    committed_at: String,
    url: String,
    parents: Vec<String>,
}

impl CommitRecord {
    pub(crate) fn from_raw(raw: &RawCommit, users: &ResolvedIdentities) -> Result<Self, String> {
        Ok(Self {
            sha: raw.sha().to_string(),
            short_sha: raw.sha().chars().take(7).collect(),
            message: raw.message().to_string(),
            author: users.internal_opt(raw.author())?,
            authored_at: raw.authored_at().to_string(),
            committed_at: raw.committed_at().to_string(),
            url: raw.url().to_string(),
            parents: raw.parents().to_vec(),
        })
    }

    /// Transient commit metadata used when a pull request does not yet exist.
    ///
    /// Forge identities are unavailable before collection. These records
    /// are used for rendering only and are never published to scan storage.
    pub(crate) fn from_git(
        sha: String,
        parents: Vec<String>,
        message: String,
        authored_at: String,
        committed_at: String,
    ) -> Self {
        Self {
            short_sha: sha.chars().take(7).collect(),
            sha,
            message,
            author: None,
            authored_at,
            committed_at,
            url: String::new(),
            parents,
        }
    }

    pub(crate) fn sha(&self) -> &str {
        &self.sha
    }

    pub(crate) fn short_sha(&self) -> &str {
        &self.short_sha
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn committed_at(&self) -> &str {
        &self.committed_at
    }

    pub(crate) fn parents(&self) -> &[String] {
        &self.parents
    }

    pub(crate) fn subject(&self) -> &str {
        let message = self.message();
        message
            .split('\n')
            .next()
            .unwrap_or(message)
            .split("\\n")
            .next()
            .unwrap_or(message)
            .trim()
    }
}
