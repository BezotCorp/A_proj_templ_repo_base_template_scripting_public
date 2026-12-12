use crate::forges::RepoPath;
use crate::format::BaseUrl;
use crate::storage::GitRemote;

/// Where a forge instance lives and the token that opens it: what both forges need,
/// besides their HTTP transport, to hand out Git access to a repository.
pub(crate) struct ForgeAccess {
    instance: BaseUrl,
    token: String,
}

impl ForgeAccess {
    pub(crate) fn new(instance: BaseUrl, token: &str) -> Self {
        Self {
            instance,
            token: token.to_string(),
        }
    }

    pub(crate) fn instance(&self) -> &BaseUrl {
        &self.instance
    }

    /// Git remote of `repo`, authenticated as `username` with the forge token.
    pub(crate) fn git_remote(&self, repo: &RepoPath, username: &str) -> GitRemote {
        GitRemote::basic(
            format!("{}/{}.git", self.instance, repo.as_str()),
            username,
            &self.token,
        )
    }
}
