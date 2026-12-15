use std::collections::{BTreeMap, BTreeSet};

use crate::actions::ActionPlan;
use crate::automation::{CascadeDecision, CascadeTransition, IssueHierarchy, IssueProgress};
use crate::constants::LABEL_REQUIRED_MISSING;

#[derive(Debug, Default)]
pub(crate) struct CascadePlan {
    decisions: Vec<CascadeDecision>,
}

impl CascadePlan {
    pub(crate) fn build(hierarchy: &IssueHierarchy<'_>, changed: u64) -> Result<Self, String> {
        Self::build_for(hierarchy, &BTreeSet::from([changed]), Some(changed))
    }

    pub(crate) fn build_for(
        hierarchy: &IssueHierarchy<'_>,
        sources: &BTreeSet<u64>,
        preserve_open: Option<u64>,
    ) -> Result<Self, String> {
        let preserved = preserve_open.into_iter().collect::<BTreeSet<_>>();

        Self::build_preserving(hierarchy, sources, &preserved)
    }

    pub(crate) fn build_preserving(
        hierarchy: &IssueHierarchy<'_>,
        sources: &BTreeSet<u64>,
        preserved: &BTreeSet<u64>,
    ) -> Result<Self, String> {
        let order = hierarchy.propagation_order_for(sources)?;

        let mut projected = BTreeMap::<u64, bool>::new();
        let mut blocked = BTreeSet::<u64>::new();
        let mut decisions = Vec::new();

        for number in order {
            let issue = hierarchy
                .issue(number)
                .ok_or_else(|| format!("Issue #{number} is unavailable."))?;

            let current = issue.metadata().is_open();
            let mut progress = IssueProgress::default();
            let mut expected = BTreeMap::new();

            let descendants = hierarchy.required_issues(number);

            let mut unsafe_transition = hierarchy.problems().contains_key(&number)
                || descendants
                    .iter()
                    .any(|target| hierarchy.problems().contains_key(target))
                || issue.metadata().has_label(LABEL_REQUIRED_MISSING);

            if let Some(requirements) = hierarchy.requirements(number) {
                for required in requirements {
                    let state = hierarchy.issue(*required).map(|target| {
                        projected
                            .get(required)
                            .copied()
                            .unwrap_or_else(|| target.metadata().is_open())
                    });

                    if blocked.contains(required)
                        || hierarchy.issue(*required).is_some_and(|target| {
                            target.metadata().has_label(LABEL_REQUIRED_MISSING)
                        })
                    {
                        unsafe_transition = true;
                    }

                    if let Some(open) = state {
                        expected.insert(*required, open);
                    } else {
                        unsafe_transition = true;
                    }

                    progress.record(*required, state);
                }
            }

            let complete = progress.complete()
                && descendants.iter().all(|required| {
                    let Some(target) = hierarchy.issue(*required) else {
                        return false;
                    };

                    if target.metadata().has_label(LABEL_REQUIRED_MISSING)
                        || blocked.contains(required)
                    {
                        return false;
                    }

                    let open = projected
                        .get(required)
                        .copied()
                        .unwrap_or_else(|| target.metadata().is_open());

                    !open
                });

            if descendants.iter().any(|required| {
                blocked.contains(required)
                    || hierarchy
                        .issue(*required)
                        .is_some_and(|target| target.metadata().has_label(LABEL_REQUIRED_MISSING))
            }) {
                unsafe_transition = true;
            }

            let transition = CascadeTransition::resolve(
                current,
                progress.total() > 0,
                complete,
                unsafe_transition,
                preserved.contains(&number) && current,
            );

            if transition == CascadeTransition::Blocked {
                blocked.insert(number);
            }

            projected.insert(number, transition.projected_open(current));

            if progress.total() > 0 || transition == CascadeTransition::Blocked {
                decisions.push(CascadeDecision::new(number, transition, progress, expected));
            }
        }

        Ok(Self { decisions })
    }

    pub(crate) fn decisions(&self) -> &[CascadeDecision] {
        &self.decisions
    }

    pub(crate) fn transitions(&self) -> usize {
        self.decisions
            .iter()
            .filter(|decision| decision.transition().changes_state())
            .count()
    }

    pub(crate) fn blocked(&self) -> usize {
        self.decisions
            .iter()
            .filter(|decision| decision.transition() == CascadeTransition::Blocked)
            .count()
    }

    pub(crate) fn schedule(
        &self,
        hierarchy: &IssueHierarchy<'_>,
        development_label: &str,
        plan: &mut ActionPlan,
    ) -> Result<(), String> {
        for decision in &self.decisions {
            let number = decision.number();

            let issue = hierarchy
                .issue(number)
                .ok_or_else(|| format!("Issue #{number} is unavailable."))?;

            let open = match decision.transition() {
                CascadeTransition::Close => false,
                CascadeTransition::Reopen => true,
                CascadeTransition::Blocked | CascadeTransition::Preserve => {
                    continue;
                }
            };

            plan.transition_hierarchy_issue(
                number,
                open,
                issue.relationships(),
                decision.expected_requirements(),
            )?;

            if issue.metadata().has_label(development_label) {
                plan.remove_issue_label(number, development_label);
            }
        }

        Ok(())
    }
}
