use crate::commands::CommandArgs;
use crate::constants::PATH_PRS;
use crate::defaults::PREFIX_ISSUE_AND_PR;
use crate::records::IssueRecord;
use crate::records::PullRequestRecord;
use crate::scan::{ScanData, ScanLoader};

pub(crate) struct AutomationContext {
    cache: ScanData,
    item_number: u64,
}

impl AutomationContext {
    pub(crate) fn new(args: &CommandArgs) -> Result<Self, String> {
        let cache = ScanLoader::load(args)?;

        Self::collected(args, cache)
    }

    pub(crate) fn collected(args: &CommandArgs, cache: ScanData) -> Result<Self, String> {
        let item_number = args.resolve_item_number()?;

        if item_number == 0 {
            return Err("Pull request number must be positive.".to_string());
        }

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
