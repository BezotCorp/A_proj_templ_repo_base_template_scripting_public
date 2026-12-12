use crate::automation::AutomationContext;
use crate::scan::{BranchHead, ScanData};
use crate::test_support::{issue, pull_request};

fn context(item_number: u64) -> AutomationContext {
    let data = ScanData::new(
        vec![issue(12), issue(40)],
        vec![pull_request(7)],
        Vec::new(),
        BranchHead::new("main", None),
        "2026-01-01T00:00:00Z",
    )
    .expect("valid scan data");

    AutomationContext::from_parts(data, item_number)
}

#[test]
fn item_number_is_the_one_given() {
    assert_eq!(context(7).item_number(), 7);
}

#[test]
fn item_returns_the_pull_request_of_the_item_number() {
    let context = context(7);

    let item = context.item().expect("pull request #7 exists");

    assert_eq!(item.metadata().number(), 7);
}

#[test]
fn item_names_the_missing_pull_request() {
    let error = context(9).item().err().expect("pull request #9 is unknown");

    assert_eq!(error, "PR #9 was not found in scan/prs.ron");
}

#[test]
fn issue_returns_a_known_issue() {
    assert_eq!(
        context(7).issue(12).map(|issue| issue.metadata().number()),
        Some(12)
    );
}

#[test]
fn issue_is_none_for_an_unknown_number() {
    assert!(context(7).issue(13).is_none());
}

#[test]
fn issue_ref_accepts_a_hash_prefixed_number() {
    assert_eq!(
        context(7)
            .issue_ref("#40")
            .map(|issue| issue.metadata().number()),
        Some(40)
    );
}

#[test]
fn issue_ref_accepts_a_bare_number() {
    assert_eq!(
        context(7)
            .issue_ref("12")
            .map(|issue| issue.metadata().number()),
        Some(12)
    );
}

#[test]
fn issue_ref_is_none_for_a_non_numeric_reference() {
    assert!(context(7).issue_ref("#abc").is_none());
    assert!(context(7).issue_ref("").is_none());
}

#[test]
fn issue_ref_is_none_for_an_unknown_issue() {
    assert!(context(7).issue_ref("#13").is_none());
}
