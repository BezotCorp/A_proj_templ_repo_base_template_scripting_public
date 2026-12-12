use crate::forges::RawPullCommits;

/// Where the commits of a collected pull request come from.
pub(crate) enum CollectedCommits {
    /// The commits stored for this pull request are still valid.
    Reuse,
    Fetched(RawPullCommits),
}
