use std::fmt;

use crate::identity::{ExternalUserId, ProviderKey};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ExternalAccount {
    provider: ProviderKey,
    id: ExternalUserId,
}

impl ExternalAccount {
    pub(crate) fn new(provider: ProviderKey, id: ExternalUserId) -> Self {
        Self { provider, id }
    }

    pub(crate) fn provider(&self) -> &ProviderKey {
        &self.provider
    }

    pub(crate) fn id(&self) -> ExternalUserId {
        self.id
    }
}

impl fmt::Display for ExternalAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} account #{}", self.provider, self.id.value())
    }
}
