use crate::constants::{FLAG_GIT_NAME_ONLY, GIT_COMMAND, GIT_WORKTREE_ARG};

use std::process::Command;

pub(crate) struct GitCli;

impl GitCli {
    pub(crate) fn new() -> Self {
        Self
    }

    pub(crate) fn diff_name_only(
        &self,
        worktree: &str,
        range: &str,
    ) -> Result<Vec<String>, String> {
        let output = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "diff",
                FLAG_GIT_NAME_ONLY,
                range,
            ])
            .output()
            .map_err(|error| format!("Failed to spawn git diff: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("git diff --name-only {range} failed: {stderr}"));
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect())
    }
}
