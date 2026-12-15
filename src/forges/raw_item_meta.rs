use serde_json::Value;

use crate::constants::FORGE_STATE_OPEN;
use crate::forges::{ForgeError, UserParser};
use crate::format::Json;
use crate::identity::ExternalUserId;
use crate::records::{IssueMilestone, IssueRelationships};

/// Fields shared by issues and pull requests, as read from a forge payload.
/// Contributors are still external accounts here.
#[derive(Debug, Clone)]
pub(crate) struct RawItemMeta {
    number: u64,
    title: String,
    author: Option<ExternalUserId>,
    labels: Vec<String>,
    assignees: Vec<ExternalUserId>,
    created_at: String,
    updated_at: String,
    closed_at: Option<String>,
    url: String,
    is_open: bool,
    relationships: IssueRelationships,
    milestone: Option<IssueMilestone>,
}

impl RawItemMeta {
    pub(crate) fn from_json(value: &Value, users: UserParser) -> Result<Self, ForgeError> {
        let malformed = ForgeError::field;
        let number = value
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed("item without numeric `number`"))?;

        let is_pull_request = value
            .get("pull_request")
            .is_some_and(|entry| !entry.is_null())
            || (value.get("head").is_some() && value.get("base").is_some());

        let (relationships, milestone) = if is_pull_request {
            (IssueRelationships::default(), None)
        } else {
            let body = match value.get("body") {
                None | Some(Value::Null) => "",
                Some(Value::String(body)) => body.as_str(),
                Some(_) => return Err(ForgeError::malformed("Invalid issue body")),
            };

            (
                IssueRelationships::parse(body),
                IssueMilestone::from_json(value).map_err(ForgeError::field)?,
            )
        };

        Ok(Self {
            number,
            relationships,
            milestone,
            title: Json::required_str(value, &["title"]).map_err(malformed)?,
            author: match value.get("user") {
                None | Some(Value::Null) => None,
                Some(user) => users(user)?,
            },
            labels: Json::array(value, "labels")
                .iter()
                .map(|label| Json::required_str(label, &["name"]).map_err(malformed))
                .collect::<Result<_, _>>()?,
            assignees: Json::array(value, "assignees")
                .iter()
                .map(users)
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flatten()
                .collect(),
            created_at: Json::required_time(value, &["created_at"]).map_err(malformed)?,
            updated_at: Json::required_time(value, &["updated_at"]).map_err(malformed)?,
            closed_at: Json::optional_time(value, "closed_at").map_err(malformed)?,
            url: Json::required_str(value, &["html_url"]).map_err(malformed)?,
            is_open: Json::required_str(value, &["state"]).map_err(malformed)? == FORGE_STATE_OPEN,
        })
    }

    pub(crate) fn relationships(&self) -> &IssueRelationships {
        &self.relationships
    }

    pub(crate) fn milestone(&self) -> Option<&IssueMilestone> {
        self.milestone.as_ref()
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn author(&self) -> Option<ExternalUserId> {
        self.author
    }

    pub(crate) fn labels(&self) -> &[String] {
        &self.labels
    }

    pub(crate) fn assignees(&self) -> &[ExternalUserId] {
        &self.assignees
    }

    pub(crate) fn created_at(&self) -> &str {
        &self.created_at
    }

    pub(crate) fn updated_at(&self) -> &str {
        &self.updated_at
    }

    pub(crate) fn closed_at(&self) -> Option<&str> {
        self.closed_at.as_deref()
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }

    /// Every external account this item refers to.
    pub(crate) fn accounts(&self) -> impl Iterator<Item = ExternalUserId> + '_ {
        self.author
            .into_iter()
            .chain(self.assignees.iter().copied())
    }
}
