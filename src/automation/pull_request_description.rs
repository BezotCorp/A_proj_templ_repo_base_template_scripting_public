use crate::records::CommitRecord;

/// Immutable inputs required to generate a pull request description.
pub(crate) struct PullRequestDescription<'a> {
    pub(crate) base_branch: &'a str,
    pub(crate) head_branch: &'a str,
    pub(crate) base_sha: &'a str,
    pub(crate) head_sha: &'a str,
    pub(crate) commits: &'a [CommitRecord],
    pub(crate) payload: &'a str,
}
