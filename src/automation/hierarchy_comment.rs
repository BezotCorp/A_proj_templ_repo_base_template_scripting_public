use std::collections::BTreeSet;

use crate::actions::ActionPlan;
use crate::automation::{CascadePlan, CascadeTransition, IssueHierarchy};

pub(crate) struct HierarchyComment;

impl HierarchyComment {
    fn marker(number: u64) -> String {
        format!("<!-- parent-issue-status:{number} -->")
    }

    fn references(numbers: &BTreeSet<u64>) -> String {
        const LIMIT: usize = 40;

        let mut references = numbers
            .iter()
            .take(LIMIT)
            .map(|number| format!("#{number}"))
            .collect::<Vec<_>>()
            .join(", ");

        if numbers.len() > LIMIT {
            references.push_str(&format!(" and {} more", numbers.len() - LIMIT));
        }

        references
    }

    pub(crate) fn schedule(
        cascade: &CascadePlan,
        hierarchy: &IssueHierarchy<'_>,
        previous: &BTreeSet<u64>,
        plan: &mut ActionPlan,
    ) {
        let mut managed = BTreeSet::new();

        for decision in cascade.decisions() {
            let number = decision.number();
            let progress = decision.progress();

            if progress.total() == 0 {
                continue;
            }

            managed.insert(number);

            let marker = Self::marker(number);

            let status = if decision.transition() == CascadeTransition::Blocked {
                "Manual review required"
            } else if progress.complete() {
                "All direct requirements completed"
            } else {
                "Work remaining"
            };

            let mut body = format!(
                "{marker}\n### Issue progress\n\n**{status}**\n\n{}",
                progress.summary(),
            );

            if !progress.open().is_empty() {
                body.push_str(&format!(
                    "\n\n**Open**\n\n{}",
                    Self::references(progress.open()),
                ));
            }

            if !progress.unavailable().is_empty() {
                body.push_str(&format!(
                    "\n\n**Unavailable**\n\n{}",
                    Self::references(progress.unavailable()),
                ));
            }

            if decision.transition() == CascadeTransition::Blocked {
                body.push_str(
                    "\n\nAutomatic state changes are suspended until the \
                     relationship or required information is resolved.",
                );
            }

            plan.upsert_issue_comment(number, &marker, &body);
        }

        for number in previous {
            if managed.contains(number)
                || hierarchy.issue(*number).is_none()
                || hierarchy
                    .requirements(*number)
                    .is_some_and(|items| !items.is_empty())
                || hierarchy.subtree_has_problems(*number)
            {
                continue;
            }

            let marker = Self::marker(*number);
            let body = format!("{marker}\n### Issue progress\n\nNo active requirements remain.",);

            plan.update_existing_issue_comment(*number, &marker, &body);
        }
    }
}
