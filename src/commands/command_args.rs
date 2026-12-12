use std::env;

use crate::cli::CliError;
use crate::constants::{
    FLAG_GH_ISSUE, FLAG_GH_PR, FLAG_GH_REPO, FLAG_GH_WORKTREE, FLAG_PR_NUMBER, GITHUB_ENV_GH_REPO,
    GITHUB_ENV_REPOSITORY,
};
use crate::defaults::{
    FLAG_REQUIRED, FLAG_VALUE_REQUIRED, INVALID_PR_NUMBER, MISSING_ISSUE_NUMBER, MISSING_PR_NUMBER,
    MISSING_REPOSITORY, PREFIX_ISSUE_AND_PR,
};

#[derive(Clone)]
pub(crate) struct CommandArgs {
    args: Vec<String>,
}

impl CommandArgs {
    pub(crate) fn new(args: Vec<String>) -> Self {
        Self { args }
    }

    /// Extracts the value of a specific flag (e.g., --text, --issue).
    pub(crate) fn extract_flag_value(&self, flag: &str) -> Result<String, CliError> {
        let mut i = 0;
        while i < self.args.len() {
            match self.args.get(i).map(String::as_str) {
                Some(f) if f == flag => {
                    i += 1;
                    return self
                        .args
                        .get(i)
                        .cloned()
                        .ok_or(CliError::Usage(FLAG_VALUE_REQUIRED));
                }
                Some(_) => i += 1,
                None => break,
            }
        }
        Err(CliError::Usage(FLAG_REQUIRED))
    }

    pub(crate) fn has_flag(&self, flag: &str) -> bool {
        self.args.iter().any(|arg| arg == flag)
    }

    pub(crate) fn resolve_repo(&self) -> Result<String, String> {
        self.extract_flag_value(FLAG_GH_REPO)
            .ok()
            .or_else(|| env::var(GITHUB_ENV_GH_REPO).ok())
            .or_else(|| env::var(GITHUB_ENV_REPOSITORY).ok())
            .ok_or_else(|| MISSING_REPOSITORY.to_string())
    }

    pub(crate) fn worktree(&self) -> Result<String, CliError> {
        self.extract_flag_value(FLAG_GH_WORKTREE)
    }

    pub(crate) fn pr_number(&self) -> Result<u64, CliError> {
        self.extract_flag_value(FLAG_GH_PR)?
            .parse::<u64>()
            .map_err(|_| CliError::Usage(INVALID_PR_NUMBER))
    }

    pub(crate) fn repo(&self) -> Result<String, CliError> {
        self.extract_flag_value(FLAG_GH_REPO)
    }

    pub(crate) fn subcommand(&self) -> &str {
        self.args.get(2).map(String::as_str).unwrap_or("")
    }

    pub(crate) fn resolve_issue_number(&self) -> Result<u64, String> {
        self.extract_flag_value(FLAG_GH_ISSUE)
            .map_err(|_| MISSING_ISSUE_NUMBER.to_string())?
            .trim_start_matches(PREFIX_ISSUE_AND_PR)
            .parse::<u64>()
            .map_err(|error| format!("Invalid issue number: {error}"))
    }

    pub(crate) fn resolve_item_number(&self) -> Result<u64, String> {
        self.extract_flag_value(FLAG_GH_PR)
            .or_else(|_| self.extract_flag_value(FLAG_PR_NUMBER))
            .map_err(|_| MISSING_PR_NUMBER.to_string())?
            .parse::<u64>()
            .map_err(|error| format!("{INVALID_PR_NUMBER}: {error}"))
    }
}
