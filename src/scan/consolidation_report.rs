/// What a consolidation fetched and changed.
pub(crate) struct ConsolidationReport {
    issues_fetched: usize,
    pull_requests_fetched: usize,
    commits_added: usize,
    commits_dropped: usize,
}

impl ConsolidationReport {
    pub(crate) fn new(
        issues_fetched: usize,
        pull_requests_fetched: usize,
        commits_added: usize,
        commits_dropped: usize,
    ) -> Self {
        Self {
            issues_fetched,
            pull_requests_fetched,
            commits_added,
            commits_dropped,
        }
    }

    pub(crate) fn issues_fetched(&self) -> usize {
        self.issues_fetched
    }

    pub(crate) fn pull_requests_fetched(&self) -> usize {
        self.pull_requests_fetched
    }

    pub(crate) fn commits_added(&self) -> usize {
        self.commits_added
    }

    pub(crate) fn commits_dropped(&self) -> usize {
        self.commits_dropped
    }
}
