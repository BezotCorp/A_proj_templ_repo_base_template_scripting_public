//! Parsing of the JSON shapes GitHub and Gitea have in common.
//!
//! Only the account extraction differs between the two forges, so it is injected.
//! Required fields that are missing make the parse fail instead of being defaulted.

use serde_json::Value;

use crate::forge::error::ForgeError;
use crate::forge::model::{RawCommit, RawIssue, RawItemMeta, RawPullRequest};
use crate::format::Timestamp;
use crate::identity::ExternalUserId;

/// Extract the account from a user object. `Ok(None)` means "no real account"
/// (null, deleted or system user).
pub(super) type UserParser = fn(&Value) -> Result<Option<ExternalUserId>, ForgeError>;

pub(super) fn parse_issue(value: &Value, users: UserParser) -> Result<RawIssue, ForgeError> {
    Ok(RawIssue {
        meta: parse_item_meta(value, users)?,
        is_pull_request: value
            .get("pull_request")
            .is_some_and(|stub| !stub.is_null()),
    })
}

pub(super) fn parse_pull_request(
    value: &Value,
    users: UserParser,
) -> Result<RawPullRequest, ForgeError> {
    Ok(RawPullRequest {
        meta: parse_item_meta(value, users)?,
        body: optional_str(value, "body").unwrap_or_default(),
        base_branch: required_str(value, &["base", "ref"])?,
        head_branch: required_str(value, &["head", "ref"])?,
        head_sha: required_str(value, &["head", "sha"])?,
        merged_at: optional_str(value, "merged_at")
            .map(|raw| Timestamp::normalize(&raw).map_err(ForgeError::malformed))
            .transpose()?,
    })
}

pub(super) fn parse_commit(value: &Value, users: UserParser) -> Result<RawCommit, ForgeError> {
    let parents = value
        .get("parents")
        .and_then(Value::as_array)
        .ok_or_else(|| ForgeError::malformed("commit without `parents`"))?
        .iter()
        .map(|parent| required_str(parent, &["sha"]))
        .collect::<Result<Vec<_>, _>>()?;

    // Top-level `author` is the account the forge associates with the commit author.
    // It is null, or an object without `id`, when no account matches the Git metadata.
    let author = match value.get("author") {
        None | Some(Value::Null) => None,
        Some(user) if user.get("id").is_none() => None,
        Some(user) => users(user)?,
    };

    Ok(RawCommit {
        sha: required_str(value, &["sha"])?,
        message: required_str(value, &["commit", "message"])?,
        author,
        authored_at: normalized_time(value, &["commit", "author", "date"])?,
        committed_at: normalized_time(value, &["commit", "committer", "date"])?,
        url: required_str(value, &["html_url"])?,
        parents,
    })
}

fn parse_item_meta(value: &Value, users: UserParser) -> Result<RawItemMeta, ForgeError> {
    let number = value
        .get("number")
        .and_then(Value::as_u64)
        .ok_or_else(|| ForgeError::malformed("item without numeric `number`"))?;
    let state = required_str(value, &["state"])?;

    Ok(RawItemMeta {
        number,
        title: required_str(value, &["title"])?,
        author: match value.get("user") {
            None | Some(Value::Null) => None,
            Some(user) => users(user)?,
        },
        labels: array(value, "labels")
            .iter()
            .map(|label| required_str(label, &["name"]))
            .collect::<Result<_, _>>()?,
        assignees: array(value, "assignees")
            .iter()
            .map(users)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect(),
        created_at: normalized_time(value, &["created_at"])?,
        updated_at: normalized_time(value, &["updated_at"])?,
        closed_at: optional_str(value, "closed_at")
            .map(|raw| Timestamp::normalize(&raw).map_err(ForgeError::malformed))
            .transpose()?,
        url: required_str(value, &["html_url"])?,
        is_open: state == "open",
    })
}

pub(super) fn required_str(value: &Value, path: &[&str]) -> Result<String, ForgeError> {
    path.iter()
        .try_fold(value, |current, key| current.get(key))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| ForgeError::malformed(format!("missing string field `{}`", path.join("."))))
}

fn optional_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn normalized_time(value: &Value, path: &[&str]) -> Result<String, ForgeError> {
    Timestamp::normalize(&required_str(value, path)?).map_err(ForgeError::malformed)
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
