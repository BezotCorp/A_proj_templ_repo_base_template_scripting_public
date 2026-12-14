/// Result of synchronizing a technical Git branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BranchSyncOutcome {
    AlreadyIntegrated,
    Unchanged,
    Created,
    Advanced,
}
