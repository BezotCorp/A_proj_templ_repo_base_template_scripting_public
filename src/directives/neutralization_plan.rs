use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

use crate::actions::ActionPlan;
use crate::constants::LABEL_REQUIRED_MISSING;
use crate::defaults::{
    CLOSE_KEY, MISSING_LABEL_REASON, NEUTRALIZATION_HEADING, NEUTRALIZATION_MESSAGE,
    NO_NEUTRALIZATION_MESSAGE, RESTORE_AUTO_CLOSE_HELP,
};
use crate::records::IssueRecord;
use crate::records::PullRequestRecord;
use crate::regex::{ISSUE_REF_REGEX, captured_numbers, compiled};

pub(crate) struct NeutralizationPlan<'pr> {
    item: &'pr PullRequestRecord,
    body: String,
    neutralized: BTreeMap<u64, String>,
}

impl<'pr> NeutralizationPlan<'pr> {
    pub(crate) fn new<'a>(
        item: &'pr PullRequestRecord,
        issue_lookup: impl Fn(u64) -> Option<&'a IssueRecord>,
    ) -> Result<Self, String> {
        let item_number = item.metadata().number();
        let original_body = item.body().to_owned();

        if original_body.trim().is_empty() {
            return Err(format!("Error: unable to read PR #{item_number}."));
        }

        let refs = Self::extract_closing_refs(&original_body)?;
        let mut updated_body = original_body;
        let mut neutralized: BTreeMap<u64, String> = BTreeMap::new();

        for issue_number in refs {
            let Some(issue) = issue_lookup(issue_number) else {
                updated_body = Self::unmark_closure_rejected(&updated_body, issue_number)?;
                continue;
            };

            if issue.metadata().has_label(LABEL_REQUIRED_MISSING) {
                updated_body = Self::mark_closure_rejected(&updated_body, issue_number)?;
                neutralized.insert(issue_number, MISSING_LABEL_REASON.to_string());
            } else {
                updated_body = Self::unmark_closure_rejected(&updated_body, issue_number)?;
            }
        }

        Ok(Self {
            item,
            body: updated_body,
            neutralized,
        })
    }

    pub(crate) fn append_actions(&self, plan: &mut ActionPlan) {
        let item_number = self.item.metadata().number();

        plan.update_pull_request_body(item_number, self.item.body(), &self.body);

        let marker = self.comment_marker();
        let body = self.render_comment(&marker);

        plan.upsert_issue_comment(item_number, &marker, &body);
    }

    fn render_comment(&self, marker: &str) -> String {
        if self.neutralized.is_empty() {
            return format!("{marker}\n{NEUTRALIZATION_HEADING}\n\n{NO_NEUTRALIZATION_MESSAGE}");
        }

        let mut body =
            format!("{marker}\n{NEUTRALIZATION_HEADING}\n\n{NEUTRALIZATION_MESSAGE}\n\n");

        for (issue_number, reason) in &self.neutralized {
            body.push_str(&format!("- Closes rejected #{issue_number}: {reason}\n"));
        }

        body.push_str(RESTORE_AUTO_CLOSE_HELP);

        body
    }

    fn extract_closing_refs(body: &str) -> Result<BTreeSet<u64>, String> {
        let regex = compiled(&ISSUE_REF_REGEX, "Issue reference")?;

        Ok(captured_numbers(regex, body, 3))
    }

    fn mark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
        let pattern = Self::closure_marker_regex(issue_number, true)?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let prefix = captures.name("prefix").map(|m| m.as_str()).unwrap_or("");
                let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or(CLOSE_KEY);
                let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let rejected = captures.name("rej").map(|m| m.as_str()).unwrap_or("");
                let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();

                if rejected.is_empty() {
                    format!("{prefix}{keyword}{whitespace}rejected {reference}")
                } else {
                    format!("{prefix}{keyword}{whitespace}{rejected}{reference}")
                }
            })
            .to_string())
    }

    fn unmark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
        let pattern = Self::closure_marker_regex(issue_number, false)?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let prefix = captures.name("prefix").map(|m| m.as_str()).unwrap_or("");
                let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or(CLOSE_KEY);
                let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();
                format!("{prefix}{keyword}{whitespace}{reference}")
            })
            .to_string())
    }

    fn closure_marker_regex(
        issue_number: u64,
        allow_existing_rejected: bool,
    ) -> Result<Regex, String> {
        let rejected = if allow_existing_rejected {
            r"(?P<rej>rejected\s+)?"
        } else {
            r"rejected\s+"
        };
        Regex::new(&format!(
            r"(?i)(?P<prefix>^|[^\w-])(?P<kw>closes)\b(?P<ws>\s+){rejected}(?P<ref>[^\s]*#{issue_number})\b"
        ))
        .map_err(|error| format!("Closure marker regex failed: {error}"))
    }

    fn comment_marker(&self) -> String {
        let item_number = self.item.metadata().number();
        format!("<!-- closure-neutralizer:{item_number} -->")
    }
}
