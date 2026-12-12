use crate::automation_context::AutomationContext;
use crate::automation_keywords::AutomationKeywords;
use crate::defaults::DIRECTIVE_EVENT_REGEX_ERROR;
use crate::directive_decision::DirectiveDecision;
use crate::regex::{ISSUE_DIRECTIVE_EVENT_REGEX, SOURCE_BRANCH_REGEX};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct DirectiveScan {
    explicit: BTreeMap<String, DirectiveDecision>,
    inferred: BTreeMap<String, DirectiveDecision>,
    closing: BTreeSet<String>,
    reopening: BTreeSet<String>,
    source_branch_count: usize,
}

impl DirectiveScan {
    pub(crate) fn allows_inference(&self) -> bool {
        self.source_branch_count <= 1
    }

    pub(crate) fn explicit(&self, issue: &str) -> Option<DirectiveDecision> {
        self.explicit.get(issue).copied()
    }

    pub(crate) fn inferred(&self, issue: &str) -> Option<DirectiveDecision> {
        self.inferred.get(issue).copied()
    }

    pub(crate) fn new(context: &AutomationContext) -> Result<Self, String> {
        let item = context.item()?;
        let commit_messages = item.commit_messages();
        let body_and_commit_payload = format!("{}\n{}", item.body(), commit_messages);
        let payload = format!("{}\n{}", item.metadata().title(), body_and_commit_payload);
        let event_regex = ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("{DIRECTIVE_EVENT_REGEX_ERROR}: {error}"))?;

        let explicit = AutomationKeywords::parse_directives(&payload)?
            .into_iter()
            .filter_map(|(issue, keyword)| {
                DirectiveDecision::from_keyword(keyword).map(|decision| (issue, decision))
            })
            .collect::<BTreeMap<_, _>>();

        let (closing, reopening) = Self::collect_events(event_regex, &payload);
        let inferred = Self::collect_inferred_decisions(event_regex, &body_and_commit_payload);

        Ok(Self {
            explicit,
            inferred,
            closing,
            reopening,
            source_branch_count: Self::count_source_branches(&commit_messages)?,
        })
    }

    pub(crate) fn conflicting_issues(&self) -> Vec<String> {
        self.closing
            .intersection(&self.reopening)
            .cloned()
            .collect::<Vec<_>>()
    }

    fn collect_events(regex: &Regex, payload: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let mut closing = BTreeSet::new();
        let mut reopening = BTreeSet::new();

        for capture in regex.captures_iter(payload) {
            let action = capture
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let rejected = capture.get(2).is_some();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or_default();

            if issue.is_empty() {
                continue;
            }

            match AutomationKeywords::parse(&action) {
                Some(action) if action.is_closing_action() && !rejected => {
                    closing.insert(issue.to_string());
                }
                Some(action) if action.is_reopening_action() && !rejected => {
                    reopening.insert(issue.to_string());
                }
                Some(AutomationKeywords::CancelCloses) => {
                    closing.remove(issue);
                }
                _ => {}
            }
        }

        (closing, reopening)
    }

    fn collect_inferred_decisions(
        regex: &Regex,
        payload: &str,
    ) -> BTreeMap<String, DirectiveDecision> {
        let mut inferred = BTreeMap::new();

        for capture in regex.captures_iter(payload) {
            let action = capture
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or_default();

            if issue.is_empty() {
                continue;
            }

            match AutomationKeywords::parse(&action) {
                Some(action) if action.is_closing_action() => {
                    inferred.insert(issue.to_string(), DirectiveDecision::Close);
                }
                Some(action) if action.is_reopening_action() => {
                    inferred.insert(issue.to_string(), DirectiveDecision::Reopen);
                }
                Some(AutomationKeywords::CancelCloses)
                    if inferred.get(issue) == Some(&DirectiveDecision::Close) =>
                {
                    inferred.remove(issue);
                }
                _ => {}
            }
        }

        inferred
    }

    fn count_source_branches(commit_messages: &str) -> Result<usize, String> {
        let source_branch_regex = SOURCE_BRANCH_REGEX
            .as_ref()
            .map_err(|error| format!("Source branch regex failed: {error}"))?;
        let branches = source_branch_regex
            .captures_iter(commit_messages)
            .filter_map(|capture| capture.get(1))
            .map(|value| value.as_str().trim().to_string())
            .filter(|value| !value.is_empty())
            .collect::<BTreeSet<_>>();

        Ok(if branches.is_empty() {
            1
        } else {
            branches.len()
        })
    }
}
