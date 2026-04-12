use std::collections::{HashMap, HashSet};

use regex::Regex;

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{
    DirectiveDecision, GitHubCli, PrDirective, PrSyncDirectiveFacts, PrSyncIssueSnapshot,
    PrSyncScan, PullRequestCommit, ReferenceNumber, ReferenceText,
};
use crate::defaults;

pub(crate) struct PrSyncScanCollector;

impl PrSyncScanCollector {
    pub(crate) fn collect(
        github: &GitHubCli,
        repo: &str,
        title: &str,
        body: &str,
        commits: Vec<PullRequestCommit>,
    ) -> Result<(Vec<PullRequestCommit>, PrSyncScan), String> {
        let commit_messages_text = commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let payload = ReferenceText::build_payload(&[title, body, &commit_messages_text]);
        let body_and_commit_payload = ReferenceText::build_payload(&[body, &commit_messages_text]);
        let directives = PrDirective::parse(&payload)?;
        let directive_facts = Self::collect_directive_facts(
            &commit_messages_text,
            &body_and_commit_payload,
            &directives,
        )?;
        let part_of_refs = Self::collect_issue_refs(&payload, |line| {
            line.to_ascii_lowercase().contains("part of")
        });
        let closing_refs = Self::collect_issue_refs(&payload, |line| {
            let lowered = line.to_ascii_lowercase();
            lowered.contains("closes") || lowered.contains("fixes")
        });
        let reopening_refs = Self::collect_issue_refs(&payload, |line| {
            line.to_ascii_lowercase().contains("reopen")
        });
        let touched_issue_numbers = Self::collect_touched_issue_numbers(
            &part_of_refs,
            &closing_refs,
            &reopening_refs,
            &directives,
        );
        let touched_issues = Self::collect_issue_snapshots(github, repo, &touched_issue_numbers)?;

        Ok((
            commits,
            PrSyncScan {
                commit_messages_text,
                payload,
                body_and_commit_payload,
                directives,
                directive_facts,
                part_of_refs,
                closing_refs,
                reopening_refs,
                touched_issues,
            },
        ))
    }

    fn collect_issue_refs<F>(payload: &str, predicate: F) -> Vec<ReferenceNumber>
    where
        F: Fn(&str) -> bool,
    {
        ReferenceText::collect_issue_references(payload.lines(), predicate)
    }

    fn collect_touched_issue_numbers(
        part_of_refs: &[ReferenceNumber],
        closing_refs: &[ReferenceNumber],
        reopening_refs: &[ReferenceNumber],
        directives: &ParsedPrDirectives,
    ) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut numbers = Vec::new();

        for issue in part_of_refs
            .iter()
            .chain(closing_refs.iter())
            .chain(reopening_refs.iter())
        {
            let number = issue.as_string();
            if seen.insert(number.clone()) {
                numbers.push(number);
            }
        }

        for issue in directives.explicit.keys() {
            if seen.insert(issue.clone()) {
                numbers.push(issue.clone());
            }
        }

        numbers
    }

    fn collect_issue_snapshots(
        github: &GitHubCli,
        repo: &str,
        issue_numbers: &[String],
    ) -> Result<HashMap<String, PrSyncIssueSnapshot>, String> {
        let mut touched_issues = HashMap::new();

        for issue_number in issue_numbers {
            let Some(details) = github.read_issue_details(repo, issue_number)? else {
                continue;
            };
            let has_done_in_dev_label = details
                .labels
                .iter()
                .any(|label| label == defaults::DONE_IN_DEV_LABEL);

            touched_issues.insert(
                issue_number.clone(),
                PrSyncIssueSnapshot {
                    number: issue_number.clone(),
                    details,
                    has_done_in_dev_label,
                },
            );
        }

        Ok(touched_issues)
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

    fn collect_directive_facts(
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
}
