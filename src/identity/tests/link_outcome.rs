use crate::identity::LinkOutcome;

#[test]
fn only_a_new_link_changes_the_registry() {
    assert!(LinkOutcome::Linked.changes_registry());
    assert!(!LinkOutcome::AlreadyLinked.changes_registry());
}

#[test]
fn describe_reports_a_new_link() {
    assert_eq!(
        LinkOutcome::Linked.describe("alice", 3),
        "Linked alice to internal identity 3."
    );
}

#[test]
fn describe_reports_an_existing_link() {
    assert_eq!(
        LinkOutcome::AlreadyLinked.describe("alice", 3),
        "alice was already linked to internal identity 3."
    );
}
