use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InstanceAccounts, InternalUserId};

fn instance(url: &str) -> BaseUrl {
    BaseUrl::parse(url).expect("valid instance url")
}

#[test]
fn an_inserted_account_is_found_on_its_instance_only() {
    let mut accounts = InstanceAccounts::default();
    accounts.insert(
        &instance("https://git.example.org"),
        ExternalUserId::new(7),
        InternalUserId::new(3),
    );

    assert_eq!(
        accounts.get(&instance("https://git.example.org"), ExternalUserId::new(7)),
        Some(InternalUserId::new(3))
    );
    assert_eq!(
        accounts.get(
            &instance("https://other.example.org"),
            ExternalUserId::new(7)
        ),
        None
    );
    assert_eq!(
        accounts.get(&instance("https://git.example.org"), ExternalUserId::new(8)),
        None
    );
}

#[test]
fn two_spellings_of_one_instance_share_their_accounts() {
    let mut accounts = InstanceAccounts::default();
    accounts.insert(
        &instance("HTTPS://Git.Example.org/"),
        ExternalUserId::new(7),
        InternalUserId::new(3),
    );

    assert_eq!(
        accounts.get(&instance("https://git.example.org"), ExternalUserId::new(7)),
        Some(InternalUserId::new(3))
    );
}

#[test]
fn identities_lists_the_internal_ids_of_every_instance() {
    let mut accounts = InstanceAccounts::default();
    accounts.insert(
        &instance("https://a.example.org"),
        ExternalUserId::new(1),
        InternalUserId::new(10),
    );
    accounts.insert(
        &instance("https://b.example.org"),
        ExternalUserId::new(1),
        InternalUserId::new(20),
    );

    let mut identities = accounts.identities().collect::<Vec<_>>();
    identities.sort();

    assert_eq!(
        identities,
        [InternalUserId::new(10), InternalUserId::new(20)]
    );
}

#[test]
fn validate_accepts_normalized_keys() {
    let mut accounts = InstanceAccounts::default();
    accounts.insert(
        &instance("https://git.example.org"),
        ExternalUserId::new(1),
        InternalUserId::new(1),
    );

    assert!(accounts.validate("gitea.ron").is_ok());
}

#[test]
fn validate_rejects_a_key_that_is_not_normalized() {
    let accounts: InstanceAccounts =
        ron::de::from_str("{\"HTTPS://Git.Example.org/\": {1: 1}}").expect("valid ron");

    let error = accounts
        .validate("gitea.ron")
        .expect_err("key is not normalized");

    assert!(error.starts_with("gitea.ron: instance key 'HTTPS://Git.Example.org/'"));
}

#[test]
fn serializes_as_the_bare_map() {
    let accounts: InstanceAccounts =
        ron::de::from_str("{\"https://git.example.org\": {7: 3}}").expect("valid ron");

    let written = ron::ser::to_string(&accounts).expect("serializable");

    assert_eq!(written, "{\"https://git.example.org\":{7:3}}");
}
