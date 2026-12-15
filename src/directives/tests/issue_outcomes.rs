use crate::directives::{DirectiveDecision, DirectiveEvent, IssueOutcomes};

fn outcomes(payload: &str) -> IssueOutcomes {
    IssueOutcomes::from_events(&DirectiveEvent::parse_all(payload).expect("valid payload"))
}

#[test]
fn closure_and_reopening_are_collected_separately() {
    let outcomes = outcomes("Closes #1\nReopen #2");

    assert!(outcomes.closing().contains("#1"));
    assert!(outcomes.reopening().contains("#2"));
}

#[test]
fn rejected_directives_have_no_effect() {
    let outcomes = outcomes("Closes rejected #1\nReopen rejected #2");

    assert!(outcomes.closing().is_empty());
    assert!(outcomes.reopening().is_empty());
}

#[test]
fn repeated_references_are_deduplicated() {
    let outcomes = outcomes("Closes #12\nCloses #12");

    assert_eq!(outcomes.closing().len(), 1);
}

#[test]
fn similar_issue_numbers_remain_distinct() {
    let outcomes = outcomes("Closes #12\nReopen #123");

    assert!(outcomes.conflicting().is_empty());
}

#[test]
fn conflicting_references_are_detected() {
    let outcomes = outcomes("Closes #12\nReopen #12");

    assert_eq!(outcomes.conflicting(), ["#12"]);
}

#[test]
fn close_decision_removes_reopening() {
    let mut outcomes = outcomes("Closes #12\nReopen #12");

    outcomes.decide("#12", DirectiveDecision::Close);

    assert!(outcomes.closing().contains("#12"));
    assert!(outcomes.reopening().is_empty());
}

#[test]
fn reopen_decision_removes_closure() {
    let mut outcomes = outcomes("Closes #12\nReopen #12");

    outcomes.decide("#12", DirectiveDecision::Reopen);

    assert!(outcomes.reopening().contains("#12"));
    assert!(outcomes.closing().is_empty());
}

#[test]
fn unresolved_issues_can_be_excluded_from_both_lists() {
    let mut outcomes = outcomes("Closes #12\nReopen #12");

    outcomes.exclude("#12");

    assert!(outcomes.closing().is_empty());
    assert!(outcomes.reopening().is_empty());
}
