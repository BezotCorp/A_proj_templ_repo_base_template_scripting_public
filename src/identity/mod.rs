mod external_account;
mod identity_store;
mod internal_user_id;
mod registry;
mod resolved_identities;
mod resolver;

pub(crate) use external_account::{ExternalAccount, ExternalUserId, ProviderKey};
pub(crate) use identity_store::IdentityStore;
pub(crate) use internal_user_id::InternalUserId;
pub(crate) use registry::LinkOutcome;
pub(crate) use resolved_identities::ResolvedIdentities;
pub(crate) use resolver::{IdentityResolver, ResolutionMode};
