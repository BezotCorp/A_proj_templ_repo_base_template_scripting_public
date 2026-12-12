use crate::constants::{PATH_COMMITS, PATH_ISSUES, PATH_PRS, SCAN_SCHEMA_VERSION};
use crate::scan::{BranchHead, LatestIndex};
use crate::test_support::{commit, issue, pull_request};

const SYNCED_AT: &str = "2026-01-01T00:00:00Z";

fn rendered(index: &LatestIndex) -> String {
    ron::ser::to_string(index).expect("serializable")
}

#[test]
fn the_index_carries_the_schema_version_sync_time_and_head() {
    let head = BranchHead::new("main", None);

    let index = LatestIndex::new(SYNCED_AT, &head, &[], &[], &[]);

    assert_eq!(index.schema_version(), SCAN_SCHEMA_VERSION);
    assert_eq!(index.synced_at(), SYNCED_AT);
    assert_eq!(index.head(), &head);
}

#[test]
fn an_empty_repository_has_no_latest_entry() {
    let index = LatestIndex::new(SYNCED_AT, &BranchHead::new("main", None), &[], &[], &[]);

    let text = rendered(&index);

    assert!(!text.contains(PATH_ISSUES));
    assert!(!text.contains(PATH_PRS));
    assert!(!text.contains(PATH_COMMITS));
}

#[test]
fn the_latest_issue_is_the_highest_number_regardless_of_order() {
    let issues = [issue(20), issue(5), issue(12)];

    let index = LatestIndex::new(SYNCED_AT, &BranchHead::new("main", None), &issues, &[], &[]);

    assert!(rendered(&index).contains("reference:\"20\""));
}

#[test]
fn the_latest_pull_request_is_the_highest_number_regardless_of_order() {
    let pulls = [pull_request(3), pull_request(9), pull_request(4)];

    let index = LatestIndex::new(SYNCED_AT, &BranchHead::new("main", None), &[], &pulls, &[]);

    assert!(rendered(&index).contains("reference:\"9\""));
}

#[test]
fn the_latest_commit_is_the_recorded_tip_not_the_newest_by_date() {
    let commits = [
        commit("aaaaaaa1", "2026-01-01T00:00:00Z", "tip"),
        commit("bbbbbbb2", "2026-06-01T00:00:00Z", "newer but not the tip"),
    ];

    let index = LatestIndex::new(
        SYNCED_AT,
        &BranchHead::new("main", Some("aaaaaaa1")),
        &[],
        &[],
        &commits,
    );

    let text = rendered(&index);
    assert!(text.contains("reference:\"aaaaaaa\""));
    assert!(!text.contains("bbbbbbb"));
}
