use std::env;

use crate::constants::{
    ENV_FORGE_TOKEN, ENV_GITEA_TOKEN, FORGE_GITEA, FORGE_GITHUB, GITEA_API_PATH,
    GITHUB_DOTCOM_API_URL, GITHUB_ENTERPRISE_API_PATH, GITHUB_ENV_APP_TOKEN, GITHUB_ENV_TOKEN,
    GITHUB_WEB_URL,
};
use crate::format::BaseUrl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ForgeKind {
    Github,
    Gitea,
}

impl ForgeKind {
    /// Parse the `--forge` value; an absent value defaults to GitHub.
    pub(crate) fn parse(name: Option<&str>) -> Result<Self, String> {
        match name {
            None | Some(FORGE_GITHUB) => Ok(Self::Github),
            Some(FORGE_GITEA) => Ok(Self::Gitea),
            Some(other) => Err(format!(
                "Unknown forge '{other}'. Supported forges: {FORGE_GITHUB}, {FORGE_GITEA}."
            )),
        }
    }

    /// Web URL used when none is given; `None` when the instance URL is mandatory.
    pub(crate) fn default_web_url(self) -> Option<&'static str> {
        match self {
            Self::Github => Some(GITHUB_WEB_URL),
            Self::Gitea => None,
        }
    }

    /// REST API root of an instance reachable at `web_url`.
    pub(crate) fn api_url(self, web_url: &BaseUrl) -> String {
        match self {
            Self::Github if web_url.is_github_dot_com() => GITHUB_DOTCOM_API_URL.to_string(),
            Self::Github => format!("{web_url}{GITHUB_ENTERPRISE_API_PATH}"),
            Self::Gitea => format!("{web_url}{GITEA_API_PATH}"),
        }
    }

    /// Human-readable name used in user-facing messages.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::Gitea => "Gitea",
        }
    }

    /// The token from the environment: the generic variable, then this forge's own
    /// convention, then (GitHub only) the Actions token.
    pub(crate) fn token_from_env(self) -> Option<String> {
        env::var(ENV_FORGE_TOKEN)
            .or_else(|_| env::var(self.native_token_env()))
            .or_else(|_| match self {
                Self::Github => env::var(GITHUB_ENV_TOKEN),
                Self::Gitea => Err(env::VarError::NotPresent),
            })
            .ok()
    }

    /// Tells which variables could have provided the token.
    pub(crate) fn missing_token_message(self) -> String {
        let native = self.native_token_env();
        match self {
            Self::Github => format!(
                "Missing forge token: set {ENV_FORGE_TOKEN}, {native} or {GITHUB_ENV_TOKEN}."
            ),
            Self::Gitea => format!("Missing forge token: set {ENV_FORGE_TOKEN} or {native}."),
        }
    }

    /// Environment variable holding the token in this forge's own convention.
    pub(crate) fn native_token_env(self) -> &'static str {
        match self {
            Self::Github => GITHUB_ENV_APP_TOKEN,
            Self::Gitea => ENV_GITEA_TOKEN,
        }
    }
}
