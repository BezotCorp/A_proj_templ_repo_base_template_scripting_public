use crate::directives::AutomationKeywords;

#[test]
fn accepts_closes_and_reopen() {
    assert_eq!(
        AutomationKeywords::parse("Closes"),
        Some(AutomationKeywords::Closes)
    );
    assert_eq!(
        AutomationKeywords::parse("Reopen"),
        Some(AutomationKeywords::Reopen)
    );
}

#[test]
fn keywords_are_case_insensitive() {
    assert_eq!(
        AutomationKeywords::parse("  CLOSES "),
        Some(AutomationKeywords::Closes)
    );
    assert_eq!(
        AutomationKeywords::parse("REOPEN"),
        Some(AutomationKeywords::Reopen)
    );
}

#[test]
fn unsupported_keywords_are_rejected() {
    for keyword in ["close", "fixes", "reopens", "cancel-closes", "resolves", ""] {
        assert!(AutomationKeywords::parse(keyword).is_none());
    }
}

#[test]
fn closing_and_reopening_are_distinct() {
    assert!(AutomationKeywords::Closes.is_closing_action());
    assert!(!AutomationKeywords::Closes.is_reopening_action());
    assert!(AutomationKeywords::Reopen.is_reopening_action());
    assert!(!AutomationKeywords::Reopen.is_closing_action());
}

#[test]
fn explicit_decisions_use_their_own_syntax() {
    let payload = "Directive Decision: #12 => close\nDirective Decision: #13 => reopen";

    let decisions = AutomationKeywords::parse_directives(payload).expect("valid decisions");

    assert_eq!(decisions["#12"], AutomationKeywords::Closes);
    assert_eq!(decisions["#13"], AutomationKeywords::Reopen);
}

#[test]
fn repeated_identical_decisions_are_accepted() {
    let payload = "Directive Decision: #12 => close\nDirective Decision: #12 => close";

    let decisions = AutomationKeywords::parse_directives(payload).expect("same decision");

    assert_eq!(decisions.len(), 1);
}

#[test]
fn contradictory_explicit_decisions_are_rejected() {
    let payload = "Directive Decision: #12 => close\nDirective Decision: #12 => reopen";

    assert!(AutomationKeywords::parse_directives(payload).is_err());
}
