use std::collections::{HashMap, HashSet};

use regex::Regex;

use crate::commands::pr_sync_context::PrSyncContext;
use crate::commands::pr_sync_plan::PrSyncPlan;
use crate::commands::validation_gate_status::ValidationGateState;
use crate::commands::{
    BreakingChangeAnalysis, GitCli, GitHubCli, ManagedBodyBlock, PrSyncBodySections,
    PrSyncDirectiveReport, ReferenceKind, ReferenceNumber,
};
use crate::defaults;

pub(crate) struct PrSyncEngine;

impl PrSyncEngine {
    pub(crate) fn build_auto_closes_enrichment_plan(
        context: &PrSyncContext,
        _github: &GitHubCli,
    ) -> Result<PrSyncPlan, String> {
        let pr_author = context.author_login.as_str();
        if pr_author.is_empty() {
            return Ok(PrSyncPlan::new());
        }

        let already_closing = context
            .closing_refs()
            .iter()
            .map(ReferenceNumber::as_string)
            .collect::<HashSet<_>>();

        let mut closes_to_add = Vec::new();

        for issue in context.part_of_refs() {
            let issue_number = issue.as_string();
            if already_closing.contains(&issue_number) {
                continue;
            }

            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };
            let assignees = snapshot.assignees();
            if assignees.len() == 1 && assignees[0] == pr_author {
                closes_to_add.push(*issue);
            }
        }

        if closes_to_add.is_empty() {
            return Ok(PrSyncPlan::new());
        }

        let new_body = Self::build_auto_closes_body(&context.body, &closes_to_add);
        if new_body == context.body {
            return Ok(PrSyncPlan::new());
        }

