use std::collections::HashMap;

use crate::{
    commands::PrSyncContext,
    regex::{DIRECTIVE_DECISION_REGEX, ISSUE_DIRECTIVE_EVENT_REGEX},
};

const CLOSE_KEY: &str = "Closes";
const REOPEN_KEY: &str = "Reopen";
const CANCEL_CLOSES_KEY: &str = "Cancel-closes";
const DONE_IN_DEV_LABEL: &str = "done-in-dev";
const REJECTED_KEY: &str = "Rejected";
const AUTOMATION_FAILED_LABEL: &str = "automation-failed";

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum AutomationKeywords {
    Closes,
    Reopen,
    CancelCloses,
    DoneInDev,
    Rejected,
    AutomationFailedLabel,
}

impl AutomationKeywords {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            AutomationKeywords::Closes => CLOSE_KEY,
            AutomationKeywords::Reopen => REOPEN_KEY,
            AutomationKeywords::CancelCloses => CANCEL_CLOSES_KEY,
            AutomationKeywords::DoneInDev => DONE_IN_DEV_LABEL,
            AutomationKeywords::Rejected => REJECTED_KEY,
            AutomationKeywords::AutomationFailedLabel => AUTOMATION_FAILED_LABEL,
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            CLOSE_KEY => Some(Self::Closes),
            REOPEN_KEY => Some(Self::Reopen),
            CANCEL_CLOSES_KEY => Some(Self::CancelCloses),
            REJECTED_KEY => Some(Self::Rejected),
            _ => None,
        }
    }

    pub(crate) fn is_closing_action(&self) -> bool {
        matches!(self, AutomationKeywords::Closes)
    }

    pub(crate) fn is_reopening_action(&self) -> bool {
        matches!(self, AutomationKeywords::Reopen)
    }

    pub(crate) fn resolve_issue_state_decision(
        context: &PrSyncContext,
        issue: &str,
    ) -> Option<Self> {
        let snapshot = context.issue_snapshot(issue)?;

        if snapshot.is_closed() {
            return Some(Self::Reopen);
        }

        if snapshot.has_done_in_dev_label {
            return Some(Self::Reopen);
        }

        if snapshot.is_open() {
            return Some(Self::Closes);
        }

        None
    }

    pub(crate) fn parse_directives(payload: &str) -> Result<HashMap<String, Self>, String> {
        let directive_re = DIRECTIVE_DECISION_REGEX
            .as_ref()
            .map_err(|error| format!("Directive regex failed: {error}"))?;
        let event_re = ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("Event regex failed: {error}"))?;

        let mut explicit = HashMap::new();

        for capture in directive_re.captures_iter(payload) {
            let issue = capture.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let decision = capture.get(2).map(|m| m.as_str()).and_then(Self::parse);
            if !issue.is_empty() {
                if let Some(keyword) = decision {
                    explicit.insert(issue, keyword);
                }
            }
        }

        for capture in event_re.captures_iter(payload) {
            let action = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
            let rejected = capture.get(2).is_some();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or("").to_string();

            if issue.is_empty() {
                continue;
            }

            match action {
                action if action == Self::CancelCloses.as_str() => {
                    explicit.remove(&issue);
                }
                _ => {}
            }
        }

        Ok(explicit)
    }
}
