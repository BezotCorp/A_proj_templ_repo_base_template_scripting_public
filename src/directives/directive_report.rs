use std::collections::BTreeMap;

use crate::automation::AutomationContext;
use crate::defaults::{
    CLOSE_DECISION_EXAMPLE, CLOSE_KEY, CLOSED_ISSUES_HEADING, DECISION_FORMAT_HEADING,
    DIRECTIVE_CONFLICT_GUARD_EVALUATED, DIRECTIVE_DECISIONS_HEADING, END_MARKER,
    GUARD_COMMENT_TITLE, GUARD_RESOLVED_MESSAGE, GUARD_UNRESOLVED_MESSAGE,
    NO_EXPLICIT_DECISION_REASON, REOPEN_DECISION_EXAMPLE, REOPEN_KEY, REOPENED_ISSUES_HEADING,
    RESOLVED_DECISIONS_HEADING, START_MARKER, UNRESOLVED_CONFLICTS_HEADING,
};
use crate::directives::{
    DirectiveConflict, DirectiveResolution, DirectiveScan, DirectiveSources, IssueOutcomes,
};
use crate::records::{CommitRecord, IssueConflictBaseline};

pub(crate) struct DirectiveReport {
    resolved: Vec<DirectiveResolution>,
    unresolved: Vec<DirectiveConflict>,
    outcomes: IssueOutcomes,
    inputs: String,
}

impl DirectiveReport {
    pub(crate) fn new(
        context: &AutomationContext,
        development_label: &str,
    ) -> Result<Self, String> {
        let item = context.item()?;

        if !item.commits_complete() {
            return Err("Complete commit data is required for directive resolution.".to_string());
        }

        Self::analyze(
            item.metadata().title(),
            item.body(),
            item.commits(),
            item.directive_conflicts(),
            development_label,
        )
    }

    pub(crate) fn analyze(
        title: &str,
        body: &str,
        commits: &[CommitRecord],
        baselines: &BTreeMap<String, IssueConflictBaseline>,
        development_label: &str,
    ) -> Result<Self, String> {
        let scan = DirectiveScan::collect(title, body, commits)?;
        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in scan.conflicting_issues() {
            if let Some((decision, origin)) = scan.resolve(&issue, baselines, development_label) {
                resolved.push(DirectiveResolution::new(issue, decision, origin));
            } else {
                unresolved.push(DirectiveConflict::new(issue, NO_EXPLICIT_DECISION_REASON));
            }
        }

        let (mut outcomes, inputs) = scan.into_parts();

        for entry in &resolved {
            outcomes.decide(entry.issue(), entry.decision());
        }

        for entry in &unresolved {
            outcomes.exclude(entry.issue());
        }

        Ok(Self {
            resolved,
            unresolved,
            outcomes,
            inputs,
        })
    }

    pub(crate) fn has_unresolved(&self) -> bool {
        !self.unresolved.is_empty()
    }

    pub(crate) fn actionable(&self) -> Result<&IssueOutcomes, String> {
        if self.has_unresolved() {
            let issues = self
                .unresolved
                .iter()
                .map(DirectiveConflict::issue)
                .collect::<Vec<_>>()
                .join(", ");

            return Err(format!("Unresolved issue directives: {issues}."));
        }

        Ok(&self.outcomes)
    }

    pub(crate) fn render_outcomes(&self) -> String {
        let mut sections = Vec::new();

        for (heading, keyword, issues) in [
            (CLOSED_ISSUES_HEADING, CLOSE_KEY, self.outcomes.closing()),
            (
                REOPENED_ISSUES_HEADING,
                REOPEN_KEY,
                self.outcomes.reopening(),
            ),
        ] {
            if issues.is_empty() {
                continue;
            }

            let lines = issues
                .iter()
                .map(|issue| format!("- {keyword} {issue}"))
                .collect::<Vec<_>>()
                .join("\n");

            sections.push(format!("{heading}\n\n{lines}"));
        }

        let block = self.render_block();

        if !block.is_empty() {
            sections.push(block);
        }

        let inputs = DirectiveSources::render_inputs(&self.inputs);

        if !inputs.is_empty() {
            sections.push(inputs);
        }

        sections.join("\n\n")
    }

