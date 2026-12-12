use std::collections::BTreeMap;

use crate::identity::external_account::ExternalUserId;
use crate::identity::internal_user_id::InternalUserId;

/// Mapping of the external accounts met during a collection (all from one provider)
/// to their internal identifiers, as published in the central registry.
pub(crate) struct ResolvedIdentities {
    users: BTreeMap<ExternalUserId, InternalUserId>,
}

impl ResolvedIdentities {
    pub(crate) fn new(users: BTreeMap<ExternalUserId, InternalUserId>) -> Self {
        Self { users }
    }

    pub(crate) fn internal(&self, external: ExternalUserId) -> Result<InternalUserId, String> {
        self.users.get(&external).copied().ok_or_else(|| {
            format!(
                "External account #{} was not resolved to an internal identity.",
                external.value()
            )
        })
    }

    pub(crate) fn internal_opt(
        &self,
        external: Option<ExternalUserId>,
    ) -> Result<Option<InternalUserId>, String> {
        external.map(|id| self.internal(id)).transpose()
    }
}
