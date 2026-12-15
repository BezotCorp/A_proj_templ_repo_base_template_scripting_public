use crate::directives::{AutomationKeywords, DirectiveDecision};

#[test]
fn closes_maps_to_close() {
    assert_eq!(
        DirectiveDecision::from_keyword(AutomationKeywords::Closes),
        DirectiveDecision::Close
    );
}

#[test]
fn reopen_maps_to_reopen() {
    assert_eq!(
        DirectiveDecision::from_keyword(AutomationKeywords::Reopen),
        DirectiveDecision::Reopen
    );
}

#[test]
fn decision_names_are_stable() {
    assert_eq!(DirectiveDecision::Close.as_str(), "close");
    assert_eq!(DirectiveDecision::Reopen.as_str(), "reopen");
}
