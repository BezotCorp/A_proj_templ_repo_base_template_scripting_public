use crate::commit_record::CommitRecord;
use crate::defaults::DEFAULT_DEVELOPMENT_BRANCH;
use crate::forge::RawPullRequest;
use crate::identity::ResolvedIdentities;
use crate::issue_pr_metadata::IssuePrMetadata;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PullRequestRecord {
    body: String,
    metadata: IssuePrMetadata,
    base_branch: String,
    head_branch: String,
    /// Head commit the `commits` list was collected for; a change invalidates that list.
    head_sha: String,
    merged: bool,
    merged_at: Option<String>,
    commits: Vec<CommitRecord>,
    /// `false` when the forge could not provide the commits (then `commits` is empty
    /// and does not mean the pull request has none).
    commits_available: bool,
    targets_dev: bool,
    part_of_refs: Vec<String>,
}

impl PullRequestRecord {
    pub(crate) fn from_raw(
        raw: &RawPullRequest,
        commits: Option<Vec<CommitRecord>>,
        users: &ResolvedIdentities,
    ) -> Result<Self, String> {
        Ok(Self {
            metadata: IssuePrMetadata::from_raw(&raw.meta, users)?,
            body: raw.body.clone(),
            targets_dev: raw.base_branch == DEFAULT_DEVELOPMENT_BRANCH,
            base_branch: raw.base_branch.clone(),
            head_branch: raw.head_branch.clone(),
            head_sha: raw.head_sha.clone(),
            merged: raw.merged_at.is_some(),
            merged_at: raw.merged_at.clone(),
            commits_available: commits.is_some(),
            commits: commits.unwrap_or_default(),
            // No forge API exposes this value; kept for the consumers that read it.
            part_of_refs: Vec::new(),
        })
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn head_branch(&self) -> &str {
        &self.head_branch
    }

    pub(crate) fn head_sha(&self) -> &str {
        &self.head_sha
    }

    pub(crate) fn base_branch(&self) -> &str {
        &self.base_branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_dev
    }

    pub(crate) fn commits(&self) -> &[CommitRecord] {
        &self.commits
    }

    pub(crate) fn commits_available(&self) -> bool {
        self.commits_available
    }

    pub(crate) fn part_of_refs(&self) -> &[String] {
        &self.part_of_refs
    }

    pub(crate) fn commit_messages(&self) -> String {
        self.commits
            .iter()
            .map(CommitRecord::message)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(crate) fn payload(&self) -> String {
        format!(
            "{}\n{}\n{}",
            self.metadata.title(),
            self.body,
            self.commit_messages()
        )
    }
}
