use crate::commands::CommandArgs;
use crate::constants::{FLAG_GH_WORKTREE, PATH_PRS};
use crate::defaults::{DEFAULT_WORKTREE, PREFIX_ISSUE_AND_PR};
use crate::issue_record::IssueRecord;
use crate::pull_request_record::PullRequestRecord;
use crate::scan_cache::ScanCache;

pub(crate) struct AutomationContext {
    cache: ScanCache,
    item_number: u64,
}

impl AutomationContext {
    pub(crate) fn new(args: &CommandArgs) -> Result<Self, String> {
        let item_number = args.resolve_item_number()?;
        let worktree = args
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());
        let cache = ScanCache::new(&worktree)?;

        Ok(Self { cache, item_number })
    }

    pub(crate) fn item_number(&self) -> u64 {
        self.item_number
    }

    pub(crate) fn item(&self) -> Result<&PullRequestRecord, String> {
        self.cache
            .pull_request(self.item_number)
            .ok_or_else(|| format!("PR #{} was not found in {PATH_PRS}", self.item_number))
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.cache.issue(number)
    }

    pub(crate) fn issue_ref(&self, reference: &str) -> Option<&IssueRecord> {
        let number = reference
            .trim_start_matches(PREFIX_ISSUE_AND_PR)
            .parse::<u64>()
            .ok()?;
        self.issue(number)
    }
}
