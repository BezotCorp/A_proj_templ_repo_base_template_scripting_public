use std::process::{Command, Output};

use serde_json::Value;

use crate::defaults::{self, GITHUB_COMMAND};

use crate::commands::{
    IssueDetails, PullRequestCommit, PullRequestDetails, ReferenceInput, ReferenceKind,
    ReferenceNumber, milestone_summary::MilestoneSummary,
};

pub(crate) struct GitHubCli;

impl GitHubCli {
    fn execute_api(&self, args: &[&str]) -> Result<Output, String> {
        let mut gh_args = vec!["api"];
        gh_args.extend_from_slice(args);
        self.execute_gh(&gh_args)
    }

    fn execute_command(&self, args: &[&str]) -> Result<Output, String> {
        self.execute_gh(args)
    }

    pub(crate) fn read_api(&self, args: &[&str]) -> Result<String, String> {
        let output = self.execute_api(args)?;
        self.require_success(&self.with_api_prefix(args), output)
    }

    pub(crate) fn read_command(&self, args: &[&str]) -> Result<String, String> {
        let output = self.execute_command(args)?;
        self.require_success(args, output)
    }

    pub(crate) fn api_succeeded(&self, args: &[&str]) -> Result<bool, String> {
        let output = self.execute_api(args)?;
        Ok(output.status.success())
    }

    pub(crate) fn read_optional_reference_command(
        &self,
        args: &[&str],
        kind: Option<ReferenceKind>,
    ) -> Result<Option<ReferenceNumber>, String> {
        let output = self.read_command(args)?;
        let trimmed = output.trim();

        if trimmed.is_empty() || trimmed == "null" {
            return Ok(None);
        }

        Ok(ReferenceInput::from_text(trimmed)
            .with_kind_opt(kind)
            .normalize())
    }

