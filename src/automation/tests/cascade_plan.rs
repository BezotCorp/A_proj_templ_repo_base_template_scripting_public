use crate::actions::ActionPlan;
use crate::automation::{CascadePlan, CascadeTransition, IssueHierarchy};
use crate::constants::LABEL_REQUIRED_MISSING;
use crate::records::{IssueRecord, IssueRelationships};
use crate::test_support::issue_with;

fn issue(number: u64, parent: &str, tasks: &[u64], open: bool) -> IssueRecord {
    let mut body = format!("## Hierarchy\n\nParent:\n\n{parent}\n");

    for task in tasks {
        body.push_str(&format!("\n- [ ] #{task}"));
    }

    let mut value = serde_json::to_value(issue_with(number, &[], &[], open)).unwrap();

    value["relationships"] = serde_json::to_value(IssueRelationships::parse(&body)).unwrap();

    serde_json::from_value(value).unwrap()
}

fn transitions(issues: &[IssueRecord], changed: u64) -> Vec<(u64, CascadeTransition)> {
    let graph = IssueHierarchy::build(issues).unwrap();
    let plan = CascadePlan::build(&graph, changed).unwrap();

    plan.decisions()
        .iter()
        .map(|decision| (decision.number(), decision.transition()))
        .collect()
}

#[test]
fn leaf_closure_closes_parent() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    assert_eq!(transitions(&issues, 2), vec![(1, CascadeTransition::Close)],);
}

#[test]
fn closure_propagates_through_multiple_levels() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[], true),
        issue(3, "#2", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 3),
        vec![(2, CascadeTransition::Close), (1, CascadeTransition::Close),],
    );
}

#[test]
fn reopening_propagates_through_multiple_levels() {
    let issues = [
        issue(1, "epic", &[], false),
        issue(2, "#1", &[], false),
        issue(3, "#2", &[], true),
    ];

    assert_eq!(
        transitions(&issues, 3),
        vec![
            (2, CascadeTransition::Reopen),
            (1, CascadeTransition::Reopen),
        ],
    );
}

#[test]
fn another_open_child_prevents_closure() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "#1", &[], true),
    ];

    assert_eq!(
        transitions(&issues, 2),
        vec![(1, CascadeTransition::Preserve)],
    );
}

#[test]
fn independent_issue_has_no_transition() {
    let issues = [issue(1, "none", &[], false)];

    assert!(transitions(&issues, 1).is_empty());
}

#[test]
fn premature_direct_parent_closure_is_reversed() {
    let issues = [issue(1, "base", &[], false), issue(2, "#1", &[], true)];

    assert_eq!(
        transitions(&issues, 1),
        vec![(1, CascadeTransition::Reopen)],
    );
}

#[test]
fn directly_reopened_parent_remains_open() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    assert_eq!(
        transitions(&issues, 1),
        vec![(1, CascadeTransition::Preserve)],
    );
}

#[test]
fn directly_reopened_parent_reopens_its_ancestor() {
    let issues = [
        issue(1, "epic", &[], false),
        issue(2, "#1", &[], true),
        issue(3, "#2", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 2),
        vec![
            (2, CascadeTransition::Preserve),
            (1, CascadeTransition::Reopen),
        ],
    );
}

#[test]
fn shared_dependency_closes_two_branches_and_one_root() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[4], true),
        issue(3, "#1", &[4], true),
        issue(4, "none", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 4),
        vec![
            (2, CascadeTransition::Close),
            (3, CascadeTransition::Close),
            (1, CascadeTransition::Close),
        ],
    );
}

#[test]
fn shared_dependency_reopens_two_branches_and_one_root() {
    let issues = [
        issue(1, "epic", &[], false),
        issue(2, "#1", &[4], false),
        issue(3, "#1", &[4], false),
        issue(4, "none", &[], true),
    ];

    assert_eq!(
        transitions(&issues, 4),
        vec![
            (2, CascadeTransition::Reopen),
            (3, CascadeTransition::Reopen),
            (1, CascadeTransition::Reopen),
        ],
    );
}

#[test]
fn missing_dependency_blocks_parent_and_root() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[99], true),
        issue(3, "#2", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 3),
        vec![
            (2, CascadeTransition::Blocked),
            (1, CascadeTransition::Blocked),
        ],
    );
}

#[test]
fn blocked_branch_does_not_prevent_an_independent_transition() {
    let issues = [
        issue(1, "base", &[3, 99], true),
        issue(2, "base", &[3], true),
        issue(3, "none", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 3),
        vec![
            (1, CascadeTransition::Blocked),
            (2, CascadeTransition::Close),
        ],
    );
}

