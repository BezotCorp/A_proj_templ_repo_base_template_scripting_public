use std::collections::BTreeSet;

use crate::forges::{RawCommit, RawItemMeta};
use crate::identity::ExternalUserId;
use crate::scan::CollectedCommits;
use crate::scan::CollectedPull;

/// What a collection fetched from the forge, before identity resolution.
pub(crate) struct RawCollection {
    branch: String,
    issues: Vec<RawItemMeta>,
    pull_requests: Vec<CollectedPull>,
    /// Commits of the branch that were not stored yet.
    commits: Vec<RawCommit>,
    /// Commit the branch pointed to when the collection started; `None` for an empty repository.
    tip: Option<String>,
}

impl RawCollection {
    pub(crate) fn new(
        branch: &str,
        issues: Vec<RawItemMeta>,
        pull_requests: Vec<CollectedPull>,
        commits: Vec<RawCommit>,
        tip: Option<String>,
    ) -> Self {
        Self {
            branch: branch.to_string(),
            issues,
            pull_requests,
            commits,
            tip,
        }
    }

    pub(crate) fn branch(&self) -> &str {
        &self.branch
    }

    pub(crate) fn issues(&self) -> &[RawItemMeta] {
        &self.issues
    }

    pub(crate) fn pull_requests(&self) -> &[CollectedPull] {
        &self.pull_requests
    }

    pub(crate) fn commits(&self) -> &[RawCommit] {
        &self.commits
    }

    pub(crate) fn tip(&self) -> Option<&str> {
        self.tip.as_deref()
    }

    /// Every external account the collection refers to.
    pub(crate) fn external_users(&self) -> BTreeSet<ExternalUserId> {
        let pull_commits = self
            .pull_requests
            .iter()
            .flat_map(|pull| match pull.commits() {
                CollectedCommits::Fetched(commits) => commits.commits(),
                CollectedCommits::Reuse => &[],
            });

        self.issues
            .iter()
            .flat_map(RawItemMeta::accounts)
            .chain(
                self.pull_requests
                    .iter()
                    .flat_map(|pull| pull.raw().meta().accounts()),
            )
            .chain(
                self.commits
                    .iter()
                    .chain(pull_commits)
                    .filter_map(RawCommit::author),
            )
            .collect()
    }
}
