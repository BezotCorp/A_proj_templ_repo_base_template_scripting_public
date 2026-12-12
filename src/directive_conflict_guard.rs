use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

use crate::automation_cli::Command;
use crate::automation_context::AutomationContext;
use crate::automation_keywords::AutomationKeywords;
use crate::common_context::CommonContext;
use crate::defaults;
use crate::github_scanner::IssueRecord;
use crate::regex::{ISSUE_DIRECTIVE_EVENT_REGEX, SOURCE_BRANCH_REGEX};

const GUARD_COMMENT_TITLE: &str = "### Directive Conflict Guard";
const MULTI_SOURCE_BRANCH_REASON: &str =
    "Closes + Reopen detected across multiple source branches; explicit decision required.";
const NO_EXPLICIT_DECISION_REASON: &str = "Closes + Reopen detected without explicit decision.";

pub(crate) struct DirectiveConflictGuard<'a> {
    context: &'a CommonContext,
}

impl<'a> DirectiveConflictGuard<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl Command for DirectiveConflictGuard<'_> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args.resolve_repo()?;
        let automation = AutomationContext::load(&self.context.args)?;
        let item_number = automation.item_number();
        let item = automation.item()?;
        let report = DirectiveReport::build(&automation)?;
        let next_body = report.updated_body(&item.body);

        if next_body != item.body {
            self.context
                .github
                .update_pull_request_body(&repo, item_number, &next_body)?;
        }

        if let Some(comment_body) = report.comment_body(item_number) {
            let marker = comment_marker(item_number);
            self.context.github.upsert_issue_comment_by_marker(
                &repo,
                item_number,
                &marker,
                &comment_body,
            )?;
        }

        println!("Directive conflict guard evaluated for PR #{item_number}.");

        if !report.unresolved.is_empty() {
            return Err(format!(
                "Unresolved directive conflicts detected for PR #{item_number}."
            ));
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        "Usage: automation directive-conflict-guard --pr <number> [--repo <owner/repo>] [--worktree <path>]\n\
         \n\
         Reads scan/*.ron from the local worktree or origin/automation-branch.\n\
         Detects issues referenced by both Closes/Fixes and Reopen in the PR\n\
         title, body, or PR commit messages. Writes a managed decision block\n\
         into the PR body and fails when conflicts remain unresolved."
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum DirectiveDecision {
    Close,
    Reopen,
}

impl DirectiveDecision {
    fn as_str(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Reopen => "reopen",
        }
    }
}

#[derive(Clone, Copy)]
enum DecisionOrigin {
    ExplicitDirective,
    IssueState,
    InferredFromLatestDirective,
}

impl DecisionOrigin {
    fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitDirective => "explicit directive",
            Self::IssueState => "issue state",
            Self::InferredFromLatestDirective => "inferred from latest directive",
        }
    }
}

struct DirectiveResolution {
    issue: String,
    decision: DirectiveDecision,
    origin: DecisionOrigin,
}

struct DirectiveConflict {
    issue: String,
    reason: &'static str,
}

struct DirectiveReport {
    resolved: Vec<DirectiveResolution>,
    unresolved: Vec<DirectiveConflict>,
}

