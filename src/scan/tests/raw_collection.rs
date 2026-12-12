use crate::forges::RawPullCommits;
use crate::identity::ExternalUserId;
use crate::scan::{CollectedCommits, CollectedPull, RawCollection};
use crate::test_support::{raw_commit, raw_issue, raw_pull_request};

fn accounts(collection: &RawCollection) -> Vec<u64> {
    collection
        .external_users()
        .into_iter()
        .map(ExternalUserId::value)
        .collect()
}

#[test]
fn external_users_gathers_every_kind_of_account_once() {
    let collection = RawCollection::new(
        "main",
        vec![
            raw_issue(1, Some(1), &[2], true),
            raw_issue(2, Some(1), &[], true),
        ],
        vec![CollectedPull::new(
            raw_pull_request(5, "PR", 3, "a"),
            CollectedCommits::Fetched(RawPullCommits::Complete(vec![raw_commit(
                "p",
                &[],
                Some(4),
            )])),
        )],
        vec![raw_commit("a", &[], Some(5))],
        Some("a".to_string()),
    );

    assert_eq!(accounts(&collection), [1, 2, 3, 4, 5]);
}

#[test]
fn external_users_ignores_commits_without_a_known_account() {
    let collection = RawCollection::new(
        "main",
        Vec::new(),
        Vec::new(),
        vec![raw_commit("a", &[], None)],
        Some("a".to_string()),
    );

    assert!(accounts(&collection).is_empty());
}

#[test]
fn external_users_does_not_count_commits_that_are_only_reused() {
    let collection = RawCollection::new(
        "main",
        Vec::new(),
        vec![CollectedPull::new(
            raw_pull_request(5, "PR", 3, "a"),
            CollectedCommits::Reuse,
        )],
        Vec::new(),
        None,
    );

    assert_eq!(accounts(&collection), [3]);
}

#[test]
fn collected_commits_expose_only_what_was_fetched() {
    let fetched =
        CollectedCommits::Fetched(RawPullCommits::Truncated(vec![raw_commit("a", &[], None)]));

    assert_eq!(fetched.fetched().len(), 1);
    assert!(CollectedCommits::Reuse.fetched().is_empty());
    assert!(
        CollectedCommits::Fetched(RawPullCommits::Unavailable)
            .fetched()
            .is_empty()
    );
}
