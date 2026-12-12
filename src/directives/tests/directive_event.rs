use crate::directives::{AutomationKeywords, DirectiveEvent};

#[test]
fn parse_all_reads_every_mention_in_order() {
    let events = DirectiveEvent::parse_all("Closes #12, then fixes #13 and Reopens #14")
        .expect("valid payload");

    let issues = events.iter().map(DirectiveEvent::issue).collect::<Vec<_>>();
    assert_eq!(issues, ["#12", "#13", "#14"]);
    assert!(events[0].keyword() == AutomationKeywords::Closes);
    assert!(events[1].keyword() == AutomationKeywords::Closes);
    assert!(events[2].keyword() == AutomationKeywords::Reopen);
}

#[test]
fn parse_all_flags_rejected_mentions() {
    let events =
        DirectiveEvent::parse_all("closes rejected #12 and closes #13").expect("valid payload");

    assert!(events[0].is_rejected());
    assert!(!events[1].is_rejected());
}

#[test]
fn parse_all_is_case_insensitive() {
    let events = DirectiveEvent::parse_all("CLOSES #1\nCancel-Closes #1").expect("valid payload");

    assert_eq!(events.len(), 2);
    assert!(events[1].keyword().is_cancellation());
}

#[test]
fn parse_all_finds_nothing_in_plain_text() {
    let events =
        DirectiveEvent::parse_all("Nothing to see, see issue 12 or #12.").expect("valid payload");

    assert!(events.is_empty());
}
