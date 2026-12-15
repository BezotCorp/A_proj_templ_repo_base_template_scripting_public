use crate::automation::{IssueHierarchy, NativeRelationships};
use crate::forges::{NativeHierarchy, NativeIssue, NativeParent};
use crate::records::{IssueRecord, IssueRelationships};
use crate::test_support::issue_with;

fn issue(number: u64, body: &str, open: bool) -> IssueRecord {
    let mut value = serde_json::to_value(issue_with(number, &[], &[], open)).unwrap();

    value["relationships"] = serde_json::to_value(IssueRelationships::parse(body)).unwrap();

    serde_json::from_value(value).unwrap()
}

fn native(
    number: u64,
    parent: NativeParent,
    total: u64,
    completed: u64,
    open: bool,
) -> NativeIssue {
    NativeIssue::new(
        number,
        format!("node-{number}"),
        parent,
        total,
        completed,
        open,
    )
    .unwrap()
}

fn inventory(entries: Vec<NativeIssue>) -> NativeHierarchy {
    let mut result = NativeHierarchy::default();

    for entry in entries {
        result.insert(entry).unwrap();
    }

    result
}

#[test]
fn matching_native_relationship_is_recognized() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 1, true),
        native(2, NativeParent::Local(1), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);

    assert_eq!(result.matched().get(&2), Some(&1));
    assert!(result.problems().is_empty());
    assert!(result.pending().is_empty());
}

#[test]
fn native_parent_requires_an_explicit_declaration() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 1, true),
        native(2, NativeParent::Local(1), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert_eq!(hierarchy.parent(2), None);
    assert!(result.problems().contains_key(&2));
    assert!(!hierarchy.complete(1));
}

#[test]
fn missing_native_link_is_pending() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 0, 0, true),
        native(2, NativeParent::None, 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);

    assert_eq!(result.pending().get(&2), Some(&1));
}

#[test]
fn pending_native_link_prevents_completion() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 0, 0, true),
        native(2, NativeParent::None, 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert!(!hierarchy.complete(1));
}

#[test]
fn conflicting_native_and_explicit_parents_are_reported() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(3, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 0, 0, true),
        native(2, NativeParent::None, 1, 0, true),
        native(3, NativeParent::Local(2), 0, 0, true),
    ]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
    assert!(result.problems().contains_key(&2));
    assert!(result.problems().contains_key(&3));
    assert!(result.pending().is_empty());
}

