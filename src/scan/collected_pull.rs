use crate::forges::RawPullRequest;
use crate::scan::CollectedCommits;

pub(crate) struct CollectedPull {
    raw: RawPullRequest,
    commits: CollectedCommits,
}

impl CollectedPull {
    pub(crate) fn new(raw: RawPullRequest, commits: CollectedCommits) -> Self {
        Self { raw, commits }
    }

    pub(crate) fn raw(&self) -> &RawPullRequest {
        &self.raw
    }

    pub(crate) fn commits(&self) -> &CollectedCommits {
        &self.commits
    }
}
