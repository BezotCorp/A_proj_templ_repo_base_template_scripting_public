//! Builders of records for unit tests. Records are built from their serialized form,
//! the same way they are read back from the data branch.

use serde_json::{Value, json};

use crate::forges::{ForgeError, RawCommit, RawItemMeta, RawPullRequest};
use crate::identity::ExternalUserId;
use crate::records::{CommitRecord, IssueRecord, PullRequestRecord};

fn metadata(
    number: u64,
    author: Option<u64>,
    assignees: &[u64],
    labels: &[&str],
    is_open: bool,
) -> Value {
    json!({
        "number": number,
        "title": format!("Item {number}"),
        "author": author,
        "labels": labels,
        "assignees": assignees,
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "url": format!("https://forge.example.org/o/r/{number}"),
        "is_open": is_open,
        "closed_at": null,
    })
}

pub(crate) fn issue(number: u64) -> IssueRecord {
    issue_assigned_to(number, &[])
}

pub(crate) fn issue_assigned_to(number: u64, assignees: &[u64]) -> IssueRecord {
    issue_with(number, assignees, &[], true)
}

pub(crate) fn issue_with(
    number: u64,
    assignees: &[u64],
    labels: &[&str],
    is_open: bool,
) -> IssueRecord {
    serde_json::from_value(
        json!({ "metadata": metadata(number, Some(1), assignees, labels, is_open) }),
    )
    .expect("valid issue record")
}

pub(crate) fn pull_request(number: u64) -> PullRequestRecord {
    pull_request_by(number, Some(1), &[], "")
}

/// A pull request targeting `dev`, written by `author`, that is "part of" `part_of_refs`
/// (spelled `#<number>`).
pub(crate) fn pull_request_by(
    number: u64,
    author: Option<u64>,
    part_of_refs: &[&str],
    body: &str,
) -> PullRequestRecord {
    serde_json::from_value(json!({
        "body": body,
        "metadata": metadata(number, author, &[], &[], true),
        "base_branch": "dev",
        "base_sha": "",
        "head_branch": "feature",
        "head_sha": "",
        "merged": false,
        "merged_at": null,
        "commits": [],
        "commits_complete": true,
        "targets_dev": true,
        "part_of_refs": part_of_refs,
        "directive_conflicts": {},
    }))
    .expect("valid pull request record")
}

/// A commit without parent, authored and committed at `committed_at`.
pub(crate) fn commit(sha: &str, committed_at: &str, message: &str) -> CommitRecord {
    serde_json::from_value(json!({
        "sha": sha,
        "short_sha": sha.chars().take(7).collect::<String>(),
        "message": message,
        "author": null,
        "authored_at": committed_at,
        "committed_at": committed_at,
        "url": format!("https://forge.example.org/o/r/commit/{sha}"),
        "parents": [],
    }))
    .expect("valid commit record")
}

/// Reads an account from `{ "id": <number> }`; anything without a numeric id is no account.
fn parse_user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
    Ok(value
        .get("id")
        .and_then(Value::as_u64)
        .map(ExternalUserId::new))
}

fn raw_item_json(
    number: u64,
    title: &str,
    author: Option<u64>,
    assignees: &[u64],
    open: bool,
) -> Value {
    json!({
        "number": number,
        "title": title,
        "user": author.map(|id| json!({ "id": id })),
        "labels": [],
        "assignees": assignees.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>(),
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "closed_at": null,
        "html_url": format!("https://forge.example.org/o/r/{number}"),
        "state": if open { "open" } else { "closed" },
    })
}

/// An issue as the forge reports it.
pub(crate) fn raw_issue(
    number: u64,
    author: Option<u64>,
    assignees: &[u64],
    open: bool,
) -> RawItemMeta {
    RawItemMeta::from_json(
        &raw_item_json(number, &format!("Item {number}"), author, assignees, open),
        parse_user,
    )
    .expect("valid raw issue")
}

/// An open pull request from `feature` into `dev`, as the forge reports it.
pub(crate) fn raw_pull_request(
    number: u64,
    title: &str,
    author: u64,
    head_sha: &str,
) -> RawPullRequest {
    let mut value = raw_item_json(number, title, Some(author), &[], true);
    value["body"] = json!("");
    value["base"] = json!({ "ref": "dev", "sha": "base0" });
    value["head"] = json!({ "ref": "feature", "sha": head_sha });
    value["merged_at"] = Value::Null;

    RawPullRequest::from_json(&value, parse_user).expect("valid raw pull request")
}

/// A commit as the forge reports it, with the given parents and author account.
pub(crate) fn raw_commit(sha: &str, parents: &[&str], author: Option<u64>) -> RawCommit {
    RawCommit::from_json(
        &json!({
            "sha": sha,
            "commit": {
                "message": format!("commit {sha}"),
                "author": { "date": "2026-01-01T00:00:00Z" },
                "committer": { "date": "2026-01-01T00:00:00Z" },
            },
            "author": author.map(|id| json!({ "id": id })),
            "html_url": format!("https://forge.example.org/o/r/commit/{sha}"),
            "parents": parents.iter().map(|parent| json!({ "sha": parent })).collect::<Vec<_>>(),
        }),
        parse_user,
    )
    .expect("valid raw commit")
}
