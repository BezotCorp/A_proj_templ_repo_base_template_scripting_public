use crate::automation::IssueProgress;

#[test]
fn empty_progress_is_not_complete() {
    let progress = IssueProgress::default();

    assert!(!progress.complete());
    assert_eq!(progress.percentage(), None);
}

#[test]
fn closed_issue_completes_progress() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(false));

    assert!(progress.complete());
    assert_eq!(progress.percentage(), Some(100));
}

#[test]
fn open_issue_prevents_completion() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(true));

    assert!(!progress.complete());
    assert_eq!(progress.percentage(), Some(0));
}

#[test]
fn unavailable_issue_prevents_completion() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(false));
    progress.record(13, None);

    assert!(!progress.complete());
    assert_eq!(progress.percentage(), Some(50));
}

#[test]
fn repeated_record_does_not_inflate_progress() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(true));
    progress.record(12, Some(true));

    assert_eq!(progress.total(), 1);
}

#[test]
fn reopening_replaces_previous_state() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(false));
    progress.record(12, Some(true));

    assert!(progress.closed().is_empty());
    assert!(progress.open().contains(&12));
    assert!(!progress.complete());
}

#[test]
fn recovered_issue_replaces_unavailable_state() {
    let mut progress = IssueProgress::default();

    progress.record(12, None);
    progress.record(12, Some(false));

    assert!(progress.unavailable().is_empty());
    assert!(progress.complete());
}

#[test]
fn partial_progress_is_rounded_down() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(false));
    progress.record(13, Some(true));
    progress.record(14, Some(true));

    assert_eq!(progress.percentage(), Some(33));
}

#[test]
fn unavailable_and_open_issues_remain_distinct() {
    let mut progress = IssueProgress::default();

    progress.record(12, Some(true));
    progress.record(13, None);

    assert_eq!(progress.open().len(), 1);
    assert_eq!(progress.unavailable().len(), 1);
    assert_eq!(progress.total(), 2);
}
