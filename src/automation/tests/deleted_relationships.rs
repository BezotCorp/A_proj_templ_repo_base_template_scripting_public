use std::collections::BTreeSet;

use crate::automation::IssueHierarchy;
use crate::forges::IssueAvailability;
use crate::records::{IssueRecord, IssueRelationships};
use crate::scan::RelationshipInventory;
use crate::test_support::issue_with;

fn issue(number: u64, body: &str, open: bool) -> IssueRecord {
    let mut value = serde_json::to_value(issue_with(number, &[], &[], open)).unwrap();

    value["relationships"] = serde_json::to_value(IssueRelationships::parse(body)).unwrap();

    serde_json::from_value(value).unwrap()
}

fn inventory(
    issues: &[IssueRecord],
    previous: &[u64],
    availability: IssueAvailability,
) -> RelationshipInventory {
    RelationshipInventory::collect(issues, &previous.iter().copied().collect(), |_| {
        Ok(availability)
    })
    .unwrap()
}

#[test]
fn deleted_task_is_removed_from_active_relationships() {
    let mut relationships = IssueRelationships::parse("- [ ] #12\n- [ ] #13");

    relationships.refresh_deleted_references(&BTreeSet::from([12]));

    assert_eq!(relationships.active_tasks().collect::<Vec<_>>(), vec![13],);
}

#[test]
fn deleted_task_retains_original_declaration() {
    let mut relationships = IssueRelationships::parse("- [ ] #12");

    relationships.refresh_deleted_references(&BTreeSet::from([12]));

    assert!(relationships.tasks().contains(&12));
    assert!(relationships.deleted_references().contains(&12));
}

#[test]
fn deleted_parent_is_detached() {
    let mut relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12");

    relationships.refresh_deleted_references(&BTreeSet::from([12]));

    assert!(relationships.parent_was_deleted());
    assert_eq!(relationships.active_parent(), None);
}

#[test]
fn unrelated_deletion_is_not_stored() {
    let mut relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12");

    relationships.refresh_deleted_references(&BTreeSet::from([99]));

    assert!(relationships.deleted_references().is_empty());
    assert_eq!(relationships.active_parent(), Some(12));
}

#[test]
fn deleted_references_survive_serialization() {
    let mut relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\n- [ ] #13");

    relationships.refresh_deleted_references(&BTreeSet::from([12, 13]));

    let serialized = ron::ser::to_string(&relationships).unwrap();
    let restored: IssueRelationships = ron::de::from_str(&serialized).unwrap();

    assert_eq!(restored, relationships);
}

#[test]
fn existing_issues_require_no_availability_requests() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let result = RelationshipInventory::collect(&issues, &BTreeSet::new(), |_| {
        panic!("unexpected availability request")
    })
    .unwrap();

    assert_eq!(result.checks(), 0);
}

