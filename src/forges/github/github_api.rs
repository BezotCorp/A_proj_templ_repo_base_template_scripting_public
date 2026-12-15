use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::actions::ActionOutcome;
use crate::constants::{GITHUB_API_USER_AGENT, GITHUB_STATE_OPEN};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::CreatedPullRequest;
use crate::forges::github::GithubCommentIdentity;
use crate::forges::{
    ForgeConfig, ForgeError, ForgeKind, GithubForge, IssueComment, ManagedCommentClient, Transport,
};

pub(crate) struct GithubApi {
    transport: Transport,
    comment_identity: OnceLock<GithubCommentIdentity>,
}

impl GithubApi {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, String> {
        if config.kind() != ForgeKind::Github {
            return Err(format!(
                "GitHub API operations require a GitHub forge, not {}.",
                config.kind().label()
            ));
        }

        let headers = GithubForge::api_headers(config.token(), GITHUB_API_USER_AGENT)
            .map_err(|error| format!("Invalid GitHub token header: {error}"))?;

        let transport = Transport::new(headers, config.api_url(), GithubForge::is_rate_limited)
            .map_err(|error| format!("Failed to initialize GitHub API transport: {error}"))?;

        Ok(Self {
            transport,
            comment_identity: OnceLock::new(),
        })
    }

    pub(crate) fn transition_hierarchy_issue(
        &self,
        repo: &str,
        number: u64,
        open: bool,
        relationships: &crate::records::IssueRelationships,
        requirements: &std::collections::BTreeMap<u64, bool>,
    ) -> Result<ActionOutcome, String> {
        crate::forges::HierarchyMutation::execute(
            &self.transport,
            repo,
            number,
            open,
            relationships,
            requirements,
        )
        .map_err(|error| format!("Failed to update GitHub hierarchy issue #{number}: {error}"))
    }

    pub(crate) fn link_issue_parent(
        &self,
        repo: &str,
        child: u64,
        parent: u64,
        child_id: &str,
        parent_id: &str,
    ) -> Result<ActionOutcome, String> {
        crate::forges::github::GithubParentLink::execute(
            &self.transport,
            repo,
            child,
            parent,
            child_id,
            parent_id,
        )
        .map_err(|error| {
            format!("Failed to link GitHub issue #{child} to parent #{parent}: {error}")
        })
    }

    pub(crate) fn merge_pull_request(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let pull = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect GitHub PR #{number}: {error}"))?;

        let head = pull
            .pointer("/head/sha")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("GitHub PR #{number} has no head SHA."))?;

        if head != expected_head {
            return Err(format!("GitHub PR #{number} head changed."));
        }

        if pull.get("merged").and_then(Value::as_bool) == Some(true) {
            return Ok(ActionOutcome::PullRequestMerged);
        }

        if pull.get("state").and_then(Value::as_str) != Some("open") {
            return Err(format!("GitHub PR #{number} is not open."));
        }

        if pull.get("draft").and_then(Value::as_bool) == Some(true) {
            return Err(format!("GitHub PR #{number} is a draft."));
        }

        if pull.get("mergeable").and_then(Value::as_bool) == Some(false) {
            return Err(format!("GitHub PR #{number} has merge conflicts."));
        }

        if pull.get("auto_merge").is_some_and(|value| !value.is_null()) {
            return Ok(ActionOutcome::PullRequestMergeScheduled);
        }

        let status = pull
            .get("mergeable_state")
            .and_then(Value::as_str)
            .unwrap_or("unknown");

        if status == "clean" && pull.get("mergeable").and_then(Value::as_bool) == Some(true) {
            let response = self
                .transport
                .put_json(
                    &format!("{path}/merge"),
                    &json!({
                        "sha": expected_head,
                        "merge_method": "merge",
                    }),
                )
                .map_err(|error| format!("Failed to merge GitHub PR #{number}: {error}"))?;

            if response.get("merged").and_then(Value::as_bool) != Some(true) {
                return Err(format!("GitHub did not confirm the merge of PR #{number}."));
            }

            return Ok(ActionOutcome::PullRequestMerged);
        }

