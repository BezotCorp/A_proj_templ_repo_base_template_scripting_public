use crate::automation::IssueEvent;
use crate::constants::LABEL_REQUIRED_MISSING;

#[test]
fn closed_issue_requires_collection() {
    assert!(IssueEvent::Closed.requires_scan(None));
}

#[test]
fn assignment_requires_collection() {
    assert!(IssueEvent::Assigned.requires_scan(None));
}

#[test]
fn removal_of_assignment_requires_collection() {
    assert!(IssueEvent::Unassigned.requires_scan(None));
}

#[test]
fn required_information_label_requires_collection() {
    assert!(IssueEvent::Labeled.requires_scan(Some(LABEL_REQUIRED_MISSING)));
}

#[test]
fn removal_of_required_information_label_requires_collection() {
    assert!(IssueEvent::Unlabeled.requires_scan(Some(LABEL_REQUIRED_MISSING)));
}

#[test]
fn unrelated_label_does_not_require_collection() {
    assert!(!IssueEvent::Labeled.requires_scan(Some("documentation")));
}

#[test]
fn development_status_label_does_not_trigger_a_feedback_loop() {
    assert!(!IssueEvent::Labeled.requires_scan(Some("done-in-dev")));
    assert!(!IssueEvent::Unlabeled.requires_scan(Some("done-in-dev")));
}

#[test]
fn missing_changed_label_does_not_trigger_collection() {
    assert!(!IssueEvent::Labeled.requires_scan(None));
    assert!(!IssueEvent::Unlabeled.requires_scan(None));
}

#[test]
fn assignment_changes_refresh_automatic_closures() {
    assert!(IssueEvent::Assigned.refreshes_assignments());
    assert!(IssueEvent::Unassigned.refreshes_assignments());
}

#[test]
fn label_changes_refresh_neutralization() {
    assert!(IssueEvent::Labeled.refreshes_closures());
    assert!(IssueEvent::Unlabeled.refreshes_closures());
}

#[test]
fn closed_issue_does_not_refresh_pull_request_assignments() {
    assert!(!IssueEvent::Closed.refreshes_assignments());
    assert!(!IssueEvent::Closed.refreshes_closures());
}

#[test]
fn supported_event_names_are_parsed() {
    for event in ["closed", "assigned", "unassigned", "labeled", "unlabeled"] {
        assert!(IssueEvent::parse(event).is_ok());
    }
}

#[test]
fn unknown_event_is_rejected() {
    assert!(IssueEvent::parse("unexpected").is_err());
}
