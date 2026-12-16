use std::ops::ControlFlow;
use std::sync::OnceLock;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::{Value, json};

use crate::actions::{Action, ActionExecutor, ActionOutcome};

use crate::constants::{
    GITHUB_ACCEPT, GITHUB_API_USER_AGENT, GITHUB_API_VERSION, GITHUB_API_VERSION_HEADER,
    GITHUB_AUTH_SCHEME, GITHUB_GHOST_ID, GITHUB_GHOST_LOGIN, GITHUB_GIT_BASIC_AUTH_USER,
    GITHUB_PR_COMMITS_LIMIT, GITHUB_STATE_OPEN, HTTP_RATE_LIMIT_REMAINING_HEADER,
    HTTP_RETRY_AFTER_HEADER,
};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::github::GithubCommentIdentity;
use crate::forges::{
    CreatedPullRequest, Forge, ForgeAccess, ForgeConfig, ForgeError, IssueComment,
    ManagedCommentClient, PullScope, RawCommit, RawIssue, RawPullCommits, RawPullRequest, RepoInfo,
    RepoPath, Transport,
};
use crate::format::Url;
use crate::git::GitRemote;
use crate::identity::{ExternalUserId, ProviderKey};

pub(crate) struct GithubForge {
    transport: Transport,
    access: ForgeAccess,
    comment_identity: OnceLock<GithubCommentIdentity>,
}

