use crate::directives::DirectiveReport;
use crate::records::CommitRecord;

/// Immutable inputs required to generate a pull request description.
pub(crate) struct PullRequestDescription<'a> {
    base_branch: &'a str,
    head_branch: &'a str,
    base_sha: &'a str,
    head_sha: &'a str,
    commits: &'a [CommitRecord],
    directives: &'a DirectiveReport,
}

impl<'a> PullRequestDescription<'a> {
    pub(crate) fn new(
        base_branch: &'a str,
        head_branch: &'a str,
        base_sha: &'a str,
        head_sha: &'a str,
        commits: &'a [CommitRecord],
        directives: &'a DirectiveReport,
    ) -> Self {
        Self {
            base_branch,
            head_branch,
            base_sha,
            head_sha,
            commits,
            directives,
        }
    }

    pub(crate) fn base_branch(&self) -> &'a str {
        self.base_branch
    }

    pub(crate) fn head_branch(&self) -> &'a str {
        self.head_branch
    }

    pub(crate) fn base_sha(&self) -> &'a str {
        self.base_sha
    }

    pub(crate) fn head_sha(&self) -> &'a str {
        self.head_sha
    }

    pub(crate) fn commits(&self) -> &'a [CommitRecord] {
        self.commits
    }

    pub(crate) fn directives(&self) -> &'a DirectiveReport {
        self.directives
    }
}
