use regex::Captures;
use std::collections::{BTreeMap, BTreeSet};

use crate::actions::ActionPlan;
use crate::constants::LABEL_REQUIRED_MISSING;
use crate::defaults::{
    MISSING_LABEL_REASON, NEUTRALIZATION_HEADING, NEUTRALIZATION_MESSAGE,
    NO_NEUTRALIZATION_MESSAGE, RESTORE_AUTO_CLOSE_HELP,
};
use crate::defaults::{UNAVAILABLE_CLOSURE_MESSAGE, UNAVAILABLE_ISSUE_REASON};
use crate::records::IssueRecord;
use crate::records::PullRequestRecord;
use crate::regex::{MANAGED_CLOSURE_REGEX, compiled};

pub(crate) struct NeutralizationPlan<'pr> {
    item: &'pr PullRequestRecord,
    body: String,
    neutralized: BTreeMap<u64, String>,
    unavailable: BTreeSet<u64>,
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
        let pattern = compiled(&MANAGED_CLOSURE_REGEX, "Managed closure")?;
        let mut neutralized = BTreeMap::new();
        let mut unavailable = BTreeSet::new();
        let mut eligibility = BTreeMap::new();

        let previous_rejections = pattern
            .captures_iter(item.body())
            .filter(Self::managed)
            .filter_map(|captures| Self::number(&captures))
            .collect::<BTreeSet<_>>();

        let updated_body = pattern
            .replace_all(original_body, |captures: &Captures<'_>| {
                let Some(number) = Self::number(captures) else {
                    return captures[0].to_string();
                };

                if !Self::actionable(captures) {
                    return captures[0].to_string();
                }

                let missing = eligibility.entry(number).or_insert_with(|| {
                    issue_lookup(number)
                        .map(|issue| issue.metadata().has_label(LABEL_REQUIRED_MISSING))
                });

                match *missing {
                    Some(true) => {
                        neutralized.insert(number, MISSING_LABEL_REASON.to_string());

                        if Self::managed(captures) {
                            captures[0].to_string()
                        } else {
                            Self::render_closure(captures, true)
                        }
                    }
                    Some(false) if Self::managed(captures) => Self::render_closure(captures, false),
                    None => {
                        unavailable.insert(number);

                        if Self::managed(captures) || previous_rejections.contains(&number) {
                            neutralized.insert(number, UNAVAILABLE_ISSUE_REASON.to_string());

                            if Self::managed(captures) {
                                captures[0].to_string()
                            } else {
                                Self::render_closure(captures, true)
                            }
                        } else {
                            captures[0].to_string()
                        }
                    }
                    _ => captures[0].to_string(),
                }
            })
            .into_owned();

        Ok(Self {
            item,
            body: updated_body,
            neutralized,
            unavailable,
        })
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn has_rejections(&self) -> bool {
        !self.neutralized.is_empty()
    }

    pub(crate) fn has_unavailable_issues(&self) -> bool {
        !self.unavailable.is_empty()
    }

    pub(crate) fn append_comment(&self, plan: &mut ActionPlan) {
        let marker = self.comment_marker();
        let body = self.render_comment(&marker);

        plan.upsert_issue_comment(self.item.metadata().number(), &marker, &body);
    }

    pub(crate) fn references(body: &str, number: u64) -> Result<bool, String> {
        let pattern = compiled(&MANAGED_CLOSURE_REGEX, "Managed closure")?;

        Ok(pattern
            .captures_iter(body)
            .any(|captures| Self::actionable(&captures) && Self::number(&captures) == Some(number)))
    }

    pub(crate) fn schedule_reconciliation(&self, plan: &mut ActionPlan) -> Result<(), String> {
        self.schedule_with_recovery(plan, false)
    }

    pub(crate) fn schedule_with_recovery(
        &self,
        plan: &mut ActionPlan,
        recover: bool,
    ) -> Result<(), String> {
        let previous = self.item.body();
        let pattern = compiled(&MANAGED_CLOSURE_REGEX, "Managed closure")?;

        let previously_rejected = pattern
            .captures_iter(previous)
            .any(|captures| Self::managed(&captures));

        let number = self.item.metadata().number();

        if self.has_rejections() || self.has_unavailable_issues() {
            self.append_comment(plan);
        } else if previously_rejected || recover {
            let marker = self.comment_marker();
            let body = self.render_comment(&marker);

            plan.update_existing_issue_comment(number, &marker, &body);
        }

        plan.update_pull_request_body(number, previous, &self.body);

        Ok(())
    }

    pub(crate) fn append_actions(&self, plan: &mut ActionPlan) {
        plan.update_pull_request_body(self.item.metadata().number(), self.item.body(), &self.body);

        self.append_comment(plan);
    }

    fn render_comment(&self, marker: &str) -> String {
        if self.neutralized.is_empty() && self.unavailable.is_empty() {
            return format!("{marker}\n{NEUTRALIZATION_HEADING}\n\n{NO_NEUTRALIZATION_MESSAGE}");
        }

        let mut body = format!("{marker}\n{NEUTRALIZATION_HEADING}\n\n");

        if !self.neutralized.is_empty() {
            body.push_str(NEUTRALIZATION_MESSAGE);
            body.push_str("\n\n");

            for (issue_number, reason) in &self.neutralized {
                body.push_str(&format!("- Closes rejected #{issue_number}: {reason}\n"));
            }
        }

        if !self.unavailable.is_empty() {
            body.push('\n');
            body.push_str(UNAVAILABLE_CLOSURE_MESSAGE);
            body.push_str("\n\n");

            for number in &self.unavailable {
                body.push_str(&format!("- #{number}: {UNAVAILABLE_ISSUE_REASON}\n"));
            }

            body.push_str(
                "\nCheck whether the issue exists in this repository and is accessible to automation.\n",
            );
        }

        if self.neutralized.is_empty() {
            return body;
        }

        body.push_str(RESTORE_AUTO_CLOSE_HELP);

        body
    }

    fn number(captures: &Captures<'_>) -> Option<u64> {
        captures.name("number")?.as_str().parse().ok()
    }

    fn managed(captures: &Captures<'_>) -> bool {
        if captures.name("rejected").is_none() {
            return false;
        }

        let Some(owner) = captures.name("owner") else {
            return false;
        };

        owner.as_str() == &captures["number"]
    }

    fn actionable(captures: &Captures<'_>) -> bool {
        Self::managed(captures)
            || (captures.name("rejected").is_none() && captures.name("marker").is_none())
    }

    fn render_closure(captures: &Captures<'_>, rejected: bool) -> String {
        let prefix = &captures["prefix"];
        let keyword = &captures["keyword"];
        let space = &captures["space"];
        let number = &captures["number"];

        if rejected {
            format!(
                "{prefix}{keyword}{space}rejected #{number} <!-- automation-rejected:{number} -->"
            )
        } else {
            format!("{prefix}{keyword}{space}#{number}")
        }
    }

    pub(crate) fn restore_managed_rejections(body: &str) -> Result<String, String> {
        if !body.contains("automation-rejected:") {
            return Ok(body.to_string());
        }

        let pattern = compiled(&MANAGED_CLOSURE_REGEX, "Managed closure")?;

        Ok(pattern
            .replace_all(body, |captures: &Captures<'_>| {
                if Self::managed(captures) && Self::number(captures).is_some() {
                    Self::render_closure(captures, false)
                } else {
                    captures[0].to_string()
                }
            })
            .into_owned())
    }

    fn comment_marker(&self) -> String {
        let item_number = self.item.metadata().number();
        format!("<!-- closure-neutralizer:{item_number} -->")
    }
}
