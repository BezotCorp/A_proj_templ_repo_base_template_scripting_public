/// Result returned by a successfully executed repository action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionOutcome {
    Completed,
    PullRequestCreated { number: u64 },
}
