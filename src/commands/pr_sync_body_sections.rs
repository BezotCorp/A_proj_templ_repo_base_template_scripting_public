use std::collections::{HashMap, HashSet};

use crate::commands::{GitCli, PrSyncContext, PrSyncDirectiveReport, PullRequestCommit};
use crate::defaults;
use crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX;

pub(crate) struct PrSyncBodySections;

impl PrSyncBodySections {
    pub(crate) fn build_issue_outcomes_section(context: &PrSyncContext) -> Result<String, String> {
        let report = PrSyncDirectiveReport::build(context)?;
        let close_only = context.close_only_issue_numbers().to_vec();
        let reopen_only = context.reopen_only_issue_numbers().to_vec();

        let mut lines = vec![
            "#### Category 1: Issues Without Conflicts".to_string(),
            String::new(),
            "##### Closes/Fixes".to_string(),
            String::new(),
        ];

        if close_only.is_empty() {
            lines.push(
                "- No resolved issues detected via GitHub references or PR body keywords."
                    .to_string(),
            );
        } else {
            for issue in close_only {
                lines.push(format!("- Closes {issue}"));
            }
        }

        lines.push(String::new());
        lines.push("##### Reopened".to_string());
        lines.push(String::new());

        if reopen_only.is_empty() {
            lines.push("- No reopened issues detected.".to_string());
        } else {
            for issue in reopen_only {
                lines.push(format!("- Reopen {issue}"));
            }
        }

        lines.push(String::new());
        lines.push("#### Category 2: Issues With Conflicts".to_string());
        lines.push(String::new());
        lines.push("##### Auto-resolved".to_string());
        lines.push(String::new());

        if report.resolved.is_empty() {
            lines.push("- No auto-resolved directive conflicts.".to_string());
        } else {
            for entry in &report.resolved {
                let action = entry.decision.action_label();
                lines.push(format!(
                    "- {action} {} - Resolved via directive decision => {}.",
                    entry.issue,
                    entry.decision.as_str()
                ));
            }
        }

        lines.push(String::new());
        lines.push("##### Not resolved".to_string());
        lines.push(String::new());

        if report.unresolved.is_empty() {
            lines.push("- No unresolved directive conflicts.".to_string());
        } else {
            for entry in &report.unresolved {
                lines.push(format!("- {}: {}", entry.issue, entry.reason));
            }
        }

        Ok(lines.join("\n"))
    }

    pub(crate) fn build_key_changes_section(commits: &[PullRequestCommit]) -> String {
        let mut groups: HashMap<&str, Vec<String>> = HashMap::from([
            ("Synchronization", Vec::new()),
            ("Features", Vec::new()),
            ("Bug Fixes", Vec::new()),
            ("Refactoring", Vec::new()),
            ("Other", Vec::new()),
        ]);
        let mut seen_shas = HashSet::new();

        for commit in commits {
            if !seen_shas.insert(commit.sha.as_str()) {
                continue;
            }

            let line = commit_subject(&commit.message);
            if line.is_empty() || line.starts_with("Merge pull request #") {
                continue;
            }
            if issue_directive_only_line(line) {
                continue;
            }

            let lower = line.to_ascii_lowercase();
            let bucket = if lower.starts_with("sync")
                || lower.contains("merge main into dev")
                || lower.contains("merge dev into main")
            {
                "Synchronization"
            } else if lower.starts_with("feat") || lower.starts_with("feature") {
                "Features"
            } else if lower.starts_with("fix")
                || lower.starts_with("bugfix")
                || lower.starts_with("hotfix")
            {
                "Bug Fixes"
            } else if lower.starts_with("refactor")
                || lower.starts_with("chore")
                || lower.starts_with("cleanup")
            {
                "Refactoring"
            } else {
                "Other"
            };

            groups.entry(bucket).or_default().push(line.to_string());
        }

        let mut parts = Vec::new();
        for name in [
            "Synchronization",
            "Features",
            "Bug Fixes",
            "Refactoring",
            "Other",
        ] {
            let items = groups.get(name).cloned().unwrap_or_default();
            if items.is_empty() {
                continue;
            }
            parts.push(format!("#### {name}"));
            parts.push(String::new());
            for item in items {
                parts.push(format!("- {item}"));
            }
            parts.push(String::new());
        }

        if parts.is_empty() {
            "- No significant items detected.".to_string()
        } else {
            parts.join("\n").trim_end().to_string()
        }
    }

    pub(crate) fn build_change_footprint_section(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<String, String> {
        let range = format!(
            "origin/{}..origin/{}",
            context.target_branch, context.origin_branch
        );
        let files = git.diff_name_only(&context.worktree, &range)?;

        if files.is_empty() {
            return Ok("- No changed files detected for this branch range.".to_string());
        }

        let mut groups: HashMap<&str, Vec<String>> = HashMap::from([
            ("Documentation", Vec::new()),
            ("Shell", Vec::new()),
            ("Crates", Vec::new()),
            ("Workspace", Vec::new()),
            ("Other", Vec::new()),
        ]);

        for file in files {
            let bucket = if file.ends_with(".md")
                || file.starts_with("documentation/")
                || file.starts_with(".github/documentation/")
            {
                "Documentation"
            } else if file.ends_with(".sh") || file.starts_with("scripts/") {
                "Shell"
            } else if file == defaults::RUST_CARGO_TOML
                || file == defaults::RUST_CARGO_LOCK
                || file.starts_with(".cargo/")
                || file.ends_with("/Cargo.toml")
                || file.ends_with("/Cargo.lock")
                || file.starts_with("rust-toolchain")
            {
                "Workspace"
            } else if file.ends_with(".rs") || file.contains("/src/") {
                "Crates"
            } else {
                "Other"
            };
            groups.entry(bucket).or_default().push(file);
        }

        let mut lines = Vec::new();
        for label in ["Documentation", "Shell", "Crates", "Workspace", "Other"] {
            let items = groups.get(label).cloned().unwrap_or_default();
            if items.is_empty() {
                continue;
            }
            lines.push(format!("- {label} ({})", items.len()));
            for item in items.into_iter().take(12) {
                lines.push(format!("  - {item}"));
            }
        }

        Ok(lines.join("\n"))
    }
}

fn issue_directive_only_line(line: &str) -> bool {
    let Ok(regex) = &*ISSUE_DIRECTIVE_EVENT_REGEX else {
        return false;
    };

    regex
        .find(line)
        .is_some_and(|matched| matched.start() == 0 && matched.end() == line.len())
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
