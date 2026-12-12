use std::collections::{BTreeMap, BTreeSet};

use crate::automation_context::AutomationContext;
use crate::automation_keywords::AutomationKeywords;
use crate::command::Command;
use crate::commands::GithubCli;
use crate::commit_record::CommitRecord;
use crate::common_context::CommonContext;
use crate::constants::{
    FLAG_GH_BASE, FLAG_GH_HEAD, FLAG_GH_WORKTREE, FLAG_GH_WRITE_PR, GITHUB_OUTPUT_BASE_REF,
    GITHUB_OUTPUT_HEAD_REF, GITHUB_OUTPUT_PR_NUMBER, GITHUB_OUTPUT_SKIP,
};
use crate::defaults::{
    BODY_CONTRACT_HELP, BREAKING_CHANGE_GATE, CHANGE_FOOTPRINT_LIMIT, CLOSE_KEY,
    CLOSED_ISSUES_HEADING, DEFAULT_REMOTE, DEFAULT_WORKTREE, DIRECTIVE_EVENT_REGEX_ERROR,
    GENERATE_PR_DESCRIPTION, GUARD_PR_BODY_CONTRACT, MERGE_PR_PREFIX, NO_BREAKING_CHANGE_GATE,
    NO_CHANGED_FILES, NO_KEY_CHANGES, NO_REOPENED_ISSUES, NO_RESOLVED_ISSUES, PR_BODY_MISMATCH,
    REOPEN_KEY, REOPENED_ISSUES_HEADING, RESOLVE_PR_BODY_CONTEXT,
};
use crate::pull_request_record::PullRequestRecord;
use crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX;

pub(crate) struct BodyContract<'a> {
    context: &'a CommonContext,
}

impl<'a> BodyContract<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl Command for BodyContract<'_> {
    fn run(&self) -> Result<(), String> {
        match self.context.args().subcommand() {
            RESOLVE_PR_BODY_CONTEXT => self.resolve_context(),
            GENERATE_PR_DESCRIPTION => self.generate_description(),
            GUARD_PR_BODY_CONTRACT => self.guard_contract(),
            other => Err(format!("Unsupported body contract command: {other}")),
        }
    }

    fn help(&self) -> &'static str {
        BODY_CONTRACT_HELP
    }
}