        let node_id = pull
            .get("node_id")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("GitHub PR #{number} has no node identifier."))?;

        let response = self
            .transport
            .post_graphql(&json!({
                "query": "mutation EnableAutoMerge($input: EnablePullRequestAutoMergeInput!) { enablePullRequestAutoMerge(input: $input) { pullRequest { id autoMergeRequest { mergeMethod } } } }",
                "variables": {
                    "input": {
                        "pullRequestId": node_id,
                        "expectedHeadOid": expected_head,
                        "mergeMethod": "MERGE"
                    }
                }
            }))
            .map_err(|error| {
                format!("Failed to enable auto-merge for GitHub PR #{number}: {error}")
            })?;

        let returned_id = response
            .pointer("/data/enablePullRequestAutoMerge/pullRequest/id")
            .and_then(Value::as_str);

        let method = response
            .pointer("/data/enablePullRequestAutoMerge/pullRequest/autoMergeRequest/mergeMethod")
            .and_then(Value::as_str);

        if returned_id != Some(node_id) || method != Some("MERGE") {
            return Err(format!(
                "GitHub did not confirm auto-merge for PR #{number}."
            ));
        }

        Ok(ActionOutcome::PullRequestMergeScheduled)
    }

    pub(crate) fn mark_pull_request_ready(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let pull = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect GitHub PR #{number}: {error}"))?;

        if pull.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("GitHub PR #{number} head changed."));
        }

        if pull.get("merged").and_then(Value::as_bool) == Some(true)
            || pull.get("state").and_then(Value::as_str) != Some("open")
        {
            return Err(format!("GitHub PR #{number} is not open."));
        }

        if pull.get("draft").and_then(Value::as_bool) != Some(true) {
            return Ok(ActionOutcome::Completed);
        }

        let node_id = pull
            .get("node_id")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("GitHub PR #{number} has no node identifier."))?;

        let response = self
            .transport
            .post_graphql(&json!({
                "query": "mutation MarkReady($input: MarkPullRequestReadyForReviewInput!) { markPullRequestReadyForReview(input: $input) { pullRequest { id isDraft } } }",
                "variables": {
                    "input": {
                        "pullRequestId": node_id
                    }
                }
            }))
            .map_err(|error| {
                format!("Failed to mark GitHub PR #{number} ready for review: {error}")
            })?;

        let returned_id = response
            .pointer("/data/markPullRequestReadyForReview/pullRequest/id")
            .and_then(Value::as_str);

        let draft = response
            .pointer("/data/markPullRequestReadyForReview/pullRequest/isDraft")
            .and_then(Value::as_bool);

        if returned_id != Some(node_id) || draft != Some(false) {
            return Err(format!(
                "GitHub did not confirm that PR #{number} became ready for review."
            ));
        }

        Ok(ActionOutcome::Completed)
    }

    pub(crate) fn create_pull_request(
        &self,
        repo: &str,
        title: &str,
        base: &str,
        head: &str,
        body: &str,
        allow_to_merge: bool,
    ) -> Result<CreatedPullRequest, String> {
        let response = self
            .transport
            .post_json(
                &format!("repos/{repo}/pulls"),
                &json!({
                    "title": title,
                    "base": base,
                    "head": head,
                    "body": body,
                    "draft": !allow_to_merge,
                }),
            )
            .map_err(|error| {
                format!("Failed to create GitHub pull request or read its response: {error}")
            })?;

        CreatedPullRequest::from_json(&response)
            .map_err(|error| format!("Invalid GitHub creation response: {error}"))
    }

    pub(crate) fn add_issue_label(
        &self,
        repo: &str,
        number: u64,
        label: &str,
    ) -> Result<ActionOutcome, String> {
        let result = self.transport.post(
            &format!("repos/{repo}/issues/{number}/labels"),
            &json!({ "labels": [label] }),
        );

        self.issue_mutation_outcome(repo, number, result, None)
            .map_err(|error| format!("Failed to label GitHub issue #{number}: {error}"))
    }

    pub(crate) fn update_pull_request_body(
        &self,
        repo: &str,
        pull_request_number: u64,
        body: &str,
    ) -> Result<(), String> {
        self.transport
            .patch(
                &format!("repos/{repo}/pulls/{pull_request_number}"),
                &json!({ "body": body }),
            )
            .map_err(|error| format!("Failed to update PR #{pull_request_number} body: {error}"))
    }

    pub(crate) fn upsert_issue_comment_by_marker(
        &self,
        repo: &str,
        issue_number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), String> {
        IssueComment::synchronize(self, repo, issue_number, marker, body).map_err(|error| {
            format!("Failed to synchronize GitHub comment on #{issue_number}: {error}")
        })
    }

    pub(crate) fn reopen_issue(
        &self,
        repo: &str,
        issue_number: u64,
    ) -> Result<ActionOutcome, String> {
        let result = self.transport.patch(
            &format!("repos/{repo}/issues/{issue_number}"),
            &json!({ "state": GITHUB_STATE_OPEN }),
        );

        self.issue_mutation_outcome(repo, issue_number, result, None)
            .map_err(|error| format!("Failed to reopen issue #{issue_number}: {error}"))
    }

    pub(crate) fn remove_issue_label(
        &self,
        repo: &str,
        issue_number: u64,
        label: &str,
    ) -> Result<ActionOutcome, String> {
        let encoded = crate::format::Url::encode_component(label);

        let result = self.transport.delete(&format!(
            "repos/{repo}/issues/{issue_number}/labels/{encoded}"
        ));

        self.issue_mutation_outcome(repo, issue_number, result, Some(label))
            .map_err(|error| format!("Failed to remove label from issue #{issue_number}: {error}"))
    }

    fn issue_mutation_outcome(
        &self,
        repo: &str,
        number: u64,
        result: Result<(), ForgeError>,
        removed_label: Option<&str>,
    ) -> Result<ActionOutcome, String> {
        let failure = match result {
            Ok(()) => return Ok(ActionOutcome::Completed),
            Err(error) if error.is_not_found() || error.is_gone() => error,
            Err(error) => return Err(error.to_string()),
        };

        let issue = match self.transport.get(&format!("repos/{repo}/issues/{number}")) {
            Ok(issue) => issue,
            Err(error) if error.is_gone() => {
                return Ok(ActionOutcome::IssueDeleted { number });
            }
            Err(error) => {
                return Err(format!(
                    "{failure}. Unable to verify issue #{number}: {error}"
                ));
            }
        };

        if issue.get("number").and_then(Value::as_u64) != Some(number)
            || issue.get("pull_request").is_some()
        {
            return Err(format!(
                "{failure}. Invalid issue identity while verifying #{number}."
            ));
        }

        if failure.is_not_found()
            && let Some(label) = removed_label
        {
            let labels = issue
                .get("labels")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!("{failure}. Missing labels while verifying issue #{number}.")
                })?;

            for entry in labels {
                let name = entry
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| {
                        format!("{failure}. Invalid label while verifying issue #{number}.")
                    })?;

                if name.eq_ignore_ascii_case(label) {
                    return Err(format!(
                        "{failure}. Label '{label}' is still present on issue #{number}."
                    ));
                }
            }

            return Ok(ActionOutcome::IssueLabelAlreadyAbsent);
        }

        Err(format!("{failure}. Issue #{number} remains accessible."))
    }
}

impl ManagedCommentClient for GithubApi {
    fn comment_transport(&self) -> &Transport {
        &self.transport
    }

    fn comment_listing(&self, repo: &str, number: u64) -> String {
        format!("repos/{repo}/issues/{number}/comments?per_page={DEFAULT_PER_PAGE}")
    }

    fn owns_comment(&self, author: &Value) -> Result<bool, ForgeError> {
        let id = author
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| ForgeError::malformed("GitHub comment author without a positive id"))?;

        let identity = match self.comment_identity.get() {
            Some(identity) => identity,
            None => {
                let identity = GithubCommentIdentity::resolve(&self.transport)?;

                self.comment_identity.get_or_init(|| identity)
            }
        };

        Ok(identity.matches(id, author.get("type").and_then(Value::as_str)))
    }
}
