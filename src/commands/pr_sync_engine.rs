use std::collections::{HashMap, HashSet};

use regex::Regex;

use crate::commands::pr_sync_context::PrSyncContext;
use crate::commands::pr_sync_plan::PrSyncPlan;
use crate::commands::validation_gate_status::ValidationGateState;
use crate::commands::{
    BreakingChangeAnalysis, DirectiveDecision, GitCli, GitHubCli, ManagedBodyBlock,
    PullRequestCommit, ReferenceKind, ReferenceNumber,
};
use crate::defaults;
use crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX;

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
        let updated_body = Self::update_directive_conflict_body(&context.body, &report);
        let marker = format!("<!-- directive-conflict-guard:{} -->", context.pr_number);

        let mut plan = PrSyncPlan::new().with_body(updated_body);

        if !report.unresolved.is_empty() {
            plan = plan
                .with_comment_upsert(
                    marker.clone(),
                    format!(
                        "{marker}
### Directive Conflict Guard

❌ Unresolved Closes/Reopen conflicts detected. Add explicit directive decisions in PR body."
                    ),
                )
                .with_guard_error(format!(
                    "Unresolved directive conflicts detected for PR #{}.",
                    context.pr_number
                ));
        } else if !report.resolved.is_empty() {
            plan = plan.with_comment_upsert(
                marker,
                format!(
                    "<!-- directive-conflict-guard:{} -->
### Directive Conflict Guard

✅ Directive conflicts resolved via explicit decisions.",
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

            if !snapshot.is_open()
                || snapshot
                    .details
                    .labels
                    .iter()
                    .any(|existing| existing == label)
            {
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

            if label_exists
                && snapshot
                    .details
                    .labels
                    .iter()
                    .any(|existing| existing == label)
            {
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
        let issue_outcomes = Self::build_issue_outcomes_section(context)?;
        let key_changes = Self::build_key_changes_section(&context.commits);
        let change_footprint = Self::build_change_footprint_section(context, git)?;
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

    fn build_issue_outcomes_section(context: &PrSyncContext) -> Result<String, String> {
        let explicit = context.directives().explicit.clone();
        let conflicts = context.conflicting_issue_numbers().to_vec();

        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in conflicts {
            if let Some(decision) = explicit.get(&issue) {
                resolved.push((issue, *decision));
            } else if let Some(decision) = Self::resolve_issue_state_decision(context, &issue) {
                resolved.push((issue, decision));
            } else {
                unresolved.push((
                    issue,
                    "Closes + Reopen detected without explicit decision.".to_string(),
                ));
            }
        }

        let close_only = context.close_only_issue_numbers().to_vec();
        let reopen_only = context.reopen_only_issue_numbers().to_vec();

        let mut lines = vec![
            "#### Category 1: Issues Without Conflicts".to_string(),
            String::new(),
            "##### Closes/Fixes".to_string(),
            String::new(),
        ];

        if close_only.is_empty() {
            lines.push(
                "- No resolved issues detected via GitHub references or PR body keywords."
                    .to_string(),
            );
        } else {
            for issue in close_only {
                lines.push(format!("- Closes {issue}"));
            }
        }

        lines.push(String::new());
        lines.push("##### Reopened".to_string());
        lines.push(String::new());

        if reopen_only.is_empty() {
            lines.push("- No reopened issues detected.".to_string());
        } else {
            for issue in reopen_only {
                lines.push(format!("- Reopen {issue}"));
            }
        }

        lines.push(String::new());
        lines.push("#### Category 2: Issues With Conflicts".to_string());
        lines.push(String::new());
        lines.push("##### Auto-resolved".to_string());
        lines.push(String::new());

        if resolved.is_empty() {
            lines.push("- No auto-resolved directive conflicts.".to_string());
        } else {
            for (issue, decision) in resolved {
                let action = decision.action_label();
                lines.push(format!(
                    "- {action} {issue} - Resolved via directive decision => {}.",
                    decision.as_str()
                ));
            }
        }

        lines.push(String::new());
        lines.push("##### Not resolved".to_string());
        lines.push(String::new());

        if unresolved.is_empty() {
            lines.push("- No unresolved directive conflicts.".to_string());
        } else {
            for (issue, reason) in unresolved {
                lines.push(format!("- {issue}: {reason}"));
            }
        }

        Ok(lines.join(
            "
",
        ))
    }

    fn build_key_changes_section(commits: &[PullRequestCommit]) -> String {
        let mut groups: HashMap<&str, Vec<String>> = HashMap::from([
            ("Synchronization", Vec::new()),
            ("Features", Vec::new()),
            ("Bug Fixes", Vec::new()),
            ("Refactoring", Vec::new()),
            ("Other", Vec::new()),
        ]);
        let mut seen_shas = HashSet::new();

        for commit in commits {
            if !seen_shas.insert(commit.sha.as_str()) {
                continue;
            }

            let line = commit_subject(&commit.message);
            if line.is_empty() || line.starts_with("Merge pull request #") {
                continue;
            }
            if issue_directive_only_line(line) {
                continue;
            }

            let lower = line.to_ascii_lowercase();
            let bucket = if lower.starts_with("sync")
                || lower.contains("merge main into dev")
                || lower.contains("merge dev into main")
            {
                "Synchronization"
            } else if lower.starts_with("feat") || lower.starts_with("feature") {
                "Features"
            } else if lower.starts_with("fix")
                || lower.starts_with("bugfix")
                || lower.starts_with("hotfix")
            {
                "Bug Fixes"
            } else if lower.starts_with("refactor")
                || lower.starts_with("chore")
                || lower.starts_with("cleanup")
            {
                "Refactoring"
            } else {
                "Other"
            };

            groups.entry(bucket).or_default().push(line.to_string());
        }

        let mut parts = Vec::new();
        for name in [
            "Synchronization",
            "Features",
            "Bug Fixes",
            "Refactoring",
            "Other",
        ] {
            let items = groups.get(name).cloned().unwrap_or_default();
            if items.is_empty() {
                continue;
            }
            parts.push(format!("#### {name}"));
            parts.push(String::new());
            for item in items {
                parts.push(format!("- {item}"));
            }
            parts.push(String::new());
        }

        if parts.is_empty() {
            "- No significant items detected.".to_string()
        } else {
            parts.join("\n").trim_end().to_string()
        }
    }

    fn build_change_footprint_section(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<String, String> {
        let range = format!(
            "origin/{}..origin/{}",
            context.target_branch, context.origin_branch
        );
        let files = git.diff_name_only(&context.worktree, &range)?;

        if files.is_empty() {
            return Ok("- No changed files detected for this branch range.".to_string());
        }

        let mut groups: HashMap<&str, Vec<String>> = HashMap::from([
            ("Documentation", Vec::new()),
            ("Shell", Vec::new()),
            ("Crates", Vec::new()),
            ("Workspace", Vec::new()),
            ("Other", Vec::new()),
        ]);

        for file in files {
            let bucket = if file.ends_with(".md")
                || file.starts_with("documentation/")
                || file.starts_with(".github/documentation/")
            {
                "Documentation"
            } else if file.ends_with(".sh") || file.starts_with("scripts/") {
                "Shell"
            } else if file == defaults::RUST_CARGO_TOML
                || file == defaults::RUST_CARGO_LOCK
                || file.starts_with(".cargo/")
                || file.ends_with("/Cargo.toml")
                || file.ends_with("/Cargo.lock")
                || file.starts_with("rust-toolchain")
            {
                "Workspace"
            } else if file.ends_with(".rs") || file.contains("/src/") {
                "Crates"
            } else {
                "Other"
            };
            groups.entry(bucket).or_default().push(file);
        }

        let mut lines = Vec::new();
        for label in ["Documentation", "Shell", "Crates", "Workspace", "Other"] {
            let items = groups.get(label).cloned().unwrap_or_default();
            if items.is_empty() {
                continue;
            }
            lines.push(format!("- {label} ({})", items.len()));
            for item in items.into_iter().take(12) {
                lines.push(format!("  - {item}"));
            }
        }

        Ok(lines.join("\n"))
    }

    fn build_directive_report(context: &PrSyncContext) -> Result<DirectiveReport, String> {
        let explicit_decision = context.directives().explicit.clone();
        let allow_inferred = context.source_branch_count() <= 1;
        let conflicting = context.conflicting_issue_numbers().to_vec();

        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in conflicting {
            if let Some(decision) = explicit_decision.get(&issue) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision: *decision,
                    origin: DataSource::ExplicitDirective,
                });
            } else if let Some(decision) = Self::resolve_issue_state_decision(context, &issue) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision,
                    origin: DataSource::IssueState,
                });
            } else if allow_inferred {
                if let Some(decision) = context.inferred_decisions().get(&issue) {
                    resolved.push(DirectiveResolution {
                        issue,
                        decision: *decision,
                        origin: DataSource::InferredFromLatestDirective,
                    });
                }
            } else {
                unresolved.push(DirectiveConflict {
                    issue,
                    reason: "Closes + Reopen detected across multiple source branches; explicit decision required.".to_string(),
                });
            }
        }

        if allow_inferred {
            for issue in context.conflicting_issue_numbers() {
                let already_recorded = resolved.iter().any(|entry| &entry.issue == issue)
                    || unresolved.iter().any(|entry| &entry.issue == issue);
                if !already_recorded {
                    unresolved.push(DirectiveConflict {
                        issue: issue.clone(),
                        reason: "Closes + Reopen detected without explicit decision.".to_string(),
                    });
                }
            }
        }

        Ok(DirectiveReport {
            resolved,
            unresolved,
        })
    }

    fn resolve_issue_state_decision(
        context: &PrSyncContext,
        issue: &str,
    ) -> Option<DirectiveDecision> {
        let snapshot = context.issue_snapshot(issue)?;

        if snapshot.is_closed() {
            return Some(DirectiveDecision::Reopen);
        }

        if snapshot.has_done_in_dev_label {
            return Some(DirectiveDecision::Reopen);
        }

        if snapshot.is_open() {
            return Some(DirectiveDecision::Close);
        }

        None
    }

    fn update_directive_conflict_body(pr_body: &str, report: &DirectiveReport) -> String {
        let mut updated_body = pr_body.to_string();

        for issue in report
            .resolved
            .iter()
            .filter(|entry| entry.decision == DirectiveDecision::Close)
            .map(|entry| entry.issue.as_str())
        {
            updated_body = reject_reopen_issue(&updated_body, issue);
        }

        let clean_body = remove_conflict_block(&updated_body);
        let conflict_block = build_conflict_block(report);

        if conflict_block.is_empty() {
            clean_body
        } else {
            format!(
                "{clean_body}

{conflict_block}
"
            )
        }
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

#[derive(Clone, Copy)]
enum DataSource {
    ExplicitDirective,
    IssueState,
    InferredFromLatestDirective,
}

impl DataSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitDirective => "explicit directive",
            Self::IssueState => "issue state",
            Self::InferredFromLatestDirective => "inferred from latest directive",
        }
    }
}

