use std::collections::{HashMap, HashSet};

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{GitHubCli, PrSyncIssueSnapshot, ReferenceNumber};
use crate::defaults;

pub(crate) struct PrSyncTouchedIssues;

impl PrSyncTouchedIssues {
    pub(crate) fn collect(
        github: &GitHubCli,
        repo: &str,
        part_of_refs: &[ReferenceNumber],
        closing_refs: &[ReferenceNumber],
        reopening_refs: &[ReferenceNumber],
        directives: &ParsedPrDirectives,
    ) -> Result<HashMap<String, PrSyncIssueSnapshot>, String> {
        let issue_numbers =
            Self::collect_issue_numbers(part_of_refs, closing_refs, reopening_refs, directives);
        let mut touched_issues = HashMap::new();

        for issue_number in issue_numbers {
            let Some(details) = github.read_issue_details(repo, &issue_number)? else {
                continue;
            };
            let has_done_in_dev_label = details
                .labels
                .iter()
                .any(|label| label == defaults::DONE_IN_DEV_LABEL);

            touched_issues.insert(
                issue_number.clone(),
                PrSyncIssueSnapshot {
                    number: issue_number,
                    details,
                    has_done_in_dev_label,
                },
            );
        }

        Ok(touched_issues)
    }

    fn collect_issue_numbers(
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
}
