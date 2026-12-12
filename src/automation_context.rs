use crate::commands::CommandArgs;
use crate::defaults;
use crate::github_scanner::{IssueRecord, PullRequestRecord};
use crate::scan_cache::ScanCache;

pub(crate) struct AutomationContext {
    cache: ScanCache,
    item_number: u64,
}

impl AutomationContext {
    pub(crate) fn load(args: &CommandArgs) -> Result<Self, String> {
        let item_number = resolve_item_number(args)?;
        let worktree = args
            .extract_flag_value(defaults::FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| ".".to_string());
        let cache = ScanCache::load(&worktree)?;

        Ok(Self { cache, item_number })
    }

    pub(crate) fn item_number(&self) -> u64 {
        self.item_number
    }

    pub(crate) fn item(&self) -> Result<&PullRequestRecord, String> {
        self.cache
            .pull_request(self.item_number)
            .ok_or_else(|| format!("PR #{} was not found in scan/prs.ron", self.item_number))
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.cache.issue(number)
    }

    pub(crate) fn issue_ref(&self, reference: &str) -> Option<&IssueRecord> {
        let number = reference.trim_start_matches('#').parse::<u64>().ok()?;
        self.issue(number)
    }

    pub(crate) fn commit_messages(&self) -> Result<String, String> {
        Ok(self
            .item()?
            .commits
            .iter()
            .map(|commit| commit.message.as_str())
            .collect::<Vec<_>>()
            .join("\n"))
    }

    pub(crate) fn payload(&self) -> Result<String, String> {
        let item = self.item()?;
        Ok(format!(
            "{}\n{}\n{}",
            item.metadata.title,
            item.body,
            self.commit_messages()?
        ))
    }

    pub(crate) fn body_and_commit_payload(&self) -> Result<String, String> {
        let item = self.item()?;
        Ok(format!("{}\n{}", item.body, self.commit_messages()?))
    }
}

pub(crate) fn resolve_item_number(args: &CommandArgs) -> Result<u64, String> {
    args.extract_flag_value(defaults::FLAG_GH_PR)
        .or_else(|_| args.extract_flag_value(defaults::FLAG_PR_NUMBER))
        .map_err(|_| "Missing PR number. Use --pr <number>.".to_string())?
        .parse::<u64>()
        .map_err(|error| format!("Invalid PR number: {error}"))
}
