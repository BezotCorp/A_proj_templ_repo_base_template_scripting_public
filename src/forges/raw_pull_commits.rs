use crate::forges::RawCommit;

/// What a forge can tell about the commits of a pull request.
pub(crate) enum RawPullCommits {
    /// The full list.
    Complete(Vec<RawCommit>),
    /// The forge cut the list short (API limit): what was returned is only a part.
    Truncated(Vec<RawCommit>),
    /// The forge cannot provide the commits at all.
    Unavailable,
}

impl RawPullCommits {
    /// A listing from a forge that silently caps its answer at `cap` commits: an answer
    /// that reaches the cap cannot be trusted to be complete.
    pub(crate) fn from_capped_listing(commits: Vec<RawCommit>, cap: usize) -> Self {
        if commits.len() >= cap {
            Self::Truncated(commits)
        } else {
            Self::Complete(commits)
        }
    }

    pub(crate) fn commits(&self) -> &[RawCommit] {
        match self {
            Self::Complete(commits) | Self::Truncated(commits) => commits,
            Self::Unavailable => &[],
        }
    }

    pub(crate) fn is_complete(&self) -> bool {
        matches!(self, Self::Complete(_))
    }
}
