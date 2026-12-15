use crate::defaults::{
    AUTOMATION_BRANCH, DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, HOTFIX_BRANCH_PREFIX,
};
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

    pub(crate) fn pull_request_target(name: &str) -> Result<Option<&'static str>, String> {
        BranchName::validate(name)?;

        if name == DEFAULT_BRANCH || name == AUTOMATION_BRANCH || name.starts_with("sync/") {
            return Ok(None);
        }

        if name == DEFAULT_DEVELOPMENT_BRANCH || name.starts_with(HOTFIX_BRANCH_PREFIX) {
            return Ok(Some(DEFAULT_BRANCH));
        }

        Ok(Some(DEFAULT_DEVELOPMENT_BRANCH))
    }

    pub(crate) fn pull_request_title(name: &str) -> Result<String, String> {
        BranchName::validate(name)?;

        if name == DEFAULT_DEVELOPMENT_BRANCH {
            return Ok("chore: promote dev to main".to_string());
        }

        let (prefix, remainder) = name.split_once('/').unwrap_or(("chore", name));

        let kind = match prefix {
            "feat" => "feat",
            "fix" | "hotfix" => "fix",
            "chore" => "chore",
            _ => "chore",
        };

        let subject = remainder
            .replace(['-', '_'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if subject.is_empty() {
            return Err(format!(
                "Cannot derive a pull request title from branch '{name}'."
            ));
        }

        Ok(format!("{kind}: {subject}"))
    }
}
