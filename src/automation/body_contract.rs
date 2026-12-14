use std::collections::{BTreeMap, BTreeSet};

use crate::actions::ActionPlan;
use crate::automation::PullRequestDescription;
use crate::automation::{AutomationContext, Command, CommandContext, ValidationGate};
use crate::constants::{
    FLAG_GH_BASE, FLAG_GH_HEAD, FLAG_GH_WORKTREE, FLAG_GH_WRITE_PR, GITHUB_OUTPUT_BASE_REF,
    GITHUB_OUTPUT_HEAD_REF, GITHUB_OUTPUT_PR_NUMBER, GITHUB_OUTPUT_SKIP,
};
use crate::defaults::{
    BODY_CONTRACT_HELP, CHANGE_FOOTPRINT_LIMIT, CLOSE_KEY, CLOSED_ISSUES_HEADING, DEFAULT_WORKTREE,
    GENERATE_PR_DESCRIPTION, GUARD_PR_BODY_CONTRACT, MERGE_PR_PREFIX, NO_CHANGED_FILES,
    NO_KEY_CHANGES, NO_REOPENED_ISSUES, NO_RESOLVED_ISSUES, PR_BODY_MISMATCH, REOPEN_KEY,
    REOPENED_ISSUES_HEADING, RESOLVE_PR_BODY_CONTEXT,
};
use crate::directives::{DirectiveEvent, IssueOutcomes};
use crate::forges::GithubOutput;
use crate::records::{CommitRecord, PullRequestRecord};

pub(crate) struct BodyContract<'a> {
    context: &'a CommandContext,
}

impl<'a> BodyContract<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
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
                GithubOutput::write(GITHUB_OUTPUT_SKIP, "true")?;
                return Ok(());
            }
        };
        let (base_ref, head_ref) = self.branch_refs(item);

        GithubOutput::write(
            GITHUB_OUTPUT_PR_NUMBER,
            &automation.item_number().to_string(),
        )?;
        GithubOutput::write(GITHUB_OUTPUT_BASE_REF, &base_ref)?;
        GithubOutput::write(GITHUB_OUTPUT_HEAD_REF, &head_ref)?;
        GithubOutput::write(GITHUB_OUTPUT_SKIP, "false")
    }

    fn generate_description(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let body = self.build_body(item)?;

        if self.context.args().has_flag(FLAG_GH_WRITE_PR) {
            let mut plan = ActionPlan::new();

            plan.update_pull_request_body(automation.item_number(), item.body(), &body);

            if plan.is_empty() {
                println!("PR body already up-to-date: #{}", automation.item_number());
            } else {
                self.context.apply(&repo, &plan)?;
                println!("Updated PR body: #{}", automation.item_number());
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

        if !item.commits_complete() {
            return Err(
                "Cannot generate a reliable PR body from an incomplete commit list.".to_string(),
            );
        }

        let payload = item.payload();

        self.render(&PullRequestDescription {
            base_branch: &base_ref,
            head_branch: &head_ref,
            base_sha: item.base_sha(),
            head_sha: item.head_sha(),
            commits: item.commits(),
            payload: &payload,
        })
    }

    pub(crate) fn render(
        &self,
        description: &PullRequestDescription<'_>,
    ) -> Result<String, String> {
        let base_ref = description.base_branch;
        let head_ref = description.head_branch;

        let worktree = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());

        let validation_gate =
            ValidationGate::render(description.commits, self.context.git(), &worktree)?;

        let issue_outcomes = Self::render_issue_outcomes(description.payload)?;
        let key_changes = Self::render_key_changes(description.commits);

        let footprint =
            self.render_change_footprint(&worktree, description.base_sha, description.head_sha)?;

        Ok(format!(
            "### Description\n\nThis pull request merges the `{head_ref}` branch into `{base_ref}` and summarizes resolved issues and notable changes.\n\n{validation_gate}\n\n### Issue Outcomes\n\n{issue_outcomes}\n\n### Key Changes\n\n{key_changes}\n\n#### Change Footprint\n\n{footprint}"
        ))
    }

    fn render_issue_outcomes(payload: &str) -> Result<String, String> {
        let outcomes = IssueOutcomes::from_events(&DirectiveEvent::parse_all(payload)?);

        let lines = [
            CLOSED_ISSUES_HEADING.to_string(),
            String::new(),
            Self::render_issue_lines(outcomes.closing(), CLOSE_KEY, NO_RESOLVED_ISSUES),
            String::new(),
            REOPENED_ISSUES_HEADING.to_string(),
            String::new(),
            Self::render_issue_lines(outcomes.reopening(), REOPEN_KEY, NO_REOPENED_ISSUES),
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

    fn render_change_footprint(
        &self,
        worktree: &str,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<String, String> {
        let files = self
            .context
            .git()
            .pull_request_files(worktree, base_sha, head_sha)?;

        if files.is_empty() {
            return Ok(NO_CHANGED_FILES.to_string());
        }

        let remaining = files.len().saturating_sub(CHANGE_FOOTPRINT_LIMIT);

        let mut lines = files
            .into_iter()
            .take(CHANGE_FOOTPRINT_LIMIT)
            .map(|file| format!("- `{file}`"))
            .collect::<Vec<_>>();

        if remaining > 0 {
            lines.push(format!("- {remaining} additional file(s)"));
        }

        Ok(lines.join("\n"))
    }
}
