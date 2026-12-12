#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PublishOutcome {
    /// A new commit was pushed; carries its revision.
    Published(String),
    /// The files are identical to the base revision: nothing was committed.
    Unchanged,
    /// The branch moved since `base` was read: nothing was pushed.
    Conflict,
}
