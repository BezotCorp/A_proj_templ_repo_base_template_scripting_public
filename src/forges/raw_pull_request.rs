use serde_json::Value;

use crate::forges::{ForgeError, RawItemMeta, UserParser};
use crate::format::Json;

#[derive(Debug, Clone)]
pub(crate) struct RawPullRequest {
    meta: RawItemMeta,
    body: String,
    base_branch: String,
    base_sha: String,
    head_branch: String,
    head_repository: Option<String>,
    head_sha: String,
    draft: bool,
    merged_at: Option<String>,
}

impl RawPullRequest {
    pub(crate) fn from_json(value: &Value, users: UserParser) -> Result<Self, ForgeError> {
        let malformed = ForgeError::field;

        Ok(Self {
            meta: RawItemMeta::from_json(value, users)?,
            body: Json::optional_str(value, "body").unwrap_or_default(),
            base_branch: Json::required_str(value, &["base", "ref"]).map_err(malformed)?,
            base_sha: Json::required_str(value, &["base", "sha"]).map_err(malformed)?,
            head_branch: Json::required_str(value, &["head", "ref"]).map_err(malformed)?,
            head_repository: value
                .pointer("/head/repo/full_name")
                .and_then(Value::as_str)
                .map(str::to_string),
            head_sha: Json::required_str(value, &["head", "sha"]).map_err(malformed)?,
            draft: value.get("draft").and_then(Value::as_bool).unwrap_or(false),
            merged_at: Json::optional_time(value, "merged_at").map_err(malformed)?,
        })
    }

    pub(crate) fn meta(&self) -> &RawItemMeta {
        &self.meta
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn base_branch(&self) -> &str {
        &self.base_branch
    }

    pub(crate) fn base_sha(&self) -> &str {
        &self.base_sha
    }

    pub(crate) fn head_branch(&self) -> &str {
        &self.head_branch
    }

    pub(crate) fn head_repository(&self) -> Option<&str> {
        self.head_repository.as_deref()
    }

    pub(crate) fn head_sha(&self) -> &str {
        &self.head_sha
    }

    pub(crate) fn is_draft(&self) -> bool {
        self.draft
    }

    pub(crate) fn merged_at(&self) -> Option<&str> {
        self.merged_at.as_deref()
    }

    pub(crate) fn is_merged(&self) -> bool {
        self.merged_at.is_some()
    }
}
