use crate::commands::{
    GitHubCli, PrDirective, PrSyncDirectiveFactsCollector, PrSyncScan, PrSyncTouchedIssues,
    PullRequestCommit, ReferenceNumber, ReferenceText,
};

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
        let directive_facts = PrSyncDirectiveFactsCollector::collect(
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
        let touched_issues = PrSyncTouchedIssues::collect(
            github,
            repo,
            &part_of_refs,
            &closing_refs,
            &reopening_refs,
            &directives,
        )?;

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
}
