use std::collections::BTreeSet;

use crate::directives::DirectiveEvent;

/// The issues a text closes and reopens once cancellations and rejections are applied.
#[derive(Default)]
pub(crate) struct IssueOutcomes {
    closing: BTreeSet<String>,
    reopening: BTreeSet<String>,
}

impl IssueOutcomes {
    pub(crate) fn from_events(events: &[DirectiveEvent]) -> Self {
        let mut outcomes = Self::default();

        for event in events {
            let keyword = event.keyword();
            if keyword.is_closing_action() && !event.is_rejected() {
                outcomes.closing.insert(event.issue().to_string());
            } else if keyword.is_reopening_action() && !event.is_rejected() {
                outcomes.reopening.insert(event.issue().to_string());
            } else if keyword.is_cancellation() {
                outcomes.closing.remove(event.issue());
            }
        }

        outcomes
    }

    pub(crate) fn closing(&self) -> &BTreeSet<String> {
        &self.closing
    }

    pub(crate) fn reopening(&self) -> &BTreeSet<String> {
        &self.reopening
    }

    /// Issues that are both closed and reopened.
    pub(crate) fn conflicting(&self) -> Vec<String> {
        self.closing
            .intersection(&self.reopening)
            .cloned()
            .collect()
    }
}
