use crate::defaults::DEFAULT_DEVELOPMENT_BRANCH;
use crate::forges::RawPullRequest;
use crate::identity::ResolvedIdentities;
use crate::records::CommitRecord;
use crate::records::IssuePrMetadata;
use crate::regex::{LazyRegex, captured_numbers, compiled};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static PART_OF_REF_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\bpart\s+of\b[^#\r\n]*#([0-9]+)"));

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PullRequestRecord {
    body: String,
    metadata: IssuePrMetadata,
    base_branch: String,
    /// Base commit the `commits` list was collected against.
    base_sha: String,
    head_branch: String,
    /// Head commit the `commits` list was collected for.
    head_sha: String,
    merged: bool,
    merged_at: Option<String>,
    commits: Vec<CommitRecord>,
    /// `false` when `commits` is not the full list: the forge could not provide it, or
    /// cut it short. An empty list then does not mean the pull request has no commit.
    commits_complete: bool,
    targets_dev: bool,
    part_of_refs: Vec<String>,
}

impl PullRequestRecord {
    pub(crate) fn from_raw(
        raw: &RawPullRequest,
        commits: Vec<CommitRecord>,
        commits_complete: bool,
        users: &ResolvedIdentities,
    ) -> Result<Self, String> {
        Ok(Self {
            metadata: IssuePrMetadata::from_raw(raw.meta(), users)?,
            body: raw.body().to_string(),
            targets_dev: raw.base_branch() == DEFAULT_DEVELOPMENT_BRANCH,
            base_branch: raw.base_branch().to_string(),
            base_sha: raw.base_sha().to_string(),
            head_branch: raw.head_branch().to_string(),
            head_sha: raw.head_sha().to_string(),
            merged: raw.is_merged(),
            merged_at: raw.merged_at().map(ToString::to_string),
            part_of_refs: Self::collect_part_of_refs(raw, &commits)?,
            commits,
            commits_complete,
        })
    }

    /// Update everything but the commits from fresh data, keeping the stored commits
    /// (see [`Self::commits_reusable_for`]). Tells whether anything changed.
    pub(crate) fn refresh(
        mut self,
        raw: &RawPullRequest,
        users: &ResolvedIdentities,
    ) -> Result<(Self, bool), String> {
        let commits = std::mem::take(&mut self.commits);
        let mut fresh = Self::from_raw(raw, Vec::new(), self.commits_complete, users)?;
        let changed = fresh != self;
        fresh.commits = commits;

        Ok((fresh, changed))
    }

    /// Whether the stored commits are still those of `current`.
    ///
    /// The list is what is reachable from the head and not from the base, so it is only
    /// valid for the same head and base branch, and, while the pull request is not merged
    /// (the base can still move), for the same, known, base commit. Incomplete lists are never reused.
    pub(crate) fn commits_reusable_for(&self, current: &RawPullRequest) -> bool {
        self.commits_complete
            && self.head_sha == current.head_sha()
            && self.base_branch == current.base_branch()
            && self.merged == current.is_merged()
            && (self.merged || (!self.base_sha.is_empty() && self.base_sha == current.base_sha()))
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

    pub(crate) fn base_branch(&self) -> &str {
        &self.base_branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_dev
    }

    pub(crate) fn base_sha(&self) -> &str {
        &self.base_sha
    }

    pub(crate) fn head_sha(&self) -> &str {
        &self.head_sha
    }

    pub(crate) fn commits_complete(&self) -> bool {
        self.commits_complete
    }

    pub(crate) fn commits(&self) -> &[CommitRecord] {
        &self.commits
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

    fn collect_part_of_refs(
        raw: &RawPullRequest,
        commits: &[CommitRecord],
    ) -> Result<Vec<String>, String> {
        let regex = compiled(&PART_OF_REF_REGEX, "Part of reference")?;

        let references = std::iter::once(raw.meta().title())
            .chain(std::iter::once(raw.body()))
            .chain(commits.iter().map(CommitRecord::message))
            .flat_map(|text| captured_numbers(regex, text, 1))
            .collect::<BTreeSet<_>>();

        Ok(references
            .into_iter()
            .map(|number| format!("#{number}"))
            .collect())
    }
}
