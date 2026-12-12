use crate::constants::{FIRST_INTERNAL_ID, IDENTITY_SCHEMA_VERSION};
use crate::identity::{InternalUserId, UsersFile};

fn parse(content: &str) -> UsersFile {
    ron::de::from_str(content).expect("valid users.ron")
}

#[test]
fn allocation_starts_at_the_first_internal_id() {
    let mut users = UsersFile::empty();

    assert_eq!(users.allocate(), InternalUserId::new(FIRST_INTERNAL_ID));
}

#[test]
fn identifiers_are_allocated_in_sequence_and_registered() {
    let mut users = UsersFile::empty();

    let first = users.allocate();
    let second = users.allocate();

    assert_eq!(second.value(), first.value() + 1);
    assert!(users.contains(first));
    assert!(users.contains(second));
    assert!(!users.contains(InternalUserId::new(second.value() + 1)));
}

#[test]
fn a_fresh_file_is_valid_and_current() {
    let mut users = UsersFile::empty();
    users.allocate();

    assert!(users.validate("users.ron").is_ok());
    assert_eq!(users.schema_version(), IDENTITY_SCHEMA_VERSION);
}

#[test]
fn validate_refuses_an_identity_that_next_id_could_reuse() {
    let users = parse("(schema_version: 2, next_id: 3, users: [1, 3])");

    let error = users
        .validate("users.ron")
        .expect_err("identity 3 collides");

    assert!(error.starts_with("users.ron: identity 3 is not below next_id 3"));
}

#[test]
fn validate_refuses_a_next_id_below_the_first_identifier() {
    let users = parse("(schema_version: 2, next_id: 0, users: [])");

    assert!(users.validate("users.ron").is_err());
}

#[test]
fn migrate_bumps_a_v1_file_and_leaves_a_current_one() {
    let (migrated, changed) = parse("(schema_version: 1, next_id: 1, users: [])")
        .migrate()
        .expect("v1 migrates");
    let (_, unchanged) = parse("(schema_version: 2, next_id: 1, users: [])")
        .migrate()
        .expect("v2 is current");

    assert!(changed);
    assert_eq!(migrated.schema_version(), IDENTITY_SCHEMA_VERSION);
    assert!(!unchanged);
}

#[test]
fn migrate_refuses_an_unknown_version() {
    assert!(
        parse("(schema_version: 9, next_id: 1, users: [])")
            .migrate()
            .is_err()
    );
}
