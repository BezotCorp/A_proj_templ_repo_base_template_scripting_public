use crate::issue_pr_metadata::IssuePrMetadata;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IssueRecord {
    #[serde(flatten)]
    metadata: IssuePrMetadata,
}

impl IssueRecord {
    pub(crate) fn new(value: Value) -> Option<Self> {
        Some(Self {
            metadata: IssuePrMetadata::new(&value)?,
        })
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }
}
