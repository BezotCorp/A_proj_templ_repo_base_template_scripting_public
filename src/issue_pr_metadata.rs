use crate::constants::GITHUB_STATE_OPEN;
use crate::format::Json;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IssuePrMetadata {
    number: u64,
    title: String,
    author: String,
    labels: Vec<String>,
    assignees: Vec<String>,
    created_at: String,
    updated_at: String,
    url: String,
    is_open: bool,
    closed_at: Option<String>,
}

impl IssuePrMetadata {
    pub(crate) fn new(value: &Value) -> Option<Self> {
        Some(Self {
            number: value["number"].as_u64()?,
            title: Json::string(value, "title"),
            author: value["user"]["login"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            labels: Json::object_string_list(value, "labels", "name"),
            assignees: Json::object_string_list(value, "assignees", "login"),
            created_at: Json::string(value, "created_at"),
            updated_at: Json::string(value, "updated_at"),
            closed_at: value["closed_at"].as_str().map(ToString::to_string),
            url: Json::string(value, "html_url"),
            is_open: value["state"].as_str() == Some(GITHUB_STATE_OPEN),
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
