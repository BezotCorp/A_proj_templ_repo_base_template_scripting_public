use serde::{Deserialize, Serialize};

use crate::constants::IDENTITY_SCHEMA_VERSION;
use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InstanceAccounts, InternalUserId};

/// `gitea.ron`: the accounts of every Gitea instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GiteaFile {
    schema_version: u32,
    instances: InstanceAccounts,
}

impl GiteaFile {
    pub(crate) fn empty() -> Self {
        Self {
            schema_version: IDENTITY_SCHEMA_VERSION,
            instances: InstanceAccounts::default(),
        }
    }

    pub(crate) fn migrate(mut self) -> Result<(Self, bool), String> {
        match self.schema_version {
            1 => {
                self.schema_version = IDENTITY_SCHEMA_VERSION;
                Ok((self, true))
            }
            IDENTITY_SCHEMA_VERSION => Ok((self, false)),
            version => Err(format!(
                "gitea.ron uses schema version {version}; expected 1 or {IDENTITY_SCHEMA_VERSION}."
            )),
        }
    }

    pub(crate) fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub(crate) fn get(&self, instance: &BaseUrl, id: ExternalUserId) -> Option<InternalUserId> {
        self.instances.get(instance, id)
    }

    pub(crate) fn insert(
        &mut self,
        instance: &BaseUrl,
        id: ExternalUserId,
        internal: InternalUserId,
    ) {
        self.instances.insert(instance, id, internal);
    }

    pub(crate) fn identities(&self) -> impl Iterator<Item = InternalUserId> + '_ {
        self.instances.identities()
    }

    pub(crate) fn validate(&self, path: &str) -> Result<(), String> {
        self.instances.validate(path)
    }
}
