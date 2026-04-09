use std::collections::{HashMap, HashSet};

use regex::Regex;

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{
    CommandArgs, GitCli, GitHubCli, IssueDetails, PrDirective, PullRequestCommit, ReferenceKind,
    ReferenceNumber, ReferenceText,
};
use crate::defaults;

#[allow(dead_code)]
pub(crate) struct PrSyncRefs {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
}

#[allow(dead_code)]
pub(crate) struct PrSyncIssueSnapshot {
    pub(crate) number: String,
    pub(crate) details: IssueDetails,
    pub(crate) has_done_in_dev_label: bool,
}

impl PrSyncIssueSnapshot {
    pub(crate) fn is_open(&self) -> bool {
        self.details.state == "OPEN"
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.details.state == "CLOSED"
    }

    pub(crate) fn assignees(&self) -> &[String] {
        &self.details.assignees
    }

    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.details.labels.iter().any(|existing| existing == label)
    }
}

#[allow(dead_code)]
pub(crate) struct PrSyncDirectiveFacts {
    pub(crate) source_branch_count: usize,
    pub(crate) conflicting_issue_numbers: Vec<String>,
    pub(crate) close_only_issue_numbers: Vec<String>,
    pub(crate) reopen_only_issue_numbers: Vec<String>,
    pub(crate) inferred_decisions: HashMap<String, String>,
}

#[allow(dead_code)]
pub(crate) struct PrSyncScan {
    pub(crate) commit_messages_text: String,
    pub(crate) payload: String,
    pub(crate) body_and_commit_payload: String,
    pub(crate) directives: ParsedPrDirectives,
    pub(crate) directive_facts: PrSyncDirectiveFacts,
    pub(crate) part_of_refs: Vec<ReferenceNumber>,
    pub(crate) closing_refs: Vec<ReferenceNumber>,
    pub(crate) reopening_refs: Vec<ReferenceNumber>,
    pub(crate) touched_issues: HashMap<String, PrSyncIssueSnapshot>,
}

#[allow(dead_code)]
pub(crate) struct PrSyncContext {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
    pub(crate) trigger_kind: String,
    pub(crate) state: String,
    pub(crate) author_login: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) commits: Vec<PullRequestCommit>,
    pub(crate) worktree: String,
    pub(crate) scan: PrSyncScan,
}

impl PrSyncContext {
    fn read_pr_refs(
        github: &GitHubCli,
        repo: &str,
        pr_number: &str,
    ) -> Result<(String, String), String> {
        let target_branch = github.read_pull_request_field(repo, pr_number, "baseRefName")?;
        let origin_branch = github.read_pull_request_field(repo, pr_number, "headRefName")?;
        Ok((target_branch, origin_branch))
    }

    fn collect_issue_refs<F>(payload: &str, predicate: F) -> Vec<ReferenceNumber>
    where
        F: Fn(&str) -> bool,
    {
        ReferenceText::collect_issue_references(payload.lines(), predicate)
    }

    fn collect_touched_issue_numbers(
        part_of_refs: &[ReferenceNumber],
        closing_refs: &[ReferenceNumber],
        reopening_refs: &[ReferenceNumber],
        directives: &ParsedPrDirectives,
    ) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut numbers = Vec::new();

        for issue in part_of_refs
            .iter()
            .chain(closing_refs.iter())
            .chain(reopening_refs.iter())
        {
            let number = issue.as_string();
            if seen.insert(number.clone()) {
                numbers.push(number);
            }
        }

        for issue in directives.explicit.keys() {
            if seen.insert(issue.clone()) {
                numbers.push(issue.clone());
            }
        }

