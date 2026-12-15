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

#[test]
fn deletion_is_a_supported_issue_event() {
    assert_eq!(IssueEvent::parse("deleted"), Ok(IssueEvent::Deleted));
}

#[test]
fn transfer_is_a_supported_issue_event() {
    assert_eq!(
        IssueEvent::parse("transferred"),
        Ok(IssueEvent::Transferred)
    );
}

#[test]
fn deletion_requires_a_complete_repository_rebuild() {
    assert!(IssueEvent::Deleted.requires_scan(None));
    assert!(IssueEvent::Deleted.requires_rebuild());
}

#[test]
fn transfer_requires_a_complete_repository_rebuild() {
    assert!(IssueEvent::Transferred.requires_scan(None));
    assert!(IssueEvent::Transferred.requires_rebuild());
}

#[test]
fn ordinary_events_preserve_incremental_collection() {
    for event in [
        IssueEvent::Closed,
        IssueEvent::Assigned,
        IssueEvent::Unassigned,
        IssueEvent::Labeled,
        IssueEvent::Unlabeled,
    ] {
        assert!(!event.requires_rebuild());
    }
}

#[test]
fn deleted_issues_refresh_assignment_based_closures() {
    assert!(IssueEvent::Deleted.refreshes_assignments());
    assert!(IssueEvent::Deleted.refreshes_closures());
}

#[test]
fn transferred_issues_refresh_assignment_based_closures() {
    assert!(IssueEvent::Transferred.refreshes_assignments());
    assert!(IssueEvent::Transferred.refreshes_closures());
}

#[test]
fn deletion_does_not_depend_on_a_changed_label() {
    assert!(IssueEvent::Deleted.requires_scan(Some("documentation")));
}

#[test]
fn transfer_does_not_depend_on_a_changed_label() {
    assert!(IssueEvent::Transferred.requires_scan(Some("documentation")));
}

#[test]
fn opened_issue_is_recognized() {
    assert_eq!(IssueEvent::parse("opened").unwrap(), IssueEvent::Opened);
}

#[test]
fn edited_issue_is_recognized() {
    assert_eq!(IssueEvent::parse("edited").unwrap(), IssueEvent::Edited);
}

#[test]
fn reopened_issue_is_recognized() {
    assert_eq!(IssueEvent::parse("reopened").unwrap(), IssueEvent::Reopened);
}

#[test]
fn hierarchy_events_require_collection() {
    for event in [IssueEvent::Opened, IssueEvent::Edited, IssueEvent::Reopened] {
        assert!(event.requires_scan(None));
    }
}

#[test]
fn hierarchy_events_preserve_incremental_collection() {
    for event in [IssueEvent::Opened, IssueEvent::Edited, IssueEvent::Reopened] {
        assert!(!event.requires_rebuild());
    }
}

#[test]
fn assignment_events_do_not_refresh_hierarchy() {
    assert!(!IssueEvent::Assigned.refreshes_hierarchy());
    assert!(!IssueEvent::Unassigned.refreshes_hierarchy());
}

#[test]
fn removal_events_refresh_hierarchy() {
    assert!(IssueEvent::Deleted.refreshes_hierarchy());
    assert!(IssueEvent::Transferred.refreshes_hierarchy());
}

#[test]
fn parent_synchronization_requires_a_declaration_event() {
    assert!(IssueEvent::Opened.synchronizes_parent());
    assert!(IssueEvent::Edited.synchronizes_parent());
    assert!(!IssueEvent::Closed.synchronizes_parent());
    assert!(!IssueEvent::Reopened.synchronizes_parent());
}

#[test]
fn explicit_reopening_preserves_the_source_state() {
    assert!(IssueEvent::Reopened.preserves_open_state());
    assert!(IssueEvent::Opened.preserves_open_state());
    assert!(!IssueEvent::Closed.preserves_open_state());
    assert!(!IssueEvent::Edited.preserves_open_state());
}

#[test]
fn hierarchy_edits_do_not_refresh_assignments() {
    assert!(!IssueEvent::Edited.refreshes_assignments());
    assert!(!IssueEvent::Opened.refreshes_assignments());
    assert!(!IssueEvent::Reopened.refreshes_assignments());
}

#[test]
fn hierarchy_edits_do_not_refresh_closure_directives() {
    assert!(!IssueEvent::Edited.refreshes_closures());
    assert!(!IssueEvent::Opened.refreshes_closures());
    assert!(!IssueEvent::Reopened.refreshes_closures());
}