impl GithubForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let headers = Self::api_headers(config.token(), GITHUB_API_USER_AGENT)?;

        Ok(Self {
            transport: Transport::new(headers, config.api_url(), Self::is_rate_limited)?,
            access: ForgeAccess::new(config.web_url().clone(), config.token()),
            comment_identity: OnceLock::new(),
        })
    }

    /// Headers every GitHub REST call carries; only the user agent differs per caller.
    pub(crate) fn api_headers(
        token: &str,
        user_agent: &'static str,
    ) -> Result<HeaderMap, header::InvalidHeaderValue> {
        let mut authorization = HeaderValue::from_str(&format!("{GITHUB_AUTH_SCHEME} {token}"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(header::USER_AGENT, HeaderValue::from_static(user_agent));
        headers.insert(header::ACCEPT, HeaderValue::from_static(GITHUB_ACCEPT));
        headers.insert(
            GITHUB_API_VERSION_HEADER,
            HeaderValue::from_static(GITHUB_API_VERSION),
        );
        Ok(headers)
    }

    /// GitHub signals rate limits with 429, or with 403 plus either an exhausted
    /// quota (primary limit) or a `Retry-After` header (secondary limit).
    pub(crate) fn is_rate_limited(status: StatusCode, headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
            || (status == StatusCode::FORBIDDEN
                && (Transport::header_u64(headers, HTTP_RATE_LIMIT_REMAINING_HEADER) == Some(0)
                    || headers.contains_key(HTTP_RETRY_AFTER_HEADER)))
    }

    fn user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
        let id = value
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed("GitHub user without numeric `id`"))?;

        if id == GITHUB_GHOST_ID
            && value.get("login").and_then(Value::as_str) == Some(GITHUB_GHOST_LOGIN)
        {
            return Ok(None);
        }

        Ok(Some(ExternalUserId::new(id)))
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

impl Forge for GithubForge {
    fn completed_milestones(&self, repo: &str) -> Result<Vec<(u64, u64)>, ForgeError> {
        crate::forges::MilestoneClosure::candidates(&self.transport, repo, true)
    }

    fn provider(&self) -> ProviderKey {
        ProviderKey::github(self.access.instance().clone())
    }

    fn git_remote(&self, repo: &str) -> Result<GitRemote, ForgeError> {
        let repo = RepoPath::parse(repo)?;

        Ok(self.access.git_remote(&repo, GITHUB_GIT_BASIC_AUTH_USER))
    }

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        RepoInfo::from_json(&self.transport.get(&format!("repos/{}", repo.as_str()))?)
    }

    fn native_hierarchy(
        &self,
        repo: &str,
    ) -> Result<Option<crate::forges::NativeHierarchy>, ForgeError> {
        crate::forges::github::GithubHierarchy::collect(&self.transport, repo).map(Some)
    }

    fn issue_availability(
        &self,
        repo: &str,
        number: u64,
    ) -> Result<crate::forges::IssueAvailability, ForgeError> {
        use crate::forges::IssueAvailability;

        if number == 0 {
            return Err(ForgeError::malformed("Invalid issue number"));
        }

        let repo = RepoPath::parse(repo)?;
        let path = format!("repos/{}/issues/{number}", repo.as_str());

        let issue = match self.transport.get(&path) {
            Ok(issue) => issue,
            Err(error) if error.is_gone() => {
                return Ok(IssueAvailability::Deleted);
            }
            Err(error) if error.is_not_found() => {
                return Ok(IssueAvailability::Unavailable);
            }
            Err(error) => return Err(error),
        };

        if issue.get("number").and_then(Value::as_u64) != Some(number) {
            return Err(ForgeError::malformed(
                "Unexpected issue number during availability verification",
            ));
        }

        if issue
            .get("pull_request")
            .is_some_and(|value| !value.is_null())
        {
            return Ok(IssueAvailability::Unavailable);
        }

        Ok(IssueAvailability::Present)
    }

    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError> {
        // The issues endpoint also lists pull requests (flagged by `pull_request`).
        // Ascending `updated` order makes concurrent edits land on later pages.
        let repo = RepoPath::parse(repo)?;
        let mut path = format!(
            "repos/{}/issues?state=all&sort=updated&direction=asc&per_page={DEFAULT_PER_PAGE}",
            repo.as_str()
        );
        if let Some(since) = since {
            path.push_str(&format!("&since={since}"));
        }

        self.transport
            .all(&path)?
            .iter()
            .map(|value| RawIssue::from_json(value, Self::user))
            .collect()
    }

    fn pull_requests(
        &self,
        repo: &str,
        scope: PullScope,
    ) -> Result<Vec<RawPullRequest>, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/pulls?state={}&sort=updated&direction=desc&per_page={DEFAULT_PER_PAGE}",
            repo.as_str(),
            scope.state()
        );

        self.transport
            .all(&path)?
            .iter()
            .map(|value| RawPullRequest::from_json(value, Self::user))
            .collect()
    }

    fn pull_request(&self, repo: &str, number: u64) -> Result<RawPullRequest, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let value = self
            .transport
            .get(&format!("repos/{}/pulls/{number}", repo.as_str()))?;
        RawPullRequest::from_json(&value, Self::user)
    }

    fn pull_request_commits(&self, repo: &str, number: u64) -> Result<RawPullCommits, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/pulls/{number}/commits?per_page={DEFAULT_PER_PAGE}",
            repo.as_str()
        );
        let commits = self
            .transport
            .all(&path)?
            .iter()
            .map(|value| RawCommit::from_json(value, Self::user))
            .collect::<Result<Vec<_>, _>>()?;

        // GitHub never returns more than 250 commits for a pull request, and does not
        // say when it cut the list: a full-size answer cannot be trusted to be complete.
        Ok(RawPullCommits::from_capped_listing(
            commits,
            GITHUB_PR_COMMITS_LIMIT,
        ))
    }

    fn branch_tip(&self, repo: &str, branch: &str) -> Result<Option<String>, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/branches/{}",
            repo.as_str(),
            Url::encode_component(branch)
        );

        match self.transport.get(&path) {
            Ok(value) => value
                .pointer("/commit/sha")
                .and_then(Value::as_str)
                .map(|sha| Some(sha.to_string()))
                .ok_or_else(|| ForgeError::malformed("branch without `commit.sha`")),
            // The default branch of an empty repository does not exist yet.
            Err(error) if error.is_not_found() => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn walk_commits(
        &self,
        repo: &str,
        tip: &str,
        visit: &mut dyn FnMut(Vec<RawCommit>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let path = format!(
            "repos/{}/commits?sha={}&per_page={DEFAULT_PER_PAGE}",
            repo.as_str(),
            Url::encode_component(tip)
        );

        self.transport.pages(&path, &mut |page| {
            let commits = page
                .iter()
                .map(|value| RawCommit::from_json(value, Self::user))
                .collect::<Result<Vec<_>, _>>()?;
            visit(commits)
        })
    }

    fn resolve_login(&self, login: &str) -> Result<ExternalUserId, ForgeError> {
        let value = self
            .transport
            .get(&format!("users/{}", Url::encode_component(login)))?;
        Self::user(&value)?.ok_or_else(|| {
            ForgeError::malformed("the login designates GitHub's placeholder for deleted accounts")
        })
    }
}

impl ActionExecutor for GithubForge {
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        let repo = repo.as_str();

        match action {
            Action::CloseMilestone { number, id } => {
                return crate::forges::MilestoneClosure::execute(
                    crate::forges::ManagedCommentClient::comment_transport(self),
                    repo,
                    *number,
                    *id,
                    true,
                )
                .map_err(|error| format!("Failed to reconcile milestone #{number}: {error}"));
            }
            Action::TransitionHierarchyIssue {
                number,
                open,
                relationships,
                requirements,
            } => {
                return self.transition_hierarchy_issue(
                    repo,
                    *number,
                    *open,
                    relationships,
                    requirements,
                );
            }
            Action::LinkIssueParent {
                child,
                parent,
                child_id,
                parent_id,
            } => {
                return self.link_issue_parent(repo, *child, *parent, child_id, parent_id);
            }
            Action::MergePullRequest {
                number,
                expected_head,
            } => {
                return self.merge_pull_request(repo, *number, expected_head);
            }
            Action::CreatePullRequest {
                title,
                base,
                head,
                body,
                allow_to_merge,
            } => {
                let created =
                    self.create_pull_request(repo, title, base, head, body, *allow_to_merge)?;

                return Ok(ActionOutcome::PullRequestCreated {
                    number: created.number(),
                });
            }
            Action::MarkPullRequestReady {
                number,
                expected_head,
            } => {
                return self.mark_pull_request_ready(repo, *number, expected_head);
            }
            Action::AddIssueLabel { number, label } => {
                return self.add_issue_label(repo, *number, label);
            }
            Action::UpdatePullRequestBody { number, body } => {
                self.update_pull_request_body(repo, *number, body)?;
            }
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::synchronize(self, repo, *number, marker, body).map_err(|error| {
                    format!("Failed to synchronize GitHub comment on #{number}: {error}")
                })?;
            }
            Action::UpdateExistingIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::update_existing(self, repo, *number, marker, body).map_err(
                    |error| {
                        format!("Failed to update existing GitHub comment on #{number}: {error}")
                    },
                )?;
            }
            Action::ReopenIssue { number } => {
                return self.reopen_issue(repo, *number);
            }
            Action::RemoveIssueLabel { number, label } => {
                return self.remove_issue_label(repo, *number, label);
            }
        }

        Ok(ActionOutcome::Completed)
    }
}

impl ManagedCommentClient for GithubForge {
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
