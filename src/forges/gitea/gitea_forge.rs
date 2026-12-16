use std::ops::ControlFlow;
use std::sync::OnceLock;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use serde_json::{Value, json};

use crate::actions::{Action, ActionExecutor, ActionOutcome};
use crate::constants::{FORGE_STATE_OPEN, GITEA_COMMIT_LIGHT_QUERY, GITEA_USER_AGENT};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::{
    CreatedPullRequest, Forge, ForgeAccess, ForgeConfig, ForgeError, IssueComment,
    ManagedCommentClient, PullScope, RawCommit, RawIssue, RawPullCommits, RawPullRequest, RepoInfo,
    RepoPath, Transport,
};
use crate::format::Url;
use crate::git::GitRemote;
use crate::identity::{ExternalUserId, ProviderKey};

pub(crate) struct GiteaForge {
    transport: Transport,
    access: ForgeAccess,
    authenticated_account: OnceLock<Value>,
}

impl GiteaForge {
    pub(crate) fn new(config: &ForgeConfig) -> Result<Self, ForgeError> {
        let mut authorization = HeaderValue::from_str(&format!("token {}", config.token()))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(
            header::USER_AGENT,
            HeaderValue::from_static(GITEA_USER_AGENT),
        );
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        Ok(Self {
            transport: Transport::new(headers, config.api_url(), Self::is_rate_limited)?,
            access: ForgeAccess::new(config.web_url().clone(), config.token()),
            authenticated_account: OnceLock::new(),
        })
    }

