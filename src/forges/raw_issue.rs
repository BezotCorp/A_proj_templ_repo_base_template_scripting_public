use serde_json::Value;

use crate::forges::{ForgeError, RawItemMeta, UserParser};

/// An entry of a forge issue listing, which also contains pull requests.
#[derive(Debug, Clone)]
pub(crate) struct RawIssue {
    meta: RawItemMeta,
    is_pull_request: bool,
}

impl RawIssue {
    pub(crate) fn from_json(value: &Value, users: UserParser) -> Result<Self, ForgeError> {
        Ok(Self {
            meta: RawItemMeta::from_json(value, users)?,
            is_pull_request: value
                .get("pull_request")
                .is_some_and(|stub| !stub.is_null()),
        })
    }

    pub(crate) fn is_pull_request(&self) -> bool {
        self.is_pull_request
    }

    pub(crate) fn meta(&self) -> &RawItemMeta {
        &self.meta
    }

    pub(crate) fn into_meta(self) -> RawItemMeta {
        self.meta
    }
}
