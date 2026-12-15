/// Result returned by a successfully executed repository action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionOutcome {
    MilestoneClosed,
    MilestonePreserved,
    Completed,
    HierarchyIssueClosed,
    HierarchyIssueReopened,
    HierarchyIssueAlreadySynchronized,
    IssueParentLinked,
    IssueParentAlreadyLinked,
    IssueDeleted { number: u64 },
    IssueLabelAlreadyAbsent,
    PullRequestMerged,
    PullRequestMergeScheduled,
    PullRequestCreated { number: u64 },
}
