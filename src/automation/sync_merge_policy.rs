use crate::automation::SyncBranches;
use crate::forges::RawPullRequest;

/// Validates the identity and revisions of a synchronization pull request.
pub(crate) struct SyncMergePolicy;

impl SyncMergePolicy {
    pub(crate) fn validate(
        pull: &RawPullRequest,
        repo: &str,
        number: u64,
        branches: &SyncBranches,
        source_sha: &str,
        target_sha: &str,
    ) -> Result<(), String> {
        if number == 0 || pull.meta().number() != number {
            return Err("Unexpected pull request identifier.".to_string());
        }

        if !pull
            .head_repository()
            .is_some_and(|source| source.eq_ignore_ascii_case(repo))
        {
            return Err(format!(
                "PR #{number} does not originate from repository '{repo}'."
            ));
        }

        if pull.head_branch() != branches.sync() {
            return Err(format!(
                "PR #{number} does not originate from synchronization branch '{}'.",
                branches.sync()
            ));
        }

        if pull.base_branch() != branches.target() {
            return Err(format!(
                "PR #{number} does not target branch '{}'.",
                branches.target()
            ));
        }

        if pull.head_sha() != source_sha {
            return Err(format!(
                "PR #{number} does not match the current source revision."
            ));
        }

        if pull.base_sha() != target_sha {
            return Err(format!(
                "PR #{number} does not match the current target revision."
            ));
        }

        if !pull.meta().is_open() || pull.is_merged() {
            return Err(format!("PR #{number} is not open."));
        }

        Ok(())
    }
}