#[test]
fn duplicate_missing_references_are_verified_once() {
    let issues = [
        issue(1, "- [ ] #99", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#99", true),
        issue(3, "- [ ] #99", true),
    ];

    let mut calls = Vec::new();

    let result = RelationshipInventory::collect(&issues, &BTreeSet::new(), |number| {
        calls.push(number);
        Ok(IssueAvailability::Deleted)
    })
    .unwrap();

    assert_eq!(calls, vec![99]);
    assert_eq!(result.confirmed(), &BTreeSet::from([99]));
}

#[test]
fn confirmed_deletion_is_not_requested_again() {
    let issues = [issue(1, "- [ ] #99", true)];

    let result = RelationshipInventory::collect(&issues, &BTreeSet::from([99]), |_| {
        panic!("confirmed deletion was requested again")
    })
    .unwrap();

    assert_eq!(result.checks(), 0);
    assert!(result.confirmed().contains(&99));
}

#[test]
fn stale_deletion_is_discarded_when_issue_is_present() {
    let issues = [
        issue(1, "- [ ] #99", true),
        issue(99, "## Hierarchy\n\nParent:\n\n#1", true),
    ];

    let result = inventory(&issues, &[99], IssueAvailability::Deleted);

    assert!(result.confirmed().is_empty());
    assert_eq!(result.checks(), 0);
}

#[test]
fn unused_deletion_is_not_retained_indefinitely() {
    let issues = [issue(1, "## Hierarchy\n\nParent:\n\nbase", true)];

    let result = inventory(&issues, &[99], IssueAvailability::Deleted);

    assert!(result.confirmed().is_empty());
}

#[test]
fn unavailable_issue_is_not_confirmed_as_deleted() {
    let issues = [issue(1, "- [ ] #99", true)];

    let result = inventory(&issues, &[], IssueAvailability::Unavailable);

    assert!(result.confirmed().is_empty());
    assert!(result.unavailable().contains(&99));
}

#[test]
fn accessible_missing_issue_is_distinguished_from_deletion() {
    let issues = [issue(1, "- [ ] #99", true)];

    let result = inventory(&issues, &[], IssueAvailability::Present);

    assert!(result.confirmed().is_empty());
    assert!(result.recovered().contains(&99));
}

#[test]
fn unsupported_provider_does_not_confirm_deletion() {
    let issues = [issue(1, "- [ ] #99", true), issue(2, "- [ ] #100", true)];

    let mut calls = 0;

    let result = RelationshipInventory::collect(&issues, &BTreeSet::new(), |_| {
        calls += 1;
        Ok(IssueAvailability::Unsupported)
    })
    .unwrap();

    assert_eq!(calls, 1);
    assert_eq!(result.checks(), 0);
    assert_eq!(result.unavailable().len(), 2);
    assert!(result.confirmed().is_empty());
}

#[test]
fn verification_errors_are_propagated() {
    let issues = [issue(1, "- [ ] #99", true)];

    let result = RelationshipInventory::collect(&issues, &BTreeSet::new(), |_| {
        Err("Forge unavailable".to_string())
    });

    assert_eq!(result.unwrap_err(), "Forge unavailable");
}

#[test]
fn deleted_child_does_not_prevent_remaining_children_from_completing() {
    let mut issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #99", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    issues[0].refresh_deleted_references(&BTreeSet::from([99]));

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.progress(1).total(), 1);
    assert_eq!(hierarchy.progress(1).percentage(), Some(100));
    assert!(hierarchy.complete(1));
}

#[test]
fn deleting_last_child_does_not_complete_parent() {
    let mut issues = [issue(1, "## Hierarchy\n\nParent:\n\nepic\n- [ ] #99", true)];

    issues[0].refresh_deleted_references(&BTreeSet::from([99]));

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.progress(1).total(), 0);
    assert!(!hierarchy.complete(1));
}

#[test]
fn deleted_parent_does_not_create_a_structural_error() {
    let mut issues = [issue(1, "## Hierarchy\n\nParent:\n\n#99", true)];

    issues[0].refresh_deleted_references(&BTreeSet::from([99]));

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(1), None);
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn deleted_parent_does_not_prevent_independent_dependencies() {
    let mut issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #2", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#99", true),
    ];

    issues[1].refresh_deleted_references(&BTreeSet::from([99]));

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(hierarchy.parent(2), None);
    assert!(hierarchy.dependencies(1).unwrap().contains(&2));
    assert!(hierarchy.problems().is_empty());
}

#[test]
fn unconfirmed_missing_child_blocks_completion() {
    let issues = [
        issue(1, "## Hierarchy\n\nParent:\n\nbase\n- [ ] #99", true),
        issue(2, "## Hierarchy\n\nParent:\n\n#1", false),
    ];

    let hierarchy = IssueHierarchy::build(&issues).unwrap();

    assert!(!hierarchy.complete(1));
    assert!(hierarchy.progress(1).unavailable().contains(&99));
}

#[test]
fn deletion_refresh_is_idempotent() {
    let mut relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\n- [ ] #13");
    let deleted = BTreeSet::from([12, 13]);

    relationships.refresh_deleted_references(&deleted);

    let first = relationships.clone();

    relationships.refresh_deleted_references(&deleted);

    assert_eq!(first, relationships);
}

#[test]
fn removed_deletion_evidence_reactivates_the_reference() {
    let mut relationships = IssueRelationships::parse("- [ ] #12");

    relationships.refresh_deleted_references(&BTreeSet::from([12]));
    relationships.refresh_deleted_references(&BTreeSet::new());

    assert_eq!(relationships.active_tasks().collect::<Vec<_>>(), vec![12],);
}
