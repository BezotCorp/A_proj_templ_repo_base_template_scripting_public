use crate::test_support::issue_with;

#[test]
fn has_label_matches_the_exact_label() {
    let issue = issue_with(1, &[], &["bug", "help wanted"], true);

    assert!(issue.metadata().has_label("bug"));
    assert!(issue.metadata().has_label("help wanted"));
    assert!(!issue.metadata().has_label("Bug"));
    assert!(!issue.metadata().has_label("help"));
}

#[test]
fn is_open_reflects_the_state() {
    assert!(issue_with(1, &[], &[], true).metadata().is_open());
    assert!(!issue_with(1, &[], &[], false).metadata().is_open());
}