    pub(crate) fn qualify_reference(
        &self,
        repo: &str,
        reference: ReferenceNumber,
    ) -> Result<Option<ReferenceNumber>, String> {
        let number = reference.as_string();
        let is_pull_request = self.api_succeeded(&[&format!("repos/{repo}/pulls/{number}")])?;

        if is_pull_request {
            return Ok(Some(reference.with_kind(ReferenceKind::PullRequest)));
        }

        let is_issue = self.api_succeeded(&[&format!("repos/{repo}/issues/{number}")])?;

        if is_issue {
            Ok(Some(reference.with_kind(ReferenceKind::Issue)))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn read_branch_sha(&self, repo: &str, branch: &str) -> Result<String, String> {
        self.read_api(&[
            &format!("repos/{repo}/git/ref/heads/{branch}"),
            "--jq",
            ".object.sha",
        ])
    }

    pub(crate) fn branch_exists(&self, repo: &str, branch: &str) -> Result<bool, String> {
        self.api_succeeded(&[&format!("repos/{repo}/git/ref/heads/{branch}")])
    }

    pub(crate) fn update_branch_ref(
        &self,
        repo: &str,
        branch: &str,
        sha: &str,
    ) -> Result<(), String> {
        self.read_api(&[
            defaults::FLAG_GH_METHOD,
            "PATCH",
            &format!("repos/{repo}/git/refs/heads/{branch}"),
            "-f",
            &format!("sha={sha}"),
            "-F",
            "force=true",
        ])?;
        Ok(())
    }

    pub(crate) fn create_branch_ref(
        &self,
        repo: &str,
        branch: &str,
        sha: &str,
    ) -> Result<(), String> {
        self.read_api(&[
            defaults::FLAG_GH_METHOD,
            "POST",
            &format!("repos/{repo}/git/refs"),
            "-f",
            &format!("ref=refs/heads/{branch}"),
            "-f",
            &format!("sha={sha}"),
        ])?;
        Ok(())
    }

    pub(crate) fn find_open_pull_request(
        &self,
        repo: &str,
        head: &str,
        base: &str,
    ) -> Result<Option<ReferenceNumber>, String> {
        self.read_optional_reference_command(
            &[
                defaults::GH_SUBCOMMAND_PR,
                "list",
                defaults::FLAG_GH_REPO,
                repo,
                defaults::FLAG_GH_STATE,
                "open",
                defaults::FLAG_GH_HEAD,
                head,
                defaults::FLAG_GH_BASE,
                base,
                "--json",
                "number",
                "--jq",
                ".[0].number",
            ],
            Some(ReferenceKind::PullRequest),
        )
    }

    pub(crate) fn create_pull_request(
        &self,
        repo: &str,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<String, String> {
        self.read_command(&[
            defaults::GH_SUBCOMMAND_PR,
            "create",
            defaults::FLAG_GH_REPO,
            repo,
            defaults::FLAG_GH_BASE,
            base,
            defaults::FLAG_GH_HEAD,
            head,
            defaults::FLAG_GH_TITLE,
            title,
            defaults::FLAG_GH_BODY,
            body,
        ])
    }

    pub(crate) fn read_pull_request_number(
        &self,
        repo: &str,
        selector: &str,
    ) -> Result<Option<ReferenceNumber>, String> {
        self.read_optional_reference_command(
            &[
                defaults::GH_SUBCOMMAND_PR,
                "view",
                defaults::FLAG_GH_REPO,
                repo,
                selector,
                "--json",
                "number",
                "--jq",
                ".number",
            ],
            Some(ReferenceKind::PullRequest),
        )
    }

    pub(crate) fn read_pull_request_details(
        &self,
        repo: &str,
        pr_number: &str,
    ) -> Result<PullRequestDetails, String> {
        let output = self.read_command(&[
            defaults::GH_SUBCOMMAND_PR,
            "view",
            defaults::FLAG_GH_REPO,
            repo,
            pr_number,
            "--json",
            "title,body,state,baseRefName,headRefName,author,mergeable,mergeStateStatus",
        ])?;
        let payload = self.parse_json(output.as_bytes(), "pull request details")?;

        Ok(PullRequestDetails {
            title: self.json_string(&payload, "title"),
            body: self.json_string(&payload, "body"),
            state: self.json_string(&payload, "state"),
            base_ref_name: self.json_string(&payload, "baseRefName"),
            head_ref_name: self.json_string(&payload, "headRefName"),
            author_login: payload
                .get("author")
                .and_then(|author| author.get("login"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            mergeable: self.json_string(&payload, "mergeable"),
            merge_state_status: self.json_string(&payload, "mergeStateStatus"),
        })
    }

    pub(crate) fn update_pull_request_body(
        &self,
        repo: &str,
        pr_number: &str,
        body: &str,
    ) -> Result<(), String> {
        let edit_args = [
            defaults::GH_SUBCOMMAND_PR,
            "edit",
            pr_number,
            defaults::FLAG_GH_REPO,
            repo,
            defaults::FLAG_GH_BODY,
            body,
        ];
        let output = self.execute_command(&edit_args)?;

        if output.status.success() {
            return Ok(());
        }

        let patch_args = [
            defaults::FLAG_GH_METHOD,
            "PATCH",
            &format!("repos/{repo}/pulls/{pr_number}"),
            "-f",
            &format!("body={body}"),
        ];
        let fallback = self.execute_api(&patch_args)?;

        if fallback.status.success() {
            return Ok(());
        }

        let primary_error = self.command_failure_message(&edit_args, &output);
        let fallback_error =
            self.command_failure_message(&self.with_api_prefix(&patch_args), &fallback);

        Err(format!(
            "{primary_error}\nFallback PR body update failed: {fallback_error}"
        ))
    }

    fn gh_pr_command_args<'a>(action: &'a str, repo: &'a str, pr_number: &'a str) -> Vec<&'a str> {
        vec![
            defaults::GH_SUBCOMMAND_PR,
            action,
            defaults::FLAG_GH_REPO,
            repo,
            pr_number,
        ]
    }

    pub(crate) fn add_pull_request_labels(
        &self,
        repo: &str,
        pr_number: &str,
        labels: &[&str],
    ) -> Result<(), String> {
        let mut args = Self::gh_pr_command_args(defaults::GH_PR_ACTION_EDIT, repo, pr_number);
        args.reserve(labels.len() * 2);

        for label in labels {
            args.push(defaults::FLAG_GH_LABELS);
            args.push(label);
        }

        let output = self.execute_command(&args)?;

        if output.status.success() {
            return Ok(());
        }

        for label in labels {
            let patch_args = [
                defaults::FLAG_GH_METHOD,
                "POST",
                &format!("repos/{repo}/issues/{pr_number}/labels"),
                "-f",
                &format!("labels[]={label}"),
            ];
            let fallback = self.execute_api(&patch_args)?;

            if !fallback.status.success() {
                let primary_error = self.command_failure_message(&args, &output);
                let fallback_error =
                    self.command_failure_message(&self.with_api_prefix(&patch_args), &fallback);

                return Err(format!(
                    "{primary_error}\nFallback PR label update failed: {fallback_error}"
                ));
            }
        }

        Ok(())
    }

    pub(crate) fn merge_pull_request(
        &self,
        repo: &str,
        pr_number: &str,
        auto: bool,
    ) -> Result<(), String> {
        let mut args = Self::gh_pr_command_args(defaults::GH_PR_ACTION_MERGE, repo, pr_number);

        if auto {
            args.push("--auto");
        }

        args.extend_from_slice(&[defaults::FLAG_GH_MERGE, defaults::FLAG_GH_DELETE_BRANCH]);
        self.read_command(&args)?;
        Ok(())
    }

    pub(crate) fn read_issue_details(
        &self,
        repo: &str,
        issue_number: &str,
    ) -> Result<Option<IssueDetails>, String> {
        let output = self.execute_command(&[
            defaults::GH_SUBCOMMAND_ISSUE,
            "view",
            issue_number,
            defaults::FLAG_GH_REPO,
            repo,
            "--json",
            "title,body,state,labels,assignees",
        ])?;

        if !output.status.success() {
            return Ok(None);
        }

        let payload = self.parse_json(&output.stdout, "issue details")?;
        Ok(Some(IssueDetails {
            title: self.json_string(&payload, "title"),
            body: self.json_string(&payload, "body"),
            state: self.json_string(&payload, "state"),
            labels: self.json_object_string_list(&payload, "labels", "name"),
            assignees: self.json_object_string_list(&payload, "assignees", "login"),
        }))
    }

    pub(crate) fn list_open_issue_numbers(
        &self,
        repo: &str,
    ) -> Result<Vec<ReferenceNumber>, String> {
        self.read_references_from_command(
            &[
                defaults::GH_SUBCOMMAND_ISSUE,
                "list",
                defaults::FLAG_GH_REPO,
                repo,
                "--state",
                "open",
                "--limit",
                "300",
                "--json",
                "number",
                "--jq",
                ".[].number",
            ],
            Some(ReferenceKind::Issue),
        )
    }

    pub(crate) fn read_issue_sub_issue_numbers(
        &self,
        repo: &str,
        issue_number: &str,
    ) -> Result<Vec<ReferenceNumber>, String> {
        let (owner, name) = self.split_repo(repo)?;
        self.read_references_from_api(
            &[
                "graphql",
                "-f",
                "query=query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){subIssues(first:100){nodes{number}}}}}",
                "-f",
                &format!("owner={owner}"),
                "-f",
                &format!("name={name}"),
                "-F",
                &format!("number={issue_number}"),
                "--jq",
                ".data.repository.issue.subIssues.nodes[]?.number",
            ],
            Some(ReferenceKind::Issue),
        )
    }

    pub(crate) fn read_issue_parent_numbers(
        &self,
        repo: &str,
        issue_number: &str,
    ) -> Result<Vec<ReferenceNumber>, String> {
        let (owner, name) = self.split_repo(repo)?;
        self.read_references_from_api(
            &[
                "graphql",
                "-f",
                "query=query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){parent{number}}}}",
                "-f",
                &format!("owner={owner}"),
                "-f",
                &format!("name={name}"),
                "-F",
                &format!("number={issue_number}"),
                "--jq",
                ".data.repository.issue.parent.number // empty",
            ],
            Some(ReferenceKind::Issue),
        )
    }

    pub(crate) fn search_issue_numbers(&self, query: &str) -> Result<Vec<ReferenceNumber>, String> {
        self.read_references_from_api(
            &[
                "search/issues",
                "-f",
                &format!("q={query}"),
                "--jq",
                ".items[].number",
            ],
            Some(ReferenceKind::Issue),
        )
        .map(|references| {
            references
                .into_iter()
                .filter(|reference| reference.is_issue())
                .collect::<Vec<_>>()
        })
        .or_else(|error| {
            if error.contains("gh [\"api\"") {
                Ok(Vec::new())
            } else {
                Err(error)
            }
        })
    }

    pub(crate) fn list_open_milestones(&self, repo: &str) -> Result<Vec<MilestoneSummary>, String> {
        let output = self.read_api(&[
            &format!("repos/{repo}/milestones?state=open"),
            "--paginate",
            "--jq",
            ".[] | [.number, (.title // \"\"), (.open_issues // 0)] | @tsv",
        ])?;

        let mut milestones = Vec::new();

        for line in output.lines() {
            let mut parts = line.split('\t');
            let Some(number) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
                continue;
            };
            let title = parts.next().unwrap_or("").to_string();
            let open_issues = parts
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);

            milestones.push(MilestoneSummary {
                number,
                title,
                open_issues,
            });
        }

        Ok(milestones)
    }

    pub(crate) fn close_milestone(&self, repo: &str, milestone_number: u64) -> Result<(), String> {
        self.read_api(&[
            "-X",
            "PATCH",
            &format!("repos/{repo}/milestones/{milestone_number}"),
            "-f",
            "state=closed",
        ])?;
        Ok(())
    }

    pub(crate) fn upsert_issue_comment_by_marker(
        &self,
        repo: &str,
        issue_number: &str,
        marker: &str,
        body: &str,
    ) -> Result<(), String> {
        let comments = self.read_comment_summaries(repo, issue_number)?;

        if let Some(existing_id) = comments
            .into_iter()
            .find(|(_, comment_body)| comment_body.contains(marker))
            .map(|(id, _)| id)
        {
            self.read_api(&[
                "-X",
                "PATCH",
                &format!("repos/{repo}/issues/comments/{existing_id}"),
                "-f",
                &format!("body={body}"),
            ])?;
        } else {
            self.read_api(&[
                "-X",
                "POST",
                &format!("repos/{repo}/issues/{issue_number}/comments"),
                "-f",
                &format!("body={body}"),
            ])?;
        }

        Ok(())
    }

    pub(crate) fn close_issue(
        &self,
        repo: &str,
        issue_number: &str,
        reason: &str,
        comment: &str,
    ) -> Result<(), String> {
        self.read_command(&[
            "issue",
            "close",
            issue_number,
            defaults::FLAG_GH_REPO,
            repo,
            defaults::FLAG_GH_REASON,
            reason,
            defaults::FLAG_GH_COMMENT,
            comment,
        ])?;
        Ok(())
    }

    pub(crate) fn reopen_issue(&self, repo: &str, issue_number: &str) -> Result<(), String> {
        self.read_command(&["issue", "reopen", issue_number, "-R", repo])?;
        Ok(())
    }

    pub(crate) fn add_label_if_exists(
        &self,
        repo: &str,
        issue_number: &str,
        label: &str,
    ) -> Result<(), String> {
        if self.label_exists(repo, label)? {
            self.add_issue_label(repo, issue_number, label)?;
        }
        Ok(())
    }

    pub(crate) fn remove_label_if_exists(
        &self,
        repo: &str,
        issue_number: &str,
        label: &str,
    ) -> Result<(), String> {
        if self.label_exists(repo, label)? && self.issue_has_label(repo, issue_number, label)? {
            self.remove_issue_label(repo, issue_number, label)?;
        }
        Ok(())
    }

    pub(crate) fn label_exists(&self, repo: &str, label: &str) -> Result<bool, String> {
        let labels = self.read_command(&[
            "label",
            "list",
            defaults::FLAG_GH_REPO,
            repo,
            "--limit",
            "1000",
            "--json",
            "name",
            "--jq",
            ".[].name",
        ])?;

        Ok(labels.lines().any(|existing| existing.trim() == label))
    }

    pub(crate) fn issue_has_label(
        &self,
        repo: &str,
        issue_number: &str,
        label: &str,
    ) -> Result<bool, String> {
        let labels = self.read_command(&[
            "issue",
            "view",
            issue_number,
            "-R",
            repo,
            "--json",
            "labels",
            "--jq",
            ".labels[].name // \"\"",
        ])?;

        Ok(labels.lines().any(|existing| existing.trim() == label))
    }

    pub(crate) fn add_issue_label(
        &self,
        repo: &str,
        issue_number: &str,
        label: &str,
    ) -> Result<(), String> {
        self.read_command(&[
            "issue",
            "edit",
            issue_number,
            "-R",
            repo,
            defaults::FLAG_GH_ADD_LABEL,
            label,
        ])?;
        Ok(())
    }

    pub(crate) fn remove_issue_label(
        &self,
        repo: &str,
        issue_number: &str,
        label: &str,
    ) -> Result<(), String> {
        self.read_command(&[
            "issue",
            "edit",
            issue_number,
            "-R",
            repo,
            defaults::FLAG_GH_REMOVE_LABEL,
            label,
        ])?;
        Ok(())
    }

    pub(crate) fn read_pull_request_commits(
        &self,
        repo: &str,
        pr_number: &str,
    ) -> Result<Vec<PullRequestCommit>, String> {
        let output = self.read_api(&[
            &format!("repos/{repo}/pulls/{pr_number}/commits"),
            defaults::FLAG_GH_PAGINATE,
            "--jq",
            ".[] | [.sha, .commit.message] | @tsv",
        ])?;

        Ok(output
            .lines()
            .filter_map(|line| {
                let (sha, message) = line.split_once('\t')?;
                let message = message.trim();
                if sha.trim().is_empty() || message.is_empty() {
                    return None;
                }

                Some(PullRequestCommit {
                    sha: sha.trim().to_string(),
                    message: message.to_string(),
                })
            })
            .collect())
    }

    pub(crate) fn list_open_pull_request_rows(
        &self,
        repo: &str,
    ) -> Result<Vec<(String, String)>, String> {
        let output = self.read_api(&[
            &format!("repos/{repo}/pulls?state=open&per_page=100"),
            defaults::FLAG_GH_PAGINATE,
            "--jq",
            ".[] | [.number, (.body // \"\")] | @tsv",
        ])?;

        Ok(output
            .lines()
            .filter_map(|line| {
                let (number, body) = line.split_once('\t')?;
                Some((number.to_string(), body.to_string()))
            })
            .collect())
    }

    pub(crate) fn query_issue_child_parent_relation(
        &self,
        repo: &str,
        child_issue_number: &str,
    ) -> Result<Value, String> {
        let (owner, name) = self.split_repo(repo)?;
        self.read_graphql_value(&[
            "-f",
            "query=query($owner:String!,$name:String!,$child:Int!){repository(owner:$owner,name:$name){child:issue(number:$child){id parent{number id}}}}",
            "-f",
            &format!("owner={owner}"),
            "-f",
            &format!("name={name}"),
            "-F",
            &format!("child={child_issue_number}"),
        ])
    }

    pub(crate) fn query_issue_parent_child_relation(
        &self,
        repo: &str,
        child_issue_number: &str,
        parent_issue_number: &str,
    ) -> Result<Value, String> {
        let (owner, name) = self.split_repo(repo)?;
        self.read_graphql_value(&[
            "-f",
            "query=query($owner:String!,$name:String!,$child:Int!,$parent:Int!){repository(owner:$owner,name:$name){child:issue(number:$child){id parent{number id}} parent:issue(number:$parent){id state}}}",
            "-f",
            &format!("owner={owner}"),
            "-f",
            &format!("name={name}"),
            "-F",
            &format!("child={child_issue_number}"),
            "-F",
            &format!("parent={parent_issue_number}"),
        ])
    }

    pub(crate) fn remove_sub_issue_relation(
        &self,
        parent_node_id: &str,
        child_node_id: &str,
    ) -> Result<Value, String> {
        self.read_graphql_value(&[
            "-f",
            "query=mutation($issueId:ID!,$subIssueId:ID!){removeSubIssue(input:{issueId:$issueId,subIssueId:$subIssueId}){issue{id}}}",
            "-f",
            &format!("issueId={parent_node_id}"),
            "-f",
            &format!("subIssueId={child_node_id}"),
        ])
    }

    pub(crate) fn add_sub_issue_relation(
        &self,
        parent_node_id: &str,
        child_node_id: &str,
    ) -> Result<Value, String> {
        self.read_graphql_value(&[
            "-f",
            "query=mutation($issueId:ID!,$subIssueId:ID!){addSubIssue(input:{issueId:$issueId,subIssueId:$subIssueId}){issue{subIssues(first:1){nodes{number}}}}}",
            "-f",
            &format!("issueId={parent_node_id}"),
            "-f",
            &format!("subIssueId={child_node_id}"),
        ])
    }

    fn execute_gh(&self, args: &[&str]) -> Result<Output, String> {
        Command::new(GITHUB_COMMAND)
            .args(args)
            .output()
            .map_err(|error| format!("Failed to execute gh {:?}: {error}", args))
    }

    fn with_api_prefix<'a>(&self, args: &'a [&'a str]) -> Vec<&'a str> {
        let mut gh_args = vec!["api"];
        gh_args.extend_from_slice(args);
        gh_args
    }

    fn command_failure_message(&self, args: &[&str], output: &Output) -> String {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let details = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("exit status {}", output.status)
        };

        format!("gh {:?} failed: {}", args, details)
    }

    fn require_success(&self, args: &[&str], output: Output) -> Result<String, String> {
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            Err(self.command_failure_message(args, &output))
        }
    }

