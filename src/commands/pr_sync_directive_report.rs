use regex::Regex;

use crate::commands::{
    DataSource, DirectiveConflict, DirectiveDecision, DirectiveResolution, ManagedBodyBlock,
    PrSyncContext,
};
use crate::defaults;

pub(crate) struct PrSyncDirectiveReport {
    pub(crate) resolved: Vec<DirectiveResolution>,
    pub(crate) unresolved: Vec<DirectiveConflict>,
}

impl PrSyncDirectiveReport {
    pub(crate) fn build(context: &PrSyncContext) -> Result<Self, String> {
        let explicit_decision = context.directives().explicit.clone();
        let allow_inferred = context.source_branch_count() <= 1;
        let conflicting = context.conflicting_issue_numbers().to_vec();

        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in conflicting {
            if let Some(decision) = explicit_decision.get(&issue) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision: *decision,
                    origin: DataSource::ExplicitDirective,
                });
            } else if let Some(decision) = Self::resolve_issue_state_decision(context, &issue) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision,
                    origin: DataSource::IssueState,
                });
            } else if allow_inferred {
                if let Some(decision) = context.inferred_decisions().get(&issue) {
                    resolved.push(DirectiveResolution {
                        issue,
                        decision: *decision,
                        origin: DataSource::InferredFromLatestDirective,
                    });
                }
            } else {
                unresolved.push(DirectiveConflict {
                    issue,
                    reason: defaults::CLOSES_REOPEN_DETECTED_ACROSS_MULTIPLE_SOURCE_BRANCHES,
                });
            }
        }

        if allow_inferred {
            for issue in context.conflicting_issue_numbers() {
                let already_recorded = resolved.iter().any(|entry| &entry.issue == issue)
                    || unresolved.iter().any(|entry| &entry.issue == issue);
                if !already_recorded {
                    unresolved.push(DirectiveConflict {
                        issue: issue.clone(),
                        reason: defaults::CLOSES_REOPEN_DETECTED_WITHOUT_EXPLICIT_DECISION,
                    });
                }
            }
        }

        Ok(Self {
            resolved,
            unresolved,
        })
    }

    pub(crate) fn update_body(&self, pr_body: &str) -> String {
        let mut updated_body = pr_body.to_string();

        for issue in self
            .resolved
            .iter()
            .filter(|entry| entry.decision == DirectiveDecision::Close)
            .map(|entry| entry.issue.as_str())
        {
            updated_body = reject_reopen_issue(&updated_body, issue);
        }

        let clean_body = remove_conflict_block(&updated_body);
        let conflict_block = self.build_conflict_block();

        if conflict_block.is_empty() {
            clean_body
        } else {
            format!("{clean_body}\n\n{conflict_block}\n")
        }
    }

    fn resolve_issue_state_decision(
        context: &PrSyncContext,
        issue: &str,
    ) -> Option<DirectiveDecision> {
        let snapshot = context.issue_snapshot(issue)?;

        if snapshot.is_closed() {
            return Some(DirectiveDecision::Reopen);
        }

        if snapshot.has_done_in_dev_label {
            return Some(DirectiveDecision::Reopen);
        }

        if snapshot.is_open() {
            return Some(DirectiveDecision::Close);
        }

        None
    }

    fn build_conflict_block(&self) -> String {
        if self.resolved.is_empty() && self.unresolved.is_empty() {
            return String::new();
        }

        let mut lines = vec![
            defaults::START_MARKER.to_string(),
            "### Issue Directive Decisions".to_string(),
        ];

        if !self.resolved.is_empty() {
            lines.push(String::new());
            lines.push("Resolved decisions:".to_string());
            for entry in &self.resolved {
                lines.push(format!(
                    "- {} => {} ({})",
                    entry.issue,
                    entry.decision.as_str(),
                    entry.origin.as_str()
                ));
            }
        }

        if !self.unresolved.is_empty() {
            lines.push(String::new());
            lines.push("❌ Unresolved conflicts (merge blocked):".to_string());
            for entry in &self.unresolved {
                lines.push(format!("- {}: {}", entry.issue, entry.reason));
            }
            lines.push(String::new());
            lines.push("Required decision format:".to_string());
            lines.push("- `Directive Decision: #<issue> => close`".to_string());
            lines.push("- `Directive Decision: #<issue> => reopen`".to_string());
        }

        lines.push(defaults::END_MARKER.to_string());
        lines.join("\n")
    }
}

fn reject_reopen_issue(body: &str, issue: &str) -> String {
    let regex = Regex::new(&format!(
        r"(?i)\b(reopen|reopens)\b(\s+)(rejected\s+)?([^\s]*{})\b",
        regex::escape(issue)
    ))
    .expect("reopen reject regex must compile");

    regex
        .replace_all(body, |captures: &regex::Captures<'_>| {
            let keyword = captures.get(1).map(|m| m.as_str()).unwrap_or("reopen");
            let whitespace = captures.get(2).map(|m| m.as_str()).unwrap_or(" ");
            let reference = captures.get(4).map(|m| m.as_str()).unwrap_or(issue);
            format!("{keyword}{whitespace}rejected {reference}")
        })
        .to_string()
}

fn remove_conflict_block(body: &str) -> String {
    ManagedBodyBlock::remove(body, defaults::START_MARKER, defaults::END_MARKER)
}
