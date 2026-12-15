use crate::actions::ActionPlan;
use crate::automation::NativeRelationships;
use crate::forges::{NativeHierarchy, NativeParent};
use crate::records::{IssueParent, IssueRecord};

pub(crate) struct ParentLinkPlanner;

impl ParentLinkPlanner {
    pub(crate) fn schedule(
        child: u64,
        issues: &[IssueRecord],
        native: &NativeHierarchy,
        plan: &mut ActionPlan,
    ) -> Result<(), String> {
        if child == 0 {
            return Err("Invalid child issue number.".to_string());
        }

        let issue = issues
            .iter()
            .find(|issue| issue.metadata().number() == child)
            .ok_or_else(|| format!("Child issue #{child} is unavailable."))?;

        let relationships = issue.relationships();

        if relationships.parent_was_deleted() {
            return Ok(());
        }

        let parent = match relationships.parent() {
            IssueParent::Issue(parent) => parent,
            IssueParent::Invalid | IssueParent::Ambiguous | IssueParent::Unspecified => {
                return Err(format!(
                    "Issue #{child} has an invalid or ambiguous parent declaration."
                ));
            }
            IssueParent::Uncollected => {
                return Err("Issue relationships have not been collected.".to_string());
            }
            _ => return Ok(()),
        };

        if child == parent {
            return Err(format!("Issue #{child} cannot be its own parent."));
        }

        let child_native = native
            .issue(child)
            .ok_or_else(|| format!("Native issue #{child} is unavailable."))?;

        let parent_native = native
            .issue(parent)
            .ok_or_else(|| format!("Native parent #{parent} is unavailable."))?;

        let comparison = NativeRelationships::compare(issues, native);
        let hierarchy = comparison.proposed_hierarchy(issues)?;

        if hierarchy.parent(child) != Some(parent) {
            return Err(format!(
                "Unable to establish the requested relationship #{child} -> #{parent}."
            ));
        }

        if hierarchy.subtree_has_problems(parent)
            || hierarchy
                .ancestors(parent)
                .iter()
                .any(|number| hierarchy.problems().contains_key(number))
        {
            return Err(format!(
                "Hierarchy validation prevents linking #{child} to #{parent}."
            ));
        }

        match child_native.parent() {
            NativeParent::Local(current) if *current == parent => Ok(()),
            NativeParent::None => {
                if comparison.pending().get(&child) != Some(&parent) {
                    return Err(format!(
                        "Missing validated parent proposal for issue #{child}."
                    ));
                }

                plan.link_issue_parent(
                    child,
                    parent,
                    child_native.node_id(),
                    parent_native.node_id(),
                )
            }
            _ => Err(format!(
                "Issue #{child} already has a protected native parent."
            )),
        }
    }
}
