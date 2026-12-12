use std::collections::HashMap;

use crate::regex::{DIRECTIVE_DECISION_REGEX, ISSUE_DIRECTIVE_EVENT_REGEX};

const CLOSE_KEY: &str = "Closes";
const REOPEN_KEY: &str = "Reopen";
const CANCEL_CLOSES_KEY: &str = "Cancel-closes";
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum AutomationKeywords {
    Closes,
    Reopen,
    CancelCloses,
}

impl AutomationKeywords {
    pub(crate) fn as_str(&self) -> &'static str {
        match *self {
            Self::Closes => CLOSE_KEY,
            Self::Reopen => REOPEN_KEY,
            Self::CancelCloses => CANCEL_CLOSES_KEY,
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "close" | "closes" | "fixes" => Some(Self::Closes),
            "reopen" | "reopens" => Some(Self::Reopen),
            "cancel-closes" => Some(Self::CancelCloses),
            _ => None,
        }
    }

    pub(crate) fn is_closing_action(&self) -> bool {
        matches!(self, AutomationKeywords::Closes)
    }

    pub(crate) fn is_reopening_action(&self) -> bool {
        matches!(self, AutomationKeywords::Reopen)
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
            if !issue.is_empty()
                && let Some(keyword) = decision
            {
                explicit.insert(issue, keyword);
            }
        }

        for capture in event_re.captures_iter(payload) {
            let action = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
            let _rejected = capture.get(2).is_some();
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
