#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PublishOutcome {
    /// A new commit was pushed; carries its revision.
    Published(String),
    /// The files are identical to the base revision: nothing was committed.
    Unchanged,
    /// The branch moved since `base` was read: nothing was pushed.
    Conflict,
}

impl PublishOutcome {
    /// Number of revision characters shown to humans.
    const SHORT_REVISION_LEN: usize = 7;

    /// The revision of the commit that was pushed, if any.
    pub(crate) fn revision(&self) -> Option<&str> {
        match self {
            Self::Published(revision) => Some(revision),
            Self::Unchanged | Self::Conflict => None,
        }
    }

    /// The pushed revision abbreviated for display, if any.
    pub(crate) fn short_revision(&self) -> Option<&str> {
        self.revision()
            .map(|revision| &revision[..Self::SHORT_REVISION_LEN.min(revision.len())])
    }

    /// For callers that only publish when they know something changed:
    /// `Some(revision)` when published, `None` on a conflict (to retry), and an
    /// error (built by `unchanged_error`) when nothing changed, which they treat as a bug.
    pub(crate) fn require_change(
        self,
        unchanged_error: impl FnOnce() -> String,
    ) -> Result<Option<String>, String> {
        match self {
            Self::Published(revision) => Ok(Some(revision)),
            Self::Conflict => Ok(None),
            Self::Unchanged => Err(unchanged_error()),
        }
    }
}
