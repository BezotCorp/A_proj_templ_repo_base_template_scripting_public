use crate::constants::{GITHUB_API_URL, GITHUB_ENV_APP_TOKEN, GITHUB_MISSING_APP_TOKEN};
use crate::defaults::{AUTOMATION_BRANCH, DEFAULT_WORKTREE, REPO_SCANNER_HELP};
use crate::latest_index::LatestIndex;
use std::env;

use crate::command::Command;
use crate::common_context::CommonContext;
use crate::github_scanner::GithubScanner;
use crate::manager_files::FileManager;

pub(crate) struct RepoScanner<'a> {
    context: &'a CommonContext,
}

impl<'a> RepoScanner<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl<'a> Command for RepoScanner<'a> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let worktree = DEFAULT_WORKTREE;

        let token =
            env::var(GITHUB_ENV_APP_TOKEN).map_err(|_| GITHUB_MISSING_APP_TOKEN.to_string())?;

        let scanner = GithubScanner::new(GITHUB_API_URL, &token)
            .map_err(|error| format!("Failed to initialize scanner: {error}"))?;

        let issues = scanner
            .fetch_issues(&repo)
            .map_err(|error| format!("Failed to fetch issues: {error}"))?;
        let prs = scanner
            .fetch_pull_requests(&repo)
            .map_err(|error| format!("Failed to fetch pull requests: {error}"))?;
        let commits = scanner
            .fetch_commits(&repo)
            .map_err(|error| format!("Failed to fetch commits: {error}"))?;
        let latest = LatestIndex::new(&issues, &prs, &commits);

        let manager = FileManager::new(self.context.git(), worktree);
        manager.publish(&issues, &prs, &commits, &latest)?;

        println!(
            "Scan complete: {} issues, {} PRs, {} commits published to {}.",
            issues.len(),
            prs.len(),
            commits.len(),
            AUTOMATION_BRANCH,
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        REPO_SCANNER_HELP
    }
}
