use std::collections::{HashMap, HashSet};

use regex::Regex;

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{DirectiveDecision, PrSyncDirectiveFacts};
use crate::defaults;

pub(crate) struct PrSyncDirectiveFactsCollector;

impl PrSyncDirectiveFactsCollector {
    pub(crate) fn collect(
        commit_messages_text: &str,
        body_and_commit_payload: &str,
        directives: &ParsedPrDirectives,
    ) -> Result<PrSyncDirectiveFacts, String> {
        let mut conflicting_issue_numbers = directives
            .closing
            .intersection(&directives.reopening)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut conflicting_issue_numbers);

        let mut close_only_issue_numbers = directives
            .closing
            .difference(&directives.reopening)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut close_only_issue_numbers);

        let mut reopen_only_issue_numbers = directives
            .reopening
            .difference(&directives.closing)
            .cloned()
            .collect::<Vec<_>>();
        Self::sort_issue_numbers(&mut reopen_only_issue_numbers);

        Ok(PrSyncDirectiveFacts {
            source_branch_count: Self::count_source_branches(commit_messages_text),
            conflicting_issue_numbers,
            close_only_issue_numbers,
            reopen_only_issue_numbers,
            inferred_decisions: Self::collect_inferred_decisions(body_and_commit_payload)?,
        })
    }

    fn count_source_branches(commit_messages: &str) -> usize {
        let regex = Regex::new(r"(?m)^Merge pull request #[0-9]+ from [^/]+/(.+)$")
            .expect("source branch regex must compile");
        let mut branches = HashSet::new();

        for capture in regex.captures_iter(commit_messages) {
            let value = capture.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            if !value.is_empty() {
                branches.insert(value.to_string());
            }
        }

        if branches.is_empty() {
            1
        } else {
            branches.len()
        }
    }

    fn sort_issue_numbers(issue_numbers: &mut [String]) {
        issue_numbers.sort_by_key(|issue| {
            issue
                .trim_start_matches(defaults::PREFIX_ISSUE_AND_PR)
                .parse::<u64>()
                .unwrap_or(0)
        });
    }

    fn collect_inferred_decisions(
        body_and_commit_payload: &str,
    ) -> Result<HashMap<String, DirectiveDecision>, String> {
        let mut inferred_decisions = HashMap::new();
        let event_re = crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("event regex compile error: {error}"))?;

        for capture in event_re.captures_iter(body_and_commit_payload) {
            let action = capture
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let issue = capture.get(3).map(|m| m.as_str()).unwrap_or("").to_string();

            if issue.is_empty() {
                continue;
            }

            match action.as_str() {
                "closes" | "fixes" => {
                    inferred_decisions.insert(issue, DirectiveDecision::Close);
                }
                "reopen" | "reopens" => {
                    inferred_decisions.insert(issue, DirectiveDecision::Reopen);
                }
                "cancel-closes" => {
                    if inferred_decisions.get(&issue) == Some(&DirectiveDecision::Close) {
                        inferred_decisions.remove(&issue);
                    }
                }
                _ => {}
            }
        }

        Ok(inferred_decisions)
    }
}