        Ok(PrSyncPlan::new().with_body(new_body))
    }

    pub(crate) fn build_directive_conflict_guard_plan(
        context: &PrSyncContext,
    ) -> Result<PrSyncPlan, String> {
        let report = Self::build_directive_report(context)?;
        let updated_body = report.update_body(&context.body);
        let marker = format!(
            "{} directive-conflict-guard:{} {}",
            defaults::BEGIN_MARKER_COMMENT,
            context.pr_number,
            defaults::END_MARKER_COMMENT
        );

        let mut plan = PrSyncPlan::new().with_body(updated_body);

        if !report.unresolved.is_empty() {
            plan = plan
                .with_comment_upsert(
                    marker.clone(),
                    format!(
                        "{marker}
{}{}
### Directive Conflict Guard

❌ Unresolved Closes/Reopen conflicts detected. Add explicit directive decisions in PR body.",
                        defaults::DIRECTIVE_CONFLICT_GUARD_EVALUATED,
                        context.pr_number
                    ),
                )
                .with_guard_error(format!(
                    "Unresolved directive conflicts detected for PR #{}.",
                    context.pr_number
                ));
        } else if !report.resolved.is_empty() {
            plan = plan.with_comment_upsert(
                marker.clone(),
                format!(
                    "{marker}
{}{}
### Directive Conflict Guard

✅ Directive conflicts resolved via explicit decisions.",
                    defaults::DIRECTIVE_CONFLICT_GUARD_EVALUATED,
                    context.pr_number
                ),
            );
        }

        Ok(plan)
    }

    pub(crate) fn build_closure_neutralizer_plan(
        context: &PrSyncContext,
    ) -> Result<PrSyncPlan, String> {
        let marker = format!("<!-- closure-neutralizer:{} -->", context.pr_number);
        let original_body = context.body.clone();

        if original_body.trim().is_empty() {
            return Err(format!("Error: unable to read PR #{}.", context.pr_number));
        }

        let refs = Self::extract_closing_refs(&original_body)?;
        let mut updated_body = original_body.clone();
        let mut neutralized: HashMap<String, (&'static str, String)> = HashMap::new();

        for issue in refs {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                updated_body = Self::unmark_closure_rejected(&updated_body, &issue.show_number())?;
                continue;
            };

            if snapshot.has_label("issue-required-missing") {
                updated_body = Self::mark_closure_rejected(&updated_body, &issue.show_number())?;
                neutralized.insert(
                    issue.show_number(),
                    (
                        "Closes",
                        "label issue-required-missing is set on issue".to_string(),
                    ),
                );
            } else {
                updated_body = Self::unmark_closure_rejected(&updated_body, &issue.show_number())?;
            }
        }

        let comment_body = if neutralized.is_empty() {
            format!(
                "{marker}
### Closure Neutralization Status

✅ No non-compliant closure refs detected. No neutralization applied."
            )
        } else {
            let mut body = format!(
                "{marker}
### Closure Neutralization Status

⚠️ Non-compliant issue references were neutralized to prevent incorrect auto-close.

"
            );

            let mut issues = neutralized.keys().cloned().collect::<Vec<_>>();
            issues.sort_by_key(|issue| {
                issue
                    .trim_start_matches(defaults::PREFIX_ISSUE_AND_PR)
                    .parse::<u64>()
                    .unwrap_or(0)
            });

            for issue in issues {
                if let Some((action, reason)) = neutralized.get(&issue) {
                    body.push_str(&format!(
                        "- {action} rejected {issue}: {reason}
"
                    ));
                }
            }

            body.push_str(
                "
How to restore standard auto-close:
- Fix issue required fields/title contract (if applicable).
- Remove or adjust `Reopen #...` for issues that should close now.
- Remove `rejected` from closure lines in PR body.",
            );
            body
        };

        Ok(PrSyncPlan::new()
            .with_body(updated_body)
            .with_comment_upsert(marker, comment_body))
    }

    pub(crate) fn collect_part_of_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.part_of_refs().to_vec()
    }

    pub(crate) fn collect_closes_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.closing_refs().to_vec()
    }

    pub(crate) fn collect_reopen_issue_numbers(context: &PrSyncContext) -> Vec<ReferenceNumber> {
        context.reopening_refs().to_vec()
    }

    pub(crate) fn build_pull_request_automation_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        Self::build_contract_plan(context, git).map(|plan| plan.with_label_to_add("pull-request"))
    }

    pub(crate) fn build_sync_pull_request_label_plan() -> PrSyncPlan {
        PrSyncPlan::new().with_labels_to_add(["automation", "pull-request"])
    }

    pub(crate) fn build_done_in_dev_plan(
        context: &PrSyncContext,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        let mut plan = PrSyncPlan::new();

        for issue in Self::collect_closes_issue_numbers(context) {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };

            if !snapshot.is_open() || snapshot.has_label(label) {
                continue;
            }

            plan = plan.with_issue_label_to_add(issue_number, label);
        }

        Ok(plan)
    }

    pub(crate) fn build_reopen_issues_on_dev_plan(
        context: &PrSyncContext,
        label_exists: bool,
        label: &str,
    ) -> Result<PrSyncPlan, String> {
        let mut plan = PrSyncPlan::new();

        for issue in Self::collect_reopen_issue_numbers(context) {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };

            if snapshot.is_closed() {
                plan = plan.with_issue_to_reopen(issue_number.clone());
            }

            if label_exists && snapshot.has_label(label) {
                plan = plan.with_issue_label_to_remove(issue_number, label);
            }
        }

        Ok(plan)
    }

    pub(crate) fn build_contract_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        let breaking_change = BreakingChangeAnalysis::analyze(
            git,
            &context.worktree,
            &context.target_branch,
            &context.origin_branch,
        )?;
        let issue_outcomes = PrSyncBodySections::build_issue_outcomes_section(context)?;
        let key_changes = PrSyncBodySections::build_key_changes_section(&context.commits);
        let change_footprint = PrSyncBodySections::build_change_footprint_section(context, git)?;
        let validation_gate = ValidationGateState::new(breaking_change).render_section();

        let body = format!(
            "### Description\n\nThis pull request merges the `{}` branch into `{}` and summarizes merged pull requests and resolved issues.\n\n{}\n\n### Issue Outcomes\n\n{}\n\n### Key Changes\n\n{}\n\n#### Change Footprint\n\n{}",
            context.origin_branch,
            context.target_branch,
            validation_gate,
            issue_outcomes,
            key_changes,
            change_footprint
        );

        Ok(PrSyncPlan::new().with_body(body))
    }

    pub(crate) fn build_validation_gate_refresh_plan(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<PrSyncPlan, String> {
        let breaking_change = BreakingChangeAnalysis::analyze(
            git,
            &context.worktree,
            &context.target_branch,
            &context.origin_branch,
        )?;
        let body = ValidationGateState::new(breaking_change).replace_in_body(&context.body);

        Ok(PrSyncPlan::new().with_body(body))
    }

    fn build_directive_report(context: &PrSyncContext) -> Result<PrSyncDirectiveReport, String> {
        PrSyncDirectiveReport::build(context)
    }

    fn extract_closing_refs(body: &str) -> Result<Vec<ReferenceNumber>, String> {
        let regex = crate::regex::ISSUE_REF_REGEX
            .as_ref()
            .map_err(|e| format!("regex compile error: {e}"))?;

        let mut seen = HashMap::new();

        for capture in regex.captures_iter(body) {
            let Some(number) = capture.get(3).map(|m| m.as_str()) else {
                continue;
            };
            seen.entry(number.to_string()).or_insert_with(|| {
                ReferenceNumber::parse(number).map(|r| r.with_kind(ReferenceKind::Issue))
            });
        }

        Ok(seen.into_values().flatten().collect())
    }

    fn mark_closure_rejected(body: &str, issue: &str) -> Result<String, String> {
        let pattern = Regex::new(&format!(
            r"(?i)\b(?P<kw>(?:closes|fixes))\b(?P<ws>\s+)(?P<rej>rejected\s+)?(?P<ref>[^\s]*{})\b",
            regex::escape(issue)
        ))
        .map_err(|e| format!("regex compile error: {e}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let kw = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
                let ws = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let rej = captures.name("rej").map(|m| m.as_str()).unwrap_or("");
                let ref_value = captures.name("ref").map(|m| m.as_str()).unwrap_or(issue);
                if rej.is_empty() {
                    format!("{kw}{ws}rejected {ref_value}")
                } else {
                    format!("{kw}{ws}{rej}{ref_value}")
                }
            })
            .to_string())
    }

    fn unmark_closure_rejected(body: &str, issue: &str) -> Result<String, String> {
        let pattern = Regex::new(&format!(
            r"(?i)\b(?P<kw>(?:closes|fixes))\b(?P<ws>\s+)rejected\s+(?P<ref>[^\s]*{})\b",
            regex::escape(issue)
        ))
        .map_err(|e| format!("regex compile error: {e}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let kw = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
                let ws = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let ref_value = captures.name("ref").map(|m| m.as_str()).unwrap_or(issue);
                format!("{kw}{ws}{ref_value}")
            })
            .to_string())
    }

    fn build_auto_closes_body(pr_body: &str, closes_to_add: &[ReferenceNumber]) -> String {
        let start = defaults::AUTO_CLOSES_START;
        let end = defaults::AUTO_CLOSES_END;
        let managed_block = format!(
            "{start}\n### Auto-managed Issue Closures\n{items}{end}",
            items = closes_to_add
                .iter()
                .map(|issue| format!("Closes {}\n", issue.show_number()))
                .collect::<String>(),
        );

        ManagedBodyBlock::replace(pr_body, start, end, &managed_block)
    }
}
