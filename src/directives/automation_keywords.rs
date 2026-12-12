use std::collections::HashMap;

use crate::directives::DirectiveEvent;
use crate::regex::{DIRECTIVE_DECISION_REGEX, compiled};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum AutomationKeywords {
    Closes,
    Reopen,
    CancelCloses,
}

impl AutomationKeywords {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "close" | "closes" | "fixes" => Some(Self::Closes),
            "reopen" | "reopens" => Some(Self::Reopen),
            "cancel-closes" => Some(Self::CancelCloses),
            _ => None,
        }
    }

    pub(crate) fn is_closing_action(&self) -> bool {
        matches!(self, Self::Closes)
    }

    pub(crate) fn is_reopening_action(&self) -> bool {
        matches!(self, Self::Reopen)
    }

    pub(crate) fn is_cancellation(&self) -> bool {
        matches!(self, Self::CancelCloses)
    }

    pub(crate) fn parse_directives(payload: &str) -> Result<HashMap<String, Self>, String> {
        let directive_re = compiled(&DIRECTIVE_DECISION_REGEX, "Directive")?;

        let mut explicit = HashMap::new();

        for capture in directive_re.captures_iter(payload) {
            // The pattern guarantees an `#<digits>` issue and a `close`/`reopen` decision;
            // should it ever not hold, the directive is skipped rather than blocking the run.
            let (Some(issue), Some(keyword)) = (
                capture.get(1),
                capture.get(2).and_then(|found| Self::parse(found.as_str())),
            ) else {
                eprintln!("Ignoring unreadable directive '{}'.", &capture[0]);
                continue;
            };
            explicit.insert(issue.as_str().to_string(), keyword);
        }

        for event in DirectiveEvent::parse_all(payload)? {
            if event.keyword().is_cancellation() {
                explicit.remove(event.issue());
            }
        }

        Ok(explicit)
    }
}
