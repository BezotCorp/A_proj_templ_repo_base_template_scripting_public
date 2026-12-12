use crate::directives::AutomationKeywords;
use crate::regex::{ISSUE_DIRECTIVE_EVENT_REGEX, compiled};

/// One `<keyword> #issue` mention found in a text.
pub(crate) struct DirectiveEvent {
    keyword: AutomationKeywords,
    /// The mention is explicitly negated and must not count as a directive.
    rejected: bool,
    issue: String,
}

impl DirectiveEvent {
    /// Every recognised directive mention of `payload`, in order of appearance.
    pub(crate) fn parse_all(payload: &str) -> Result<Vec<Self>, String> {
        let regex = compiled(&ISSUE_DIRECTIVE_EVENT_REGEX, "Issue directive event")?;

        Ok(regex
            .captures_iter(payload)
            .filter_map(|capture| {
                // The pattern guarantees a known keyword and an `#<digits>` issue reference;
                // should it ever not hold, the mention is skipped rather than blocking the run.
                let event = capture
                    .get(1)
                    .zip(capture.get(3))
                    .and_then(|(keyword, issue)| {
                        Some(Self {
                            keyword: AutomationKeywords::parse(keyword.as_str())?,
                            rejected: capture.get(2).is_some(),
                            issue: issue.as_str().to_string(),
                        })
                    });
                if event.is_none() {
                    eprintln!("Ignoring unreadable directive '{}'.", &capture[0]);
                }
                event
            })
            .collect())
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
