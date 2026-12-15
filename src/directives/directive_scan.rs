use std::collections::BTreeMap;

use crate::directives::{
    AutomationKeywords, DecisionOrigin, DirectiveDecision, DirectiveEvent, DirectiveHistory,
    DirectiveSources, IssueOutcomes,
};
use crate::records::{CommitRecord, IssueConflictBaseline};

pub(crate) struct DirectiveScan {
    explicit: BTreeMap<String, DirectiveDecision>,
    history: DirectiveHistory,
    outcomes: IssueOutcomes,
    external: IssueOutcomes,
    inputs: String,
}

impl DirectiveScan {
    pub(crate) fn collect(
        title: &str,
        body: &str,
        commits: &[CommitRecord],
    ) -> Result<Self, String> {
        let inputs = DirectiveSources::inputs(body)?;
        let external_payload = format!("{title}\n{inputs}");

        let external_events = DirectiveEvent::parse_all(&external_payload)?;
        let external = IssueOutcomes::from_events(&external_events);
        let mut outcomes = IssueOutcomes::from_events(&external_events);

        let history = DirectiveHistory::collect(commits, &mut outcomes)?;

        let mut explicit_payload = external_payload;

        for commit in commits {
            explicit_payload.push('\n');
            explicit_payload.push_str(commit.message());
        }

        let explicit = AutomationKeywords::parse_directives(&explicit_payload)?
            .into_iter()
            .map(|(issue, keyword)| (issue, DirectiveDecision::from_keyword(keyword)))
            .collect();

        Ok(Self {
            explicit,
            history,
            outcomes,
            external,
            inputs,
        })
    }

    pub(crate) fn resolve(
        &self,
        issue: &str,
        baselines: &BTreeMap<String, IssueConflictBaseline>,
        development_label: &str,
    ) -> Option<(DirectiveDecision, DecisionOrigin)> {
        if let Some(decision) = self.explicit.get(issue) {
            return Some((*decision, DecisionOrigin::ExplicitDirective));
        }

        let external_close = self.external.closing().contains(issue);
        let external_reopen = self.external.reopening().contains(issue);

        if external_close && external_reopen {
            return None;
        }

        if let Some(decision) = self.history.latest(issue) {
            if (decision == DirectiveDecision::Close && external_reopen)
                || (decision == DirectiveDecision::Reopen && external_close)
            {
                return None;
            }

            return Some((decision, DecisionOrigin::CommitAncestry));
        }

        if self.history.ambiguous_commit(issue) || external_close || external_reopen {
            return None;
        }

        let sources = self.history.sources(issue);

        if sources.len() < 2 {
            return None;
        }

        baselines
            .get(issue)
            .filter(|baseline| baseline.matches(&sources))
            .map(|baseline| baseline.resolution(development_label))
    }

    pub(crate) fn conflicting_issues(&self) -> Vec<String> {
        self.outcomes.conflicting()
    }

    pub(crate) fn into_parts(self) -> (IssueOutcomes, String) {
        (self.outcomes, self.inputs)
    }
}
