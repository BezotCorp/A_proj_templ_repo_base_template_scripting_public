use crate::forges::RawPullCommits;

#[test]
fn a_listing_below_the_cap_is_complete() {
    let listing = RawPullCommits::from_capped_listing(Vec::new(), 1);

    assert!(listing.is_complete());
}

#[test]
fn a_listing_reaching_the_cap_is_truncated() {
    let listing = RawPullCommits::from_capped_listing(Vec::new(), 0);

    assert!(!listing.is_complete());
    assert!(matches!(listing, RawPullCommits::Truncated(_)));
}

#[test]
fn an_unavailable_listing_is_neither_complete_nor_holds_commits() {
    let listing = RawPullCommits::Unavailable;

    assert!(!listing.is_complete());
    assert!(listing.commits().is_empty());
}
