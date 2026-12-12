use crate::cli::CommandArgs;
use crate::constants::SCAN_PATHS;
use crate::defaults::AUTOMATION_BRANCH;
use crate::forges::ForgeConfig;
use crate::scan::ScanData;
use crate::storage::GitStore;

pub(crate) struct ScanLoader;

impl ScanLoader {
    /// Read the collected data of the repository selected by `--repo`/`GH_REPO`,
    /// from one single revision of `automation-branch`. Never reads the local checkout.
    pub(crate) fn load(args: &CommandArgs) -> Result<ScanData, String> {
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;
        let store = GitStore::open(config.git_remote(&repo)?)?;
        let snapshot = store.snapshot(AUTOMATION_BRANCH, &SCAN_PATHS)?;

        ScanData::from_snapshot(&snapshot)?.ok_or_else(|| {
            format!(
                "No scan data found on {AUTOMATION_BRANCH} of {repo}. Run `automation scan` first."
            )
        })
    }
}
