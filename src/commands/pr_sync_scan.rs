use std::collections::HashMap;

use crate::commands::{
    PrSyncDirectiveFacts, PrSyncIssueSnapshot, ReferenceNumber, pr_directive::ParsedPrDirectives,
};

pub(crate) struct PrSyncScan {
    #[allow(dead_code)]
    pub(crate) commit_messages_text: String,
    #[allow(dead_code)]
    pub(crate) payload: String,
    #[allow(dead_code)]
    pub(crate) body_and_commit_payload: String,
    pub(crate) directives: ParsedPrDirectives,
    pub(crate) directive_facts: PrSyncDirectiveFacts,
    pub(crate) part_of_refs: Vec<ReferenceNumber>,
    pub(crate) closing_refs: Vec<ReferenceNumber>,
    pub(crate) reopening_refs: Vec<ReferenceNumber>,
    pub(crate) touched_issues: HashMap<String, PrSyncIssueSnapshot>,
}
