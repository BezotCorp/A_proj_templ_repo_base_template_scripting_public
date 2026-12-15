use crate::automation::ReconciliationMode;
use crate::defaults::{DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, SYNC_MAIN_INTO_DEV};

#[test]
fn development_pull_request_requires_reporting_and_reopening() {
    let mode =
        ReconciliationMode::resolve(DEFAULT_DEVELOPMENT_BRANCH, "feat/customer", true, false)
            .expect("valid development pull request");

    assert_eq!(mode, ReconciliationMode::Development);
    assert!(mode.writes_description());
    assert!(mode.reopens_issues());
    assert!(!mode.marks_development_status());
}

#[test]
fn merged_development_pull_request_updates_issue_status() {
    let mode =
        ReconciliationMode::resolve(DEFAULT_DEVELOPMENT_BRANCH, "feat/customer", false, true)
            .expect("merged development pull request");

    assert_eq!(mode, ReconciliationMode::DevelopmentMerge);
    assert!(mode.marks_development_status());
    assert!(mode.reopens_issues());
    assert!(!mode.writes_description());
}

#[test]
fn main_pull_request_only_requires_reporting() {
    let mode = ReconciliationMode::resolve(DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, true, false)
        .expect("valid main pull request");

    assert_eq!(mode, ReconciliationMode::Report);
    assert!(mode.writes_description());
    assert!(!mode.reopens_issues());
    assert!(!mode.marks_development_status());
}

#[test]
fn merged_main_pull_request_is_handled_by_branch_synchronization() {
    let mode = ReconciliationMode::resolve(DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, false, true)
        .expect("merged main pull request");

    assert_eq!(mode, ReconciliationMode::Ignore);
}

#[test]
fn abandoned_pull_request_does_not_mutate_issues() {
    let mode =
        ReconciliationMode::resolve(DEFAULT_DEVELOPMENT_BRANCH, "feat/customer", false, false)
            .expect("closed pull request");

    assert_eq!(mode, ReconciliationMode::Ignore);
}

#[test]
fn technical_synchronization_pull_request_is_excluded() {
    let mode =
        ReconciliationMode::resolve(DEFAULT_DEVELOPMENT_BRANCH, SYNC_MAIN_INTO_DEV, true, false)
            .expect("technical pull request");

    assert_eq!(mode, ReconciliationMode::Ignore);
}

#[test]
fn merged_technical_pull_request_does_not_replay_issue_directives() {
    let mode =
        ReconciliationMode::resolve(DEFAULT_DEVELOPMENT_BRANCH, SYNC_MAIN_INTO_DEV, false, true)
            .expect("merged technical pull request");

    assert_eq!(mode, ReconciliationMode::Ignore);
}

#[test]
fn unrelated_target_branch_is_ignored() {
    let mode = ReconciliationMode::resolve("experiment", "feat/customer", true, false)
        .expect("unmanaged branch");

    assert_eq!(mode, ReconciliationMode::Ignore);
}

#[test]
fn missing_target_branch_is_rejected() {
    assert!(ReconciliationMode::resolve("", "feature", true, false).is_err());
}

#[test]
fn missing_source_branch_is_rejected() {
    assert!(ReconciliationMode::resolve("dev", "", true, false).is_err());
}

#[test]
fn inconsistent_merged_state_is_rejected() {
    assert!(ReconciliationMode::resolve("dev", "feature", true, true).is_err());
}

#[test]
fn ignored_events_have_no_side_effects() {
    let mode = ReconciliationMode::Ignore;

    assert!(!mode.writes_description());
    assert!(!mode.reopens_issues());
    assert!(!mode.marks_development_status());
}
