use std::collections::{BTreeMap, BTreeSet};

use crate::identity::external_account::{ExternalAccount, ExternalUserId, ProviderKey};
use crate::identity::identity_store::IdentityStore;
use crate::identity::internal_user_id::InternalUserId;
use crate::identity::registry::LinkOutcome;
use crate::identity::resolved_identities::ResolvedIdentities;
use crate::storage::PublishOutcome;

/// Concurrent writers each make progress on every conflict, so this only guards against
/// pathological contention.
const MAX_REGISTRY_ATTEMPTS: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolutionMode {
    /// Unknown accounts get a new internal identity (normal collection).
    Discover,
    /// Unknown accounts abort the operation (migration): no identity is ever created.
    Strict,
}

pub(crate) struct IdentityResolver {
    store: IdentityStore,
}

impl IdentityResolver {
    pub(crate) fn new(store: IdentityStore) -> Self {
        Self { store }
    }

    /// Resolve every account to an internal identity.
    ///
    /// Newly created identities are published to the central registry before this
    /// returns, so data referencing them can safely be published afterwards.
    pub(crate) fn resolve(
        &self,
        provider: &ProviderKey,
        accounts: &BTreeSet<ExternalUserId>,
        mode: ResolutionMode,
    ) -> Result<ResolvedIdentities, String> {
        for _ in 0..MAX_REGISTRY_ATTEMPTS {
            let (mut registry, revision) = self.store.load()?;
            let wanted = accounts
                .iter()
                .map(|id| ExternalAccount::new(provider.clone(), *id))
                .collect::<Vec<_>>();
            let missing = wanted
                .iter()
                .filter(|account| registry.lookup(account).is_none())
                .collect::<Vec<_>>();

            if !missing.is_empty() {
                if mode == ResolutionMode::Strict {
                    return Err(Self::blocked_message(&missing));
                }

                for account in &missing {
                    registry.register_new(account);
                }

                match self.store.publish(&registry, revision.as_deref())? {
                    PublishOutcome::Published(_) => {}
                    PublishOutcome::Conflict => continue,
                    PublishOutcome::Unchanged => {
                        return Err(
                            "Identity registry unexpectedly unchanged after additions.".into()
                        );
                    }
                }
            }

            let mut resolved = BTreeMap::new();
            for account in &wanted {
                let internal = registry.lookup(account).ok_or_else(|| {
                    format!("{account} is missing from the registry after resolution.")
                })?;
                resolved.insert(account.id(), internal);
            }
            return Ok(ResolvedIdentities::new(resolved));
        }

        Err(format!(
            "Identity registry is too contended: gave up after {MAX_REGISTRY_ATTEMPTS} attempts."
        ))
    }

    /// Administratively declare that `account` is the existing identity `internal`.
    pub(crate) fn link(
        &self,
        account: &ExternalAccount,
        internal: InternalUserId,
    ) -> Result<LinkOutcome, String> {
        for _ in 0..MAX_REGISTRY_ATTEMPTS {
            let (mut registry, revision) = self.store.load()?;
            let outcome = registry.link(account, internal)?;
            if outcome == LinkOutcome::AlreadyLinked {
                return Ok(outcome);
            }

            match self.store.publish(&registry, revision.as_deref())? {
                PublishOutcome::Published(_) => return Ok(outcome),
                PublishOutcome::Conflict => {}
                PublishOutcome::Unchanged => {
                    return Err("Identity registry unexpectedly unchanged after link.".into());
                }
            }
        }

        Err(format!(
            "Identity registry is too contended: gave up after {MAX_REGISTRY_ATTEMPTS} attempts."
        ))
    }

    fn blocked_message(missing: &[&ExternalAccount]) -> String {
        let list = missing
            .iter()
            .map(|account| format!("  - {account}"))
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            "Strict identity mode: {} account(s) have no internal identity. No identity was created.\n\
             Declare each correspondence with `automation identity-link` first:\n{list}",
            missing.len()
        )
    }
}
