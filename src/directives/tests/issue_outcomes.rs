use crate::directives::{DirectiveEvent, IssueOutcomes};

fn outcomes(payload: &str) -> IssueOutcomes {
    IssueOutcomes::from_events(&DirectiveEvent::parse_all(payload).expect("valid payload"))
}

fn names(issues: &std::collections::BTreeSet<String>) -> Vec<&str> {
    issues.iter().map(String::as_str).collect()
}

#[test]
fn closing_and_reopening_are_collected_apart() {
    let outcomes = outcomes("closes #1\nfixes #2\nreopens #3");

    assert_eq!(names(outcomes.closing()), ["#1", "#2"]);
    assert_eq!(names(outcomes.reopening()), ["#3"]);
}

#[test]
fn a_rejected_mention_counts_for_nothing() {
    let outcomes = outcomes("closes rejected #1\nreopens rejected #2");

    assert!(outcomes.closing().is_empty());
    assert!(outcomes.reopening().is_empty());
}

#[test]
fn a_cancellation_removes_the_close_that_came_before() {
    let outcomes = outcomes("closes #1\ncloses #2\ncancel-closes #1");

    assert_eq!(names(outcomes.closing()), ["#2"]);
}

#[test]
fn a_cancellation_does_not_touch_reopens() {
    let outcomes = outcomes("reopens #1\ncancel-closes #1");

    assert_eq!(names(outcomes.reopening()), ["#1"]);
}

#[test]
fn conflicting_lists_issues_both_closed_and_reopened() {
    let outcomes = outcomes("closes #1\nreopens #1\ncloses #2\nreopens #3");

    assert_eq!(outcomes.conflicting(), ["#1"]);
}

#[test]
fn no_conflict_without_overlap() {
    assert!(outcomes("closes #1\nreopens #2").conflicting().is_empty());
}
