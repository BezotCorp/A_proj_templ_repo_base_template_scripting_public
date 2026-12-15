use std::env;

use crate::actions::ActionExecutor;
use crate::cli::CommandArgs;
use crate::constants::{ENV_FORGE, ENV_FORGE_URL, FLAG_FORGE, FLAG_FORGE_URL};
use crate::forges::{Forge, ForgeError, ForgeKind, GiteaForge, GithubApi, GithubForge};
use crate::format::BaseUrl;

/// Which forge hosts the project being collected, where, and how to authenticate.
pub(crate) struct ForgeConfig {
    kind: ForgeKind,
    web_url: BaseUrl,
    api_url: String,
    token: String,
}

impl ForgeConfig {
    pub(crate) fn from_target(kind: ForgeKind, url: &str) -> Result<Self, String> {
        let web_url = BaseUrl::parse(url)?;
        let api_url = kind.api_url(&web_url);
        let token = kind
            .token_from_env()
            .ok_or_else(|| kind.missing_token_message())?;

        Ok(Self {
            kind,
            web_url,
            api_url,
            token,
        })
    }

    pub(crate) fn connect(&self) -> Result<Box<dyn Forge>, ForgeError> {
        Ok(match self.kind() {
            ForgeKind::Github => Box::new(GithubForge::new(self)?),
            ForgeKind::Gitea => Box::new(GiteaForge::new(self)?),
        })
    }

    /// Select the mutation executor for the configured forge.
    pub(crate) fn action_executor(&self) -> Result<Box<dyn ActionExecutor>, String> {
        match self.kind() {
            ForgeKind::Github => Ok(Box::new(GithubApi::new(self)?)),
            ForgeKind::Gitea => {
                let forge = GiteaForge::new(self)
                    .map_err(|error| format!("Failed to initialize Gitea: {error}"))?;

                Ok(Box::new(forge))
            }
        }
    }

    /// Resolve the configuration from `--forge`/`--forge-url` or
    /// `AUTOMATION_FORGE`/`AUTOMATION_FORGE_URL`.
    ///
    /// The forge defaults to GitHub; a Gitea instance URL is mandatory.
    pub(crate) fn from_args(args: &CommandArgs) -> Result<Self, String> {
        let kind = ForgeKind::parse(Self::setting(args, FLAG_FORGE, ENV_FORGE).as_deref())?;
        let url = Self::setting(args, FLAG_FORGE_URL, ENV_FORGE_URL)
            .or_else(|| kind.default_web_url().map(str::to_string))
            .ok_or_else(|| {
                format!(
                    "A {} forge needs its instance URL: use {FLAG_FORGE_URL} or {ENV_FORGE_URL}.",
                    kind.label()
                )
            })?;

        Self::from_target(kind, &url)
    }

    pub(crate) fn kind(&self) -> ForgeKind {
        self.kind
    }

    pub(crate) fn web_url(&self) -> &BaseUrl {
        &self.web_url
    }

    pub(crate) fn api_url(&self) -> &str {
        &self.api_url
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    fn setting(args: &CommandArgs, flag: &str, variable: &str) -> Option<String> {
        args.extract_flag_value(flag)
            .ok()
            .or_else(|| env::var(variable).ok())
            .filter(|value| !value.trim().is_empty())
    }
}

#[cfg(test)]
mod tests;
