use std::collections::BTreeSet;

use crate::forge::{RawCommit, RawItemMeta, RawPullRequest};
use crate::identity::ExternalUserId;

pub(crate) enum CollectedCommits {
    /// The commits stored for this pull request are still valid.
    Reuse,
    Fetched(Vec<RawCommit>),
    /// The forge cannot provide them; recorded as such instead of as "no commit".
    Unavailable,
}

pub(crate) struct CollectedPull {
    pub(crate) raw: RawPullRequest,
    pub(crate) commits: CollectedCommits,
}

/// What a collection fetched from the forge, before identity resolution.
pub(crate) struct RawCollection {
    pub(crate) issues: Vec<RawItemMeta>,
    pub(crate) pull_requests: Vec<CollectedPull>,
    /// Commits of the branch that were not stored yet.
    pub(crate) commits: Vec<RawCommit>,
    /// Tip of the collected branch; `None` for an empty repository.
    pub(crate) tip: Option<String>,
}

impl RawCollection {
    /// Every external account the collection refers to.
    pub(crate) fn external_users(&self) -> BTreeSet<ExternalUserId> {
        let mut users = BTreeSet::new();
        let mut add_meta = |meta: &RawItemMeta| {
            users.extend(meta.author);
            users.extend(meta.assignees.iter().copied());
        };

        self.issues.iter().for_each(&mut add_meta);
        self.pull_requests
            .iter()
            .for_each(|pull| add_meta(&pull.raw.meta));

        let pull_commits = self
            .pull_requests
            .iter()
            .flat_map(|pull| match &pull.commits {
                CollectedCommits::Fetched(commits) => commits.as_slice(),
                CollectedCommits::Reuse | CollectedCommits::Unavailable => &[],
            });
        users.extend(
            self.commits
                .iter()
                .chain(pull_commits)
                .filter_map(|commit| commit.author),
        );

        users
    }
}
