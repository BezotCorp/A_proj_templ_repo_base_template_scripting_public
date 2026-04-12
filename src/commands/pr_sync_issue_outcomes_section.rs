use crate::commands::{PrSyncContext, PrSyncDirectiveReport};

pub(crate) struct PrSyncIssueOutcomesSection;

impl PrSyncIssueOutcomesSection {
    pub(crate) fn build(context: &PrSyncContext) -> Result<String, String> {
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
}
