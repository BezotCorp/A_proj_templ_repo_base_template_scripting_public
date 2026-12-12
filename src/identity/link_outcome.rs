use std::fmt::Display;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkOutcome {
    Linked,
    AlreadyLinked,
}

impl LinkOutcome {
    /// Whether the registry changed and therefore has to be published.
    pub(crate) fn changes_registry(self) -> bool {
        matches!(self, Self::Linked)
    }

    /// Human-readable report of the outcome.
    pub(crate) fn describe(self, account: impl Display, internal: impl Display) -> String {
        match self {
            Self::Linked => format!("Linked {account} to internal identity {internal}."),
            Self::AlreadyLinked => {
                format!("{account} was already linked to internal identity {internal}.")
            }
        }
    }
}
