use std::collections::BTreeMap;

use crate::regex::{DIRECTIVE_DECISION_REGEX, compiled};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AutomationKeywords {
    Closes,
    Reopen,
}

impl AutomationKeywords {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "closes" => Some(Self::Closes),
            "reopen" => Some(Self::Reopen),
            _ => None,
        }
    }

    pub(crate) fn is_closing_action(self) -> bool {
        self == Self::Closes
    }

    pub(crate) fn is_reopening_action(self) -> bool {
        self == Self::Reopen
    }

    pub(crate) fn parse_directives(payload: &str) -> Result<BTreeMap<String, Self>, String> {
        let pattern = compiled(&DIRECTIVE_DECISION_REGEX, "Directive decision")?;
        let mut decisions = BTreeMap::new();

        for capture in pattern.captures_iter(payload) {
            let issue = capture
                .get(1)
                .ok_or_else(|| "Missing issue in directive decision.".to_string())?
                .as_str();

            let number = issue
                .trim_start_matches('#')
                .parse::<u64>()
                .map_err(|error| format!("Invalid issue {issue}: {error}"))?;

            let keyword = capture
                .get(2)
                .ok_or_else(|| "Missing directive decision.".to_string())?
                .as_str();

            let decision = match keyword.to_ascii_lowercase().as_str() {
                "close" => Self::Closes,
                "reopen" => Self::Reopen,
                _ => return Err(format!("Invalid directive decision for {issue}.")),
            };

            if decisions
                .insert(format!("#{number}"), decision)
                .is_some_and(|previous| previous != decision)
            {
                return Err(format!(
                    "Contradictory explicit directive decisions for {issue}."
                ));
            }
        }

        Ok(decisions)
    }
}
