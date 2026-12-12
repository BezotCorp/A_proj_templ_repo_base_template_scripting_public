use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::OpenOptions;
use std::io::Write;

use crate::automation_cli::Command;
use crate::automation_context::AutomationContext;
use crate::automation_keywords::AutomationKeywords;
use crate::common_context::CommonContext;
use crate::defaults;
use crate::github_scanner::{CommitRecord, PullRequestRecord};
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
        match self.subcommand() {
            "resolve-pr-body-context" => self.resolve_context(),
            "generate-pr-description" => self.generate_description(),
            "guard-pr-body-contract" => self.guard_contract(),
            other => Err(format!("Unsupported body contract command: {other}")),
        }
    }

    fn help(&self) -> &'static str {
        "Usage:\n\
         automation resolve-pr-body-context --pr <number> [--base <branch>] [--head <branch>]\n\
         automation generate-pr-description --pr <number> [--repo <owner/repo>] [--write-pr]\n\
         automation guard-pr-body-contract --pr <number> [--repo <owner/repo>]"
    }
}

impl BodyContract<'_> {
    fn subcommand(&self) -> &str {
        self.context
            .args
            .args
            .get(2)
            .map(String::as_str)
            .unwrap_or("")
    }

    fn resolve_context(&self) -> Result<(), String> {
        let automation = AutomationContext::load(&self.context.args)?;
        let item = match automation.item() {
            Ok(item) => item,
            Err(error) => {
                println!("{error}; skipping.");
                write_github_output("skip", "true")?;
                return Ok(());
            }
        };
        let base_ref = self
            .context
            .args
            .extract_flag_value(defaults::FLAG_GH_BASE)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.base_branch.clone());
        let head_ref = self
            .context
            .args
            .extract_flag_value(defaults::FLAG_GH_HEAD)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.head_branch.clone());

        write_github_output("pr_number", &automation.item_number().to_string())?;
        write_github_output("base_ref", &base_ref)?;
        write_github_output("head_ref", &head_ref)?;
        write_github_output("skip", "false")
    }

    fn generate_description(&self) -> Result<(), String> {
        let repo = self.context.args.resolve_repo()?;
        let automation = AutomationContext::load(&self.context.args)?;
        let item = automation.item()?;
        let body = build_body(&self.context.args, &self.context.git, item)?;

        if self.context.args.has_flag(defaults::FLAG_GH_WRITE_PR) {
            if body != item.body {
                self.context.github.update_pull_request_body(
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
        let automation = AutomationContext::load(&self.context.args)?;
        let item = automation.item()?;
        let expected = build_body(&self.context.args, &self.context.git, item)?;

        if expected != item.body {
            return Err("PR body contract mismatch after auto-sync.".to_string());
        }

        Ok(())
    }
}

fn build_body(
    args: &crate::commands::CommandArgs,
    git: &crate::commands::GitCli,
    item: &PullRequestRecord,
) -> Result<String, String> {
    let base_ref = args
        .extract_flag_value(defaults::FLAG_GH_BASE)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| item.base_branch.clone());
    let head_ref = args
        .extract_flag_value(defaults::FLAG_GH_HEAD)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| item.head_branch.clone());

    let validation_gate = render_validation_gate(&item.commits);
    let issue_outcomes = render_issue_outcomes(item)?;
    let key_changes = render_key_changes(&item.commits);
    let footprint = render_change_footprint(args, git, &base_ref, &head_ref);

    Ok(format!(
        "### Description\n\nThis pull request merges the `{head_ref}` branch into `{base_ref}` and summarizes resolved issues and notable changes.\n\n{validation_gate}\n\n### Issue Outcomes\n\n{issue_outcomes}\n\n### Key Changes\n\n{key_changes}\n\n#### Change Footprint\n\n{footprint}"
    ))
}

fn render_validation_gate(commits: &[CommitRecord]) -> String {
    let breaking = commits.iter().any(|commit| {
        commit
            .message
            .to_ascii_lowercase()
            .contains("breaking change")
    });

    if breaking {
        "### Validation Gate\n\n- Breaking change".to_string()
    } else {
        "### Validation Gate\n\n- No breaking change".to_string()
    }
}

fn render_issue_outcomes(item: &PullRequestRecord) -> Result<String, String> {
    let event_regex = ISSUE_DIRECTIVE_EVENT_REGEX
        .as_ref()
        .map_err(|error| format!("Issue directive event regex failed: {error}"))?;
    let payload = format!(
        "{}\n{}\n{}",
        item.metadata.title,
        item.body,
        item.commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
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
        "#### Closes/Fixes".to_string(),
        String::new(),
        render_issue_lines(&closes, "Closes", "- No resolved issues detected."),
        String::new(),
        "#### Reopened".to_string(),
        String::new(),
        render_issue_lines(&reopens, "Reopen", "- No reopened issues detected."),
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
    let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::from([
        ("Synchronization", Vec::new()),
        ("Features", Vec::new()),
        ("Bug Fixes", Vec::new()),
        ("Refactoring", Vec::new()),
        ("Other", Vec::new()),
    ]);
    let mut seen = BTreeSet::new();

    for commit in commits {
        if !seen.insert(commit.sha.as_str()) {
            continue;
        }
        let subject = commit_subject(&commit.message);
        if subject.is_empty() || subject.starts_with("Merge pull request #") {
            continue;
        }

        let lowered = subject.to_ascii_lowercase();
        let bucket = if lowered.starts_with("sync") {
            "Synchronization"
        } else if lowered.starts_with("feat") || lowered.starts_with("feature") {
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
        if items.is_empty() {
            continue;
        }
        sections.push(format!("#### {bucket}"));
        sections.push(String::new());
        sections.extend(items.into_iter().map(|item| format!("- {item}")));
        sections.push(String::new());
    }

    if sections.is_empty() {
        "- No significant items detected.".to_string()
    } else {
        sections.join("\n").trim_end().to_string()
    }
}

fn render_change_footprint(
    args: &crate::commands::CommandArgs,
    git: &crate::commands::GitCli,
    base_ref: &str,
    head_ref: &str,
) -> String {
    let worktree = args
        .extract_flag_value(defaults::FLAG_GH_WORKTREE)
        .unwrap_or_else(|_| ".".to_string());
    let range = format!("origin/{base_ref}..origin/{head_ref}");
    let files = git.diff_name_only(&worktree, &range).unwrap_or_default();

    if files.is_empty() {
        return "- No changed files detected for this branch range.".to_string();
    }

    files
        .into_iter()
        .take(24)
        .map(|file| format!("- `{file}`"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn commit_subject(message: &str) -> &str {
    message
        .split('\n')
        .next()
        .unwrap_or(message)
        .split("\\n")
        .next()
        .unwrap_or(message)
        .trim()
}

fn write_github_output(key: &str, value: &str) -> Result<(), String> {
    if let Ok(path) = env::var("GITHUB_OUTPUT") {
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .map_err(|error| format!("Failed to open GITHUB_OUTPUT at {path}: {error}"))?;
        writeln!(file, "{key}={value}")
            .map_err(|error| format!("Failed to write GITHUB_OUTPUT: {error}"))?;
    } else {
        println!("{key}={value}");
    }

    Ok(())
}