    fn render_block(&self) -> String {
        if self.resolved.is_empty() && self.unresolved.is_empty() {
            return String::new();
        }

        let mut lines = vec![
            START_MARKER.to_string(),
            DIRECTIVE_DECISIONS_HEADING.to_string(),
        ];

        if !self.resolved.is_empty() {
            lines.push(String::new());
            lines.push(RESOLVED_DECISIONS_HEADING.to_string());
            lines.push(String::new());
            lines.push("| Issue | Decision | Evidence |".to_string());
            lines.push("| --- | --- | --- |".to_string());

            for entry in &self.resolved {
                lines.push(format!(
                    "| {} | {} | {} |",
                    entry.issue(),
                    entry.decision().as_str(),
                    entry.origin().as_str(),
                ));
            }
        }

        if !self.unresolved.is_empty() {
            lines.push(String::new());
            lines.push(UNRESOLVED_CONFLICTS_HEADING.to_string());
            lines.push(String::new());
            lines.push("| Issue | Reason |".to_string());
            lines.push("| --- | --- |".to_string());

            for entry in &self.unresolved {
                lines.push(format!("| {} | {} |", entry.issue(), entry.reason(),));
            }

            lines.push(String::new());
            lines.push(DECISION_FORMAT_HEADING.to_string());
            lines.push(String::new());
            lines.push(CLOSE_DECISION_EXAMPLE.to_string());
            lines.push(REOPEN_DECISION_EXAMPLE.to_string());
        }

        lines.push(END_MARKER.to_string());
        lines.join("\n")
    }

    pub(crate) fn updated_body(&self, body: &str) -> Result<String, String> {
        let normalized = body.replace("\r\n", "\n");

        let updated = if DirectiveSources::generated(&normalized) {
            let start_marker = "\n### Issue Outcomes\n";
            let end_marker = "\n### Key Changes\n";

            let start = normalized
                .find(start_marker)
                .ok_or_else(|| "Missing issue outcomes heading.".to_string())?
                + start_marker.len();

            let end = normalized[start..]
                .find(end_marker)
                .map(|offset| start + offset)
                .ok_or_else(|| "Missing key changes heading.".to_string())?;

            format!(
                "{}\n{}\n{}",
                &normalized[..start],
                self.render_outcomes(),
                &normalized[end..],
            )
        } else {
            let cleaned = DirectiveSources::without_report(&normalized)?;
            let cleaned = cleaned.trim_end();
            let block = self.render_block();

            if block.is_empty() {
                cleaned.to_string()
            } else if cleaned.is_empty() {
                block
            } else {
                format!("{cleaned}\n\n{block}")
            }
        };

        if body.contains("\r\n") {
            Ok(updated.replace('\n', "\r\n"))
        } else {
            Ok(updated)
        }
    }

    pub(crate) fn comment_body(&self, pr_number: u64) -> Option<String> {
        let marker = Self::comment_marker(pr_number);

        if !self.unresolved.is_empty() {
            return Some(format!(
                "{marker}\n{DIRECTIVE_CONFLICT_GUARD_EVALUATED}{pr_number}.\n\n{GUARD_COMMENT_TITLE}\n\n{GUARD_UNRESOLVED_MESSAGE}"
            ));
        }

        if !self.resolved.is_empty() {
            return Some(format!(
                "{marker}\n{DIRECTIVE_CONFLICT_GUARD_EVALUATED}{pr_number}.\n\n{GUARD_COMMENT_TITLE}\n\n{GUARD_RESOLVED_MESSAGE}"
            ));
        }

        None
    }

    pub(crate) fn comment_marker(pr_number: u64) -> String {
        format!("<!-- directive-conflict-guard:{pr_number} -->")
    }
}
