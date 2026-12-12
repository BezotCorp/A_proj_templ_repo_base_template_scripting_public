use std::fs;
use std::path::Path;
use std::process::Command;

use ron::de::from_str;
use serde::de::DeserializeOwned;

use crate::commit_record::CommitRecord;
use crate::constants::{GIT_COMMAND, GIT_WORKTREE_ARG, PATH_COMMITS, PATH_ISSUES, PATH_PRS};
use crate::defaults::{AUTOMATION_BRANCH, DEFAULT_REMOTE};
use crate::issue_record::IssueRecord;
use crate::pull_request_record::PullRequestRecord;

pub(crate) struct ScanCache {
    issues: Vec<IssueRecord>,
    pull_requests: Vec<PullRequestRecord>,
    commits: Vec<CommitRecord>,
}

impl ScanCache {
    pub(crate) fn open_pull_requests(&self) -> impl Iterator<Item = &PullRequestRecord> {
        self.pull_requests
            .iter()
            .filter(|pr| pr.metadata().is_open())
    }

    pub(crate) fn new(worktree: &str) -> Result<Self, String> {
        Ok(Self {
            issues: Self::read_ron(worktree, PATH_ISSUES)?,
            pull_requests: Self::read_ron(worktree, PATH_PRS)?,
            commits: Self::read_ron(worktree, PATH_COMMITS)?,
        })
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.issues
            .iter()
            .find(|issue| issue.metadata().number() == number)
    }

    pub(crate) fn pull_request(&self, number: u64) -> Option<&PullRequestRecord> {
        self.pull_requests
            .iter()
            .find(|pr| pr.metadata().number() == number)
    }

    fn read_ron<T: DeserializeOwned>(worktree: &str, relative_path: &str) -> Result<T, String> {
        let content = Self::read_local(worktree, relative_path)
            .or_else(|_| Self::read_from_automation_branch(worktree, relative_path))?;

        from_str(&content).map_err(|error| format!("Failed to parse {relative_path}: {error}"))
    }

    fn read_local(worktree: &str, relative_path: &str) -> Result<String, String> {
        let path = Path::new(worktree).join(relative_path);
        fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read {}: {error}", path.display()))
    }

    fn read_from_automation_branch(worktree: &str, relative_path: &str) -> Result<String, String> {
        let _ = Command::new(GIT_COMMAND)
            .args([
                GIT_WORKTREE_ARG,
                worktree,
                "fetch",
                DEFAULT_REMOTE,
                AUTOMATION_BRANCH,
            ])
            .output();

        let object = format!("{DEFAULT_REMOTE}/{AUTOMATION_BRANCH}:{relative_path}");
        let output = Command::new(GIT_COMMAND)
            .args([GIT_WORKTREE_ARG, worktree, "show", &object])
            .output()
            .map_err(|error| format!("Failed to spawn git show for {object}: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to read {object}: {stderr}"));
        }

        String::from_utf8(output.stdout)
            .map_err(|error| format!("Failed to decode {object} as UTF-8: {error}"))
    }
}
