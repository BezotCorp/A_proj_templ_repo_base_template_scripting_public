use crate::directives::AutomationKeywords;

#[test]
fn parse_maps_every_spelling_to_its_keyword() {
    for closing in ["close", "closes", "fixes", "Fixes", "  CLOSES "] {
        assert!(AutomationKeywords::parse(closing) == Some(AutomationKeywords::Closes));
    }
    for reopening in ["reopen", "Reopens"] {
        assert!(AutomationKeywords::parse(reopening) == Some(AutomationKeywords::Reopen));
    }
    assert!(AutomationKeywords::parse("cancel-closes") == Some(AutomationKeywords::CancelCloses));
}

#[test]
fn parse_ignores_unknown_words() {
    assert!(AutomationKeywords::parse("resolves").is_none());
    assert!(AutomationKeywords::parse("").is_none());
}

#[test]
fn action_predicates_match_their_keyword_only() {
    assert!(AutomationKeywords::Closes.is_closing_action());
    assert!(!AutomationKeywords::Reopen.is_closing_action());
    assert!(AutomationKeywords::Reopen.is_reopening_action());
    assert!(!AutomationKeywords::CancelCloses.is_reopening_action());
    assert!(AutomationKeywords::CancelCloses.is_cancellation());
    assert!(!AutomationKeywords::Closes.is_cancellation());
}

#[test]
fn parse_directives_reads_explicit_decisions() {
    let payload = "Directive Decision: #12 => close\nDirective Decision: #13 => reopen";

    let directives = AutomationKeywords::parse_directives(payload).expect("valid payload");

    assert_eq!(directives.len(), 2);
    assert!(directives["#12"] == AutomationKeywords::Closes);
    assert!(directives["#13"] == AutomationKeywords::Reopen);
}

#[test]
fn parse_directives_drops_a_decision_that_was_cancelled() {
    let payload = "Directive Decision: #12 => close\ncancel-closes #12";

    let directives = AutomationKeywords::parse_directives(payload).expect("valid payload");

    assert!(directives.is_empty());
}

#[test]
fn parse_directives_cancels_whatever_the_case() {
    let payload = "Directive Decision: #12 => close\nCancel-Closes #12";

    let directives = AutomationKeywords::parse_directives(payload).expect("valid payload");

    assert!(directives.is_empty());
}
