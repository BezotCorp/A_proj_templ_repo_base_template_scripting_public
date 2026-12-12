use crate::forges::{RawCommit, RawPullCommits};

/// Where the commits of a collected pull request come from.
pub(crate) enum CollectedCommits {
    /// The commits stored for this pull request are still valid.
    Reuse,
    Fetched(RawPullCommits),
}

impl CollectedCommits {
    /// The commits freshly fetched from the forge (none when the stored ones are reused).
    pub(crate) fn fetched(&self) -> &[RawCommit] {
        match self {
            Self::Fetched(commits) => commits.commits(),
            Self::Reuse => &[],
        }
    }
}
