use serde::{Deserialize, Serialize};

use crate::directives::{DecisionOrigin, DirectiveDecision};
use crate::records::IssueRecord;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct IssueConflictBaseline {
    source_commits: Vec<String>,
    initially_open: bool,
    initial_labels: BTreeSet<String>,
}

impl IssueConflictBaseline {
    pub(crate) fn capture(issue: &IssueRecord, mut source_commits: Vec<String>) -> Self {
        source_commits.sort();
        source_commits.dedup();

        Self {
            source_commits,
            initially_open: issue.metadata().is_open(),
            initial_labels: issue.metadata().labels().iter().cloned().collect(),
        }
    }

    pub(crate) fn matches(&self, source_commits: &[String]) -> bool {
        self.source_commits == source_commits
    }

    pub(crate) fn matches_source_of(&self, other: &Self) -> bool {
        self.source_commits == other.source_commits
    }

    pub(crate) fn resolution(
        &self,
        development_label: &str,
    ) -> (DirectiveDecision, DecisionOrigin) {
        if !self.initially_open {
            (DirectiveDecision::Reopen, DecisionOrigin::PreviouslyClosed)
        } else if self.initial_labels.contains(development_label) {
            (
                DirectiveDecision::Reopen,
                DecisionOrigin::PreviouslyDoneInDev,
            )
        } else {
            (DirectiveDecision::Close, DecisionOrigin::PreviouslyOpen)
        }
    }
}
