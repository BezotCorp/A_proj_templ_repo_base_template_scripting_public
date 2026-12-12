use crate::constants::{FORGE_PULL_STATE_ALL, FORGE_PULL_STATE_OPEN};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PullScope {
    Open,
    All,
}

impl PullScope {
    /// Value of the `state` query parameter shared by both forges.
    pub(crate) fn state(self) -> &'static str {
        match self {
            Self::Open => FORGE_PULL_STATE_OPEN,
            Self::All => FORGE_PULL_STATE_ALL,
        }
    }
}
