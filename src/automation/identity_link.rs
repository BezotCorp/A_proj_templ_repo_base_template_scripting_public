use crate::automation::Command;
use crate::automation::CommandContext;
use crate::constants::{FLAG_EXTERNAL_ID, FLAG_INTERNAL_ID, FLAG_LOGIN};
use crate::defaults::IDENTITY_LINK_HELP;
use crate::forges::ForgeConfig;
use crate::identity::{
    ExternalAccount, ExternalUserId, IdentityResolver, IdentityStore, InternalUserId, LinkOutcome,
};

/// Administrative declaration that a forge account is an already known identity.
pub(crate) struct IdentityLink<'a> {
    context: &'a CommandContext,
}

impl<'a> IdentityLink<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    fn number(&self, flag: &str) -> Result<Option<u64>, String> {
        match self.context.args().extract_flag_value(flag) {
            Ok(value) => value
                .parse::<u64>()
                .map(Some)
                .map_err(|error| format!("Invalid value for {flag}: {error}")),
            Err(_) => Ok(None),
        }
    }
}

impl Command for IdentityLink<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let internal = self
            .number(FLAG_INTERNAL_ID)?
            .map(InternalUserId::new)
            .ok_or_else(|| format!("{FLAG_INTERNAL_ID} is required."))?;

        let config = ForgeConfig::from_args(args)?;
        let forge = config
            .connect()
            .map_err(|error| format!("Failed to initialize forge: {error}"))?;

        let external = match (
            self.number(FLAG_EXTERNAL_ID)?,
            args.extract_flag_value(FLAG_LOGIN).ok(),
        ) {
            (Some(id), None) => ExternalUserId::new(id),
            (None, Some(login)) => forge
                .resolve_login(&login)
                .map_err(|error| format!("Failed to resolve the account '{login}': {error}"))?,
            _ => {
                return Err(format!(
                    "Give exactly one of {FLAG_EXTERNAL_ID} or {FLAG_LOGIN}."
                ));
            }
        };

        let account = ExternalAccount::new(forge.provider(), external);
        let resolver = IdentityResolver::new(IdentityStore::from_env()?);

        match resolver.link(&account, internal)? {
            LinkOutcome::Linked => println!("Linked {account} to internal identity {internal}."),
            LinkOutcome::AlreadyLinked => {
                println!("{account} was already linked to internal identity {internal}.");
            }
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        IDENTITY_LINK_HELP
    }
}
