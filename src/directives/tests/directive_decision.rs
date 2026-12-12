use crate::directives::{AutomationKeywords, DirectiveDecision, DirectiveEvent};

fn infer(payload: &str) -> std::collections::BTreeMap<String, DirectiveDecision> {
    DirectiveDecision::infer(&DirectiveEvent::parse_all(payload).expect("valid payload"))
}

#[test]
fn from_keyword_maps_decisions_and_drops_cancellations() {
    assert!(
        DirectiveDecision::from_keyword(AutomationKeywords::Closes)
            == Some(DirectiveDecision::Close)
    );
    assert!(
        DirectiveDecision::from_keyword(AutomationKeywords::Reopen)
            == Some(DirectiveDecision::Reopen)
    );
    assert!(DirectiveDecision::from_keyword(AutomationKeywords::CancelCloses).is_none());
}

#[test]
fn as_str_names_the_decision() {
    assert_eq!(DirectiveDecision::Close.as_str(), "close");
    assert_eq!(DirectiveDecision::Reopen.as_str(), "reopen");
}

#[test]
fn infer_keeps_the_last_directive_of_an_issue() {
    let inferred = infer("closes #1\nreopens #1\ncloses #2");

    assert!(inferred["#1"] == DirectiveDecision::Reopen);
    assert!(inferred["#2"] == DirectiveDecision::Close);
}

#[test]
fn infer_withdraws_a_pending_close_when_cancelled() {
    assert!(infer("closes #1\ncancel-closes #1").is_empty());
}

#[test]
fn infer_keeps_a_reopen_when_a_close_is_cancelled() {
    let inferred = infer("reopens #1\ncancel-closes #1");

    assert!(inferred["#1"] == DirectiveDecision::Reopen);
}
