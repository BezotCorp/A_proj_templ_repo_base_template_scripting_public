use crate::scan::{BranchHead, ScanData};
use crate::test_support::{commit, issue, issue_with, pull_request};

const SYNCED_AT: &str = "2026-01-01T00:00:00Z";

fn data_with_commits(
    commits: Vec<crate::records::CommitRecord>,
    tip: Option<&str>,
) -> Result<ScanData, String> {
    ScanData::new(
        Vec::new(),
        Vec::new(),
        commits,
        BranchHead::new("main", tip),
        SYNCED_AT,
    )
}

#[test]
fn issues_and_pull_requests_are_kept_sorted_by_number() {
    let data = ScanData::new(
        vec![issue(30), issue(10), issue(20)],
        vec![pull_request(9), pull_request(2)],
        Vec::new(),
        BranchHead::new("main", None),
        SYNCED_AT,
    )
    .expect("valid data");

    let issues = data
        .issues()
        .iter()
        .map(|i| i.metadata().number())
        .collect::<Vec<_>>();
    let pulls = data
        .pull_requests()
        .iter()
        .map(|p| p.metadata().number())
        .collect::<Vec<_>>();
    assert_eq!(issues, [10, 20, 30]);
    assert_eq!(pulls, [2, 9]);
}

#[test]
fn commits_are_kept_newest_first_then_by_sha() {
    let data = data_with_commits(
        vec![
            commit("bbb", "2026-01-01T00:00:00Z", "m"),
            commit("aaa", "2026-01-01T00:00:00Z", "m"),
            commit("ccc", "2026-01-02T00:00:00Z", "m"),
        ],
        Some("ccc"),
    )
    .expect("valid data");

    let shas = data.commits().iter().map(|c| c.sha()).collect::<Vec<_>>();
    assert_eq!(shas, ["ccc", "aaa", "bbb"]);
}

#[test]
fn a_tip_missing_from_the_commits_is_refused() {
    let error = data_with_commits(vec![commit("aaa", SYNCED_AT, "m")], Some("zzz"))
        .err()
        .expect("tip is not a collected commit");

    assert_eq!(error, "The branch tip zzz is missing from the commits.");
}

#[test]
fn commits_without_a_tip_are_refused() {
    let error = data_with_commits(vec![commit("aaa", SYNCED_AT, "m")], None)
        .err()
        .expect("commits of a branch without tip");

    assert_eq!(error, "Commits were collected for a branch without tip.");
}

#[test]
fn an_empty_repository_is_valid() {
    assert!(data_with_commits(Vec::new(), None).is_ok());
}

#[test]
fn lookups_find_items_by_number() {
    let data = ScanData::new(
        vec![issue(10)],
        vec![pull_request(7)],
        Vec::new(),
        BranchHead::new("main", None),
        SYNCED_AT,
    )
    .expect("valid data");

    assert!(data.issue(10).is_some());
    assert!(data.issue(7).is_none());
    assert!(data.pull_request(7).is_some());
    assert!(data.pull_request(10).is_none());
}

#[test]
fn head_and_sync_time_are_the_ones_given() {
    let data =
        data_with_commits(vec![commit("aaa", SYNCED_AT, "m")], Some("aaa")).expect("valid data");

    assert_eq!(data.head().tip(), Some("aaa"));
    assert_eq!(data.synced_at(), SYNCED_AT);
}

#[test]
fn open_pull_requests_leaves_out_closed_ones() {
    // A closed item is built the way it is read back: from its serialized form.
    let closed = serde_json::from_value(serde_json::json!({
        "body": "", "base_branch": "dev", "base_sha": "", "head_branch": "f", "head_sha": "",
        "merged": false, "merged_at": null, "commits": [], "commits_complete": true,
        "targets_dev": true, "part_of_refs": [],
        "metadata": serde_json::to_value(issue_with(8, &[], &[], false).metadata()).expect("serializable"),
    }))
    .expect("valid pull request record");

    let data = ScanData::new(
        Vec::new(),
        vec![pull_request(7), closed],
        Vec::new(),
        BranchHead::new("main", None),
        SYNCED_AT,
    )
    .expect("valid data");

    let open = data
        .open_pull_requests()
        .map(|p| p.metadata().number())
        .collect::<Vec<_>>();
    assert_eq!(open, [7]);
}
