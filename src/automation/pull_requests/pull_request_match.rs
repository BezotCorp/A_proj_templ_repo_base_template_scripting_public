use crate::forges::RawPullRequest;

/// Selects a unique open pull request from the same repository.
pub(crate) struct PullRequestMatch;

impl PullRequestMatch {
    pub(crate) fn find(
        pulls: Vec<RawPullRequest>,
        repo: &str,
        base: &str,
        head: &str,
    ) -> Result<Option<RawPullRequest>, String> {
        let mut selected = None;

        for pull in pulls {
            if !pull.meta().is_open()
                || pull.is_merged()
                || pull.base_branch() != base
                || pull.head_branch() != head
            {
                continue;
            }

            let source = pull.head_repository().ok_or_else(|| {
                format!(
                    "Cannot identify the source repository of PR #{}.",
                    pull.meta().number()
                )
            })?;

            if !source.eq_ignore_ascii_case(repo) {
                continue;
            }

            if selected.is_some() {
                return Err(format!(
                    "Multiple open pull requests match '{head}' into '{base}'."
                ));
            }

            selected = Some(pull);
        }

        Ok(selected)
    }
}