#[test]
fn already_closed_hierarchy_requires_no_mutation() {
    let issues = [issue(1, "base", &[], false), issue(2, "#1", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 2).unwrap();
    let mut plan = ActionPlan::new();

    cascade.schedule(&graph, "done-in-dev", &mut plan).unwrap();

    assert!(plan.is_empty());
    assert_eq!(cascade.transitions(), 0);
}

#[test]
fn transition_plan_contains_mutations_for_eligible_parents() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 2).unwrap();
    let mut plan = ActionPlan::new();

    cascade.schedule(&graph, "done-in-dev", &mut plan).unwrap();

    assert!(!plan.is_empty());
    assert_eq!(cascade.transitions(), 1);
}

#[test]
fn simulated_parent_state_is_used_by_the_next_level() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[], true),
        issue(3, "#2", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 3).unwrap();

    let root = cascade
        .decisions()
        .iter()
        .find(|decision| decision.number() == 1)
        .unwrap();

    assert_eq!(root.expected_requirements().get(&2), Some(&false));
    assert_eq!(root.progress().percentage(), Some(100));
}

#[test]
fn malformed_parent_cannot_authorize_closure() {
    let issues = [
        issue(1, "invalid", &[2], true),
        issue(2, "none", &[], false),
    ];

    assert_eq!(
        transitions(&issues, 2),
        vec![(1, CascadeTransition::Blocked)],
    );
}

#[test]
fn missing_required_information_prevents_closure() {
    let parent = issue(1, "base", &[], true);
    let mut child = serde_json::to_value(issue(2, "#1", &[], false)).unwrap();

    child["metadata"]["labels"] = serde_json::json!([LABEL_REQUIRED_MISSING]);

    let child: IssueRecord = serde_json::from_value(child).unwrap();
    let issues = [parent, child];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 2).unwrap();

    assert_eq!(cascade.transitions(), 0);
    assert!(cascade.blocked() > 0);
}

#[test]
fn cycle_prevents_cascade_planning() {
    let issues = [issue(1, "none", &[2], true), issue(2, "none", &[1], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(CascadePlan::build(&graph, 1).is_err());
}

#[test]
fn unavailable_source_is_rejected() {
    let issues = [issue(1, "none", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(CascadePlan::build(&graph, 99).is_err());
}

#[test]
fn projected_reopening_prevents_ancestor_closure() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "#2", &[], true),
    ];

    assert_eq!(
        transitions(&issues, 3),
        vec![
            (2, CascadeTransition::Reopen),
            (1, CascadeTransition::Preserve),
        ],
    );
}

#[test]
fn simultaneous_sources_share_one_parent_decision() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "#1", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([2, 3]);
    let plan = CascadePlan::build_for(&graph, &sources, None).unwrap();

    assert_eq!(plan.transitions(), 1);
    assert_eq!(plan.decisions().len(), 1);
    assert_eq!(plan.decisions()[0].number(), 1);
    assert_eq!(plan.decisions()[0].transition(), CascadeTransition::Close);
}

#[test]
fn multi_source_order_places_dependencies_first() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], true),
        issue(3, "#2", &[], false),
        issue(4, "#1", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([3, 4]);

    let order = graph.propagation_order_for(&sources).unwrap();

    let position = |number| order.iter().position(|value| *value == number).unwrap();

    assert!(position(3) < position(2));
    assert!(position(2) < position(1));
    assert!(position(4) < position(1));
    assert_eq!(order.len(), 4);
}

#[test]
fn overlapping_sources_do_not_duplicate_decisions() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], true),
        issue(3, "#2", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([1, 2, 3]);

    let plan = CascadePlan::build_for(&graph, &sources, None).unwrap();

    assert_eq!(plan.transitions(), 2);
    assert_eq!(plan.decisions().len(), 2);
    assert_eq!(plan.decisions()[0].number(), 2);
    assert_eq!(plan.decisions()[1].number(), 1);
}

#[test]
fn empty_source_set_produces_no_work() {
    let issues = [issue(1, "base", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();

    let plan = CascadePlan::build_for(&graph, &std::collections::BTreeSet::new(), None).unwrap();

    assert!(plan.decisions().is_empty());
    assert_eq!(plan.transitions(), 0);
    assert_eq!(plan.blocked(), 0);
}

#[test]
fn missing_source_rejects_the_projection() {
    let issues = [issue(1, "base", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([1, 999]);

    assert!(CascadePlan::build_for(&graph, &sources, None).is_err());
}

#[test]
fn reopened_parent_is_not_immediately_closed() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([1]);

    let plan = CascadePlan::build_for(&graph, &sources, Some(1)).unwrap();

    assert_eq!(plan.transitions(), 0);
    assert_eq!(
        plan.decisions()[0].transition(),
        CascadeTransition::Preserve
    );
}

#[test]
fn completed_former_owner_can_be_reconciled() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "base", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([1, 3]);

    let plan = CascadePlan::build_for(&graph, &sources, None).unwrap();

    assert_eq!(plan.transitions(), 1);
    assert_eq!(plan.decisions()[0].number(), 1);
}

#[test]
fn independent_hierarchies_are_reconciled_together() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "base", &[], true),
        issue(4, "#3", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([2, 4]);

    let plan = CascadePlan::build_for(&graph, &sources, None).unwrap();

    assert_eq!(plan.transitions(), 2);
    assert_eq!(plan.blocked(), 0);
}

#[test]
fn progress_comments_are_scheduled_for_active_parents() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 2).unwrap();
    let mut actions = ActionPlan::new();

    crate::automation::HierarchyComment::schedule(
        &cascade,
        &graph,
        &std::collections::BTreeSet::new(),
        &mut actions,
    );

    assert!(!actions.is_empty());
}

