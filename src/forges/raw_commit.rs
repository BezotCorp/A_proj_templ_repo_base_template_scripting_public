use serde_json::Value;

use crate::forges::{ForgeError, UserParser};
use crate::format::Json;
use crate::identity::ExternalUserId;

#[derive(Debug, Clone)]
pub(crate) struct RawCommit {
    sha: String,
    message: String,
    /// Account the forge associates with the commit *author* (not the committer).
    author: Option<ExternalUserId>,
    authored_at: String,
    committed_at: String,
    url: String,
    parents: Vec<String>,
}

impl RawCommit {
    pub(crate) fn from_json(value: &Value, users: UserParser) -> Result<Self, ForgeError> {
        let malformed = ForgeError::field;
        let parents = value
            .get("parents")
            .and_then(Value::as_array)
            .ok_or_else(|| ForgeError::malformed("commit without `parents`"))?
            .iter()
            .map(|parent| Json::required_str(parent, &["sha"]).map_err(malformed))
            .collect::<Result<Vec<_>, _>>()?;

        // Top-level `author` is the account the forge associates with the commit author.
        // It is null, or an object without `id`, when no account matches the Git metadata.
        let author = match value.get("author") {
            None | Some(Value::Null) => None,
            Some(user) if user.get("id").is_none() => None,
            Some(user) => users(user)?,
        };

        Ok(Self {
            sha: Json::required_str(value, &["sha"]).map_err(malformed)?,
            message: Json::required_str(value, &["commit", "message"]).map_err(malformed)?,
            author,
            authored_at: Json::required_time(value, &["commit", "author", "date"])
                .map_err(malformed)?,
            committed_at: Json::required_time(value, &["commit", "committer", "date"])
                .map_err(malformed)?,
            url: Json::required_str(value, &["html_url"]).map_err(malformed)?,
            parents,
        })
    }

    pub(crate) fn sha(&self) -> &str {
        &self.sha
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn author(&self) -> Option<ExternalUserId> {
        self.author
    }

    pub(crate) fn authored_at(&self) -> &str {
        &self.authored_at
    }

    pub(crate) fn committed_at(&self) -> &str {
        &self.committed_at
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn parents(&self) -> &[String] {
        &self.parents
    }
}
