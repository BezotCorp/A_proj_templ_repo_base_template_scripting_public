mod external_account;
mod external_user_id;
mod gitea_file;
mod github_file;
mod identity_registry;
mod identity_resolver;
mod identity_store;
mod instance_accounts;
mod internal_user_id;
mod link_outcome;
mod provider_key;
mod resolution_mode;
mod resolved_identities;
mod users_file;

#[cfg(test)]
mod tests;

pub(crate) use self::external_account::ExternalAccount;
pub(crate) use self::external_user_id::ExternalUserId;
pub(crate) use self::gitea_file::GiteaFile;
pub(crate) use self::github_file::GithubFile;
pub(crate) use self::identity_registry::IdentityRegistry;
pub(crate) use self::identity_resolver::IdentityResolver;
pub(crate) use self::identity_store::IdentityStore;
pub(crate) use self::instance_accounts::InstanceAccounts;
pub(crate) use self::internal_user_id::InternalUserId;
pub(crate) use self::link_outcome::LinkOutcome;
pub(crate) use self::provider_key::ProviderKey;
pub(crate) use self::resolution_mode::ResolutionMode;
pub(crate) use self::resolved_identities::ResolvedIdentities;
pub(crate) use self::users_file::UsersFile;
