use std::process::Command;

use crate::constants::{FLAG_GIT_NAME_ONLY, GIT_COMMAND, GIT_WORKTREE_ARG};

pub(crate) struct GitCli;

impl GitCli {
    pub(crate) fn new() -> Self {
        Self
    }

    fn diff_name_only(&self, worktree: &str, range: &str) -> Result<Vec<String>, String> {
        let output = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "diff",
                FLAG_GIT_NAME_ONLY,
                "-z",
                range,
                "--",
            ])
            .output()
            .map_err(|error| format!("Failed to spawn git diff: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("git diff --name-only {range} failed: {stderr}"));
        }

        Self::parse_paths(&output.stdout)
    }

    /// Return the paths changed by one immutable commit.
    pub(crate) fn commit_changed_files(
        &self,
        worktree: &str,
        sha: &str,
    ) -> Result<Vec<String>, String> {
        Self::validate_commit_sha(sha)?;

        let output = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-only",
                "--no-renames",
                "-r",
                "-z",
                sha,
                "--",
            ])
            .output()
            .map_err(|error| format!("Failed to inspect commit {sha}: {error}"))?;

        if !output.status.success() {
            return Err(format!("Cannot inspect changed files for commit {sha}."));
        }

        Self::parse_paths(&output.stdout)
    }

    /// Compare the pull request head with its merge base.
    pub(crate) fn pull_request_files(
        &self,
        worktree: &str,
        base: &str,
        head: &str,
    ) -> Result<Vec<String>, String> {
        Self::validate_commit_sha(base)?;
        Self::validate_commit_sha(head)?;

        if base.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        let range = format!("{base}...{head}");

        self.diff_name_only(worktree, &range)
    }

    fn parse_paths(bytes: &[u8]) -> Result<Vec<String>, String> {
        bytes
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| {
                String::from_utf8(path.to_vec())
                    .map_err(|error| format!("Invalid Git path encoding: {error}"))
            })
            .collect()
    }

    fn validate_commit_sha(sha: &str) -> Result<(), String> {
        if matches!(sha.len(), 40 | 64) && sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(());
        }

        Err("Invalid Git commit identifier.".to_string())
    }
}
