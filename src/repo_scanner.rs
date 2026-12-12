use std::env;

use crate::automation_cli::Command;
use crate::common_context::CommonContext;
use crate::defaults;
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
        let repo = self.context.args.resolve_repo()?;
        let worktree = ".";

        let token = env::var("APP_GH_TOKEN")
            .map_err(|_| "Missing APP_GH_TOKEN environment variable.".to_string())?;

        let scanner = GithubScanner::new("https://api.github.com", &token)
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
        let latest = scanner.build_latest_index(&issues, &prs, &commits);

        let manager = FileManager::new(&self.context.git, worktree);
        manager.publish(&issues, &prs, &commits, &latest)?;

        println!(
            "Scan complete: {} issues, {} PRs, {} commits published to {}.",
            issues.len(),
            prs.len(),
            commits.len(),
            defaults::AUTOMATION_BRANCH,
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        "Usage: automation scan [--repo <owner/repo>]\n\
         \n\
         Fetches all issues, pull requests, and commits from the repository\n\
         and publishes RON data files to the automation-branch.\n\
         \n\
         Environment variables:\n\
           APP_GH_TOKEN   GitHub App installation token (required)\n\
           GH_REPO        Repository in owner/repo format (fallback for --repo)"
    }
}
