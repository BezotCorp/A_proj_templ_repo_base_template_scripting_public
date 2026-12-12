use serde_json::Value;

use crate::forges::ForgeError;
use crate::format::Json;

pub(crate) struct RepoInfo {
    full_name: String,
    default_branch: String,
}

impl RepoInfo {
    pub(crate) fn from_json(value: &Value) -> Result<Self, ForgeError> {
        Ok(Self {
            full_name: Json::required_str(value, &["full_name"]).map_err(ForgeError::field)?,
            default_branch: Json::required_str(value, &["default_branch"])
                .map_err(ForgeError::field)?,
        })
    }

    pub(crate) fn full_name(&self) -> &str {
        &self.full_name
    }

    pub(crate) fn default_branch(&self) -> &str {
        &self.default_branch
    }
}
