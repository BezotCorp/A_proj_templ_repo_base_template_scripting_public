use regex::Regex;

use crate::commands::{DirectiveDecision, DirectiveResolution, ManagedBodyBlock};
use crate::defaults;

pub(crate) struct PrSyncDirectiveBody;

impl PrSyncDirectiveBody {
    pub(crate) fn update(
        pr_body: &str,
        resolved: &[DirectiveResolution],
        conflict_block: &str,
    ) -> String {
        let mut updated_body = pr_body.to_string();

        for issue in resolved
            .iter()
            .filter(|entry| entry.decision == DirectiveDecision::Close)
            .map(|entry| entry.issue.as_str())
        {
            updated_body = reject_reopen_issue(&updated_body, issue);
        }

        let clean_body = remove_conflict_block(&updated_body);

        if conflict_block.is_empty() {
            clean_body
        } else {
            format!("{clean_body}\n\n{conflict_block}\n")
        }
    }
}

fn reject_reopen_issue(body: &str, issue: &str) -> String {
    let regex = Regex::new(&format!(
        r"(?i)\b(reopen|reopens)\b(\s+)(rejected\s+)?([^\s]*{})\b",
        regex::escape(issue)
    ))
    .expect("reopen reject regex must compile");

    regex
        .replace_all(body, |captures: &regex::Captures<'_>| {
            let keyword = captures.get(1).map(|m| m.as_str()).unwrap_or("reopen");
            let whitespace = captures.get(2).map(|m| m.as_str()).unwrap_or(" ");
            let reference = captures.get(4).map(|m| m.as_str()).unwrap_or(issue);
            format!("{keyword}{whitespace}rejected {reference}")
        })
        .to_string()
}

fn remove_conflict_block(body: &str) -> String {
    ManagedBodyBlock::remove(body, defaults::START_MARKER, defaults::END_MARKER)
}
