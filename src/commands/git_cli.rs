use std::process::Command;

use crate::records::CommitRecord;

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

    /// Read the commits introduced by a branch before a PR exists.
    pub(crate) fn pull_request_commits(
        &self,
        worktree: &str,
        base: &str,
        head: &str,
    ) -> Result<Vec<CommitRecord>, String> {
        Self::validate_commit_sha(base)?;
        Self::validate_commit_sha(head)?;

        if base.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        if base == head {
            return Ok(Vec::new());
        }

        let shallow = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "rev-parse",
                "--is-shallow-repository",
            ])
            .output()
            .map_err(|error| format!("Failed to inspect Git history: {error}"))?;

        if !shallow.status.success() {
            return Err("Cannot determine Git repository history depth.".to_string());
        }

        if String::from_utf8_lossy(&shallow.stdout).trim() != "false" {
            return Err("Complete Git history is required to prepare a pull request.".to_string());
        }

        let range = format!("{base}..{head}");

        let output = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "log",
                "--reverse",
                "--topo-order",
                "--no-show-signature",
                "--no-decorate",
                "--no-color",
                "--format=%H%x00%P%x00%aI%x00%cI%x00%B",
                "-z",
                &range,
                "--",
            ])
            .output()
            .map_err(|error| format!("Failed to inspect Git commits: {error}"))?;

        if !output.status.success() {
            return Err(format!(
                "Failed to inspect Git range {range}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        if output.stdout.is_empty() {
            return Ok(Vec::new());
        }

        let bytes = output
            .stdout
            .strip_suffix(&[0])
            .ok_or_else(|| "Incomplete Git commit listing.".to_string())?;

        let fields = bytes
            .split(|byte| *byte == 0)
            .map(|field| {
                std::str::from_utf8(field)
                    .map_err(|error| format!("Invalid Git commit encoding: {error}"))
            })
            .collect::<Result<Vec<_>, _>>()?;

        if fields.len() % 5 != 0 {
            return Err("Malformed Git commit listing.".to_string());
        }

        let mut commits = Vec::with_capacity(fields.len() / 5);

        for fields in fields.chunks_exact(5) {
            Self::validate_commit_sha(fields[0])?;

            let parents = fields[1]
                .split_ascii_whitespace()
                .map(|parent| {
                    Self::validate_commit_sha(parent)?;
                    Ok(parent.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;

            commits.push(CommitRecord::from_git(
                fields[0].to_string(),
                parents,
                fields[4].trim_end_matches('\n').to_string(),
                fields[2].to_string(),
                fields[3].to_string(),
            ));
        }

        Ok(commits)
    }

    fn validate_commit_sha(sha: &str) -> Result<(), String> {
        if matches!(sha.len(), 40 | 64) && sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(());
        }

        Err("Invalid Git commit identifier.".to_string())
    }
}
