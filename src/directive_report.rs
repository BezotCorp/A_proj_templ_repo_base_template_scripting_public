use crate::automation_context::AutomationContext;
use crate::decision_origin::DecisionOrigin;
use crate::defaults::{
    CLOSE_DECISION_EXAMPLE, DECISION_FORMAT_HEADING, DIRECTIVE_CONFLICT_GUARD_EVALUATED,
    DIRECTIVE_DECISIONS_HEADING, END_MARKER, GUARD_COMMENT_TITLE, GUARD_RESOLVED_MESSAGE,
    GUARD_UNRESOLVED_MESSAGE, MULTI_SOURCE_BRANCH_REASON, NO_EXPLICIT_DECISION_REASON,
    REOPEN_DECISION_EXAMPLE, RESOLVED_DECISIONS_HEADING, START_MARKER,
    UNRESOLVED_CONFLICTS_HEADING,
};
use crate::directive_conflict::DirectiveConflict;
use crate::directive_decision::DirectiveDecision;
use crate::directive_resolution::DirectiveResolution;
use crate::directive_scan::DirectiveScan;
use regex::Regex;

pub(crate) struct DirectiveReport {
    resolved: Vec<DirectiveResolution>,
    unresolved: Vec<DirectiveConflict>,
}

impl DirectiveReport {
    pub(crate) fn has_unresolved(&self) -> bool {
        !self.unresolved.is_empty()
    }

    pub(crate) fn new(context: &AutomationContext) -> Result<Self, String> {
        let scan = DirectiveScan::new(context)?;
        let allow_inferred = scan.allows_inference();

        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in scan.conflicting_issues() {
            if let Some(decision) = scan.explicit(&issue) {
                resolved.push(DirectiveResolution::new(
                    issue,
                    decision,
                    DecisionOrigin::ExplicitDirective,
                ));
            } else if let Some(decision) = context
                .issue_ref(&issue)
                .map(DirectiveDecision::from_issue_state)
            {
                resolved.push(DirectiveResolution::new(
                    issue,
                    decision,
                    DecisionOrigin::IssueState,
                ));
            } else if allow_inferred {
                if let Some(decision) = scan.inferred(&issue) {
                    resolved.push(DirectiveResolution::new(
                        issue,
                        decision,
                        DecisionOrigin::InferredFromLatestDirective,
                    ));
                } else {
                    unresolved.push(DirectiveConflict::new(issue, NO_EXPLICIT_DECISION_REASON));
                }
            } else {
                unresolved.push(DirectiveConflict::new(issue, MULTI_SOURCE_BRANCH_REASON));
            }
        }

        Ok(Self {
            resolved,
            unresolved,
        })
    }

    pub(crate) fn updated_body(&self, body: &str) -> String {
        let mut updated = body.to_string();

        for issue in self
            .resolved
            .iter()
            .filter(|entry| entry.decision() == DirectiveDecision::Close)
            .map(|entry| entry.issue())
        {
            updated = Self::reject_reopen_issue(&updated, issue);
        }

        let cleaned = Self::remove_managed_block(&updated);
        let block = self.render_block();

        if block.is_empty() {
            cleaned
        } else if cleaned.is_empty() {
            block
        } else {
            format!("{cleaned}\n\n{block}\n")
        }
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
            for entry in &self.resolved {
                lines.push(format!(
                    "- {} => {} ({})",
                    entry.issue(),
                    entry.decision().as_str(),
                    entry.origin().as_str()
                ));
            }
        }

        if !self.unresolved.is_empty() {
            lines.push(String::new());
            lines.push(UNRESOLVED_CONFLICTS_HEADING.to_string());
            for entry in &self.unresolved {
                lines.push(format!("- {}: {}", entry.issue(), entry.reason()));
            }
            lines.push(String::new());
            lines.push(DECISION_FORMAT_HEADING.to_string());
            lines.push(CLOSE_DECISION_EXAMPLE.to_string());
            lines.push(REOPEN_DECISION_EXAMPLE.to_string());
        }

        lines.push(END_MARKER.to_string());
        lines.join("\n")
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

    fn reject_reopen_issue(body: &str, issue: &str) -> String {
        let regex = match Regex::new(&format!(
            r"(?i)\b(reopen|reopens)\b(\s+)(rejected\s+)?([^\s]*{})\b",
            regex::escape(issue)
        )) {
            Ok(regex) => regex,
            Err(_) => return body.to_string(),
        };

        regex
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let keyword = captures.get(1).map(|m| m.as_str()).unwrap_or("reopen");
                let whitespace = captures.get(2).map(|m| m.as_str()).unwrap_or(" ");
                let reference = captures.get(4).map(|m| m.as_str()).unwrap_or(issue);
                format!("{keyword}{whitespace}rejected {reference}")
            })
            .to_string()
    }

    fn remove_managed_block(body: &str) -> String {
        let regex = match Regex::new(&format!(
            r"\n?{}\n.*?\n{}\n?",
            regex::escape(START_MARKER),
            regex::escape(END_MARKER)
        )) {
            Ok(regex) => regex,
            Err(_) => return body.to_string(),
        };

        let mut cleaned = regex.replace(body, "").to_string();
        while cleaned.contains("\n\n\n") {
            cleaned = cleaned.replace("\n\n\n", "\n\n");
        }
        cleaned.trim_end_matches('\n').to_string()
    }

    pub(crate) fn comment_marker(pr_number: u64) -> String {
        format!("<!-- directive-conflict-guard:{pr_number} -->")
    }
}
