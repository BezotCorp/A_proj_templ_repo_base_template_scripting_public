use std::collections::BTreeMap;

use crate::forges::RawPullCommits;
use crate::identity::{ExternalUserId, InternalUserId, ResolvedIdentities};
use crate::scan::{
    CollectedCommits, CollectedPull, ConsolidationReport, Consolidator, RawCollection, ScanData,
};
use crate::test_support::{raw_commit, raw_issue, raw_pull_request};

const FIRST_SYNC: &str = "2026-01-01T00:00:00Z";
const SECOND_SYNC: &str = "2026-02-01T00:00:00Z";

/// Account `n` of the forge is internal identity `n * 10`, for the accounts 1 to 3.
fn users() -> ResolvedIdentities {
    ResolvedIdentities::new(BTreeMap::from(
        [1, 2, 3].map(|id| (ExternalUserId::new(id), InternalUserId::new(id * 10))),
    ))
}

fn fetched(commits: Vec<crate::forges::RawCommit>) -> CollectedCommits {
    CollectedCommits::Fetched(RawPullCommits::Complete(commits))
}

fn collection(
    issues: Vec<crate::forges::RawItemMeta>,
    pulls: Vec<CollectedPull>,
    commits: Vec<crate::forges::RawCommit>,
    tip: Option<&str>,
) -> RawCollection {
    RawCollection::new("main", issues, pulls, commits, tip.map(ToString::to_string))
}

fn consolidate(
    started_at: &str,
    previous: Option<ScanData>,
    raw: &RawCollection,
) -> Result<(ScanData, ConsolidationReport), String> {
    Consolidator::new(&users(), started_at).consolidate(previous, raw)
}

fn shas(data: &ScanData) -> Vec<&str> {
    let mut shas = data.commits().iter().map(|c| c.sha()).collect::<Vec<_>>();
    shas.sort_unstable();
    shas
}

/// Issue #1 and pull request #5 (with commit `a`), history `a` <- `b`, tip `b`.
fn first_collection() -> RawCollection {
    collection(
        vec![raw_issue(1, Some(1), &[2], true)],
        vec![CollectedPull::new(
            raw_pull_request(5, "Add a", 1, "a"),
            fetched(vec![raw_commit("a", &[], Some(1))]),
        )],
        vec![
            raw_commit("a", &[], Some(1)),
            raw_commit("b", &["a"], Some(2)),
        ],
        Some("b"),
    )
}

fn first_data() -> ScanData {
    consolidate(FIRST_SYNC, None, &first_collection())
        .expect("first collection")
        .0
}

#[test]
fn a_first_collection_builds_every_record_and_resolves_accounts() {
    let (data, report) = consolidate(FIRST_SYNC, None, &first_collection()).expect("consolidated");

    assert_eq!(data.issues().len(), 1);
    assert_eq!(
        data.issue(1).and_then(|i| i.metadata().author()),
        Some(InternalUserId::new(10))
    );
    assert_eq!(
        data.issue(1).map(|i| i.metadata().assignees().to_vec()),
        Some(vec![InternalUserId::new(20)])
    );
    assert_eq!(data.pull_requests().len(), 1);
    assert_eq!(shas(&data), ["a", "b"]);
    assert_eq!(data.head().tip(), Some("b"));
    assert_eq!(data.synced_at(), FIRST_SYNC);
    assert_eq!(
        (
            report.issues_fetched(),
            report.pull_requests_fetched(),
            report.commits_added(),
            report.commits_dropped()
        ),
        (1, 1, 2, 0)
    );
}

#[test]
fn a_rerun_that_finds_nothing_new_keeps_the_previous_sync_time() {
    let previous = first_data();
    let rerun = collection(
        vec![raw_issue(1, Some(1), &[2], true)],
        vec![CollectedPull::new(
            raw_pull_request(5, "Add a", 1, "a"),
            fetched(vec![raw_commit("a", &[], Some(1))]),
        )],
        Vec::new(),
        Some("b"),
    );

    let (data, report) = consolidate(SECOND_SYNC, Some(previous), &rerun).expect("consolidated");

    assert_eq!(data.synced_at(), FIRST_SYNC);
    assert_eq!((report.commits_added(), report.commits_dropped()), (0, 0));
    assert_eq!(shas(&data), ["a", "b"]);
}

