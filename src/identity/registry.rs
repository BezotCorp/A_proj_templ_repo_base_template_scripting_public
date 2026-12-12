use std::collections::{BTreeMap, BTreeSet};

use ron::de::from_str;
use ron::ser::{PrettyConfig, to_string_pretty};
use serde::{Deserialize, Serialize};

use crate::constants::{PATH_IDENTITY_GITEA, PATH_IDENTITY_GITHUB, PATH_IDENTITY_USERS};
use crate::format::Url;
use crate::identity::external_account::{ExternalAccount, ProviderKey};
use crate::identity::internal_user_id::InternalUserId;

const IDENTITY_SCHEMA_VERSION: u32 = 1;
const FIRST_INTERNAL_ID: u64 = 1;

/// `users.ron`: every internal identifier ever allocated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct UsersFile {
    schema_version: u32,
    /// Next identifier to allocate. Only ever increases, so identifiers are never reused.
    next_id: u64,
    users: BTreeSet<InternalUserId>,
}

/// `github.ron`: GitHub account id -> internal identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct GithubFile {
    schema_version: u32,
    accounts: BTreeMap<u64, InternalUserId>,
}

/// `gitea.ron`: Gitea instance -> (account id on that instance -> internal identifier).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct GiteaFile {
    schema_version: u32,
    instances: BTreeMap<String, BTreeMap<u64, InternalUserId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkOutcome {
    Linked,
    AlreadyLinked,
}

/// In-memory view of the central identity registry.
///
/// It only holds numeric identifiers: no names, e-mail addresses or handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IdentityRegistry {
    users: UsersFile,
    github: GithubFile,
    gitea: GiteaFile,
}

impl IdentityRegistry {
    pub(crate) fn empty() -> Self {
        Self {
            users: UsersFile {
                schema_version: IDENTITY_SCHEMA_VERSION,
                next_id: FIRST_INTERNAL_ID,
                users: BTreeSet::new(),
            },
            github: GithubFile {
                schema_version: IDENTITY_SCHEMA_VERSION,
                accounts: BTreeMap::new(),
            },
            gitea: GiteaFile {
                schema_version: IDENTITY_SCHEMA_VERSION,
                instances: BTreeMap::new(),
            },
        }
    }

    /// Build the registry from the three files read at one revision.
    ///
    /// All three files must be present, or none of them (uninitialized registry).
    pub(crate) fn from_files(
        users: Option<&str>,
        github: Option<&str>,
        gitea: Option<&str>,
    ) -> Result<Self, String> {
        let registry = match (users, github, gitea) {
            (None, None, None) => Self::empty(),
            (Some(users), Some(github), Some(gitea)) => Self {
                users: Self::parse(users, PATH_IDENTITY_USERS)?,
                github: Self::parse(github, PATH_IDENTITY_GITHUB)?,
                gitea: Self::parse(gitea, PATH_IDENTITY_GITEA)?,
            },
            _ => {
                return Err(format!(
                    "Identity registry is inconsistent: {PATH_IDENTITY_USERS}, \
                     {PATH_IDENTITY_GITHUB} and {PATH_IDENTITY_GITEA} must all exist or all be absent."
                ));
            }
        };

        registry.validate()?;
        Ok(registry)
    }

    pub(crate) fn render(&self) -> Result<BTreeMap<String, String>, String> {
        self.validate()?;

        Ok(BTreeMap::from([
            (
                PATH_IDENTITY_USERS.to_string(),
                Self::serialize(&self.users, PATH_IDENTITY_USERS)?,
            ),
            (
                PATH_IDENTITY_GITHUB.to_string(),
                Self::serialize(&self.github, PATH_IDENTITY_GITHUB)?,
            ),
            (
                PATH_IDENTITY_GITEA.to_string(),
                Self::serialize(&self.gitea, PATH_IDENTITY_GITEA)?,
            ),
        ]))
    }

