use crate::forges::RawItemMeta;
use crate::identity::{InternalUserId, ResolvedIdentities};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IssuePrMetadata {
    number: u64,
    title: String,
    author: Option<InternalUserId>,
    labels: Vec<String>,
    assignees: Vec<InternalUserId>,
    created_at: String,
    updated_at: String,
    url: String,
    is_open: bool,
    closed_at: Option<String>,
}

impl IssuePrMetadata {
    pub(crate) fn from_raw(raw: &RawItemMeta, users: &ResolvedIdentities) -> Result<Self, String> {
        let mut assignees = raw
            .assignees()
            .iter()
            .map(|id| users.internal(*id))
            .collect::<Result<Vec<_>, _>>()?;
        assignees.sort();
        assignees.dedup();

        Ok(Self {
            number: raw.number(),
            title: raw.title().to_string(),
            author: users.internal_opt(raw.author())?,
            labels: raw.labels().to_vec(),
            assignees,
            created_at: raw.created_at().to_string(),
            updated_at: raw.updated_at().to_string(),
            closed_at: raw.closed_at().map(ToString::to_string),
            url: raw.url().to_string(),
            is_open: raw.is_open(),
        })
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn author(&self) -> Option<InternalUserId> {
        self.author
    }

    pub(crate) fn assignees(&self) -> &[InternalUserId] {
        &self.assignees
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
    }

    pub(crate) fn labels(&self) -> &[String] {
        &self.labels
    }

    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.labels.iter().any(|existing| existing == label)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }
}
