use std::env;

use crate::cli::CommandArgs;
use crate::constants::{
    ENV_FORGE, ENV_FORGE_TOKEN, ENV_FORGE_URL, FLAG_FORGE, FLAG_FORGE_URL, GIT_BASIC_AUTH_USER,
};
use crate::forges::{Forge, ForgeError, ForgeKind, GiteaForge, GithubForge, RepoPath};
use crate::format::BaseUrl;
use crate::storage::GitRemote;

/// Which forge hosts the project being collected, where, and how to authenticate.
pub(crate) struct ForgeConfig {
    kind: ForgeKind,
    web_url: BaseUrl,
    api_url: String,
    token: String,
}

impl ForgeConfig {
    pub(crate) fn connect(&self) -> Result<Box<dyn Forge>, ForgeError> {
        Ok(match self.kind() {
            ForgeKind::Github => Box::new(GithubForge::new(self)?),
            ForgeKind::Gitea => Box::new(GiteaForge::new(self)?),
        })
    }

    /// Resolve the configuration from `--forge`/`--forge-url` or `AUTOMATION_FORGE`/`AUTOMATION_FORGE_URL`.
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
        let web_url = BaseUrl::parse(&url)?;
        let api_url = kind.api_url(&web_url);
        let native_token_env = kind.native_token_env();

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

    pub(crate) fn web_url(&self) -> &BaseUrl {
        &self.web_url
    }

    pub(crate) fn api_url(&self) -> &str {
        &self.api_url
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Git remote of `repo` on this forge, used to read and publish the data branch.
    pub(crate) fn git_remote(&self, repo: &str) -> Result<GitRemote, String> {
        let repo = RepoPath::parse(repo).map_err(|error| error.to_string())?;
        Ok(GitRemote::new(
            format!("{}/{}.git", self.web_url, repo.as_str()),
            GIT_BASIC_AUTH_USER,
            &self.token,
        ))
    }

    fn setting(args: &CommandArgs, flag: &str, variable: &str) -> Option<String> {
        args.extract_flag_value(flag)
            .ok()
            .or_else(|| env::var(variable).ok())
            .filter(|value| !value.trim().is_empty())
    }
}
