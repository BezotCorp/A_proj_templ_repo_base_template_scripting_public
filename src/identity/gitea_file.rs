use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants::IDENTITY_SCHEMA_VERSION;
use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InternalUserId};

/// `gitea.ron`: Gitea instance -> (account id on that instance -> internal identifier).
/// Account ids are only unique within one instance, hence the separation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GiteaFile {
    schema_version: u32,
    instances: BTreeMap<String, BTreeMap<u64, InternalUserId>>,
}

impl GiteaFile {
    pub(crate) fn empty() -> Self {
        Self {
            schema_version: IDENTITY_SCHEMA_VERSION,
            instances: BTreeMap::new(),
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
        self.instances
            .get(instance.as_str())
            .and_then(|accounts| accounts.get(&id.value()))
            .copied()
    }

    pub(crate) fn insert(
        &mut self,
        instance: &BaseUrl,
        id: ExternalUserId,
        internal: InternalUserId,
    ) {
        self.instances
            .entry(instance.to_string())
            .or_default()
            .insert(id.value(), internal);
    }

    pub(crate) fn identities(&self) -> impl Iterator<Item = InternalUserId> + '_ {
        self.instances.values().flat_map(BTreeMap::values).copied()
    }

    /// Every instance key must be the normalized spelling of its URL, otherwise two
    /// spellings of one instance could hold diverging mappings.
    pub(crate) fn validate(&self, path: &str) -> Result<(), String> {
        for key in self.instances.keys() {
            let normalized = BaseUrl::parse(key).map_err(|error| format!("{path}: {error}"))?;
            if normalized.as_str() != key {
                return Err(format!(
                    "{path}: instance key '{key}' is not normalized (expected '{normalized}')."
                ));
            }
        }
        Ok(())
    }
}