#[derive(Clone)]
struct DirectiveResolution {
    issue: String,
    decision: DirectiveDecision,
    origin: DataSource,
}

#[derive(Clone)]
struct DirectiveConflict {
    issue: String,
    reason: String,
}

struct DirectiveReport {
    resolved: Vec<DirectiveResolution>,
    unresolved: Vec<DirectiveConflict>,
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

fn build_conflict_block(report: &DirectiveReport) -> String {
    if report.resolved.is_empty() && report.unresolved.is_empty() {
        return String::new();
    }

    let mut lines = vec![
        defaults::START_MARKER.to_string(),
        "### Issue Directive Decisions".to_string(),
    ];

    if !report.resolved.is_empty() {
        lines.push(String::new());
        lines.push("Resolved decisions:".to_string());
        for entry in &report.resolved {
            lines.push(format!(
                "- {} => {} ({})",
                entry.issue,
                entry.decision.as_str(),
                entry.origin.as_str()
            ));
        }
    }

    if !report.unresolved.is_empty() {
        lines.push(String::new());
        lines.push("❌ Unresolved conflicts (merge blocked):".to_string());
        for entry in &report.unresolved {
            lines.push(format!("- {}: {}", entry.issue, entry.reason));
        }
        lines.push(String::new());
        lines.push("Required decision format:".to_string());
        lines.push("- `Directive Decision: #<issue> => close`".to_string());
        lines.push("- `Directive Decision: #<issue> => reopen`".to_string());
    }

    lines.push(defaults::END_MARKER.to_string());
    lines.join("\n")
}

fn issue_directive_only_line(line: &str) -> bool {
    let Ok(regex) = &*ISSUE_DIRECTIVE_EVENT_REGEX else {
        return false;
    };

    regex
        .find(line)
        .is_some_and(|matched| matched.start() == 0 && matched.end() == line.len())
}

fn commit_subject(message: &str) -> &str {
    message
        .split('\n')
        .next()
        .unwrap_or(message)
        .split("\\n")
        .next()
        .unwrap_or(message)
        .trim()
}
