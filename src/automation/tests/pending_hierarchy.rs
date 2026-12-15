use std::collections::BTreeSet;

use crate::automation::{IssueEvent, PendingHierarchy};

#[test]
fn missing_recovery_inventory_is_empty() {
    assert!(PendingHierarchy::load(None).unwrap().is_empty());
}

#[test]
fn malformed_recovery_inventory_is_rejected() {
    assert!(PendingHierarchy::load(Some("invalid")).is_err());
}

#[test]
fn pending_hierarchy_survives_serialization() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(12, BTreeSet::from([1, 2]), IssueEvent::Edited, "first")
        .unwrap();

    let encoded = pending.render().unwrap();

    assert_eq!(PendingHierarchy::load(Some(&encoded)).unwrap(), pending,);
}

#[test]
fn repeated_events_preserve_previous_owners() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(12, BTreeSet::from([1]), IssueEvent::Edited, "first")
        .unwrap();

    pending
        .register(12, BTreeSet::from([2]), IssueEvent::Edited, "second")
        .unwrap();

    assert_eq!(pending.owners(12), BTreeSet::from([1, 2]));
}

#[test]
fn older_acknowledgement_preserves_newer_work() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(12, BTreeSet::new(), IssueEvent::Closed, "first")
        .unwrap();

    let completed = pending.clone();

    pending
        .register(12, BTreeSet::new(), IssueEvent::Reopened, "second")
        .unwrap();

    assert_eq!(pending.acknowledge(&completed), 0);
    assert!(pending.preserves_open(12));
}

#[test]
fn acknowledgement_only_removes_completed_entries() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Closed, "one")
        .unwrap();

    let completed = pending.clone();

    pending
        .register(2, BTreeSet::new(), IssueEvent::Closed, "two")
        .unwrap();

    assert_eq!(pending.acknowledge(&completed), 1);
    assert_eq!(pending.numbers(), BTreeSet::from([2]));
}

#[test]
fn acknowledgement_is_idempotent() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Closed, "one")
        .unwrap();

    let completed = pending.clone();

    assert_eq!(pending.acknowledge(&completed), 1);
    assert_eq!(pending.acknowledge(&completed), 0);
    assert!(pending.is_empty());
}

#[test]
fn reopening_survives_a_description_edit() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Reopened, "one")
        .unwrap();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Edited, "two")
        .unwrap();

    assert!(pending.preserves_open(1));
    assert!(pending.synchronizes_parent(1));
}

#[test]
fn later_closure_cancels_open_preservation() {
    let mut pending = PendingHierarchy::default();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Reopened, "one")
        .unwrap();

    pending
        .register(1, BTreeSet::new(), IssueEvent::Closed, "two")
        .unwrap();

    assert!(!pending.preserves_open(1));
}

#[test]
fn invalid_recovery_issue_is_rejected() {
    let mut pending = PendingHierarchy::default();

    assert!(
        pending
            .register(0, BTreeSet::new(), IssueEvent::Edited, "one",)
            .is_err()
    );
}

#[test]
fn invalid_recovery_owner_is_rejected() {
    let mut pending = PendingHierarchy::default();

    assert!(
        pending
            .register(1, BTreeSet::from([0]), IssueEvent::Edited, "one",)
            .is_err()
    );
}

#[test]
fn missing_recovery_generation_is_rejected() {
    let mut pending = PendingHierarchy::default();

    assert!(
        pending
            .register(1, BTreeSet::new(), IssueEvent::Edited, "",)
            .is_err()
    );
}
