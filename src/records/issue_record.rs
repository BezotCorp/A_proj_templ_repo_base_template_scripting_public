use crate::forges::RawItemMeta;
use crate::identity::ResolvedIdentities;
use crate::records::{IssueMilestone, IssuePrMetadata, IssueRelationships};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IssueRecord {
    metadata: IssuePrMetadata,
    #[serde(default)]
    relationships: IssueRelationships,
    #[serde(default)]
    milestone: Option<IssueMilestone>,
}

impl IssueRecord {
    pub(crate) fn from_raw(raw: &RawItemMeta, users: &ResolvedIdentities) -> Result<Self, String> {
        Ok(Self {
            metadata: IssuePrMetadata::from_raw(raw, users)?,
            relationships: raw.relationships().clone(),
            milestone: raw.milestone().cloned(),
        })
    }

    pub(crate) fn relationships(&self) -> &IssueRelationships {
        &self.relationships
    }

    pub(crate) fn refresh_deleted_references(
        &mut self,
        confirmed: &std::collections::BTreeSet<u64>,
    ) {
        self.relationships.refresh_deleted_references(confirmed);
    }

    pub(crate) fn milestone(&self) -> Option<&IssueMilestone> {
        self.milestone.as_ref()
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }
}
