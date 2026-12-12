use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::constants::{FIRST_INTERNAL_ID, IDENTITY_SCHEMA_VERSION};
use crate::identity::InternalUserId;

/// `users.ron`: every internal identifier ever allocated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UsersFile {
    schema_version: u32,
    /// Next identifier to allocate. Only ever increases, so identifiers are never reused.
    next_id: u64,
    users: BTreeSet<InternalUserId>,
}

impl UsersFile {
    pub(crate) fn empty() -> Self {
        Self {
            schema_version: IDENTITY_SCHEMA_VERSION,
            next_id: FIRST_INTERNAL_ID,
            users: BTreeSet::new(),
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
                "users.ron uses schema version {version}; expected 1 or {IDENTITY_SCHEMA_VERSION}."
            )),
        }
    }

    pub(crate) fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub(crate) fn contains(&self, id: InternalUserId) -> bool {
        self.users.contains(&id)
    }

    pub(crate) fn allocate(&mut self) -> InternalUserId {
        let id = InternalUserId::new(self.next_id);
        self.next_id += 1;
        self.users.insert(id);
        id
    }

    pub(crate) fn validate(&self, path: &str) -> Result<(), String> {
        if self.next_id < FIRST_INTERNAL_ID {
            return Err(format!("{path}: next_id must be >= {FIRST_INTERNAL_ID}."));
        }
        match self.users.iter().next_back() {
            Some(highest) if highest.value() >= self.next_id => Err(format!(
                "{path}: identity {highest} is not below next_id {}.",
                self.next_id
            )),
            _ => Ok(()),
        }
    }
}