        numbers
    }

    fn collect_issue_snapshots(
        github: &GitHubCli,
        repo: &str,
        issue_numbers: &[String],
    ) -> Result<HashMap<String, PrSyncIssueSnapshot>, String> {
        let mut touched_issues = HashMap::new();

        for issue_number in issue_numbers {
            let Some(details) = github.read_issue_details(repo, issue_number)? else {
                continue;
            };
            let has_done_in_dev_label = details
                .labels
                .iter()
                .any(|label| label == defaults::DONE_IN_DEV_LABEL);

            touched_issues.insert(
                issue_number.clone(),
                PrSyncIssueSnapshot {
                    number: issue_number.clone(),
                    details,
                    has_done_in_dev_label,
                },
            );
        }

        Ok(touched_issues)
    }

    fn count_source_branches(commit_messages: &str) -> usize {
        let regex = Regex::new(r"(?m)^Merge pull request #[0-9]+ from [^/]+/(.+)$")
            .expect("source branch regex must compile");
        let mut branches = HashSet::new();

        for capture in regex.captures_iter(commit_messages) {
            let value = capture.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            if !value.is_empty() {
                branches.insert(value.to_string());
            }
        }

        if branches.is_empty() {
            1
        } else {
            branches.len()
        }
    }

    fn sort_issue_numbers(issue_numbers: &mut [String]) {
        issue_numbers.sort_by_key(|issue| {
            issue
                .trim_start_matches(defaults::PREFIX_ISSUE_AND_PR)
                .parse::<u64>()
                .unwrap_or(0)
        });
    }

    fn collect_inferred_decisions(
        body_and_commit_payload: &str,
    ) -> Result<HashMap<String, String>, String> {
        let mut inferred_decisions = HashMap::new();
        let event_re = crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("event regex compile error: {error}"))?;

        for capture in event_re.captures_iter(body_and_commit_payload) {
            let action = capture
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or("").to_string();

            if issue.is_empty() {
                continue;
            }

            match action.as_str() {
                "closes" | "fixes" => {
                    inferred_decisions.insert(issue, "close".to_string());
                }
                "reopen" | "reopens" => {
                    inferred_decisions.insert(issue, "reopen".to_string());
                }
                "cancel-closes" => {
                    if inferred_decisions.get(&issue).map(String::as_str) == Some("close") {
                        inferred_decisions.remove(&issue);
                    }
                }
                _ => {}
            }
        }

        Ok(inferred_decisions)
    }

    fn collect_directive_facts(
        commit_messages_text: &str,
        body_and_commit_payload: &str,
        directives: &ParsedPrDirectives,
    ) -> Result<PrSyncDirectiveFacts, String> {
        let mut conflicting_issue_numbers = directives
            .closing
            .intersection(&directives.reopening)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut conflicting_issue_numbers);

        let mut close_only_issue_numbers = directives
            .closing
            .difference(&directives.reopening)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut close_only_issue_numbers);

        let mut reopen_only_issue_numbers = directives
            .reopening
            .difference(&directives.closing)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut reopen_only_issue_numbers);

        Ok(PrSyncDirectiveFacts {
            source_branch_count: Self::count_source_branches(commit_messages_text),
            conflicting_issue_numbers,
            close_only_issue_numbers,
            reopen_only_issue_numbers,
            inferred_decisions: Self::collect_inferred_decisions(body_and_commit_payload)?,
        })
    }

    pub(crate) fn resolve_refs(
        args: &CommandArgs,
        github: &GitHubCli,
    ) -> Result<PrSyncRefs, String> {
        let repo = args.resolve_repo()?;
        let pr = args
            .extract_reference_number("--pr", Some(ReferenceKind::PullRequest))
            .ok_or_else(|| "Invalid or missing pr.".to_string())?;
        let pr_number = pr.as_string();
        let mut target_branch = args.extract_flag_value_or("--base", "").to_string();
        let mut origin_branch = args.extract_flag_value_or("--head", "").to_string();

        if target_branch.is_empty() || origin_branch.is_empty() {
            let (resolved_target_branch, resolved_origin_branch) =
                Self::read_pr_refs(github, &repo, &pr_number)?;
            if target_branch.is_empty() {
                target_branch = resolved_target_branch;
            }
            if origin_branch.is_empty() {
                origin_branch = resolved_origin_branch;
            }
        }

        if target_branch.is_empty() || origin_branch.is_empty() {
            return Err(format!(
                "Unable to resolve base/head refs for PR #{}.",
                pr_number
            ));
        }

        Ok(PrSyncRefs {
            repo,
            pr_number,
            origin_branch,
            target_branch,
        })
    }

    pub(crate) fn collect_for_pr(
        github: &GitHubCli,
        git: &GitCli,
        refs: PrSyncRefs,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let _ = git.fetch_branches(&worktree, &refs.target_branch, &refs.origin_branch);

        let title = github.read_pull_request_field(&refs.repo, &refs.pr_number, "title")?;
        let body = github.read_pull_request_field(&refs.repo, &refs.pr_number, "body")?;
        let state = github.read_pull_request_field(&refs.repo, &refs.pr_number, "state")?;
        let author_login = github.read_pull_request_author_login(&refs.repo, &refs.pr_number)?;
        let commits = github.read_pull_request_commits(&refs.repo, &refs.pr_number)?;
        let commit_messages_text = commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let payload =
            ReferenceText::build_payload(&[title.as_str(), body.as_str(), &commit_messages_text]);
        let body_and_commit_payload =
            ReferenceText::build_payload(&[body.as_str(), &commit_messages_text]);
        let directives = PrDirective::parse(&payload)?;
        let directive_facts = Self::collect_directive_facts(
            &commit_messages_text,
            &body_and_commit_payload,
            &directives,
        )?;
        let part_of_refs = Self::collect_issue_refs(&payload, |line| {
            line.to_ascii_lowercase().contains("part of")
        });
        let closing_refs = Self::collect_issue_refs(&payload, |line| {
            let lowered = line.to_ascii_lowercase();
            lowered.contains("closes") || lowered.contains("fixes")
        });
        let reopening_refs = Self::collect_issue_refs(&payload, |line| {
            line.to_ascii_lowercase().contains("reopen")
        });
        let touched_issue_numbers = Self::collect_touched_issue_numbers(
            &part_of_refs,
            &closing_refs,
            &reopening_refs,
            &directives,
        );
        let touched_issues =
            Self::collect_issue_snapshots(github, &refs.repo, &touched_issue_numbers)?;

        Ok(Self {
            repo: refs.repo,
            pr_number: refs.pr_number,
            origin_branch: refs.origin_branch,
            target_branch: refs.target_branch,
            trigger_kind,
            state,
            author_login,
            title,
            body,
            commits,
            worktree,
            scan: PrSyncScan {
                commit_messages_text,
                payload,
                body_and_commit_payload,
                directives,
                directive_facts,
                part_of_refs,
                closing_refs,
                reopening_refs,
                touched_issues,
            },
        })
    }

    pub(crate) fn collect_for_existing_pr(
        github: &GitHubCli,
        git: &GitCli,
        repo: String,
        pr_number: String,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let (target_branch, origin_branch) = Self::read_pr_refs(github, &repo, &pr_number)?;

        Self::collect_for_pr(
            github,
            git,
            PrSyncRefs {
                repo,
                pr_number,
                origin_branch,
                target_branch,
            },
            worktree,
            trigger_kind,
        )
    }

    pub(crate) fn collect(
        args: &CommandArgs,
        github: &GitHubCli,
        git: &GitCli,
    ) -> Result<Self, String> {
        let refs = Self::resolve_refs(args, github)?;
        let worktree = args.extract_flag_value_or("--worktree", ".").to_string();
        let trigger_kind = args
            .extract_flag_value_or("--trigger-kind", "manual")
            .to_string();

        Self::collect_for_pr(github, git, refs, worktree, trigger_kind)
    }

    pub(crate) fn directives(&self) -> &ParsedPrDirectives {
        &self.scan.directives
    }

    pub(crate) fn conflicting_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.conflicting_issue_numbers
    }

    pub(crate) fn close_only_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.close_only_issue_numbers
    }

    pub(crate) fn reopen_only_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.reopen_only_issue_numbers
    }

    pub(crate) fn inferred_decisions(&self) -> &HashMap<String, String> {
        &self.scan.directive_facts.inferred_decisions
    }

    pub(crate) fn source_branch_count(&self) -> usize {
        self.scan.directive_facts.source_branch_count
    }

    pub(crate) fn part_of_refs(&self) -> &[ReferenceNumber] {
        &self.scan.part_of_refs
    }

    pub(crate) fn closing_refs(&self) -> &[ReferenceNumber] {
        &self.scan.closing_refs
    }

    pub(crate) fn reopening_refs(&self) -> &[ReferenceNumber] {
        &self.scan.reopening_refs
    }

    pub(crate) fn issue_snapshot(&self, issue_number: &str) -> Option<&PrSyncIssueSnapshot> {
        self.scan.touched_issues.get(issue_number)
    }

    pub(crate) fn targets_branch(&self, branch: &str) -> bool {
        self.target_branch == branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_branch("dev")
    }

    pub(crate) fn is_open(&self) -> bool {
        self.state == "OPEN"
    }

    pub(crate) fn is_merged(&self) -> bool {
        self.state == "MERGED"
    }
}
