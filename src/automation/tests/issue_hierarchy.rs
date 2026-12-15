use crate::automation::IssueHierarchy;
use crate::records::{IssueRecord, IssueRelationships};
use crate::test_support::issue_with;

fn issue(number: u64, body: &str, open: bool) -> IssueRecord {
    let mut value =
        serde_json::to_value(issue_with(number, &[], &[], open)).expect("serialized issue");

    value["relationships"] =
        serde_json::to_value(IssueRelationships::parse(body)).expect("serialized relationships");

    serde_json::from_value(value).expect("issue with collected relationships")
}

#[test]
fn explicit_parent_is_indexed() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(2), Some(1));
    assert!(hierarchy.children(1).unwrap().contains(&2));
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn self_reference_is_rejected() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\n#1", true)];
    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.problems().contains_key(&1));
    assert!(!hierarchy.complete(1));
}

#[test]
fn missing_parent_is_reported() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\n#99", true)];
    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.problems().contains_key(&1));
}

#[test]
fn duplicate_issue_numbers_are_rejected() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nnone", true),
        issue(1, "## Hierarchy\n\nParent:\n\nnone", false),
    ];

    assert!(IssueHierarchy::build(&issues).is_err());
}

#[test]
fn two_issue_cycle_is_detected() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\n#2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.problems().contains_key(&1));
    assert!(hierarchy.problems().contains_key(&2));
    assert!(!hierarchy.complete(1));
    assert!(!hierarchy.complete(2));
}

#[test]
fn longer_cycle_is_detected() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\n#2", false),
        issue(2, "## Hierarchy\n\nParent:\n\n#3", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.problems().len(), 3);
    assert!(!hierarchy.complete(1));
}

#[test]
fn cyclic_traversal_terminates() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\n#2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.ancestors(1), vec![2]);
    assert_eq!(hierarchy.descendants(1).len(), 1);
}

#[test]
fn independent_issue_can_be_a_functional_dependency() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2", true),
        issue(2, "## Hierarchy\n\nParent:\n\nnone", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(2), None);
    assert!(hierarchy.dependencies(1).unwrap().contains(&2));
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn task_list_never_supplies_a_missing_parent() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2", true),
        issue(2, "", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(2), None);
    assert!(hierarchy.dependencies(1).unwrap().contains(&2));
    assert!(hierarchy.problems().contains_key(&2));
}

#[test]
fn multiple_task_lists_can_share_a_dependency() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #3", true),
        issue(2, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #3", true),
        issue(3, "## Hierarchy\n\nParent:\n\nnone", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(3), None);
    assert!(hierarchy.complete(1));
    assert!(hierarchy.complete(2));
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn explicit_parent_and_task_reference_are_deduplicated() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.progress(1).total(), 1);
}

#[test]
fn functional_dependency_can_differ_from_declared_parent() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #3", true),
        issue(3, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(3), Some(1));
    assert!(hierarchy.dependencies(2).unwrap().contains(&3));
    assert!(hierarchy.problems().is_empty());
    assert!(hierarchy.complete(1));
    assert!(hierarchy.complete(2));
}

#[test]
fn checked_task_cannot_override_actual_issue_state() {
    let issues = [
        issue(1, "- [x] #2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(!hierarchy.complete(1));
    assert!(hierarchy.progress(1).open().contains(&2));
}

#[test]
fn closed_children_complete_a_parent() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.complete(1));
    assert_eq!(hierarchy.progress(1).percentage(), Some(100));
}

#[test]
fn empty_root_is_not_complete() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\nepic", true)];
    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(!hierarchy.complete(1));
}

#[test]
fn unavailable_child_prevents_completion() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #99", true)];
    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(!hierarchy.complete(1));
    assert!(hierarchy.progress(1).unavailable().contains(&99));
}

#[test]
fn open_grandchild_prevents_root_completion() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#2", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(!hierarchy.complete(1));
    assert!(!hierarchy.complete(2));
}

#[test]
fn complete_cascade_is_recognized() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#2", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.complete(1));
    assert!(hierarchy.complete(2));
    assert_eq!(hierarchy.ancestors(3), vec![2, 1]);
}

#[test]
fn independent_hierarchies_do_not_interfere() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#99", true),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(hierarchy.complete(1));
    assert!(hierarchy.problems().contains_key(&3));
}

#[test]
fn legacy_inventory_requires_relationship_collection() {
    let issues = [issue_with(1, &[], &[], true)];

    assert!(IssueHierarchy::build(&issues).is_err());
}

#[test]
fn hierarchy_is_independent_of_collection_order() {
    let first = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let second = [
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
    ];

    let left = IssueHierarchy::build(&first).unwrap();
    let right = IssueHierarchy::build(&second).unwrap();

    assert_eq!(left.progress(1), right.progress(1));
    assert_eq!(left.parent(2), right.parent(2));
}

#[test]
fn deep_cascade_does_not_require_recursive_traversal() {
    let issues = (1..=1000)
        .map(|number| {
            if number == 1 {
                issue(number, "## Hierarchy\n\nParent:\n\nepic", true)
            } else {
                issue(
                    number,
                    &format!("## Hierarchy\n\nParent:\n\n#{}", number - 1),
                    false,
                )
            }
        })
        .collect::<Vec<_>>();

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.descendants(1).len(), 999);
    assert_eq!(hierarchy.ancestors(1000).len(), 999);
    assert!(hierarchy.complete(1));
}
