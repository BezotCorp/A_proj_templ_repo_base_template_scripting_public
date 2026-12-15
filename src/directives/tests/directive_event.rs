use crate::directives::{AutomationKeywords, DirectiveEvent};

#[test]
fn directives_preserve_source_order() {
    let events =
        DirectiveEvent::parse_all("Closes #12, then Reopen #13").expect("valid directives");

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].issue(), "#12");
    assert_eq!(events[1].issue(), "#13");
    assert_eq!(events[0].keyword(), AutomationKeywords::Closes);
    assert_eq!(events[1].keyword(), AutomationKeywords::Reopen);
}

#[test]
fn rejected_directives_are_identified() {
    let events = DirectiveEvent::parse_all("Closes rejected #12\nReopen rejected #13")
        .expect("valid directives");

    assert_eq!(events.len(), 2);
    assert!(events.iter().all(DirectiveEvent::is_rejected));
}

#[test]
fn removed_aliases_are_ignored() {
    let events = DirectiveEvent::parse_all("Fixes #12\nReopens #13\nCancel-Closes #14\nClose #15")
        .expect("valid payload");

    assert!(events.is_empty());
}

#[test]
fn cancelled_closes_is_not_a_closes_suffix() {
    let events = DirectiveEvent::parse_all("Cancel-Closes #42").expect("valid payload");

    assert!(events.is_empty());
}

#[test]
fn directives_are_case_insensitive() {
    let events = DirectiveEvent::parse_all("CLOSES #1\nREOPEN #2").expect("valid payload");

    assert_eq!(events.len(), 2);
}

#[test]
fn plain_issue_references_are_ignored() {
    let events = DirectiveEvent::parse_all("See #12 and #13.").expect("valid payload");

    assert!(events.is_empty());
}

#[test]
fn zero_is_not_an_issue_number() {
    assert!(
        DirectiveEvent::parse_all("Closes #0")
            .expect("valid payload")
            .is_empty()
    );
}

#[test]
fn issue_numbers_cannot_overflow() {
    assert!(DirectiveEvent::parse_all("Closes #18446744073709551616").is_err());
}

#[test]
fn directive_cannot_consume_the_next_line() {
    let events = DirectiveEvent::parse_all("Closes\n#12").expect("valid payload");

    assert!(events.is_empty());
}
