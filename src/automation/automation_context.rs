use crate::cli::CommandArgs;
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
        let item_number = args.resolve_item_number()?;
        let cache = ScanLoader::load(args)?;

        Ok(Self::from_parts(cache, item_number))
    }

    pub(crate) fn from_parts(cache: ScanData, item_number: u64) -> Self {
        Self { cache, item_number }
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