impl DirectiveReport {
    fn build(context: &AutomationContext) -> Result<Self, String> {
        let scan = DirectiveScan::parse(context)?;
        let allow_inferred = scan.source_branch_count <= 1;

        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();

        for issue in scan.conflicting_issues() {
            if let Some(decision) = scan.explicit.get(&issue) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision: *decision,
                    origin: DecisionOrigin::ExplicitDirective,
                });
            } else if let Some(decision) = resolve_from_issue_state(context.issue_ref(&issue)) {
                resolved.push(DirectiveResolution {
                    issue,
                    decision,
                    origin: DecisionOrigin::IssueState,
                });
            } else if allow_inferred {
                if let Some(decision) = scan.inferred.get(&issue) {
                    resolved.push(DirectiveResolution {
                        issue,
                        decision: *decision,
                        origin: DecisionOrigin::InferredFromLatestDirective,
                    });
                } else {
                    unresolved.push(DirectiveConflict {
                        issue,
                        reason: NO_EXPLICIT_DECISION_REASON,
                    });
                }
            } else {
                unresolved.push(DirectiveConflict {
                    issue,
                    reason: MULTI_SOURCE_BRANCH_REASON,
                });
            }
        }

        Ok(Self {
            resolved,
            unresolved,
        })
    }

    fn updated_body(&self, body: &str) -> String {
        let mut updated = body.to_string();

        for issue in self
            .resolved
            .iter()
            .filter(|entry| entry.decision == DirectiveDecision::Close)
            .map(|entry| entry.issue.as_str())
        {
            updated = reject_reopen_issue(&updated, issue);
        }

        let cleaned = remove_managed_block(&updated);
        let block = self.render_block();

        if block.is_empty() {
            cleaned
        } else if cleaned.is_empty() {
            block
        } else {
            format!("{cleaned}\n\n{block}\n")
        }
    }

    fn render_block(&self) -> String {
        if self.resolved.is_empty() && self.unresolved.is_empty() {
            return String::new();
        }

        let mut lines = vec![
            defaults::START_MARKER.to_string(),
            "### Issue Directive Decisions".to_string(),
        ];

        if !self.resolved.is_empty() {
            lines.push(String::new());
            lines.push("Resolved decisions:".to_string());
            for entry in &self.resolved {
                lines.push(format!(
                    "- {} => {} ({})",
                    entry.issue,
                    entry.decision.as_str(),
                    entry.origin.as_str()
                ));
            }
        }

        if !self.unresolved.is_empty() {
            lines.push(String::new());
            lines.push("Unresolved conflicts (merge blocked):".to_string());
            for entry in &self.unresolved {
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

    fn comment_body(&self, pr_number: u64) -> Option<String> {
        let marker = comment_marker(pr_number);

        if !self.unresolved.is_empty() {
            return Some(format!(
                "{marker}\nDirective conflict guard evaluated for PR #{pr_number}.\n\n{GUARD_COMMENT_TITLE}\n\nUnresolved Closes/Reopen conflicts detected. Add explicit directive decisions in PR body."
            ));
        }

        if !self.resolved.is_empty() {
            return Some(format!(
                "{marker}\nDirective conflict guard evaluated for PR #{pr_number}.\n\n{GUARD_COMMENT_TITLE}\n\nDirective conflicts resolved via explicit decisions or issue state."
            ));
        }

        None
    }
}

struct DirectiveScan {
    explicit: BTreeMap<String, DirectiveDecision>,
    inferred: BTreeMap<String, DirectiveDecision>,
    closing: BTreeSet<String>,
    reopening: BTreeSet<String>,
    source_branch_count: usize,
}

impl DirectiveScan {
    fn parse(context: &AutomationContext) -> Result<Self, String> {
        let commit_messages = context.commit_messages()?;
        let payload = context.payload()?;
        let body_and_commit_payload = context.body_and_commit_payload()?;
        let event_regex = ISSUE_DIRECTIVE_EVENT_REGEX
            .as_ref()
            .map_err(|error| format!("Issue directive event regex failed: {error}"))?;

        let explicit = AutomationKeywords::parse_directives(&payload)?
            .into_iter()
            .filter_map(|(issue, keyword)| {
                keyword_to_decision(keyword).map(|decision| (issue, decision))
            })
            .collect::<BTreeMap<_, _>>();

        let (closing, reopening) = collect_events(event_regex, &payload);
        let inferred = collect_inferred_decisions(event_regex, &body_and_commit_payload);

        Ok(Self {
            explicit,
            inferred,
            closing,
            reopening,
            source_branch_count: count_source_branches(&commit_messages)?,
        })
    }

    fn conflicting_issues(&self) -> Vec<String> {
        self.closing
            .intersection(&self.reopening)
            .cloned()
            .collect::<Vec<_>>()
    }
}

fn collect_events(regex: &Regex, payload: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut closing = BTreeSet::new();
    let mut reopening = BTreeSet::new();

    for capture in regex.captures_iter(payload) {
        let action = capture
            .get(1)
            .map(|m| m.as_str().to_ascii_lowercase())
            .unwrap_or_default();
        let rejected = capture.get(2).is_some();
        let issue = capture.get(3).map(|m| m.as_str()).unwrap_or_default();

        if issue.is_empty() {
            continue;
        }

        match AutomationKeywords::parse(&action) {
            Some(action) if action.is_closing_action() && !rejected => {
                closing.insert(issue.to_string());
            }
            Some(action) if action.is_reopening_action() && !rejected => {
                reopening.insert(issue.to_string());
            }
            Some(AutomationKeywords::CancelCloses) => {
                closing.remove(issue);
            }
            _ => {}
        }
    }

    (closing, reopening)
}

fn collect_inferred_decisions(regex: &Regex, payload: &str) -> BTreeMap<String, DirectiveDecision> {
    let mut inferred = BTreeMap::new();

    for capture in regex.captures_iter(payload) {
        let action = capture
            .get(1)
            .map(|m| m.as_str().to_ascii_lowercase())
            .unwrap_or_default();
        let issue = capture.get(3).map(|m| m.as_str()).unwrap_or_default();

        if issue.is_empty() {
            continue;
        }

        match AutomationKeywords::parse(&action) {
            Some(action) if action.is_closing_action() => {
                inferred.insert(issue.to_string(), DirectiveDecision::Close);
            }
            Some(action) if action.is_reopening_action() => {
                inferred.insert(issue.to_string(), DirectiveDecision::Reopen);
            }
            Some(AutomationKeywords::CancelCloses)
                if inferred.get(issue) == Some(&DirectiveDecision::Close) =>
            {
                inferred.remove(issue);
            }
            _ => {}
        }
    }

    inferred
}

fn keyword_to_decision(keyword: AutomationKeywords) -> Option<DirectiveDecision> {
    match keyword {
        AutomationKeywords::Closes => Some(DirectiveDecision::Close),
        AutomationKeywords::Reopen => Some(DirectiveDecision::Reopen),
        AutomationKeywords::CancelCloses => None,
    }
}

fn resolve_from_issue_state(issue: Option<&IssueRecord>) -> Option<DirectiveDecision> {
    let issue = issue?;

    if !issue.metadata.is_open {
        return Some(DirectiveDecision::Reopen);
    }

    if issue
        .metadata
        .labels
        .iter()
        .any(|label| label == defaults::DONE_IN_DEV_LABEL)
    {
        return Some(DirectiveDecision::Reopen);
    }

    if issue.metadata.is_open {
        return Some(DirectiveDecision::Close);
    }

    None
}

fn reject_reopen_issue(body: &str, issue: &str) -> String {
    let regex = match Regex::new(&format!(
        r"(?i)\b(reopen|reopens)\b(\s+)(rejected\s+)?([^\s]*{})\b",
        regex::escape(issue)
    )) {
        Ok(regex) => regex,
        Err(_) => return body.to_string(),
    };

    regex
        .replace_all(body, |captures: &regex::Captures<'_>| {
            let keyword = captures.get(1).map(|m| m.as_str()).unwrap_or("reopen");
            let whitespace = captures.get(2).map(|m| m.as_str()).unwrap_or(" ");
            let reference = captures.get(4).map(|m| m.as_str()).unwrap_or(issue);
            format!("{keyword}{whitespace}rejected {reference}")
        })
        .to_string()
}

fn remove_managed_block(body: &str) -> String {
    let regex = match Regex::new(&format!(
        r"\n?{}\n.*?\n{}\n?",
        regex::escape(defaults::START_MARKER),
        regex::escape(defaults::END_MARKER)
    )) {
        Ok(regex) => regex,
        Err(_) => return body.to_string(),
    };

    let mut cleaned = regex.replace(body, "").to_string();
    while cleaned.contains("\n\n\n") {
        cleaned = cleaned.replace("\n\n\n", "\n\n");
    }
    cleaned.trim_end_matches('\n').to_string()
}

fn count_source_branches(commit_messages: &str) -> Result<usize, String> {
    let source_branch_regex = SOURCE_BRANCH_REGEX
        .as_ref()
        .map_err(|error| format!("Source branch regex failed: {error}"))?;
    let branches = source_branch_regex
        .captures_iter(commit_messages)
        .filter_map(|capture| capture.get(1))
        .map(|value| value.as_str().trim().to_string())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>();

    Ok(if branches.is_empty() {
        1
    } else {
        branches.len()
    })
}

fn comment_marker(pr_number: u64) -> String {
    format!("<!-- directive-conflict-guard:{pr_number} -->")
}