#[test]
fn a_changed_issue_moves_the_sync_time() {
    let rerun = collection(
        vec![raw_issue(1, Some(1), &[2], false)],
        Vec::new(),
        Vec::new(),
        Some("b"),
    );

    let (data, _) = consolidate(SECOND_SYNC, Some(first_data()), &rerun).expect("consolidated");

    assert_eq!(data.synced_at(), SECOND_SYNC);
    assert_eq!(data.issue(1).map(|i| i.metadata().is_open()), Some(false));
}

#[test]
fn stored_records_that_were_not_fetched_are_kept() {
    let rerun = collection(
        vec![raw_issue(2, Some(1), &[], true)],
        Vec::new(),
        Vec::new(),
        Some("b"),
    );

    let (data, _) = consolidate(SECOND_SYNC, Some(first_data()), &rerun).expect("consolidated");

    assert!(data.issue(1).is_some());
    assert!(data.issue(2).is_some());
    assert!(data.pull_request(5).is_some());
}

#[test]
fn reusing_commits_refreshes_the_pull_request_but_keeps_its_stored_commits() {
    let rerun = collection(
        Vec::new(),
        vec![CollectedPull::new(
            raw_pull_request(5, "Add a, renamed", 1, "a"),
            CollectedCommits::Reuse,
        )],
        Vec::new(),
        Some("b"),
    );

    let (data, report) =
        consolidate(SECOND_SYNC, Some(first_data()), &rerun).expect("consolidated");

    let pull = data.pull_request(5).expect("pull request kept");
    assert_eq!(pull.commits().len(), 1);
    assert_eq!(pull.commits()[0].sha(), "a");
    assert_eq!(data.synced_at(), SECOND_SYNC);
    assert_eq!(report.pull_requests_fetched(), 1);
}

#[test]
fn reusing_the_commits_of_an_unknown_pull_request_is_an_error() {
    let rerun = collection(
        Vec::new(),
        vec![CollectedPull::new(
            raw_pull_request(9, "New", 1, "x"),
            CollectedCommits::Reuse,
        )],
        Vec::new(),
        Some("b"),
    );

    let error = consolidate(SECOND_SYNC, Some(first_data()), &rerun)
        .err()
        .expect("nothing to reuse");

    assert_eq!(error, "Pull request #9 has no stored commits to reuse.");
}

#[test]
fn a_rewritten_history_drops_the_commits_no_longer_reachable() {
    let rewritten = collection(Vec::new(), Vec::new(), Vec::new(), Some("a"));

    let (data, report) =
        consolidate(SECOND_SYNC, Some(first_data()), &rewritten).expect("consolidated");

    assert_eq!(shas(&data), ["a"]);
    assert_eq!(report.commits_dropped(), 1);
    assert_eq!(data.synced_at(), SECOND_SYNC);
}

#[test]
fn new_commits_extend_the_stored_history() {
    let next = collection(
        Vec::new(),
        Vec::new(),
        vec![raw_commit("c", &["b"], Some(3))],
        Some("c"),
    );

    let (data, report) = consolidate(SECOND_SYNC, Some(first_data()), &next).expect("consolidated");

    assert_eq!(shas(&data), ["a", "b", "c"]);
    assert_eq!((report.commits_added(), report.commits_dropped()), (1, 0));
    assert_eq!(data.head().tip(), Some("c"));
}

#[test]
fn a_parent_missing_from_the_data_is_an_error_not_a_silent_gap() {
    let broken = collection(
        Vec::new(),
        Vec::new(),
        vec![raw_commit("b", &["a"], None)],
        Some("b"),
    );

    let error = consolidate(FIRST_SYNC, None, &broken)
        .err()
        .expect("history has a hole");

    assert!(error.starts_with("Commit a is reachable from the branch tip but missing"));
}

#[test]
fn an_account_that_was_not_resolved_is_an_error() {
    let unknown = collection(
        vec![raw_issue(1, Some(99), &[], true)],
        Vec::new(),
        Vec::new(),
        None,
    );

    let error = consolidate(FIRST_SYNC, None, &unknown)
        .err()
        .expect("unknown account");

    assert_eq!(
        error,
        "External account #99 was not resolved to an internal identity."
    );
}

#[test]
fn an_empty_repository_consolidates_to_empty_data() {
    let empty = collection(Vec::new(), Vec::new(), Vec::new(), None);

    let (data, report) = consolidate(FIRST_SYNC, None, &empty).expect("consolidated");

    assert!(data.commits().is_empty());
    assert_eq!(data.head().tip(), None);
    assert_eq!(report.commits_added(), 0);
}
