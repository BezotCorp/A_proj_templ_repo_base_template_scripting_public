use std::collections::BTreeMap;

use ron::de::from_str;
use ron::ser::{PrettyConfig, to_string_pretty};
use serde::{Deserialize, Serialize};

use crate::constants::{
    IDENTITY_SCHEMA_VERSION, PATH_IDENTITY_GITEA, PATH_IDENTITY_GITHUB, PATH_IDENTITY_USERS,
};
use crate::identity::GiteaFile;
use crate::identity::GithubFile;
use crate::identity::UsersFile;
use crate::identity::{ExternalAccount, InternalUserId, LinkOutcome, ProviderKey};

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
    fn empty() -> Self {
        Self {
            users: UsersFile::empty(),
            github: GithubFile::empty(),
            gitea: GiteaFile::empty(),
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
            (Some(users), Some(github), Some(gitea)) => {
                let (users, _) = Self::parse::<UsersFile>(users, PATH_IDENTITY_USERS)?.migrate()?;
                let (github, _) =
                    Self::parse::<GithubFile>(github, PATH_IDENTITY_GITHUB)?.migrate()?;
                let (gitea, _) = Self::parse::<GiteaFile>(gitea, PATH_IDENTITY_GITEA)?.migrate()?;

                Self {
                    users,
                    github,
                    gitea,
                }
            }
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
        match account.provider() {
            ProviderKey::Github { instance } => self.github.get(instance, account.id()),
            ProviderKey::Gitea { instance } => self.gitea.get(instance, account.id()),
        }
    }

    /// Allocate a new internal identity for an account that has no mapping yet.
    pub(crate) fn register_new(
        &mut self,
        account: &ExternalAccount,
    ) -> Result<InternalUserId, String> {
        if let Some(existing) = self.lookup(account) {
            return Err(format!(
                "{account} is already linked to internal identity {existing}."
            ));
        }

        let internal = self.users.allocate();
        self.insert_mapping(account, internal);
        Ok(internal)
    }

    /// Administratively declare that `account` belongs to the existing identity `internal`.
    pub(crate) fn link(
        &mut self,
        account: &ExternalAccount,
        internal: InternalUserId,
    ) -> Result<LinkOutcome, String> {
        if !self.users.contains(internal) {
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

    fn validate(&self) -> Result<(), String> {
        for (path, version) in [
            (PATH_IDENTITY_USERS, self.users.schema_version()),
            (PATH_IDENTITY_GITHUB, self.github.schema_version()),
            (PATH_IDENTITY_GITEA, self.gitea.schema_version()),
        ] {
            if version != IDENTITY_SCHEMA_VERSION {
                return Err(format!(
                    "{path} uses schema version {version}; expected {IDENTITY_SCHEMA_VERSION}."
                ));
            }
        }

        self.users.validate(PATH_IDENTITY_USERS)?;
        self.github.validate(PATH_IDENTITY_GITHUB)?;
        self.gitea.validate(PATH_IDENTITY_GITEA)?;

        for internal in self.github.identities().chain(self.gitea.identities()) {
            if !self.users.contains(internal) {
                return Err(format!(
                    "A provider mapping references internal identity {internal}, \
                     which is missing from {PATH_IDENTITY_USERS}."
                ));
            }
        }

        Ok(())
    }

    fn insert_mapping(&mut self, account: &ExternalAccount, internal: InternalUserId) {
        match account.provider() {
            ProviderKey::Github { instance } => {
                self.github.insert(instance, account.id(), internal)
            }
            ProviderKey::Gitea { instance } => self.gitea.insert(instance, account.id(), internal),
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
