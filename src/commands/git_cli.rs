use std::process::Command;

use crate::defaults::{self, GIT_COMMAND};

pub(crate) struct GitCli;

impl GitCli {
    pub(crate) fn log_commit_records(
        &self,
        worktree: &str,
        range: &str,
    ) -> Result<Vec<(String, String, String)>, String> {
        let output = Self::git_command()
            .args(["log", "--format=%H%x1f%s%x1f%b%x1e", range])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git log: {error}"))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .split('\x1e')
            .filter_map(|record| {
                if record.trim().is_empty() {
                    return None;
                }
                let mut parts = record.splitn(3, '\x1f');
                let hash = parts.next()?.trim().to_string();
                let subject = parts.next().unwrap_or_default().trim().to_string();
                let body = parts.next().unwrap_or_default().trim().to_string();
                Some((hash, subject, body))
            })
            .collect())
    }

    pub(crate) fn fetch_branches(
        &self,
        worktree: &str,
        base_ref: &str,
        head_ref: &str,
    ) -> Result<(), String> {
        let output = Self::git_command()
            .args([
                "fetch",
                "--no-tags",
                "--depth=1",
                defaults::DEFAULT_REMOTE,
                base_ref,
                head_ref,
            ])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git fetch: {error}"))?;

        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "git fetch failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    pub(crate) fn diff_name_only(
        &self,
        worktree: &str,
        range: &str,
    ) -> Result<Vec<String>, String> {
        let output = Self::git_command()
            .args(["diff", defaults::FLAG_GIT_NAME_ONLY, range])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git diff: {error}"))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect())
    }

    pub(crate) fn diff_name_only_with_filter(
        &self,
        worktree: &str,
        range: &str,
        diff_filter: &str,
    ) -> Result<Vec<String>, String> {
        let output = Self::git_command()
            .args([
                "diff",
                defaults::FLAG_GIT_NAME_ONLY,
                &format!("--diff-filter={diff_filter}"),
                range,
            ])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git diff: {error}"))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect())
    }

    pub(crate) fn show_commit_files(
        &self,
        worktree: &str,
        commit: &str,
    ) -> Result<Vec<String>, String> {
        let output = Self::git_command()
            .args(["show", "--name-only", "--pretty=format:", commit])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git show: {error}"))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect())
    }

    pub(crate) fn has_diff(&self, worktree: &str) -> Result<bool, String> {
        let output = Self::git_command()
            .args(["diff", "--quiet"])
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute git diff --quiet: {error}"))?;

        Ok(!output.status.success())
    }

    fn git_command() -> Command {
        Command::new(GIT_COMMAND)
    }
}
