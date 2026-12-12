use crate::forge::RawItemMeta;
use crate::identity::ResolvedIdentities;
use crate::issue_pr_metadata::IssuePrMetadata;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IssueRecord {
    metadata: IssuePrMetadata,
}

impl IssueRecord {
    pub(crate) fn from_raw(raw: &RawItemMeta, users: &ResolvedIdentities) -> Result<Self, String> {
        Ok(Self {
            metadata: IssuePrMetadata::from_raw(raw, users)?,
        })
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }
}
