use std::collections::{HashMap, HashSet};

use crate::commands::{
    GitCli, PrSyncChangeFootprintSection, PrSyncContext, PrSyncIssueOutcomesSection,
    PullRequestCommit,
};
use crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX;

pub(crate) struct PrSyncBodySections;

impl PrSyncBodySections {
    pub(crate) fn build_issue_outcomes_section(context: &PrSyncContext) -> Result<String, String> {
        PrSyncIssueOutcomesSection::build(context)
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
        PrSyncChangeFootprintSection::build(context, git)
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
