use crate::automation::CascadeTransition;

#[test]
fn completed_open_parent_is_closed() {
    assert_eq!(
        CascadeTransition::resolve(true, true, true, false, false),
        CascadeTransition::Close,
    );
}

#[test]
fn incomplete_closed_parent_is_reopened() {
    assert_eq!(
        CascadeTransition::resolve(false, true, false, false, false),
        CascadeTransition::Reopen,
    );
}

#[test]
fn completed_closed_parent_is_preserved() {
    assert_eq!(
        CascadeTransition::resolve(false, true, true, false, false),
        CascadeTransition::Preserve,
    );
}

#[test]
fn incomplete_open_parent_is_preserved() {
    assert_eq!(
        CascadeTransition::resolve(true, true, false, false, false),
        CascadeTransition::Preserve,
    );
}

#[test]
fn empty_parent_is_not_closed() {
    assert_eq!(
        CascadeTransition::resolve(true, false, true, false, false),
        CascadeTransition::Preserve,
    );
}

#[test]
fn empty_closed_parent_is_not_reopened() {
    assert_eq!(
        CascadeTransition::resolve(false, false, false, false, false),
        CascadeTransition::Preserve,
    );
}

#[test]
fn explicit_reopening_is_preserved() {
    assert_eq!(
        CascadeTransition::resolve(true, true, true, false, true),
        CascadeTransition::Preserve,
    );
}

#[test]
fn blocked_parent_is_not_closed() {
    assert_eq!(
        CascadeTransition::resolve(true, true, true, true, false),
        CascadeTransition::Blocked,
    );
}

#[test]
fn blocked_parent_is_not_reopened() {
    assert_eq!(
        CascadeTransition::resolve(false, true, false, true, false),
        CascadeTransition::Blocked,
    );
}

#[test]
fn close_projects_a_closed_state() {
    assert!(!CascadeTransition::Close.projected_open(true));
}

#[test]
fn reopen_projects_an_open_state() {
    assert!(CascadeTransition::Reopen.projected_open(false));
}

#[test]
fn blocked_transition_preserves_current_state() {
    assert!(CascadeTransition::Blocked.projected_open(true));
    assert!(!CascadeTransition::Blocked.projected_open(false));
}

#[test]
fn only_actual_transitions_change_state() {
    assert!(CascadeTransition::Close.changes_state());
    assert!(CascadeTransition::Reopen.changes_state());
    assert!(!CascadeTransition::Blocked.changes_state());
    assert!(!CascadeTransition::Preserve.changes_state());
}
