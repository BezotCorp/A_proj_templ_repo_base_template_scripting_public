use crate::identity::ResolutionMode;

#[test]
fn from_strict_flag_picks_the_mode() {
    assert_eq!(
        ResolutionMode::from_strict_flag(true),
        ResolutionMode::Strict
    );
    assert_eq!(
        ResolutionMode::from_strict_flag(false),
        ResolutionMode::Discover
    );
}

#[test]
fn only_discover_creates_identities() {
    assert!(ResolutionMode::Discover.creates_identities());
    assert!(!ResolutionMode::Strict.creates_identities());
}

#[test]
fn only_strict_requires_a_full_rebuild() {
    assert!(ResolutionMode::Strict.requires_full_rebuild());
    assert!(!ResolutionMode::Discover.requires_full_rebuild());
}
