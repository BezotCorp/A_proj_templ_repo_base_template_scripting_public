use crate::commands::{
    DataSource, DirectiveConflict, DirectiveDecision, DirectiveResolution, PrSyncContext,
};
use crate::defaults;

pub(crate) struct PrSyncDirectiveResolver;

impl PrSyncDirectiveResolver {
    pub(crate) fn resolve(
        context: &PrSyncContext,
    ) -> (Vec<DirectiveResolution>, Vec<DirectiveConflict>) {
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

        (resolved, unresolved)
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
}
