use crate::actions::ActionExecutor;
use crate::commands::CommandArgs;
use crate::forges::{Forge, ForgeConfigResolver, ForgeError, ForgeKind, GiteaForge, GithubForge};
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
            ForgeKind::Github => {
                let forge = GithubForge::new(self)
                    .map_err(|error| format!("Failed to initialize GitHub: {error}"))?;

                Ok(Box::new(forge))
            }
            ForgeKind::Gitea => {
                let forge = GiteaForge::new(self)
                    .map_err(|error| format!("Failed to initialize Gitea: {error}"))?;

                Ok(Box::new(forge))
            }
        }
    }

    pub(crate) fn from_args(args: &CommandArgs) -> Result<Self, String> {
        ForgeConfigResolver::new(args).resolve()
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
}

#[cfg(test)]
mod tests;
