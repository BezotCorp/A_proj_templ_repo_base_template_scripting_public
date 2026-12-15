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
        if item.body().trim().is_empty() {
            return Err(format!(
                "Error: unable to read PR #{}.",
                item.metadata().number(),
            ));
        }

        Self::from_body(item, item.body(), issue_lookup)
    }

    pub(crate) fn from_body<'a>(
        item: &'pr PullRequestRecord,
        original_body: &str,
        issue_lookup: impl Fn(u64) -> Option<&'a IssueRecord>,
    ) -> Result<Self, String> {
        let refs = Self::extract_closing_refs(original_body)?;
        let mut updated_body = original_body.to_string();
        let mut neutralized: BTreeMap<u64, String> = BTreeMap::new();

        for issue_number in refs {
            let Some(issue) = issue_lookup(issue_number) else {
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

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn has_rejections(&self) -> bool {
        !self.neutralized.is_empty()
    }

    pub(crate) fn append_comment(&self, plan: &mut ActionPlan) {
        let marker = self.comment_marker();
        let body = self.render_comment(&marker);

        plan.upsert_issue_comment(self.item.metadata().number(), &marker, &body);
    }

    pub(crate) fn references(body: &str, number: u64) -> Result<bool, String> {
        Ok(Self::extract_closing_refs(body)?.contains(&number))
    }

    pub(crate) fn append_actions(&self, plan: &mut ActionPlan) {
        plan.update_pull_request_body(self.item.metadata().number(), self.item.body(), &self.body);

        self.append_comment(plan);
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

    fn rejection_marker(issue_number: u64) -> String {
        format!("<!-- automation-rejected:{issue_number} -->")
    }

    pub(crate) fn restore_managed_rejections(body: &str) -> Result<String, String> {
        let pattern = Regex::new(
            r"(?i)(?P<prefix>^|[^\w-])(?P<kw>closes)(?P<ws>[ \t]+)rejected[ \t]+(?P<ref>#[1-9][0-9]*)[ \t]*<!-- automation-rejected:(?P<number>[1-9][0-9]*) -->",
        )
        .map_err(|error| format!("Managed rejection regex failed: {error}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();
                let number = captures
                    .name("number")
                    .map(|m| m.as_str())
                    .unwrap_or_default();

                if reference.strip_prefix('#') != Some(number) {
                    return captures[0].to_string();
                }

                let prefix = captures
                    .name("prefix")
                    .map(|m| m.as_str())
                    .unwrap_or_default();
                let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or(CLOSE_KEY);
                let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");

                format!("{prefix}{keyword}{whitespace}{reference}")
            })
            .to_string())
    }

    fn mark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
        let marker = Self::rejection_marker(issue_number);

        let pattern = Regex::new(&format!(
            r"(?i)(?P<prefix>^|[^\w-])(?P<kw>closes)\b(?P<ws>[ \t]+)(?P<ref>#{issue_number})\b"
        ))
        .map_err(|error| format!("Closure marker regex failed: {error}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let prefix = captures
                    .name("prefix")
                    .map(|m| m.as_str())
                    .unwrap_or_default();
                let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or(CLOSE_KEY);
                let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();

                format!("{prefix}{keyword}{whitespace}rejected {reference} {marker}")
            })
            .to_string())
    }

    fn unmark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
        let marker = Self::rejection_marker(issue_number);

        if !body.contains(&marker) {
            return Ok(body.to_string());
        }

        let pattern = Regex::new(&format!(
            r"(?i)(?P<prefix>^|[^\w-])(?P<kw>closes)(?P<ws>[ \t]+)rejected[ \t]+(?P<ref>#{issue_number})\b[ \t]*{}",
            regex::escape(&marker),
        ))
        .map_err(|error| format!("Closure restoration regex failed: {error}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let prefix = captures
                    .name("prefix")
                    .map(|m| m.as_str())
                    .unwrap_or_default();
                let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or(CLOSE_KEY);
                let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();

                format!("{prefix}{keyword}{whitespace}{reference}")
            })
            .to_string())
    }

    fn comment_marker(&self) -> String {
        let item_number = self.item.metadata().number();
        format!("<!-- closure-neutralizer:{item_number} -->")
    }
}
