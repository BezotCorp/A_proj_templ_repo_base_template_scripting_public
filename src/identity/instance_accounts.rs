use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::format::BaseUrl;
use crate::identity::{ExternalUserId, InternalUserId};

/// Forge instance -> (account id on that instance -> internal identifier).
/// Account ids are only unique within one instance, hence the separation.
///
/// Serialized as the bare map, so the files holding it keep their format.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct InstanceAccounts(BTreeMap<String, BTreeMap<u64, InternalUserId>>);

impl InstanceAccounts {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Adds the accounts of an instance that had none recorded under that key.
    pub(crate) fn adopt(&mut self, instance: &str, accounts: BTreeMap<u64, InternalUserId>) {
        self.0.insert(instance.to_string(), accounts);
    }

    pub(crate) fn get(&self, instance: &BaseUrl, id: ExternalUserId) -> Option<InternalUserId> {
        self.0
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
        self.0
            .entry(instance.to_string())
            .or_default()
            .insert(id.value(), internal);
    }

    pub(crate) fn identities(&self) -> impl Iterator<Item = InternalUserId> + '_ {
        self.0.values().flat_map(BTreeMap::values).copied()
    }

    /// Every instance key must be the normalized spelling of its URL, otherwise two
    /// spellings of one instance could hold diverging mappings.
    pub(crate) fn validate(&self, path: &str) -> Result<(), String> {
        for key in self.0.keys() {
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