    fn read_references_from_command(
        &self,
        args: &[&str],
        kind: Option<ReferenceKind>,
    ) -> Result<Vec<ReferenceNumber>, String> {
        let output = self.read_command(args)?;
        Ok(self.parse_references(&output, kind))
    }

    fn read_references_from_api(
        &self,
        args: &[&str],
        kind: Option<ReferenceKind>,
    ) -> Result<Vec<ReferenceNumber>, String> {
        let output = self.read_api(args)?;
        Ok(self.parse_references(&output, kind))
    }

    fn parse_references(&self, output: &str, kind: Option<ReferenceKind>) -> Vec<ReferenceNumber> {
        output
            .lines()
            .filter_map(|line| {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    ReferenceInput::from_text(trimmed)
                        .with_kind_opt(kind)
                        .normalize()
                }
            })
            .collect()
    }

    fn split_repo<'a>(&self, repo: &'a str) -> Result<(&'a str, &'a str), String> {
        repo.split_once('/')
            .ok_or_else(|| format!("Invalid repository format: {repo}"))
    }

    fn read_comment_summaries(
        &self,
        repo: &str,
        issue_number: &str,
    ) -> Result<Vec<(u64, String)>, String> {
        let output = self.read_api(&[
            &format!("repos/{repo}/issues/{issue_number}/comments"),
            defaults::FLAG_GH_PAGINATE,
            "--jq",
            ".[] | {id: .id, body: (.body // \"\")} | @json",
        ])?;

        let mut comments = Vec::new();

        for line in output.lines() {
            let payload = self.parse_json(line.as_bytes(), "issue comment")?;
            let Some(id) = payload.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let body = self.json_string(&payload, "body");
            comments.push((id, body));
        }

        Ok(comments)
    }

    fn parse_json(&self, input: &[u8], label: &str) -> Result<Value, String> {
        serde_json::from_slice(input)
            .map_err(|error| format!("Failed to parse {label} JSON: {error}"))
    }

    fn read_graphql_value(&self, args: &[&str]) -> Result<Value, String> {
        let mut graphql_args = vec!["graphql"];
        graphql_args.extend_from_slice(args);
        let output = self.execute_api(&graphql_args)?;

        if output.status.success() {
            self.parse_json(&output.stdout, "graphql response")
        } else {
            Err(format!(
                "gh {:?} failed: {}",
                self.with_api_prefix(&graphql_args),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    fn json_string(&self, payload: &Value, key: &str) -> String {
        payload
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn json_object_string_list(&self, payload: &Value, key: &str, field: &str) -> Vec<String> {
        payload
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|value| value.get(field).and_then(Value::as_str))
            .map(ToString::to_string)
            .collect()
    }
}
