use std::collections::BTreeMap;

use crate::identity::{ExternalUserId, InternalUserId, ResolvedIdentities};

fn identities() -> ResolvedIdentities {
    ResolvedIdentities::new(BTreeMap::from([(
        ExternalUserId::new(7),
        InternalUserId::new(3),
    )]))
}

#[test]
fn internal_returns_the_resolved_identity() {
    assert_eq!(
        identities().internal(ExternalUserId::new(7)),
        Ok(InternalUserId::new(3))
    );
}

#[test]
fn internal_fails_for_an_account_that_was_not_resolved() {
    assert_eq!(
        identities().internal(ExternalUserId::new(8)),
        Err("External account #8 was not resolved to an internal identity.".to_string())
    );
}

#[test]
fn internal_opt_keeps_an_absent_account_absent() {
    assert_eq!(identities().internal_opt(None), Ok(None));
}

#[test]
fn internal_opt_resolves_a_present_account() {
    assert_eq!(
        identities().internal_opt(Some(ExternalUserId::new(7))),
        Ok(Some(InternalUserId::new(3)))
    );
}

#[test]
fn internal_opt_fails_for_a_present_account_that_was_not_resolved() {
    assert!(
        identities()
            .internal_opt(Some(ExternalUserId::new(8)))
            .is_err()
    );
}
