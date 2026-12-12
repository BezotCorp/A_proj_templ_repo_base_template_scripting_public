use crate::constants::LABEL_DONE_IN_DEV;
use std::collections::BTreeMap;

use crate::directives::{AutomationKeywords, DirectiveEvent};
use crate::records::IssueRecord;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum DirectiveDecision {
    Close,
    Reopen,
}

impl DirectiveDecision {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Reopen => "reopen",
        }
    }

    pub(crate) fn from_keyword(keyword: AutomationKeywords) -> Option<Self> {
        match keyword {
            AutomationKeywords::Closes => Some(Self::Close),
            AutomationKeywords::Reopen => Some(Self::Reopen),
            AutomationKeywords::CancelCloses => None,
        }
    }
    /// The decision each issue ends up with when only the last directive counts and a
    /// cancellation withdraws a pending close.
    pub(crate) fn infer(events: &[DirectiveEvent]) -> BTreeMap<String, Self> {
        let mut inferred = BTreeMap::new();

        for event in events {
            let keyword = event.keyword();
            if keyword.is_closing_action() {
                inferred.insert(event.issue().to_string(), Self::Close);
            } else if keyword.is_reopening_action() {
                inferred.insert(event.issue().to_string(), Self::Reopen);
            } else if keyword.is_cancellation() && inferred.get(event.issue()) == Some(&Self::Close)
            {
                inferred.remove(event.issue());
            }
        }

        inferred
    }

    pub(crate) fn from_issue_state(issue: &IssueRecord) -> Self {
        let metadata = issue.metadata();
        if !metadata.is_open() || metadata.has_label(LABEL_DONE_IN_DEV) {
            Self::Reopen
        } else {
            Self::Close
        }
    }
}
