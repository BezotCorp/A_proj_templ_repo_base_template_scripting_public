use crate::directives::AutomationKeywords;
use crate::regex::{ISSUE_DIRECTIVE_EVENT_REGEX, compiled};

pub(crate) struct DirectiveEvent {
    keyword: AutomationKeywords,
    rejected: bool,
    issue: String,
}

impl DirectiveEvent {
    pub(crate) fn parse_all(payload: &str) -> Result<Vec<Self>, String> {
        let regex = compiled(&ISSUE_DIRECTIVE_EVENT_REGEX, "Issue directive event")?;
        let mut events = Vec::new();

        for capture in regex.captures_iter(payload) {
            let keyword = capture
                .get(1)
                .and_then(|value| AutomationKeywords::parse(value.as_str()))
                .ok_or_else(|| "Invalid issue directive keyword.".to_string())?;

            let reference = capture
                .get(3)
                .ok_or_else(|| "Missing issue directive reference.".to_string())?
                .as_str();

            let number = reference
                .trim_start_matches('#')
                .parse::<u64>()
                .map_err(|error| format!("Invalid issue reference {reference}: {error}"))?;

            events.push(Self {
                keyword,
                rejected: capture.get(2).is_some(),
                issue: format!("#{number}"),
            });
        }

        Ok(events)
    }

    pub(crate) fn keyword(&self) -> AutomationKeywords {
        self.keyword
    }

    pub(crate) fn is_rejected(&self) -> bool {
        self.rejected
    }

    pub(crate) fn issue(&self) -> &str {
        &self.issue
    }
}
