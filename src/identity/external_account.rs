use std::fmt;

/// Numeric identifier of an account, scoped to one provider (and one instance for Gitea).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ExternalUserId(u64);

impl ExternalUserId {
    pub(crate) fn new(value: u64) -> Self {
        Self(value)
    }

    pub(crate) fn value(self) -> u64 {
        self.0
    }
}

/// The namespace in which external identifiers are unique.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ProviderKey {
    Github,
    /// `instance` is the normalized base URL of the Gitea instance.
    Gitea {
        instance: String,
    },
}

impl fmt::Display for ProviderKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Github => f.write_str("github"),
            Self::Gitea { instance } => write!(f, "gitea ({instance})"),
        }
    }
}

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
