use crate::actions::ActionPlan;
use crate::automation::ParentLinkPlanner;
use crate::forges::{NativeHierarchy, NativeIssue, NativeParent};
use crate::records::{IssueRecord, IssueRelationships};
use crate::test_support::issue_with;

fn issue(number: u64, body: &str) -> IssueRecord {
    let mut value = serde_json::to_value(issue_with(number, &[], &[], true)).unwrap();

    value["relationships"] = serde_json::to_value(IssueRelationships::parse(body)).unwrap();

    serde_json::from_value(value).unwrap()
}

fn inventory(entries: &[(u64, NativeParent, u64)]) -> NativeHierarchy {
    let mut result = NativeHierarchy::default();

    for (number, parent, children) in entries {
        let issue = NativeIssue::new(
            *number,
            format!("node-{number}"),
            parent.clone(),
            *children,
            0,
            true,
        )
        .unwrap();

        result.insert(issue).unwrap();
    }

    result
}

#[test]
fn explicit_missing_link_is_scheduled() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
    ];

    let native = inventory(&[(1, NativeParent::None, 0), (2, NativeParent::None, 0)]);

    let mut plan = ActionPlan::new();

    ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn existing_link_requires_no_mutation() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
    ];

    let native = inventory(&[(1, NativeParent::None, 1), (2, NativeParent::Local(1), 0)]);

    let mut plan = ActionPlan::new();

    ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn task_list_alone_does_not_authorize_native_linking() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2"),
        issue(2, "## Hierarchy\n\nParent:\n\nnone"),
    ];

    let native = inventory(&[(1, NativeParent::None, 0), (2, NativeParent::None, 0)]);

    let mut plan = ActionPlan::new();

    ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn independent_issue_is_not_linked() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\nnone")];
    let mut plan = ActionPlan::new();

    ParentLinkPlanner::schedule(1, &issues, &NativeHierarchy::default(), &mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn root_declarations_do_not_authorize_linking() {
    for declaration in [
        "## Hierarchy\n\nParent:\n\nbase",
        "## Hierarchy\n\nParent:\n\nepic",
    ] {
        let issues = [issue(1, declaration)];
        let mut plan = ActionPlan::new();

        ParentLinkPlanner::schedule(1, &issues, &NativeHierarchy::default(), &mut plan).unwrap();

        assert!(plan.is_empty());
    }
}

#[test]
fn ambiguous_parent_is_rejected() {
    let issues = [issue(2, "## Hierarchy\n\nParent:\n\n#1\nParent: #3")];
    let mut plan = ActionPlan::new();

    assert!(
        ParentLinkPlanner::schedule(2, &issues, &NativeHierarchy::default(), &mut plan,).is_err()
    );

    assert!(plan.is_empty());
}

#[test]
fn missing_parent_is_rejected() {
    let issues = [issue(2, "## Hierarchy\n\nParent:\n\n#1")];
    let native = inventory(&[(2, NativeParent::None, 0)]);
    let mut plan = ActionPlan::new();

    assert!(ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn conflicting_native_parent_is_preserved() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
        issue(3, "## Hierarchy\n\nParent:\n\nbase"),
    ];

    let native = inventory(&[
        (1, NativeParent::None, 0),
        (2, NativeParent::Local(3), 0),
        (3, NativeParent::None, 1),
    ]);

    let mut plan = ActionPlan::new();

    assert!(ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn external_native_parent_is_protected() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
    ];

    let native = inventory(&[
        (1, NativeParent::None, 0),
        (
            2,
            NativeParent::External {
                repository: "other/project".to_string(),
                number: 1,
            },
            0,
        ),
    ]);

    let mut plan = ActionPlan::new();

    assert!(ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn proposed_cycle_is_rejected() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\n#2"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
    ];

    let native = inventory(&[(1, NativeParent::None, 0), (2, NativeParent::None, 0)]);

    let mut plan = ActionPlan::new();

    assert!(ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn self_link_is_rejected_before_execution() {
    let mut plan = ActionPlan::new();

    assert!(plan.link_issue_parent(1, 1, "a", "b").is_err());
    assert!(plan.is_empty());
}

#[test]
fn duplicate_identifiers_are_rejected() {
    let mut plan = ActionPlan::new();

    assert!(plan.link_issue_parent(2, 1, "a", "a").is_err());
    assert!(plan.is_empty());
}

#[test]
fn zero_parent_is_rejected() {
    let mut plan = ActionPlan::new();

    assert!(plan.link_issue_parent(2, 0, "a", "b").is_err());
    assert!(plan.is_empty());
}

#[test]
fn duplicate_link_requests_are_idempotent() {
    let mut plan = ActionPlan::new();

    plan.link_issue_parent(2, 1, "a", "b").unwrap();
    plan.link_issue_parent(2, 1, "a", "b").unwrap();
}

#[test]
fn conflicting_link_requests_are_rejected() {
    let mut plan = ActionPlan::new();

    plan.link_issue_parent(2, 1, "a", "b").unwrap();

    assert!(plan.link_issue_parent(2, 3, "a", "c").is_err());
}

#[test]
fn unrelated_conflict_does_not_prevent_valid_linking() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase"),
        issue(2, "## Hierarchy\n\nParent:\n\n#1"),
        issue(3, "## Hierarchy\n\nParent:\n\n#99"),
    ];

    let native = inventory(&[
        (1, NativeParent::None, 0),
        (2, NativeParent::None, 0),
        (3, NativeParent::None, 0),
    ]);

    let mut plan = ActionPlan::new();

    ParentLinkPlanner::schedule(2, &issues, &native, &mut plan).unwrap();

    assert!(!plan.is_empty());
}
