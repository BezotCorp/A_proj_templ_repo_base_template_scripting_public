use std::fs;
use std::path::Path;
use std::process::Command;

use ron::de::from_str;
use serde::de::DeserializeOwned;

use crate::defaults::{COMMITS_PATH, ISSUES_PATH, PRS_PATH};
use crate::github_scanner::{CommitRecord, IssueRecord, PullRequestRecord};

const AUTOMATION_REF: &str = "origin/automation-branch";

pub(crate) struct ScanCache {
    pub(crate) issues: Vec<IssueRecord>,
    pub(crate) pull_requests: Vec<PullRequestRecord>,
    #[allow(dead_code)]
    pub(crate) commits: Vec<CommitRecord>,
}

impl ScanCache {
    pub(crate) fn load(worktree: &str) -> Result<Self, String> {
        Ok(Self {
            issues: read_ron(worktree, ISSUES_PATH)?,
            pull_requests: read_ron(worktree, PRS_PATH)?,
            commits: read_ron(worktree, COMMITS_PATH)?,
        })
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.issues
            .iter()
            .find(|issue| issue.metadata.number == number)
    }

    pub(crate) fn pull_request(&self, number: u64) -> Option<&PullRequestRecord> {
        self.pull_requests
            .iter()
            .find(|pr| pr.metadata.number == number)
    }
}

fn read_ron<T: DeserializeOwned>(worktree: &str, relative_path: &str) -> Result<T, String> {
    let content = read_local(worktree, relative_path)
        .or_else(|_| read_from_automation_branch(worktree, relative_path))?;

    from_str(&content).map_err(|error| format!("Failed to parse {relative_path}: {error}"))
}

fn read_local(worktree: &str, relative_path: &str) -> Result<String, String> {
    let path = Path::new(worktree).join(relative_path);
    fs::read_to_string(&path).map_err(|error| format!("Failed to read {}: {error}", path.display()))
}

fn read_from_automation_branch(worktree: &str, relative_path: &str) -> Result<String, String> {
    let _ = Command::new("git")
        .args(["-C", worktree, "fetch", "origin", "automation-branch"])
        .output();

    let object = format!("{AUTOMATION_REF}:{relative_path}");
    let output = Command::new("git")
        .args(["-C", worktree, "show", &object])
        .output()
        .map_err(|error| format!("Failed to spawn git show for {object}: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to read {object}: {stderr}"));
    }

    String::from_utf8(output.stdout)
        .map_err(|error| format!("Failed to decode {object} as UTF-8: {error}"))
}
