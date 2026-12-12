use crate::forge::RawItemMeta;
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
            .assignees
            .iter()
            .map(|id| users.internal(*id))
            .collect::<Result<Vec<_>, _>>()?;
        assignees.sort();
        assignees.dedup();

        Ok(Self {
            number: raw.number,
            title: raw.title.clone(),
            author: users.internal_opt(raw.author)?,
            labels: raw.labels.clone(),
            assignees,
            created_at: raw.created_at.clone(),
            updated_at: raw.updated_at.clone(),
            closed_at: raw.closed_at.clone(),
            url: raw.url.clone(),
            is_open: raw.is_open,
        })
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
    }

    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.labels.iter().any(|existing| existing == label)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }
}
