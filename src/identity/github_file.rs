use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants::{GITHUB_WEB_URL, IDENTITY_SCHEMA_VERSION};
use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InternalUserId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GithubFile {
    schema_version: u32,

    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    accounts: BTreeMap<u64, InternalUserId>,

    #[serde(default)]
    instances: BTreeMap<String, BTreeMap<u64, InternalUserId>>,
}

impl GithubFile {
    pub(crate) fn empty() -> Self {
        Self {
            schema_version: IDENTITY_SCHEMA_VERSION,
            accounts: BTreeMap::new(),
            instances: BTreeMap::new(),
        }
    }

    pub(crate) fn migrate(mut self) -> Result<(Self, bool), String> {
        match self.schema_version {
            1 => {
                if !self.instances.is_empty() {
                    return Err(
                        "github.ron schema v1 unexpectedly contains per-instance mappings."
                            .to_string(),
                    );
                }

                if !self.accounts.is_empty() {
                    self.instances.insert(
                        GITHUB_WEB_URL.to_string(),
                        std::mem::take(&mut self.accounts),
                    );
                }

                self.schema_version = IDENTITY_SCHEMA_VERSION;

                Ok((self, true))
            }

            IDENTITY_SCHEMA_VERSION => {
                if !self.accounts.is_empty() {
                    return Err("github.ron schema v2 still contains legacy accounts.".to_string());
                }

                Ok((self, false))
            }

            version => Err(format!(
                "github.ron uses schema version {version}; expected 1 or {IDENTITY_SCHEMA_VERSION}."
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

    pub(crate) fn validate(&self, path: &str) -> Result<(), String> {
        if !self.accounts.is_empty() {
            return Err(format!("{path} still contains legacy schema-v1 accounts."));
        }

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
