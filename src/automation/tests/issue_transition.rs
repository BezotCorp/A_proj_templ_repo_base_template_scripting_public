use crate::actions::ActionPlan;
use crate::automation::IssueTransition;

#[test]
fn merged_open_issue_receives_the_label() {
    assert_eq!(
        IssueTransition::merged(true, false),
        IssueTransition::MarkDone
    );
}

#[test]
fn merged_already_marked_issue_is_unchanged() {
    assert_eq!(
        IssueTransition::merged(true, true),
        IssueTransition::Unchanged
    );
}

#[test]
fn merged_closed_issue_is_unchanged() {
    assert_eq!(
        IssueTransition::merged(false, false),
        IssueTransition::Unchanged
    );
}

#[test]
fn merged_closed_marked_issue_is_unchanged() {
    assert_eq!(
        IssueTransition::merged(false, true),
        IssueTransition::Unchanged
    );
}

#[test]
fn closed_marked_issue_loses_the_label() {
    assert_eq!(
        IssueTransition::closed(false, true),
        IssueTransition::RemoveDone
    );
}

#[test]
fn closed_unmarked_issue_is_unchanged() {
    assert_eq!(
        IssueTransition::closed(false, false),
        IssueTransition::Unchanged
    );
}

#[test]
fn open_marked_issue_keeps_its_label_on_a_stale_close_event() {
    assert_eq!(
        IssueTransition::closed(true, true),
        IssueTransition::Unchanged
    );
}

#[test]
fn open_unmarked_issue_ignores_a_stale_close_event() {
    assert_eq!(
        IssueTransition::closed(true, false),
        IssueTransition::Unchanged
    );
}

#[test]
fn reopen_on_open_unmarked_issue_is_unchanged() {
    assert_eq!(
        IssueTransition::reopened(true, false),
        IssueTransition::Unchanged
    );
}

#[test]
fn reopen_on_open_marked_issue_only_removes_the_label() {
    assert_eq!(
        IssueTransition::reopened(true, true),
        IssueTransition::RemoveDone
    );
}

#[test]
fn reopen_on_closed_unmarked_issue_only_reopens() {
    assert_eq!(
        IssueTransition::reopened(false, false),
        IssueTransition::Reopen
    );
}

#[test]
fn reopen_on_closed_marked_issue_reopens_and_removes_the_label() {
    assert_eq!(
        IssueTransition::reopened(false, true),
        IssueTransition::ReopenAndRemoveDone
    );
}

#[test]
fn unchanged_transition_schedules_no_action() {
    let mut plan = ActionPlan::new();

    IssueTransition::Unchanged.schedule(&mut plan, 12, "done-in-dev");

    assert!(plan.is_empty());
}

#[test]
fn mark_done_schedules_an_action() {
    let mut plan = ActionPlan::new();

    IssueTransition::MarkDone.schedule(&mut plan, 12, "done-in-dev");

    assert!(!plan.is_empty());
}

#[test]
fn repeated_merge_after_label_application_is_unchanged() {
    assert_eq!(
        IssueTransition::merged(true, false),
        IssueTransition::MarkDone
    );

    assert_eq!(
        IssueTransition::merged(true, true),
        IssueTransition::Unchanged
    );
}

#[test]
fn repeated_reopen_after_state_synchronization_is_unchanged() {
    assert_eq!(
        IssueTransition::reopened(false, true),
        IssueTransition::ReopenAndRemoveDone
    );

    assert_eq!(
        IssueTransition::reopened(true, false),
        IssueTransition::Unchanged
    );
}

#[test]
fn missing_required_information_prevents_development_completion() {
    assert_eq!(
        IssueTransition::development_status(true, false, true),
        IssueTransition::Unchanged,
    );
}

#[test]
fn complete_information_allows_development_completion() {
    assert_eq!(
        IssueTransition::development_status(true, false, false),
        IssueTransition::MarkDone,
    );
}

#[test]
fn missing_information_does_not_reopen_closed_issues() {
    assert_eq!(
        IssueTransition::development_status(false, false, true),
        IssueTransition::Unchanged,
    );
}

#[test]
fn existing_development_status_remains_idempotent() {
    assert_eq!(
        IssueTransition::development_status(true, true, false),
        IssueTransition::Unchanged,
    );
}
