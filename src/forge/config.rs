use std::env;

use crate::commands::CommandArgs;
use crate::constants::{
    ENV_FORGE, ENV_FORGE_TOKEN, ENV_FORGE_URL, ENV_GITEA_TOKEN, FLAG_FORGE, FLAG_FORGE_URL,
    FORGE_GITEA, FORGE_GITHUB, GIT_BASIC_AUTH_USER, GITEA_API_PATH, GITHUB_DOTCOM_API_URL,
    GITHUB_ENTERPRISE_API_PATH, GITHUB_ENV_APP_TOKEN, GITHUB_WEB_URL,
};
use crate::format::Url;
use crate::storage::GitRemote;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ForgeKind {
    Github,
    Gitea,
}

/// Which forge hosts the project being collected, where, and how to authenticate.
#[derive(Clone)]
pub(crate) struct ForgeConfig {
    kind: ForgeKind,
    web_url: String,
    api_url: String,
    token: String,
}

impl ForgeConfig {
    /// Resolve the configuration from `--forge`/`--forge-url` or `AUTOMATION_FORGE`/`AUTOMATION_FORGE_URL`.
    /// The forge defaults to GitHub; a Gitea instance URL is mandatory.
    pub(crate) fn from_args(args: &CommandArgs) -> Result<Self, String> {
        let kind = match Self::setting(args, FLAG_FORGE, ENV_FORGE).as_deref() {
            None | Some(FORGE_GITHUB) => ForgeKind::Github,
            Some(FORGE_GITEA) => ForgeKind::Gitea,
            Some(other) => {
                return Err(format!(
                    "Unknown forge '{other}'. Supported forges: {FORGE_GITHUB}, {FORGE_GITEA}."
                ));
            }
        };
        let url = Self::setting(args, FLAG_FORGE_URL, ENV_FORGE_URL);

        let (web_url, api_url, native_token_env) = match kind {
            ForgeKind::Github => match url {
                None => (
                    GITHUB_WEB_URL.to_string(),
                    GITHUB_DOTCOM_API_URL.to_string(),
                    GITHUB_ENV_APP_TOKEN,
                ),
                Some(url) => {
                    let web_url = Url::normalize_base(&url)?;
                    let api_url = if web_url == GITHUB_WEB_URL {
                        GITHUB_DOTCOM_API_URL.to_string()
                    } else {
                        format!("{web_url}{GITHUB_ENTERPRISE_API_PATH}")
                    };
                    (web_url, api_url, GITHUB_ENV_APP_TOKEN)
                }
            },
            ForgeKind::Gitea => {
                let url = url.ok_or_else(|| {
                    format!("A Gitea forge needs its instance URL: use {FLAG_FORGE_URL} or {ENV_FORGE_URL}.")
                })?;
                let web_url = Url::normalize_base(&url)?;
                let api_url = format!("{web_url}{GITEA_API_PATH}");
                (web_url, api_url, ENV_GITEA_TOKEN)
            }
        };

        let token = env::var(ENV_FORGE_TOKEN)
            .or_else(|_| env::var(native_token_env))
            .map_err(|_| {
                format!("Missing forge token: set {ENV_FORGE_TOKEN} or {native_token_env}.")
            })?;

        Ok(Self {
            kind,
            web_url,
            api_url,
            token,
        })
    }

    pub(crate) fn kind(&self) -> ForgeKind {
        self.kind
    }

    pub(crate) fn web_url(&self) -> &str {
        &self.web_url
    }

    pub(crate) fn api_url(&self) -> &str {
        &self.api_url
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Git remote of `repo` on this forge, used to read and publish the data branch.
    pub(crate) fn git_remote(&self, repo: &str) -> GitRemote {
        GitRemote::new(
            format!("{}/{repo}.git", self.web_url),
            GIT_BASIC_AUTH_USER,
            &self.token,
        )
    }

    fn setting(args: &CommandArgs, flag: &str, variable: &str) -> Option<String> {
        args.extract_flag_value(flag)
            .ok()
            .or_else(|| env::var(variable).ok())
            .filter(|value| !value.trim().is_empty())
    }
}
