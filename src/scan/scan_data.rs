use std::collections::BTreeMap;

use ron::de::from_str;
use ron::ser::{PrettyConfig, to_string_pretty};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::commit_record::CommitRecord;
use crate::constants::{PATH_COMMITS, PATH_ISSUES, PATH_LATEST, PATH_PRS};
use crate::issue_record::IssueRecord;
use crate::latest_index::{LatestIndex, SCAN_SCHEMA_VERSION};
use crate::pull_request_record::PullRequestRecord;
use crate::storage::Snapshot;

pub(crate) const SCAN_PATHS: [&str; 4] = [PATH_ISSUES, PATH_PRS, PATH_COMMITS, PATH_LATEST];

/// The consolidated data of one repository: what the RON files on `automation-branch` hold.
///
/// Records are kept in a canonical order so that identical data always serializes
/// to identical files.
pub(crate) struct ScanData {
    issues: Vec<IssueRecord>,
    pull_requests: Vec<PullRequestRecord>,
    commits: Vec<CommitRecord>,
    latest: LatestIndex,
}

impl ScanData {
    pub(crate) fn new(
        mut issues: Vec<IssueRecord>,
        mut pull_requests: Vec<PullRequestRecord>,
        mut commits: Vec<CommitRecord>,
        synced_at: &str,
    ) -> Self {
        issues.sort_by_key(|issue| issue.metadata().number());
        pull_requests.sort_by_key(|pr| pr.metadata().number());
        commits.sort_by(|a, b| {
            b.committed_at()
                .cmp(a.committed_at())
                .then_with(|| a.sha().cmp(b.sha()))
        });

        let latest = LatestIndex::new(synced_at, &issues, &pull_requests, &commits);
        Self {
            issues,
            pull_requests,
            commits,
            latest,
        }
    }

    /// Read the data from one snapshot.
    ///
    /// `Ok(None)` means the repository was never collected (no data file at all).
    /// Missing files next to present ones, unreadable files and unsupported formats are errors.
    pub(crate) fn from_snapshot(snapshot: &Snapshot) -> Result<Option<Self>, String> {
        let contents = SCAN_PATHS.map(|path| snapshot.file(path));
        if contents.iter().all(Option::is_none) {
            return Ok(None);
        }

        let [issues, prs, commits, latest] = contents;
        let latest: LatestIndex = Self::parse(latest, PATH_LATEST)?;
        if latest.schema_version() != SCAN_SCHEMA_VERSION {
            return Err(format!(
                "{PATH_LATEST} uses schema version {}, expected {SCAN_SCHEMA_VERSION}. \
                 Rebuild the data with `automation scan --full`.",
                latest.schema_version()
            ));
        }

        let data = Self::new(
            Self::parse(issues, PATH_ISSUES)?,
            Self::parse(prs, PATH_PRS)?,
            Self::parse(commits, PATH_COMMITS)?,
            latest.synced_at(),
        );

        if data.latest != latest {
            return Err(format!(
                "{PATH_LATEST} does not match the other scan files. \
                 Rebuild the data with `automation scan --full`."
            ));
        }

        Ok(Some(data))
    }

    pub(crate) fn render(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(BTreeMap::from([
            (
                PATH_ISSUES.to_string(),
                Self::serialize(&self.issues, PATH_ISSUES)?,
            ),
            (
                PATH_PRS.to_string(),
                Self::serialize(&self.pull_requests, PATH_PRS)?,
            ),
            (
                PATH_COMMITS.to_string(),
                Self::serialize(&self.commits, PATH_COMMITS)?,
            ),
            (
                PATH_LATEST.to_string(),
                Self::serialize(&self.latest, PATH_LATEST)?,
            ),
        ]))
    }

    /// Whether both hold the same issues, pull requests and commits (sync time aside).
    pub(crate) fn same_content(&self, other: &Self) -> bool {
        self.issues == other.issues
            && self.pull_requests == other.pull_requests
            && self.commits == other.commits
    }

    /// Keep the sync time of `existing` when nothing changed, so that an unchanged
    /// collection produces byte-identical files and therefore no commit.
    pub(crate) fn keep_sync_time_if_unchanged(self, existing: &Self) -> Self {
        if !self.same_content(existing) {
            return self;
        }

        Self::new(
            self.issues,
            self.pull_requests,
            self.commits,
            existing.synced_at(),
        )
    }

    pub(crate) fn synced_at(&self) -> &str {
        self.latest.synced_at()
    }

    pub(crate) fn issues(&self) -> &[IssueRecord] {
        &self.issues
    }

    pub(crate) fn pull_requests(&self) -> &[PullRequestRecord] {
        &self.pull_requests
    }

    pub(crate) fn commits(&self) -> &[CommitRecord] {
        &self.commits
    }

    pub(crate) fn open_pull_requests(&self) -> impl Iterator<Item = &PullRequestRecord> {
        self.pull_requests
            .iter()
            .filter(|pr| pr.metadata().is_open())
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.issues
            .iter()
            .find(|issue| issue.metadata().number() == number)
    }

    pub(crate) fn pull_request(&self, number: u64) -> Option<&PullRequestRecord> {
        self.pull_requests
            .iter()
            .find(|pr| pr.metadata().number() == number)
    }

    fn parse<T: DeserializeOwned>(content: Option<&str>, path: &str) -> Result<T, String> {
        let content = content.ok_or_else(|| {
            format!(
                "{path} is missing while other scan files exist. \
                 Rebuild the data with `automation scan --full`."
            )
        })?;
        from_str(content).map_err(|error| format!("Failed to parse {path}: {error}"))
    }

    fn serialize<T: Serialize + ?Sized>(data: &T, path: &str) -> Result<String, String> {
        to_string_pretty(data, PrettyConfig::default())
            .map_err(|error| format!("Failed to serialize {path}: {error}"))
    }
}
