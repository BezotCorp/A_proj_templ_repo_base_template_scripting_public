use std::collections::{BTreeMap, BTreeSet};

use crate::automation::IssueHierarchy;
use crate::records::IssueRecord;

pub(crate) struct HierarchyPolicy;

impl HierarchyPolicy {
    pub(crate) fn authorize(
        repo: &str,
        issues: &[IssueRecord],
        sources: &BTreeSet<u64>,
    ) -> Result<(), String> {
        let policy = std::env::var("AUTOMATION_HIERARCHY_POLICY").unwrap_or_default();

        Self::validate(repo, issues, sources, &policy)
    }

    pub(crate) fn validate(
        repo: &str,
        issues: &[IssueRecord],
        sources: &BTreeSet<u64>,
        policy: &str,
    ) -> Result<(), String> {
        if sources.is_empty() {
            return Ok(());
        }

        if repo.trim().is_empty() {
            return Err("Missing repository identity.".to_string());
        }

        if policy == format!("trusted:{repo}") {
            return Ok(());
        }

        if policy.trim().is_empty() {
            return Err(
                "Hierarchy mutations require an explicit repository trust policy.".to_string(),
            );
        }

        let approvals: BTreeMap<String, BTreeMap<u64, (Option<u64>, BTreeSet<u64>)>> =
            ron::from_str(policy)
                .map_err(|error| format!("Invalid hierarchy approval policy: {error}"))?;

        let approved = approvals
            .get(repo)
            .ok_or_else(|| format!("No hierarchy approvals are configured for {repo}."))?;

        let hierarchy = IssueHierarchy::build(issues)?;
        let mut affected = BTreeSet::new();
        let mut pending = sources.clone();

        while let Some(number) = pending.pop_first() {
            if !affected.insert(number) {
                continue;
            }

            if let Some(requirements) = hierarchy.requirements(number) {
                pending.extend(requirements.iter().copied());
            }

            if let Some(dependents) = hierarchy.dependents(number) {
                pending.extend(dependents.iter().copied());
            }
        }

        for number in &affected {
            let Some(issue) = hierarchy.issue(*number) else {
                continue;
            };

            let relationships = issue.relationships();

            let actual = (
                relationships.active_parent(),
                relationships.active_tasks().collect::<BTreeSet<_>>(),
            );

            if approved.get(number) != Some(&actual) {
                return Err(format!(
                    "Issue #{number} has no matching relationship approval."
                ));
            }
        }

        for (number, (parent, tasks)) in approved {
            let touches_component = parent.is_some_and(|target| affected.contains(&target))
                || tasks.iter().any(|target| affected.contains(target));

            if touches_component && !affected.contains(number) {
                return Err(format!(
                    "Previously approved issue #{number} requires relationship review."
                ));
            }
        }

        Ok(())
    }
}
