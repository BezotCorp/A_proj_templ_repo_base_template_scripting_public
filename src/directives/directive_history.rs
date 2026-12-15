use std::collections::{BTreeMap, BTreeSet};

use crate::directives::{DirectiveDecision, DirectiveEvent, IssueOutcomes};
use crate::records::CommitRecord;

#[derive(Default)]
pub(crate) struct DirectiveHistory {
    parents: BTreeMap<String, Vec<String>>,
    mentions: BTreeMap<String, BTreeMap<String, Option<DirectiveDecision>>>,
}

impl DirectiveHistory {
    pub(crate) fn collect(
        commits: &[CommitRecord],
        outcomes: &mut IssueOutcomes,
    ) -> Result<Self, String> {
        let mut history = Self::default();

        for commit in commits {
            let sha = commit.sha();

            if sha.is_empty() {
                return Err("Missing commit identifier during directive analysis.".to_string());
            }

            if history
                .parents
                .insert(sha.to_string(), commit.parents().to_vec())
                .is_some()
            {
                return Err(format!("Duplicate commit in directive history: {sha}."));
            }

            let events = DirectiveEvent::parse_all(commit.message())?;

            outcomes.extend(IssueOutcomes::from_events(&events));

            for event in events.iter().filter(|event| !event.is_rejected()) {
                let decision = DirectiveDecision::from_keyword(event.keyword());

                history
                    .mentions
                    .entry(event.issue().to_string())
                    .or_default()
                    .entry(sha.to_string())
                    .and_modify(|existing| {
                        if *existing != Some(decision) {
                            *existing = None;
                        }
                    })
                    .or_insert(Some(decision));
            }
        }

        Ok(history)
    }

    pub(crate) fn sources(&self, issue: &str) -> Vec<String> {
        self.mentions
            .get(issue)
            .map(|mentions| mentions.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub(crate) fn ambiguous_commit(&self, issue: &str) -> bool {
        self.mentions
            .get(issue)
            .is_some_and(|mentions| mentions.values().any(Option::is_none))
    }

    pub(crate) fn latest(&self, issue: &str) -> Option<DirectiveDecision> {
        let mentions = self.mentions.get(issue)?;

        if mentions.len() < 2 {
            return None;
        }

        let mut ancestors = BTreeSet::new();
        let mut pending = Vec::new();

        for sha in mentions.keys() {
            if let Some(parents) = self.parents.get(sha) {
                pending.extend(parents.iter().map(String::as_str));
            }
        }

        while let Some(sha) = pending.pop() {
            if !ancestors.insert(sha) {
                continue;
            }

            if let Some(parents) = self.parents.get(sha) {
                pending.extend(parents.iter().map(String::as_str));
            }
        }

        let mut latest = None;

        for (sha, decision) in mentions {
            if ancestors.contains(sha.as_str()) {
                continue;
            }

            let decision = (*decision)?;

            if latest.is_some_and(|previous| previous != decision) {
                return None;
            }

            latest = Some(decision);
        }

        latest
    }
}
