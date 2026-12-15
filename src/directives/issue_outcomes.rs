use std::collections::BTreeSet;

use crate::directives::{DirectiveDecision, DirectiveEvent};

#[derive(Default)]
pub(crate) struct IssueOutcomes {
    closing: BTreeSet<String>,
    reopening: BTreeSet<String>,
}

impl IssueOutcomes {
    pub(crate) fn from_events(events: &[DirectiveEvent]) -> Self {
        let mut outcomes = Self::default();

        for event in events.iter().filter(|event| !event.is_rejected()) {
            if event.keyword().is_closing_action() {
                outcomes.closing.insert(event.issue().to_string());
            } else if event.keyword().is_reopening_action() {
                outcomes.reopening.insert(event.issue().to_string());
            }
        }

        outcomes
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.closing.extend(other.closing);
        self.reopening.extend(other.reopening);
    }

    pub(crate) fn decide(&mut self, issue: &str, decision: DirectiveDecision) {
        self.exclude(issue);

        match decision {
            DirectiveDecision::Close => {
                self.closing.insert(issue.to_string());
            }
            DirectiveDecision::Reopen => {
                self.reopening.insert(issue.to_string());
            }
        }
    }

    pub(crate) fn exclude(&mut self, issue: &str) {
        self.closing.remove(issue);
        self.reopening.remove(issue);
    }

    pub(crate) fn closing(&self) -> &BTreeSet<String> {
        &self.closing
    }

    pub(crate) fn reopening(&self) -> &BTreeSet<String> {
        &self.reopening
    }

    pub(crate) fn conflicting(&self) -> Vec<String> {
        self.closing
            .intersection(&self.reopening)
            .cloned()
            .collect()
    }
}