impl BodyContract<'_> {
    fn resolve_context(&self) -> Result<(), String> {
        let automation = AutomationContext::new(self.context.args())?;
        let item = match automation.item() {
            Ok(item) => item,
            Err(error) => {
                println!("{error}; skipping.");
                GithubCli::write_output(GITHUB_OUTPUT_SKIP, "true")?;
                return Ok(());
            }
        };
        let (base_ref, head_ref) = self.branch_refs(item);

        GithubCli::write_output(
            GITHUB_OUTPUT_PR_NUMBER,
            &automation.item_number().to_string(),
        )?;
        GithubCli::write_output(GITHUB_OUTPUT_BASE_REF, &base_ref)?;
        GithubCli::write_output(GITHUB_OUTPUT_HEAD_REF, &head_ref)?;
        GithubCli::write_output(GITHUB_OUTPUT_SKIP, "false")
    }

    fn generate_description(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let body = self.build_body(item)?;

        if self.context.args().has_flag(FLAG_GH_WRITE_PR) {
            if body != item.body() {
                self.context.github().update_pull_request_body(
                    &repo,
                    automation.item_number(),
                    &body,
                )?;
                println!("Updated PR body: #{}", automation.item_number());
            } else {
                println!("PR body already up-to-date: #{}", automation.item_number());
            }
        } else {
            println!("{body}");
        }

        Ok(())
    }

    fn guard_contract(&self) -> Result<(), String> {
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let expected = self.build_body(item)?;

        if expected != item.body() {
            return Err(PR_BODY_MISMATCH.to_string());
        }

        Ok(())
    }

    fn branch_refs(&self, item: &PullRequestRecord) -> (String, String) {
        let args = self.context.args();
        let base_ref = args
            .extract_flag_value(FLAG_GH_BASE)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.base_branch().to_owned());
        let head_ref = args
            .extract_flag_value(FLAG_GH_HEAD)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.head_branch().to_owned());
        (base_ref, head_ref)
    }
    fn build_body(&self, item: &PullRequestRecord) -> Result<String, String> {
        let (base_ref, head_ref) = self.branch_refs(item);
        let validation_gate = Self::render_validation_gate(item.commits());
        let issue_outcomes = Self::render_issue_outcomes(item)?;
        let key_changes = Self::render_key_changes(item.commits());
        let footprint = self.render_change_footprint(&base_ref, &head_ref);

        Ok(format!(
            "### Description\n\nThis pull request merges the `{head_ref}` branch into `{base_ref}` and summarizes resolved issues and notable changes.\n\n{validation_gate}\n\n### Issue Outcomes\n\n{issue_outcomes}\n\n### Key Changes\n\n{key_changes}\n\n#### Change Footprint\n\n{footprint}"
        ))
    }

    fn render_validation_gate(commits: &[CommitRecord]) -> String {
        let breaking = commits.iter().any(|commit| {
            commit
                .message()
                .to_ascii_lowercase()
                .contains("breaking change")
        });

        if breaking {
            BREAKING_CHANGE_GATE.to_string()
        } else {
            NO_BREAKING_CHANGE_GATE.to_string()
        }
    }

    fn render_issue_outcomes(item: &PullRequestRecord) -> Result<String, String> {
        let event_regex = ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("{DIRECTIVE_EVENT_REGEX_ERROR}: {error}"))?;
        let payload = item.payload();
        let mut closes = BTreeSet::new();
        let mut reopens = BTreeSet::new();

        for capture in event_regex.captures_iter(&payload) {
            let action = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
            let rejected = capture.get(2).is_some();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or_default();
            let Some(keyword) = AutomationKeywords::parse(action) else {
                continue;
            };

            if keyword.is_closing_action() && !rejected {
                closes.insert(issue.to_string());
            } else if keyword.is_reopening_action() && !rejected {
                reopens.insert(issue.to_string());
            } else if keyword == AutomationKeywords::CancelCloses {
                closes.remove(issue);
            }
        }

        let lines = [
            CLOSED_ISSUES_HEADING.to_string(),
            String::new(),
            Self::render_issue_lines(&closes, CLOSE_KEY, NO_RESOLVED_ISSUES),
            String::new(),
            REOPENED_ISSUES_HEADING.to_string(),
            String::new(),
            Self::render_issue_lines(&reopens, REOPEN_KEY, NO_REOPENED_ISSUES),
        ];

        Ok(lines.join("\n"))
    }

    fn render_issue_lines(issues: &BTreeSet<String>, prefix: &str, empty: &str) -> String {
        if issues.is_empty() {
            return empty.to_string();
        }

        issues
            .iter()
            .map(|issue| format!("- {prefix} {issue}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn render_key_changes(commits: &[CommitRecord]) -> String {
        let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut seen = BTreeSet::new();

        for commit in commits {
            if !seen.insert(commit.sha()) {
                continue;
            }
            let subject = commit.subject();
            if subject.is_empty() || subject.starts_with(MERGE_PR_PREFIX) {
                continue;
            }

            let lowered = subject.to_ascii_lowercase();
            let bucket = if lowered.starts_with("sync") {
                "Synchronization"
            } else if lowered.starts_with("feat") {
                "Features"
            } else if lowered.starts_with("fix")
                || lowered.starts_with("bugfix")
                || lowered.starts_with("hotfix")
            {
                "Bug Fixes"
            } else if lowered.starts_with("refactor")
                || lowered.starts_with("chore")
                || lowered.starts_with("cleanup")
            {
                "Refactoring"
            } else {
                "Other"
            };
            groups.entry(bucket).or_default().push(subject.to_string());
        }

        let mut sections = Vec::new();
        for (bucket, items) in groups {
            sections.push(format!("#### {bucket}"));
            sections.push(String::new());
            sections.extend(items.into_iter().map(|item| format!("- {item}")));
            sections.push(String::new());
        }

        if sections.is_empty() {
            NO_KEY_CHANGES.to_string()
        } else {
            sections.join("\n").trim_end().to_string()
        }
    }

    fn render_change_footprint(&self, base_ref: &str, head_ref: &str) -> String {
        let worktree = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());
        let range = format!("{DEFAULT_REMOTE}/{base_ref}..{DEFAULT_REMOTE}/{head_ref}");
        let files = self
            .context
            .git()
            .diff_name_only(&worktree, &range)
            .unwrap_or_default();

        if files.is_empty() {
            return NO_CHANGED_FILES.to_string();
        }

        files
            .into_iter()
            .take(CHANGE_FOOTPRINT_LIMIT)
            .map(|file| format!("- `{file}`"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
