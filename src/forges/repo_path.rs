use crate::forges::ForgeError;

/// A validated `owner/name` repository path, safe to put in a URL.
pub(crate) struct RepoPath(String);

impl RepoPath {
    pub(crate) fn parse(repo: &str) -> Result<Self, ForgeError> {
        let valid_segment = |segment: &str| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };

        match repo.split_once('/') {
            Some((owner, name)) if valid_segment(owner) && valid_segment(name) => {
                Ok(Self(repo.to_string()))
            }
            _ => Err(ForgeError::InvalidRepository(repo.to_string())),
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
