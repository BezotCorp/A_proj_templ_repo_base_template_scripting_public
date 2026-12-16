use std::env;

use crate::constants::{
    DEFAULT_DATA_BRANCH, DEFAULT_DATA_REPO, ENV_DATA_BRANCH, ENV_DATA_REPO, ENV_DATA_TOKEN,
    ENV_DATA_URL, GITHUB_ENV_APP_TOKEN, GITHUB_GIT_BASIC_AUTH_USER, GITHUB_WEB_URL,
    PATH_IDENTITY_GITEA, PATH_IDENTITY_GITHUB, PATH_IDENTITY_USERS, REGISTRY_COMMIT_MESSAGE,
};
use crate::forges::RepoPath;
use crate::format::BaseUrl;
use crate::git::{GitRemote, GitStore};
use crate::identity::IdentityRegistry;
use crate::storage::PublishOutcome;

/// The identity registry as persisted in the central private data repository.
pub(crate) struct IdentityStore {
    remote: GitRemote,
    branch: String,
}

impl IdentityStore {
    /// Configured through `AUTOMATION_DATA_REPO`, `AUTOMATION_DATA_BRANCH`, `AUTOMATION_DATA_URL`
    /// and `AUTOMATION_DATA_TOKEN` (falling back to `APP_GH_TOKEN`).
    pub(crate) fn from_env() -> Result<Self, String> {
        let repo = env::var(ENV_DATA_REPO).unwrap_or_else(|_| DEFAULT_DATA_REPO.to_string());
        let branch = env::var(ENV_DATA_BRANCH).unwrap_or_else(|_| DEFAULT_DATA_BRANCH.to_string());
        let base =
            BaseUrl::parse(&env::var(ENV_DATA_URL).unwrap_or_else(|_| GITHUB_WEB_URL.to_string()))?;
        let repo = RepoPath::parse(&repo).map_err(|error| error.to_string())?;
        let token = env::var(ENV_DATA_TOKEN)
            .or_else(|_| env::var(GITHUB_ENV_APP_TOKEN))
            .map_err(|_| {
                format!(
                    "Missing token for the central data repository: set {ENV_DATA_TOKEN} (or {GITHUB_ENV_APP_TOKEN})."
                )
            })?;

        Ok(Self::new(
            GitRemote::basic(
                format!("{base}/{}.git", repo.as_str()),
                GITHUB_GIT_BASIC_AUTH_USER,
                &token,
            ),
            branch,
        ))
    }

    pub(crate) fn new(remote: GitRemote, branch: String) -> Self {
        Self { remote, branch }
    }

    /// Read the registry from a single revision of the central repository.
    ///
    /// The returned revision is `None` while the registry has never been published.
    pub(crate) fn load(&self) -> Result<(IdentityRegistry, Option<String>), String> {
        let store = GitStore::open(self.remote.clone())?;
        let snapshot = store.snapshot(
            &self.branch,
            &[
                PATH_IDENTITY_USERS,
                PATH_IDENTITY_GITHUB,
                PATH_IDENTITY_GITEA,
            ],
        )?;
        let registry = IdentityRegistry::from_files(
            snapshot.file(PATH_IDENTITY_USERS),
            snapshot.file(PATH_IDENTITY_GITHUB),
            snapshot.file(PATH_IDENTITY_GITEA),
        )?;

        Ok((registry, snapshot.revision().map(ToString::to_string)))
    }

    /// Publish all registry files in one commit on top of `base`.
    /// A concurrent update of the branch yields `PublishOutcome::Conflict`.
    pub(crate) fn publish(
        &self,
        registry: &IdentityRegistry,
        base: Option<&str>,
    ) -> Result<PublishOutcome, String> {
        let store = GitStore::open(self.remote.clone())?;
        store.publish(
            &self.branch,
            base,
            &registry.render()?,
            REGISTRY_COMMIT_MESSAGE,
        )
    }
}
