use crate::commit_record::CommitRecord;
use crate::constants::PATH_COMMITS;
use crate::issue_pr_metadata::IssuePrMetadata;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LatestEntry {
    /// ISO 8601 timestamp of the item.
    timestamp: String,
    /// Human-readable reference: issue/PR number or short SHA for commits.
    reference: String,
    /// Path of the full data file on `automation-branch`.
    file: String,
}

impl LatestEntry {
    pub(crate) fn from_metadata(metadata: &IssuePrMetadata, file: &str) -> Self {
        Self::new(metadata.created_at(), metadata.number().to_string(), file)
    }

    pub(crate) fn from_commit(commit: &CommitRecord) -> Self {
        Self::new(
            commit.committed_at(),
            commit.short_sha().to_owned(),
            PATH_COMMITS,
        )
    }

    fn new(timestamp: &str, reference: String, file: &str) -> Self {
        Self {
            timestamp: timestamp.to_owned(),
            reference,
            file: file.to_owned(),
        }
    }
}
