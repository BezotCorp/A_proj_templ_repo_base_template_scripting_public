use serde::{Deserialize, Serialize};

/// The branch whose history was collected, and the commit it pointed to at collection time.
/// Recorded as observed from the forge, never deduced from commit dates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BranchHead {
    branch: String,
    /// `None` for an empty repository.
    tip: Option<String>,
}

impl BranchHead {
    pub(crate) fn new(branch: &str, tip: Option<&str>) -> Self {
        Self {
            branch: branch.to_string(),
            tip: tip.map(ToString::to_string),
        }
    }

    pub(crate) fn tip(&self) -> Option<&str> {
        self.tip.as_deref()
    }
}
