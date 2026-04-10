use std::collections::HashMap;

use crate::commands::DirectiveDecision;

pub(crate) struct PrSyncDirectiveFacts {
    pub(crate) source_branch_count: usize,
    pub(crate) conflicting_issue_numbers: Vec<String>,
    pub(crate) close_only_issue_numbers: Vec<String>,
    pub(crate) reopen_only_issue_numbers: Vec<String>,
    pub(crate) inferred_decisions: HashMap<String, DirectiveDecision>,
}
