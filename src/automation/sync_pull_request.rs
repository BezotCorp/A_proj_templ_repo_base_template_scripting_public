use crate::automation::{CommandContext, CreatePullRequest, SyncBranches, SyncOutput};
use crate::commands::Command;
use crate::defaults::{
    AUTOMATED_PULL_REQUEST_LABEL, SYNC_AUTOMATION_LABEL, SYNC_PULL_REQUEST_HELP,
};
use crate::forges::ForgeConfig;

pub(crate) struct SyncPullRequest<'a> {
    context: &'a CommandContext,
}

impl<'a> SyncPullRequest<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    pub(crate) fn synchronize(&self, branches: &SyncBranches) -> Result<Option<u64>, String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;

        let forge = config
            .connect()
            .map_err(|error| format!("Failed to initialize forge: {error}"))?;

        let source = forge
            .branch_tip(&repo, branches.source())
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Missing source branch '{}'.", branches.source()))?;

        let sync = forge
            .branch_tip(&repo, branches.sync())
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Missing synchronization branch '{}'.", branches.sync()))?;

        if source != sync {
            return Err(format!(
                "Synchronization branch '{}' does not match '{}'.",
                branches.sync(),
                branches.source()
            ));
        }

        let number = CreatePullRequest::new(self.context).ensure(
            &branches.title(),
            branches.target(),
            branches.sync(),
            true,
            None,
            &[SYNC_AUTOMATION_LABEL, AUTOMATED_PULL_REQUEST_LABEL],
        )?;

        SyncOutput::pull_request(number)?;

        Ok(number)
    }
}

impl Command for SyncPullRequest<'_> {
    fn run(&self) -> Result<(), String> {
        let branches = SyncBranches::from_args(self.context.args())?;

        self.synchronize(&branches)?;

        Ok(())
    }

    fn help(&self) -> &'static str {
        SYNC_PULL_REQUEST_HELP
    }
}
