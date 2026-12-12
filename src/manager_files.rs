//the scan create files one with the last informations for exemple the last commit, the last pr, the last issue and have path files too, and one file by use for exemple issues.ron, prs.ron, commits.ron, and so on
//these files will be created into a branch named "automation-branch" in github
use std::fs;
use std::path::Path;

use ron::ser::{PrettyConfig, to_string_pretty};
use serde::Serialize;

use crate::commands::GitCli;
use crate::commit_record::CommitRecord;
use crate::constants::{PATH_COMMITS, PATH_ISSUES, PATH_LATEST, PATH_PRS};
use crate::defaults::SCAN_DIR;
use crate::issue_record::IssueRecord;
use crate::latest_index::LatestIndex;
use crate::pull_request_record::PullRequestRecord;

const COMMIT_MESSAGE: &str = "chore(automation): update scan data";

pub(crate) struct FileManager<'a> {
    git: &'a GitCli,
    worktree: &'a str,
}

impl<'a> FileManager<'a> {
    pub(crate) fn new(git: &'a GitCli, worktree: &'a str) -> Self {
        Self { git, worktree }
    }

    /// Write all scan files to `automation-branch` and push.
    pub(crate) fn publish(
        &self,
        issues: &[IssueRecord],
        prs: &[PullRequestRecord],
        commits: &[CommitRecord],
        latest: &LatestIndex,
    ) -> Result<(), String> {
        self.git.checkout_automation_branch(self.worktree)?;
        self.ensure_scan_dir()?;

        let pretty = PrettyConfig::default();

        self.write(PATH_ISSUES, issues, &pretty)?;
        self.write(PATH_PRS, prs, &pretty)?;
        self.write(PATH_COMMITS, commits, &pretty)?;
        self.write(PATH_LATEST, latest, &pretty)?;

        self.git.add_all(self.worktree)?;
        self.git.commit(self.worktree, COMMIT_MESSAGE)?;
        self.git.push(self.worktree)?;

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Internal
    // -----------------------------------------------------------------------

    fn ensure_scan_dir(&self) -> Result<(), String> {
        let path = Path::new(self.worktree).join(SCAN_DIR);
        fs::create_dir_all(&path).map_err(|error| {
            format!(
                "Failed to create scan directory at {}: {error}",
                path.display()
            )
        })
    }

    fn write<T: Serialize + ?Sized>(
        &self,
        relative_path: &str,
        data: &T,
        pretty: &PrettyConfig,
    ) -> Result<(), String> {
        let content = to_string_pretty(data, pretty.clone())
            .map_err(|error| format!("Failed to serialize {relative_path}: {error}"))?;

        let path = Path::new(self.worktree).join(relative_path);
        fs::write(&path, content)
            .map_err(|error| format!("Failed to write {}: {error}", path.display()))
    }
}