#[test]
fn standalone_issues_do_not_receive_progress_comments() {
    let issues = [issue(1, "base", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 1).unwrap();
    let mut actions = ActionPlan::new();

    crate::automation::HierarchyComment::schedule(
        &cascade,
        &graph,
        &std::collections::BTreeSet::new(),
        &mut actions,
    );

    assert!(actions.is_empty());
}

#[test]
fn former_parents_receive_an_existing_comment_update() {
    let issues = [issue(1, "base", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 1).unwrap();
    let mut actions = ActionPlan::new();

    crate::automation::HierarchyComment::schedule(
        &cascade,
        &graph,
        &std::collections::BTreeSet::from([1]),
        &mut actions,
    );

    assert!(!actions.is_empty());
}

#[test]
fn deleted_former_parents_receive_no_comments() {
    let issues = [issue(1, "base", &[], true)];
    let graph = IssueHierarchy::build(&issues).unwrap();
    let cascade = CascadePlan::build(&graph, 1).unwrap();
    let mut actions = ActionPlan::new();

    crate::automation::HierarchyComment::schedule(
        &cascade,
        &graph,
        &std::collections::BTreeSet::from([999]),
        &mut actions,
    );

    assert!(actions.is_empty());
}

#[test]
fn missing_hierarchy_authorization_is_rejected() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    let sources = std::collections::BTreeSet::from([2]);

    assert!(
        crate::automation::HierarchyPolicy::validate("owner/project", &issues, &sources, "",)
            .is_err()
    );
}

#[test]
fn trusted_policy_is_bound_to_the_repository() {
    let issues = [issue(1, "base", &[], true)];
    let sources = std::collections::BTreeSet::from([1]);

    assert!(
        crate::automation::HierarchyPolicy::validate(
            "owner/project",
            &issues,
            &sources,
            "trusted:another/project",
        )
        .is_err()
    );
}

#[test]
fn explicitly_trusted_repository_is_accepted() {
    let issues = [issue(1, "base", &[], true)];
    let sources = std::collections::BTreeSet::from([1]);

    assert!(
        crate::automation::HierarchyPolicy::validate(
            "owner/project",
            &issues,
            &sources,
            "trusted:owner/project",
        )
        .is_ok()
    );
}

#[test]
fn approved_relationship_component_is_accepted() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[], false)];

    let sources = std::collections::BTreeSet::from([2]);

    let policy = r#"{"owner/project":{1:(None,[]),2:(Some(1),[])}}"#;

    assert!(
        crate::automation::HierarchyPolicy::validate("owner/project", &issues, &sources, policy,)
            .is_ok()
    );
}

#[test]
fn unapproved_parent_change_is_rejected() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#3", &[], false),
        issue(3, "base", &[], true),
    ];

    let sources = std::collections::BTreeSet::from([2]);
    let policy = r#"{"owner/project":{1:(None,[]),2:(Some(1),[]),3:(None,[])}}"#;

    assert!(
        crate::automation::HierarchyPolicy::validate("owner/project", &issues, &sources, policy,)
            .is_err()
    );
}

#[test]
fn unapproved_task_change_is_rejected() {
    let issues = [issue(1, "base", &[2], true), issue(2, "none", &[], false)];

    let sources = std::collections::BTreeSet::from([1]);
    let policy = r#"{"owner/project":{1:(None,[]),2:(None,[])}}"#;

    assert!(
        crate::automation::HierarchyPolicy::validate("owner/project", &issues, &sources, policy,)
            .is_err()
    );
}

#[test]
fn simultaneous_explicit_reopenings_are_preserved() {
    let issues = [
        issue(1, "base", &[], true),
        issue(2, "#1", &[], false),
        issue(3, "base", &[], true),
        issue(4, "#3", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([1, 3]);

    let cascade = CascadePlan::build_preserving(&graph, &sources, &sources).unwrap();

    assert_eq!(cascade.transitions(), 0);
}

#[test]
fn reopening_multiple_children_reopens_the_shared_parent_once() {
    let issues = [
        issue(1, "base", &[], false),
        issue(2, "#1", &[], true),
        issue(3, "#1", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();
    let sources = std::collections::BTreeSet::from([2, 3]);

    let cascade = CascadePlan::build_preserving(&graph, &sources, &sources).unwrap();

    assert_eq!(cascade.transitions(), 1);
    assert_eq!(
        cascade.decisions()[0].transition(),
        CascadeTransition::Reopen
    );
}
