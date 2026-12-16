use crate::constants::{GITHUB_WEB_URL, IDENTITY_SCHEMA_VERSION};
use crate::forges::GithubFile;
use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InternalUserId};

fn parse(content: &str) -> GithubFile {
    ron::de::from_str(content).expect("valid github.ron")
}

#[test]
fn migrating_v1_moves_the_legacy_accounts_under_github_com() {
    let (file, migrated) = parse("(schema_version: 1, accounts: {7: 3})")
        .migrate()
        .expect("v1 migrates");

    assert!(migrated);
    assert_eq!(file.schema_version(), IDENTITY_SCHEMA_VERSION);
    let github = BaseUrl::parse(GITHUB_WEB_URL).expect("valid url");
    assert_eq!(
        file.get(&github, ExternalUserId::new(7)),
        Some(InternalUserId::new(3))
    );
    assert!(file.validate("github.ron").is_ok());
}

#[test]
fn migrating_v1_without_accounts_just_bumps_the_version() {
    let (file, migrated) = parse("(schema_version: 1)").migrate().expect("v1 migrates");

    assert!(migrated);
    assert_eq!(file.identities().count(), 0);
}

#[test]
fn a_current_file_is_left_alone() {
    let (_, migrated) = parse("(schema_version: 2, instances: {})")
        .migrate()
        .expect("v2 is current");

    assert!(!migrated);
}

#[test]
fn v1_with_per_instance_mappings_is_refused() {
    let file = parse("(schema_version: 1, instances: {\"https://github.com\": {1: 1}})");

    assert!(file.migrate().is_err());
}

#[test]
fn v2_still_holding_legacy_accounts_is_refused() {
    let file = parse("(schema_version: 2, accounts: {1: 1})");

    assert!(file.migrate().is_err());
}

#[test]
fn an_unknown_schema_version_is_refused() {
    assert!(parse("(schema_version: 9)").migrate().is_err());
}
