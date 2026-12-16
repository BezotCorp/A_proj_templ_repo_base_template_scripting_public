use std::env;

use crate::actions::ActionPlan;
use crate::automation::{CommandContext, SyncBranches, SyncMergePolicy};
use crate::commands::Command;
use crate::constants::{FLAG_GH_PR, FLAG_PR_NUMBER};
use crate::defaults::{
    AUTOMATED_PULL_REQUEST_LABEL, MERGE_SYNC_PULL_REQUEST_HELP, SYNC_AUTOMATION_LABEL,
};
use crate::forges::ForgeConfig;

pub(crate) struct MergeSyncPullRequest<'a> {
    context: &'a CommandContext,
}

impl<'a> MergeSyncPullRequest<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    fn number(&self) -> Result<u64, String> {
        let args = self.context.args();

        let number = if args.has_flag(FLAG_GH_PR) || args.has_flag(FLAG_PR_NUMBER) {
            args.resolve_item_number()?
        } else {
            env::var("PR_NUMBER")
                .map_err(|_| "Missing --pr-number and PR_NUMBER.".to_string())?
                .trim()
                .trim_start_matches('#')
                .parse::<u64>()
                .map_err(|error| format!("Invalid PR_NUMBER: {error}"))?
        };

        if number == 0 {
            return Err("Invalid pull request number.".to_string());
        }

        Ok(number)
    }

    pub(crate) fn merge(&self, branches: &SyncBranches, number: u64) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;

        let forge = config
            .connect()
            .map_err(|error| format!("Failed to initialize forge: {error}"))?;

        let pull = forge
            .pull_request(&repo, number)
            .map_err(|error| format!("Failed to retrieve PR #{number}: {error}"))?;

        if pull.is_merged() {
            if pull.head_branch() != branches.sync()
                || pull.base_branch() != branches.target()
                || !pull
                    .head_repository()
                    .is_some_and(|source| source.eq_ignore_ascii_case(&repo))
            {
                return Err(format!(
                    "Merged PR #{number} is not the expected synchronization pull request."
                ));
            }

            println!("Synchronization PR #{number} is already merged.");

            return Ok(());
        }

        let source = forge
            .branch_tip(&repo, branches.source())
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Missing source branch '{}'.", branches.source()))?;

        let target = forge
            .branch_tip(&repo, branches.target())
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Missing target branch '{}'.", branches.target()))?;

        SyncMergePolicy::validate(&pull, &repo, number, branches, &source, &target)?;

        let mut plan = ActionPlan::new();

        plan.ensure_issue_labels(
            number,
            pull.meta().labels(),
            &[SYNC_AUTOMATION_LABEL, AUTOMATED_PULL_REQUEST_LABEL],
        );

        plan.merge_pull_request(number, &source)?;

        let report = self.context.apply(&repo, &plan)?;

        if report.merged_pull_requests() == [number] {
            println!("Merged synchronization PR #{number}.");
            return Ok(());
        }

        if report.scheduled_pull_requests() == [number] {
            println!("Auto-merge is scheduled for synchronization PR #{number}.");
            return Ok(());
        }

        Err(format!(
            "The forge did not return a merge outcome for PR #{number}."
        ))
    }
}

impl Command for MergeSyncPullRequest<'_> {
    fn run(&self) -> Result<(), String> {
        let branches = SyncBranches::from_args(self.context.args())?;
        let number = self.number()?;

        self.merge(&branches, number)
    }

    fn help(&self) -> &'static str {
        MERGE_SYNC_PULL_REQUEST_HELP
    }
}
