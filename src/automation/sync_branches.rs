use crate::commands::CommandArgs;
use crate::constants::{FLAG_SOURCE_BRANCH, FLAG_SYNC_BRANCH, FLAG_TARGET_BRANCH};
use crate::defaults::{
    AUTOMATION_BRANCH, DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, SYNC_MAIN_INTO_DEV,
};
use crate::storage::BranchName;

/// Validated source, target and technical synchronization branches.
pub(crate) struct SyncBranches {
    source: String,
    target: String,
    sync: String,
}

impl SyncBranches {
    pub(crate) fn from_args(args: &CommandArgs) -> Result<Self, String> {
        let source = Self::branch(args, FLAG_SOURCE_BRANCH, DEFAULT_BRANCH)?;
        let target = Self::branch(args, FLAG_TARGET_BRANCH, DEFAULT_DEVELOPMENT_BRANCH)?;
        let sync = Self::branch(args, FLAG_SYNC_BRANCH, SYNC_MAIN_INTO_DEV)?;

        Self::new(source, target, sync)
    }

    pub(crate) fn new(source: String, target: String, sync: String) -> Result<Self, String> {
        BranchName::validate(&source)?;
        BranchName::validate(&target)?;
        BranchName::validate(&sync)?;

        if source == target || source == sync || target == sync {
            return Err(
                "Source, target and synchronization branches must be distinct.".to_string(),
            );
        }

        if sync == DEFAULT_BRANCH || sync == DEFAULT_DEVELOPMENT_BRANCH || sync == AUTOMATION_BRANCH
        {
            return Err(format!(
                "Branch '{sync}' cannot be used as a technical synchronization branch."
            ));
        }

        if !sync.starts_with("sync/") {
            return Err(
                "Technical synchronization branches must use the 'sync/' namespace.".to_string(),
            );
        }

        if target == DEFAULT_BRANCH {
            return Err("Automatic branch synchronization cannot target main.".to_string());
        }

        if source == AUTOMATION_BRANCH || target == AUTOMATION_BRANCH {
            return Err(
                "The automation storage branch cannot participate in synchronization.".to_string(),
            );
        }

        Ok(Self {
            source,
            target,
            sync,
        })
    }

    pub(crate) fn source(&self) -> &str {
        &self.source
    }

    pub(crate) fn target(&self) -> &str {
        &self.target
    }

    pub(crate) fn sync(&self) -> &str {
        &self.sync
    }

    pub(crate) fn title(&self) -> String {
        format!("Sync {} into {}", self.source, self.target)
    }

    fn branch(args: &CommandArgs, flag: &str, default: &str) -> Result<String, String> {
        if !args.has_flag(flag) {
            return Ok(default.to_string());
        }

        args.extract_flag_value(flag)
            .ok()
            .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
            .ok_or_else(|| format!("Missing branch value for {flag}."))
    }
}