    pub(crate) fn lookup(&self, account: &ExternalAccount) -> Option<InternalUserId> {
        let id = account.id().value();

        match account.provider() {
            ProviderKey::Github => self.github.accounts.get(&id).copied(),
            ProviderKey::Gitea { instance } => self
                .gitea
                .instances
                .get(instance)
                .and_then(|accounts| accounts.get(&id))
                .copied(),
        }
    }

    /// Allocate a new internal identity for an account that has no mapping yet.
    pub(crate) fn register_new(&mut self, account: &ExternalAccount) -> InternalUserId {
        debug_assert!(self.lookup(account).is_none());

        let internal = InternalUserId::new(self.users.next_id);
        self.users.next_id += 1;
        self.users.users.insert(internal);
        self.insert_mapping(account, internal);
        internal
    }

    /// Administratively declare that `account` belongs to the existing identity `internal`.
    pub(crate) fn link(
        &mut self,
        account: &ExternalAccount,
        internal: InternalUserId,
    ) -> Result<LinkOutcome, String> {
        if !self.users.users.contains(&internal) {
            return Err(format!(
                "Internal identity {internal} does not exist in the registry."
            ));
        }

        match self.lookup(account) {
            Some(existing) if existing == internal => Ok(LinkOutcome::AlreadyLinked),
            Some(existing) => Err(format!(
                "{account} is already linked to internal identity {existing}; \
                 refusing to link it to {internal}."
            )),
            None => {
                self.insert_mapping(account, internal);
                Ok(LinkOutcome::Linked)
            }
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (path, version) in [
            (PATH_IDENTITY_USERS, self.users.schema_version),
            (PATH_IDENTITY_GITHUB, self.github.schema_version),
            (PATH_IDENTITY_GITEA, self.gitea.schema_version),
        ] {
            if version != IDENTITY_SCHEMA_VERSION {
                return Err(format!(
                    "{path} uses schema version {version}; expected {IDENTITY_SCHEMA_VERSION}."
                ));
            }
        }

        if self.users.next_id < FIRST_INTERNAL_ID {
            return Err(format!("{PATH_IDENTITY_USERS}: next_id must be >= 1."));
        }
        if let Some(highest) = self.users.users.iter().next_back()
            && highest.value() >= self.users.next_id
        {
            return Err(format!(
                "{PATH_IDENTITY_USERS}: identity {highest} is not below next_id {}.",
                self.users.next_id
            ));
        }

        let mapped = self
            .github
            .accounts
            .values()
            .chain(self.gitea.instances.values().flat_map(BTreeMap::values));
        for internal in mapped {
            if !self.users.users.contains(internal) {
                return Err(format!(
                    "A provider mapping references internal identity {internal}, \
                     which is missing from {PATH_IDENTITY_USERS}."
                ));
            }
        }

        for instance in self.gitea.instances.keys() {
            if Url::normalize_base(instance).as_deref() != Ok(instance.as_str()) {
                return Err(format!(
                    "{PATH_IDENTITY_GITEA}: instance key '{instance}' is not normalized."
                ));
            }
        }

        Ok(())
    }

    fn insert_mapping(&mut self, account: &ExternalAccount, internal: InternalUserId) {
        let id = account.id().value();

        match account.provider() {
            ProviderKey::Github => {
                self.github.accounts.insert(id, internal);
            }
            ProviderKey::Gitea { instance } => {
                self.gitea
                    .instances
                    .entry(instance.clone())
                    .or_default()
                    .insert(id, internal);
            }
        }
    }

    fn parse<T: for<'de> Deserialize<'de>>(content: &str, path: &str) -> Result<T, String> {
        from_str(content).map_err(|error| format!("Failed to parse {path}: {error}"))
    }

    fn serialize<T: Serialize>(value: &T, path: &str) -> Result<String, String> {
        to_string_pretty(value, PrettyConfig::default())
            .map_err(|error| format!("Failed to serialize {path}: {error}"))
    }
}
