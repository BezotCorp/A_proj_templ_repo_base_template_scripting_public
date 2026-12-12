use std::env;

use crate::cli::CliError;
use crate::defaults;

#[derive(Clone)]
pub(crate) struct CommandArgs {
    pub(crate) args: Vec<String>,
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
                        .ok_or(CliError::Usage("flag requires a value"));
                }
                Some(_) => i += 1,
                None => break,
            }
        }
        Err(CliError::Usage("flag is required"))
    }

    pub(crate) fn has_flag(&self, flag: &str) -> bool {
        self.args.iter().any(|arg| arg == flag)
    }

    pub(crate) fn resolve_repo(&self) -> Result<String, String> {
        self.extract_flag_value(defaults::FLAG_GH_REPO)
            .ok()
            .or_else(|| env::var(defaults::ENV_GH_REPO).ok())
            .or_else(|| env::var("GITHUB_REPOSITORY").ok())
            .ok_or_else(|| {
                "Missing repository. Use --repo or GH_REPO/GITHUB_REPOSITORY.".to_string()
            })
    }

    pub(crate) fn worktree(&self) -> Result<String, CliError> {
        self.extract_flag_value("--worktree")
    }

    pub(crate) fn pr_number(&self) -> Result<u64, CliError> {
        self.extract_flag_value("--pr")?
            .parse::<u64>()
            .map_err(|_| CliError::Usage("Invalid PR number"))
    }

    pub(crate) fn repo(&self) -> Result<String, CliError> {
        self.extract_flag_value("--repo")
    }
}