    /// Gitea only throttles with 429 (when its optional rate limiter is enabled).
    fn is_rate_limited(status: StatusCode, _headers: &HeaderMap) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS
    }

    fn authenticated_account(&self) -> Result<&Value, ForgeError> {
        if let Some(account) = self.authenticated_account.get() {
            return Ok(account);
        }

        let account = self.transport.get("user")?;

        Self::positive_id(&account, "authenticated Gitea account")?;

        Ok(self.authenticated_account.get_or_init(|| account))
    }

    fn authenticated_login(&self) -> Result<String, ForgeError> {
        self.authenticated_account()?
            .get("login")
            .and_then(Value::as_str)
            .filter(|login| !login.is_empty())
            .map(str::to_string)
            .ok_or_else(|| ForgeError::malformed("authenticated Gitea user without `login`"))
    }

    /// Gitea account identifiers are positive; zero or negative values denote
    /// the deleted-user placeholder (-1) and system users such as Actions (-2).
    fn user(value: &Value) -> Result<Option<ExternalUserId>, ForgeError> {
        let id = value
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ForgeError::malformed("Gitea user without numeric `id`"))?;

        Ok(u64::try_from(id)
            .ok()
            .filter(|id| *id > 0)
            .map(ExternalUserId::new))
    }

    fn mark_pull_request_ready(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let current = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect Gitea PR #{number}: {error}"))?;

        if current.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed."));
        }

        if current.get("merged").and_then(Value::as_bool) == Some(true)
            || current.get("state").and_then(Value::as_str) != Some("open")
        {
            return Err(format!("Gitea PR #{number} is not open."));
        }

        if current.get("draft").and_then(Value::as_bool) != Some(true) {
            return Ok(ActionOutcome::Completed);
        }

        let title = current
            .get("title")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| format!("Gitea PR #{number} has no title."))?;

        let prefix = title
            .get(..4)
            .filter(|prefix| prefix.eq_ignore_ascii_case("WIP:"))
            .ok_or_else(|| {
                format!("Gitea PR #{number} is a draft but is not an automation WIP pull request.")
            })?;

        let ready_title = title[prefix.len()..].trim_start();

        if ready_title.is_empty() {
            return Err(format!(
                "Gitea PR #{number} has no title after its WIP prefix."
            ));
        }

        self.transport
            .patch(&path, &json!({ "title": ready_title }))
            .map_err(|error| format!("Failed to mark Gitea PR #{number} ready: {error}"))?;

        let refreshed = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to verify Gitea PR #{number}: {error}"))?;

        if refreshed.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!(
                "Gitea PR #{number} head changed while becoming ready."
            ));
        }

        if refreshed.get("draft").and_then(Value::as_bool) == Some(true) {
            return Err(format!(
                "Gitea did not confirm that PR #{number} became ready."
            ));
        }

        Ok(ActionOutcome::Completed)
    }

    fn merge_scheduled(pull: &Value) -> bool {
        pull.get("merge_scheduled").is_some_and(|value| {
            value.as_bool() == Some(true) || value.as_str().is_some_and(|text| !text.is_empty())
        })
    }

    fn merge_pull_request(
        &self,
        repo: &str,
        number: u64,
        expected_head: &str,
    ) -> Result<ActionOutcome, String> {
        let path = format!("repos/{repo}/pulls/{number}");

        let current = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to inspect Gitea PR #{number}: {error}"))?;

        if current.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed."));
        }

        if current.get("merged").and_then(Value::as_bool) == Some(true) {
            return Ok(ActionOutcome::PullRequestMerged);
        }

        if current.get("state").and_then(Value::as_str) != Some("open") {
            return Err(format!("Gitea PR #{number} is not open."));
        }

        if current.get("draft").and_then(Value::as_bool) == Some(true) {
            return Err(format!("Gitea PR #{number} is a draft."));
        }

        if current.get("mergeable").and_then(Value::as_bool) == Some(false) {
            return Err(format!("Gitea PR #{number} has merge conflicts."));
        }

        if Self::merge_scheduled(&current) {
            return Ok(ActionOutcome::PullRequestMergeScheduled);
        }

        self.transport
            .post(
                &format!("{path}/merge"),
                &json!({
                    "Do": "merge",
                    "head_commit_id": expected_head,
                    "merge_when_checks_succeed": true,
                    "delete_branch_after_merge": false,
                    "force_merge": false
                }),
            )
            .map_err(|error| format!("Failed to request merge of Gitea PR #{number}: {error}"))?;

        let refreshed = self
            .transport
            .get(&path)
            .map_err(|error| format!("Failed to verify Gitea PR #{number} merge: {error}"))?;

        if refreshed.pointer("/head/sha").and_then(Value::as_str) != Some(expected_head) {
            return Err(format!("Gitea PR #{number} head changed during merge."));
        }

        if refreshed.get("merged").and_then(Value::as_bool) == Some(true) {
            return Ok(ActionOutcome::PullRequestMerged);
        }

        if refreshed.get("state").and_then(Value::as_str) == Some("open")
            && Self::merge_scheduled(&refreshed)
        {
            return Ok(ActionOutcome::PullRequestMergeScheduled);
        }

        Err(format!(
            "Gitea accepted the request but did not confirm a merge or scheduled merge for PR #{number}."
        ))
    }

    fn authenticated_account_id(&self) -> Result<u64, ForgeError> {
        Self::positive_id(self.authenticated_account()?, "authenticated Gitea account")
    }

    fn positive_id(value: &Value, resource: &str) -> Result<u64, ForgeError> {
        value
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| {
                ForgeError::malformed(format!("{resource} without a positive numeric id"))
            })
    }

    fn add_label_by_name(&self, repo: &str, number: u64, label: &str) -> Result<(), ForgeError> {
        if label.trim().is_empty() {
            return Err(ForgeError::malformed("Empty Gitea label name"));
        }

        let path = format!("repos/{repo}/labels");

        let id = self.label_id(&path, label)?.ok_or_else(|| {
            ForgeError::malformed(format!(
                "Required label '{label}' does not exist in repository '{repo}'"
            ))
        })?;

        self.transport.post(
            &format!("repos/{repo}/issues/{number}/labels"),
            &json!({ "labels": [id] }),
        )
    }

    fn remove_label_by_name(
        &self,
        repo: &str,
        number: u64,
        label: &str,
    ) -> Result<ActionOutcome, ForgeError> {
        if label.trim().is_empty() {
            return Err(ForgeError::malformed("Empty Gitea label name"));
        }

        let path = format!("repos/{repo}/issues/{number}/labels");

        let Some(id) = self.label_id(&path, label)? else {
            return Ok(ActionOutcome::IssueLabelAlreadyAbsent);
        };

        match self.transport.delete(&format!("{path}/{id}")) {
            Ok(()) => Ok(ActionOutcome::Completed),
            Err(error) if error.is_not_found() => {
                if self.label_id(&path, label)?.is_none() {
                    return Ok(ActionOutcome::IssueLabelAlreadyAbsent);
                }

                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    fn label_id(&self, path: &str, label: &str) -> Result<Option<u64>, ForgeError> {
        let listing = format!("{path}?limit={DEFAULT_PER_PAGE}");
        let mut target = None;

        self.transport.pages(&listing, &mut |page| {
            for candidate in page {
                let name = candidate
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| ForgeError::malformed("Gitea label without a name"))?;

                if name != label {
                    continue;
                }

                target = Some(Self::positive_id(&candidate, "Gitea label")?);

                return Ok(ControlFlow::Break(()));
            }

            Ok(ControlFlow::Continue(()))
        })?;

        Ok(target)
    }
}

impl Forge for GiteaForge {
    fn completed_milestones(&self, repo: &str) -> Result<Vec<(u64, u64)>, ForgeError> {
        crate::forges::MilestoneClosure::candidates(&self.transport, repo, false)
    }

    fn provider(&self) -> ProviderKey {
        ProviderKey::gitea(self.access.instance().clone())
    }

    fn git_remote(&self, repo: &str) -> Result<GitRemote, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let username = self.authenticated_login()?;

        Ok(self.access.git_remote(&repo, &username))
    }

    fn repository(&self, repo: &str) -> Result<RepoInfo, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        RepoInfo::from_json(&self.transport.get(&format!("repos/{}", repo.as_str()))?)
    }

    fn changed_items(&self, repo: &str, since: Option<&str>) -> Result<Vec<RawIssue>, ForgeError> {
        // Without `type`, Gitea lists issues and pull requests (flagged by `pull_request`).
        // The endpoint offers no sort order, so every page must be read.
        let repo = RepoPath::parse(repo)?;
        let mut path = format!(
            "repos/{}/issues?state=all&limit={DEFAULT_PER_PAGE}",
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
            "repos/{}/pulls?state={}&limit={DEFAULT_PER_PAGE}",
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
            "repos/{}/pulls/{number}/commits?verification=false&files=false&limit={DEFAULT_PER_PAGE}",
            repo.as_str()
        );

        // The pull request itself was just read, so a 404 here means its Git ref
        // (`refs/pull/N/head`) no longer exists: the commits are unavailable.
        match self.transport.all(&path) {
            Ok(values) => Ok(RawPullCommits::Complete(
                values
                    .iter()
                    .map(|value| RawCommit::from_json(value, Self::user))
                    .collect::<Result<Vec<_>, _>>()?,
            )),
            Err(error) if error.is_not_found() => Ok(RawPullCommits::Unavailable),
            Err(error) => Err(error),
        }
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
                .pointer("/commit/id")
                .and_then(Value::as_str)
                .map(|sha| Some(sha.to_string()))
                .ok_or_else(|| ForgeError::malformed("branch without `commit.id`")),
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
            "repos/{}/commits?sha={}&{GITEA_COMMIT_LIGHT_QUERY}&limit={DEFAULT_PER_PAGE}",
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
            ForgeError::malformed("the login designates a Gitea placeholder or system account")
        })
    }
}

