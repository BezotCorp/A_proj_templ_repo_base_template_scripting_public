use crate::automation::{CommandContext, SyncBranches};
use crate::commands::Command;
use crate::defaults::SYNC_BRANCH_HELP;
use crate::forges::ForgeConfig;
use crate::git::GitStore;
use crate::storage::BranchSyncOutcome;

pub(crate) struct SyncBranch<'a> {
    context: &'a CommandContext,
}

impl<'a> SyncBranch<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    pub(crate) fn synchronize(&self, branches: &SyncBranches) -> Result<BranchSyncOutcome, String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;

        let config = ForgeConfig::from_args(args)?;

        let forge = config
            .connect()
            .map_err(|error| format!("Failed to initialize forge: {error}"))?;

        let remote = forge
            .git_remote(&repo)
            .map_err(|error| format!("Failed to configure Git access: {error}"))?;

        let store = GitStore::open(remote)?;

        let outcome =
            store.synchronize_branch(branches.source(), branches.target(), branches.sync())?;

        match outcome {
            BranchSyncOutcome::AlreadyIntegrated => {
                println!(
                    "'{}' already contains '{}'.",
                    branches.target(),
                    branches.source()
                );
            }
            BranchSyncOutcome::Unchanged => {
                println!(
                    "Synchronization branch '{}' is already up-to-date.",
                    branches.sync()
                );
            }
            BranchSyncOutcome::Created => {
                println!("Created synchronization branch '{}'.", branches.sync());
            }
            BranchSyncOutcome::Advanced => {
                println!("Advanced synchronization branch '{}'.", branches.sync());
            }
        }

        Ok(outcome)
    }
}

impl Command for SyncBranch<'_> {
    fn run(&self) -> Result<(), String> {
        let branches = SyncBranches::from_args(self.context.args())?;

        self.synchronize(&branches)?;

        Ok(())
    }

    fn help(&self) -> &'static str {
        SYNC_BRANCH_HELP
    }
}
