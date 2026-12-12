use crate::automation::AutomationContext;
use crate::directives::{AutomationKeywords, DirectiveDecision, DirectiveEvent, IssueOutcomes};
use crate::regex::{SOURCE_BRANCH_REGEX, compiled};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct DirectiveScan {
    explicit: BTreeMap<String, DirectiveDecision>,
    inferred: BTreeMap<String, DirectiveDecision>,
    outcomes: IssueOutcomes,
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
        let explicit = AutomationKeywords::parse_directives(&payload)?
            .into_iter()
            .filter_map(|(issue, keyword)| {
                DirectiveDecision::from_keyword(keyword).map(|decision| (issue, decision))
            })
            .collect::<BTreeMap<_, _>>();

        let outcomes = IssueOutcomes::from_events(&DirectiveEvent::parse_all(&payload)?);
        let inferred =
            DirectiveDecision::infer(&DirectiveEvent::parse_all(&body_and_commit_payload)?);

        Ok(Self {
            explicit,
            inferred,
            outcomes,
            source_branch_count: Self::count_source_branches(&commit_messages)?,
        })
    }

    pub(crate) fn conflicting_issues(&self) -> Vec<String> {
        self.outcomes.conflicting()
    }

    fn count_source_branches(commit_messages: &str) -> Result<usize, String> {
        let source_branch_regex = compiled(&SOURCE_BRANCH_REGEX, "Source branch")?;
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
