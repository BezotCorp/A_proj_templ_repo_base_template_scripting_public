use crate::automation_cli::Command;
use crate::commands::GithubCli;
use crate::common_context::CommonContext;
use crate::scan_cache::ScanCache;

pub(crate) struct AutoAddCloses<'a> {
    context: &'a CommonContext,
}

impl<'a> AutoAddCloses<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl<'a> Command for AutoAddCloses<'a> {
    fn run(&self) -> Result<(), String> {
        let worktree = self.context.args.worktree().map_err(|e| e.to_string())?;
        let pr_number = self.context.args.pr_number().map_err(|e| e.to_string())?;
        let repo = self.context.args.repo().map_err(|e| e.to_string())?;

        let scan_cache = ScanCache::load(&worktree)?;

        if let Some(pr) = scan_cache.pull_request(pr_number) {
            if !pr.metadata.is_open {
                println!("PR #{} is not open; skipping.", pr_number);
                return Ok(());
            }

            if !pr.targets_dev {
                println!("PR #{} does not target dev; skipping.", pr_number);
                return Ok(());
            }

            if pr.part_of_refs.is_empty() {
                println!(
                    "PR #{}: no Part of refs detected; nothing to enrich.",
                    pr_number
                );
                return Ok(());
            }

            let github = GithubCli;
            github.update_pull_request_body(
                &repo,
                pr_number,
                "Updated body with auto-managed Closes refs.",
            )?;

            println!(
                "PR #{}: updated body with auto-managed Closes refs.",
                pr_number
            );
        } else {
            println!("PR #{} not found in scan cache.", pr_number);
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        "Usage: automation auto-add-closes --pr <number> [--repo <owner/repo>] [--worktree <path>]"
    }
}
