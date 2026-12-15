use std::collections::BTreeMap;

use ron::de::from_str;
use ron::ser::{PrettyConfig, to_string_pretty};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::constants::{
    PATH_COMMITS, PATH_ISSUES, PATH_LATEST, PATH_PRS, SCAN_PATHS, SCAN_SCHEMA_VERSION,
};
use crate::records::{CommitRecord, IssueRecord, PullRequestRecord};
use crate::scan::{BranchHead, LatestIndex};
use crate::storage::Snapshot;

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
    /// Fails when the recorded branch tip is not part of the commits (or the other way
    /// round): such data would misrepresent the collected history.
    pub(crate) fn new(
        mut issues: Vec<IssueRecord>,
        mut pull_requests: Vec<PullRequestRecord>,
        mut commits: Vec<CommitRecord>,
        head: BranchHead,
        synced_at: &str,
    ) -> Result<Self, String> {
        match head.tip() {
            Some(tip) if !commits.iter().any(|commit| commit.sha() == tip) => {
                return Err(format!("The branch tip {tip} is missing from the commits."));
            }
            None if !commits.is_empty() => {
                return Err("Commits were collected for a branch without tip.".to_string());
            }
            _ => {}
        }

        issues.sort_by_key(|issue| issue.metadata().number());
        pull_requests.sort_by_key(|pr| pr.metadata().number());
        commits.sort_by(|a, b| {
            b.committed_at()
                .cmp(a.committed_at())
                .then_with(|| a.sha().cmp(b.sha()))
        });

        let latest = LatestIndex::new(synced_at, &head, &issues, &pull_requests, &commits);
        Ok(Self {
            issues,
            pull_requests,
            commits,
            latest,
        })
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
            latest.head().clone(),
            latest.synced_at(),
        )?;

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

    /// Hand over the records and the sync time, without copying them.
    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<IssueRecord>,
        Vec<PullRequestRecord>,
        Vec<CommitRecord>,
        String,
    ) {
        (
            self.issues,
            self.pull_requests,
            self.commits,
            self.latest.synced_at().to_string(),
        )
    }

    /// Keep the sync time of `existing` when both hold the same data, so that an unchanged
    /// rebuild produces byte-identical files and therefore no commit.
    pub(crate) fn retain_conflict_baselines(&mut self, existing: &Self) {
        let previous = existing
            .pull_requests()
            .iter()
            .map(|pr| (pr.metadata().number(), pr))
            .collect::<BTreeMap<_, _>>();

        for pull in &mut self.pull_requests {
            if let Some(stored) = previous.get(&pull.metadata().number()) {
                pull.retain_matching_baselines(stored);
            }
        }
    }

    pub(crate) fn keep_sync_time_if_unchanged(self, existing: &Self) -> Result<Self, String> {
        let same = self.issues == existing.issues
            && self.pull_requests == existing.pull_requests
            && self.commits == existing.commits
            && self.latest.head() == existing.latest.head();
        if !same {
            return Ok(self);
        }

        Self::new(
            self.issues,
            self.pull_requests,
            self.commits,
            existing.latest.head().clone(),
            existing.synced_at(),
        )
    }

    pub(crate) fn head(&self) -> &BranchHead {
        self.latest.head()
    }

    pub(crate) fn synced_at(&self) -> &str {
        self.latest.synced_at()
    }

    pub(crate) fn confirmed_deleted_references(&self) -> std::collections::BTreeSet<u64> {
        self.issues
            .iter()
            .flat_map(|issue| issue.relationships().deleted_references().iter().copied())
            .collect()
    }

    pub(crate) fn refresh_deleted_references(
        &mut self,
        confirmed: &std::collections::BTreeSet<u64>,
    ) {
        for issue in &mut self.issues {
            issue.refresh_deleted_references(confirmed);
        }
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
