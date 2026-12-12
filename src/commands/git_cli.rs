use std::process::Command;

use crate::defaults;

pub(crate) struct GitCli;

impl GitCli {
    /// Ensure `automation-branch` exists locally and is checked out.
    ///
    /// If the branch already exists on the remote, it is checked out and
    /// pulled. If it does not exist yet, it is created from the current HEAD.
    pub(crate) fn checkout_automation_branch(&self, worktree: &str) -> Result<(), String> {
        let branch = defaults::AUTOMATION_BRANCH;

        // Try to checkout existing branch first.
        let checkout = Command::new("git")
            .args(["-C", worktree, "checkout", branch])
            .output()
            .map_err(|e| format!("Failed to spawn git checkout: {e}"))?;

        if checkout.status.success() {
            // Branch existed locally or on remote after fetch — pull latest.
            return self.run(worktree, &["pull", "--ff-only", "origin", branch]);
        }

        // Branch does not exist yet — create it.
        self.run(worktree, &["checkout", "-b", branch])
    }

    /// Stage all changes in the worktree.
    pub(crate) fn add_all(&self, worktree: &str) -> Result<(), String> {
        self.run(worktree, &["add", "--all"])
    }

    /// Commit staged changes with the given message.
    ///
    /// Returns `Ok(())` even if there is nothing to commit (already up to date).
    pub(crate) fn commit(&self, worktree: &str, message: &str) -> Result<(), String> {
        let output = Command::new("git")
            .args(["-C", worktree, "commit", "--message", message])
            .output()
            .map_err(|error| format!("Failed to spawn git commit: {error}"))?;

        // Exit code 1 with "nothing to commit" is not an error.
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let combined = format!("{stdout}{stderr}");
            if combined.contains("nothing to commit") {
                return Ok(());
            }
            return Err(format!("git commit failed: {combined}"));
        }

        Ok(())
    }

    /// Push the current branch to origin.
    ///
    /// Uses `--set-upstream` so the first push on a new branch succeeds
    /// without additional configuration.
    pub(crate) fn push(&self, worktree: &str) -> Result<(), String> {
        let branch = defaults::AUTOMATION_BRANCH;
        self.run(worktree, &["push", "--set-upstream", "origin", branch])
    }

    pub(crate) fn diff_name_only(
        &self,
        worktree: &str,
        range: &str,
    ) -> Result<Vec<String>, String> {
        let output = Command::new("git")
            .args(["-C", worktree, "diff", "--name-only", range])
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

    // -----------------------------------------------------------------------
    // Internal
    // -----------------------------------------------------------------------

    /// Run a git command in `worktree` and return an error if it fails.
    fn run(&self, worktree: &str, args: &[&str]) -> Result<(), String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(worktree)
            .args(args)
            .output()
            .map_err(|error| format!("Failed to spawn git {}: {error}", args.join(" ")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(format!(
                "git {} failed: {}{}",
                args.join(" "),
                stdout,
                stderr,
            ));
        }

        Ok(())
    }
}
