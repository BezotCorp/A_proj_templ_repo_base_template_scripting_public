use crate::defaults::{DEFAULT_DEVELOPMENT_BRANCH, HOTFIX_BRANCH_PREFIX};
use crate::storage::BranchName;

/// Branch policies shared by synchronization and pull request validation.
pub(crate) struct BranchPolicy;

impl BranchPolicy {
    pub(crate) fn validate_main_source(name: &str) -> Result<(), String> {
        BranchName::validate(name)?;

        if name == DEFAULT_DEVELOPMENT_BRANCH || name.starts_with(HOTFIX_BRANCH_PREFIX) {
            return Ok(());
        }

        Err(format!(
            "Only '{DEFAULT_DEVELOPMENT_BRANCH}' or '{HOTFIX_BRANCH_PREFIX}*' branches can merge into main. Received '{name}'."
        ))
    }
}
