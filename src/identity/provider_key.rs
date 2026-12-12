use std::fmt;

use crate::format::BaseUrl;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ProviderKey {
    Github { instance: BaseUrl },
    Gitea { instance: BaseUrl },
}

impl ProviderKey {
    pub(crate) fn github(instance: BaseUrl) -> Self {
        Self::Github { instance }
    }

    pub(crate) fn gitea(instance: BaseUrl) -> Self {
        Self::Gitea { instance }
    }
}

impl fmt::Display for ProviderKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Github { instance } => {
                write!(f, "github ({instance})",)
            }
            Self::Gitea { instance } => {
                write!(f, "gitea ({instance})",)
            }
        }
    }
}