#[test]
fn external_parent_is_protected() {
    let issues = [issue(1, "", true)];

    let native = inventory(vec![native(
        1,
        NativeParent::External {
            repository: "other/project".to_string(),
            number: 42,
        },
        0,
        0,
        true,
    )]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
    assert!(result.pending().is_empty());
}

#[test]
fn external_parent_cannot_be_overwritten_by_task_fallback() {
    let issues = [issue(1, "- [ ] #2", true), issue(2, "", true)];

    let native = inventory(vec![
        native(1, NativeParent::None, 0, 0, true),
        native(
            2,
            NativeParent::External {
                repository: "other/project".to_string(),
                number: 1,
            },
            0,
            0,
            true,
        ),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert_eq!(hierarchy.parent(2), None);
    assert!(!hierarchy.complete(1));
}

#[test]
fn native_child_count_mismatch_blocks_completion() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(2, "", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 2, 1, true),
        native(2, NativeParent::Local(1), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert!(result.problems().contains_key(&1));
    assert!(!hierarchy.complete(1));
}

#[test]
fn native_completion_count_mismatch_is_reported() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(2, "", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 0, true),
        native(2, NativeParent::Local(1), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
}

#[test]
fn stale_issue_state_is_reported() {
    let issues = [issue(1, "", true)];

    let native = inventory(vec![native(1, NativeParent::None, 0, 0, false)]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
}

#[test]
fn missing_native_issue_is_reported() {
    let issues = [issue(1, "", true)];
    let native = NativeHierarchy::default();

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
}

#[test]
fn missing_stored_issue_is_reported() {
    let native = inventory(vec![native(1, NativeParent::None, 0, 0, true)]);

    let result = NativeRelationships::compare(&[], &native);

    assert!(result.problems().contains_key(&1));
}

#[test]
fn native_cycle_is_detected_by_shared_hierarchy() {
    let issues = [issue(1, "", true), issue(2, "", true)];

    let native = inventory(vec![
        native(1, NativeParent::Local(2), 1, 0, true),
        native(2, NativeParent::Local(1), 1, 0, true),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert!(hierarchy.problems().contains_key(&1));
    assert!(hierarchy.problems().contains_key(&2));
}

#[test]
fn native_parent_and_matching_task_are_deduplicated() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 1, true),
        native(2, NativeParent::Local(1), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert_eq!(hierarchy.progress(1).total(), 1);
    assert!(hierarchy.complete(1));
}

#[test]
fn native_parent_and_other_functional_dependency_can_coexist() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #3", true),
        issue(2, "## Hierarchy\n\nParent:\n\nepic", true),
        issue(3, "## Hierarchy\n\nParent:\n\n#2", false),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 0, 0, true),
        native(2, NativeParent::None, 1, 1, true),
        native(3, NativeParent::Local(2), 0, 0, false),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert_eq!(hierarchy.parent(3), Some(2));
    assert!(hierarchy.complete(1));
    assert!(hierarchy.complete(2));
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn explicit_independence_is_not_overridden_by_native_parent() {
    let issues = [
        issue(1, "", true),
        issue(2, "## Hierarchy\n\nParent:\n\nnone", true),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 0, true),
        native(2, NativeParent::Local(1), 0, 0, true),
    ]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&2));
}

#[test]
fn native_self_reference_is_rejected() {
    let issues = [issue(1, "", true)];

    let native = inventory(vec![native(1, NativeParent::Local(1), 1, 0, true)]);

    let result = NativeRelationships::compare(&issues, &native);

    assert!(result.problems().contains_key(&1));
}

#[test]
fn duplicate_native_numbers_are_rejected() {
    let mut inventory = NativeHierarchy::default();

    inventory
        .insert(native(1, NativeParent::None, 0, 0, true))
        .unwrap();

    assert!(
        inventory
            .insert(native(1, NativeParent::None, 0, 0, true))
            .is_err()
    );
}

#[test]
fn duplicate_native_identifiers_are_rejected() {
    let mut inventory = NativeHierarchy::default();

    inventory
        .insert(native(1, NativeParent::None, 0, 0, true))
        .unwrap();

    let duplicate =
        NativeIssue::new(2, "node-1".to_string(), NativeParent::None, 0, 0, true).unwrap();

    assert!(inventory.insert(duplicate).is_err());
}

#[test]
fn invalid_native_issue_number_is_rejected() {
    assert!(NativeIssue::new(0, "node".to_string(), NativeParent::None, 0, 0, true).is_err());
}

#[test]
fn missing_native_identifier_is_rejected() {
    assert!(NativeIssue::new(1, String::new(), NativeParent::None, 0, 0, true).is_err());
}

#[test]
fn invalid_native_progress_is_rejected() {
    assert!(NativeIssue::new(1, "node".to_string(), NativeParent::None, 1, 2, true).is_err());
}

#[test]
fn unrelated_native_problem_does_not_block_independent_hierarchy() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
        issue(3, "## Hierarchy\n\nParent:\n\n#99", true),
    ];

    let native = inventory(vec![
        native(1, NativeParent::None, 1, 1, true),
        native(2, NativeParent::Local(1), 0, 0, false),
        native(3, NativeParent::None, 0, 0, true),
    ]);

    let result = NativeRelationships::compare(&issues, &native);
    let hierarchy = IssueHierarchy::build_with_native(&issues, Some(&result)).unwrap();

    assert!(hierarchy.complete(1));
    assert!(result.problems().contains_key(&3));
}
