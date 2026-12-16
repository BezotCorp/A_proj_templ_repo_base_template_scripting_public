use crate::automation::{
    CommandContext, MergeSyncPullRequest, SyncBranch, SyncBranches, SyncOutput, SyncPullRequest,
};
use crate::commands::Command;
use crate::defaults::SYNC_HELP;
use crate::storage::BranchSyncOutcome;

pub(crate) struct Sync<'a> {
    context: &'a CommandContext,
}

impl<'a> Sync<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for Sync<'_> {
    fn run(&self) -> Result<(), String> {
        let branches = SyncBranches::from_args(self.context.args())?;

        let outcome = SyncBranch::new(self.context).synchronize(&branches)?;

        if outcome == BranchSyncOutcome::AlreadyIntegrated {
            SyncOutput::pull_request(None)?;

            println!("Synchronization is already complete.");

            return Ok(());
        }

        let Some(number) = SyncPullRequest::new(self.context).synchronize(&branches)? else {
            println!("No synchronization pull request is required.");
            return Ok(());
        };

        MergeSyncPullRequest::new(self.context).merge(&branches, number)
    }

    fn help(&self) -> &'static str {
        SYNC_HELP
    }
}