impl ActionExecutor for GiteaForge {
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
                    false,
                )
                .map_err(|error| format!("Failed to reconcile milestone #{number}: {error}"));
            }
            Action::TransitionHierarchyIssue {
                number,
                open,
                relationships,
                requirements,
            } => {
                return crate::forges::HierarchyMutation::execute(
                    &self.transport,
                    repo,
                    *number,
                    *open,
                    relationships,
                    requirements,
                )
                .map_err(|error| {
                    format!("Failed to update Gitea hierarchy issue #{number}: {error}")
                });
            }
            Action::LinkIssueParent { .. } => {
                return Err(
                    "Native parent linking is unsupported by this Gitea integration.".to_string(),
                );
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
                let title = if *allow_to_merge
                    || title
                        .get(..4)
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("WIP:"))
                {
                    title.to_string()
                } else {
                    format!("WIP: {title}")
                };

                let response = self
                    .transport
                    .post_json(
                        &format!("repos/{repo}/pulls"),
                        &json!({
                            "title": title,
                            "base": base,
                            "head": head,
                            "body": body,
                        }),
                    )
                    .map_err(|error| {
                        format!("Failed to create Gitea pull request or read its response: {error}")
                    })?;

                let created = CreatedPullRequest::from_json(&response)
                    .map_err(|error| format!("Invalid Gitea creation response: {error}"))?;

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
                self.add_label_by_name(repo, *number, label)
                    .map_err(|error| format!("Failed to label Gitea issue #{number}: {error}"))?;
            }
            Action::UpdatePullRequestBody { number, body } => {
                self.transport
                    .patch(
                        &format!("repos/{repo}/pulls/{number}"),
                        &json!({ "body": body }),
                    )
                    .map_err(|error| {
                        format!("Failed to update Gitea PR #{number} body: {error}")
                    })?;
            }
            Action::UpsertIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::synchronize(self, repo, *number, marker, body).map_err(|error| {
                    format!("Failed to synchronize Gitea comment on #{number}: {error}")
                })?;
            }
            Action::UpdateExistingIssueComment {
                number,
                marker,
                body,
            } => {
                IssueComment::update_existing(self, repo, *number, marker, body).map_err(
                    |error| {
                        format!("Failed to update existing Gitea comment on #{number}: {error}")
                    },
                )?;
            }
            Action::ReopenIssue { number } => {
                self.transport
                    .patch(
                        &format!("repos/{repo}/issues/{number}"),
                        &json!({ "state": FORGE_STATE_OPEN }),
                    )
                    .map_err(|error| format!("Failed to reopen Gitea issue #{number}: {error}"))?;
            }
            Action::RemoveIssueLabel { number, label } => {
                return self
                    .remove_label_by_name(repo, *number, label)
                    .map_err(|error| {
                        format!("Failed to remove a label from Gitea issue #{number}: {error}")
                    });
            }
        }

        Ok(ActionOutcome::Completed)
    }
}

impl ManagedCommentClient for GiteaForge {
    fn comment_transport(&self) -> &Transport {
        &self.transport
    }

    fn comment_listing(&self, repo: &str, number: u64) -> String {
        format!("repos/{repo}/issues/{number}/comments?limit={DEFAULT_PER_PAGE}")
    }

    fn owns_comment(&self, author: &Value) -> Result<bool, ForgeError> {
        let id = author
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ForgeError::malformed("Gitea comment author without a numeric id"))?;

        let Ok(id) = u64::try_from(id) else {
            return Ok(false);
        };

        if id == 0 {
            return Ok(false);
        }

        Ok(id == self.authenticated_account_id()?)
    }
}
