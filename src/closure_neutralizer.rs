use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::OpenOptions;
use std::io::Write;

use regex::Regex;

use crate::automation_cli::Command;
use crate::automation_context::AutomationContext;
use crate::common_context::CommonContext;
use crate::defaults;
use crate::github_scanner::{IssueRecord, PullRequestRecord};
use crate::regex::{CHECKBOX_REGEX, ISSUE_REF_REGEX, REJECTED_REGEX};
use crate::scan_cache::ScanCache;

pub(crate) struct ClosureNeutralizer<'a> {
    context: &'a CommonContext,
}

impl<'a> ClosureNeutralizer<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl Command for ClosureNeutralizer<'_> {
    fn run(&self) -> Result<(), String> {
        match self.subcommand() {
            "closure-neutralizer" => self.run_neutralize(),
            "closure-neutralizer-reevaluate" => self.run_reevaluate(),
            "closure-neutralizer-skip-check" => self.run_skip_check(),
            other => Err(format!("Unsupported closure neutralizer command: {other}")),
        }
    }

    fn help(&self) -> &'static str {
        "Usage:\n\
         automation closure-neutralizer --pr <number> [--repo <owner/repo>]\n\
         automation closure-neutralizer-reevaluate --issue <number> [--repo <owner/repo>]\n\
         automation closure-neutralizer-skip-check --previous-body <text> --current-body <text>"
    }
}

impl ClosureNeutralizer<'_> {
    fn subcommand(&self) -> &str {
        self.context
            .args
            .args
            .get(2)
            .map(String::as_str)
            .unwrap_or("")
    }

    fn run_neutralize(&self) -> Result<(), String> {
        let repo = self.context.args.resolve_repo()?;
        let automation = AutomationContext::load(&self.context.args)?;
        let item = automation.item()?;
        let item_number = automation.item_number();
        let plan = build_plan(item_number, item, |number| automation.issue(number))?;

        apply_plan(&self.context.github, &repo, item_number, item, &plan)?;
        println!("Closure neutralization evaluated for PR #{item_number}.");

        Ok(())
    }

    fn run_reevaluate(&self) -> Result<(), String> {
        let repo = self.context.args.resolve_repo()?;
        let issue_number = resolve_issue_number(&self.context.args)?;
        let issue_key = format!("#{issue_number}");
        let worktree = self
            .context
            .args
            .extract_flag_value(defaults::FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| ".".to_string());
        let cache = ScanCache::load(&worktree)?;
        let mut evaluated = 0usize;

        for item in cache
            .pull_requests
            .iter()
            .filter(|item| item.metadata.is_open)
        {
            if !references_issue_in_closure_line(&item.body, &issue_key)? {
                continue;
            }

            let plan = build_plan(item.metadata.number, item, |number| cache.issue(number))?;
            apply_plan(
                &self.context.github,
                &repo,
                item.metadata.number,
                item,
                &plan,
            )?;
            evaluated += 1;
        }

        if evaluated == 0 {
            println!("No open PRs found referencing issue #{issue_number}.");
        } else {
            println!("Re-evaluation complete. {evaluated} PR(s) evaluated.");
        }

        Ok(())
    }

    fn run_skip_check(&self) -> Result<(), String> {
        let previous = self
            .context
            .args
            .extract_flag_value(defaults::FLAG_GH_PREVIOUS_BODY)
            .unwrap_or_default();
        let current = self
            .context
            .args
            .extract_flag_value(defaults::FLAG_GH_CURRENT_BODY)
            .unwrap_or_default();
        let skip = normalize_skip_body(&previous)? == normalize_skip_body(&current)?;

        write_github_output("skip", if skip { "true" } else { "false" })
    }
}

struct NeutralizationPlan {
    body: String,
    comment: String,
}

fn build_plan<'a>(
    item_number: u64,
    item: &PullRequestRecord,
    issue_lookup: impl Fn(u64) -> Option<&'a IssueRecord>,
) -> Result<NeutralizationPlan, String> {
    let marker = comment_marker(item_number);
    let original_body = item.body.clone();

    if original_body.trim().is_empty() {
        return Err(format!("Error: unable to read PR #{item_number}."));
    }

    let refs = extract_closing_refs(&original_body)?;
    let mut updated_body = original_body;
    let mut neutralized: BTreeMap<u64, String> = BTreeMap::new();

    for issue_number in refs {
        let Some(issue) = issue_lookup(issue_number) else {
            updated_body = unmark_closure_rejected(&updated_body, issue_number)?;
            continue;
        };

        if issue
            .metadata
            .labels
            .iter()
            .any(|label| label == defaults::REQUIRED_MISSING_LABEL)
        {
            updated_body = mark_closure_rejected(&updated_body, issue_number)?;
            neutralized.insert(
                issue_number,
                "label issue-required-missing is set on issue".to_string(),
            );
        } else {
            updated_body = unmark_closure_rejected(&updated_body, issue_number)?;
        }
    }

    Ok(NeutralizationPlan {
        body: updated_body,
        comment: render_comment(&marker, &neutralized),
    })
}

fn apply_plan(
    github: &crate::commands::GithubCli,
    repo: &str,
    item_number: u64,
    item: &PullRequestRecord,
    plan: &NeutralizationPlan,
) -> Result<(), String> {
    if plan.body != item.body {
        github.update_pull_request_body(repo, item_number, &plan.body)?;
    }

    github.upsert_issue_comment_by_marker(
        repo,
        item_number,
        &comment_marker(item_number),
        &plan.comment,
    )
}

fn render_comment(marker: &str, neutralized: &BTreeMap<u64, String>) -> String {
    if neutralized.is_empty() {
        return format!(
            "{marker}\n### Closure Neutralization Status\n\nNo non-compliant closure refs detected. No neutralization applied."
        );
    }

    let mut body = format!(
        "{marker}\n### Closure Neutralization Status\n\nNon-compliant issue references were neutralized to prevent incorrect auto-close.\n\n"
    );

    for (issue_number, reason) in neutralized {
        body.push_str(&format!("- Closes rejected #{issue_number}: {reason}\n"));
    }

    body.push_str(
        "\nHow to restore standard auto-close:\n- Fix issue required fields/title contract if applicable.\n- Remove or adjust `Reopen #...` for issues that should close now.\n- Remove `rejected` from closure lines in the PR body.",
    );

    body
}

fn extract_closing_refs(body: &str) -> Result<BTreeSet<u64>, String> {
    let regex = ISSUE_REF_REGEX
        .as_ref()
        .map_err(|error| format!("Issue reference regex failed: {error}"))?;

    Ok(regex
        .captures_iter(body)
        .filter_map(|capture| capture.get(3))
        .filter_map(|number| number.as_str().parse::<u64>().ok())
        .collect())
}

fn references_issue_in_closure_line(body: &str, issue: &str) -> Result<bool, String> {
    let pattern = Regex::new(&format!(
        r"(?i)(closes|fixes)[[:space:]]+(rejected[[:space:]]+)?{}",
        regex::escape(issue)
    ))
    .map_err(|error| format!("Closure reference regex failed: {error}"))?;

    Ok(pattern.is_match(body))
}

fn mark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
    let pattern = closure_marker_regex(issue_number, true)?;

    Ok(pattern
        .replace_all(body, |captures: &regex::Captures<'_>| {
            let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
            let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
            let rejected = captures.name("rej").map(|m| m.as_str()).unwrap_or("");
            let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();

            if rejected.is_empty() {
                format!("{keyword}{whitespace}rejected {reference}")
            } else {
                format!("{keyword}{whitespace}{rejected}{reference}")
            }
        })
        .to_string())
}

fn unmark_closure_rejected(body: &str, issue_number: u64) -> Result<String, String> {
    let pattern = closure_marker_regex(issue_number, false)?;

    Ok(pattern
        .replace_all(body, |captures: &regex::Captures<'_>| {
            let keyword = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
            let whitespace = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
            let reference = captures.name("ref").map(|m| m.as_str()).unwrap_or_default();
            format!("{keyword}{whitespace}{reference}")
        })
        .to_string())
}

fn closure_marker_regex(issue_number: u64, allow_existing_rejected: bool) -> Result<Regex, String> {
    let rejected = if allow_existing_rejected {
        r"(?P<rej>rejected\s+)?"
    } else {
        r"rejected\s+"
    };
    Regex::new(&format!(
        r"(?i)\b(?P<kw>(?:closes|fixes))\b(?P<ws>\s+){rejected}(?P<ref>[^\s]*#{issue_number})\b"
    ))
    .map_err(|error| format!("Closure marker regex failed: {error}"))
}

fn normalize_skip_body(body: &str) -> Result<String, String> {
    let checkbox_regex = CHECKBOX_REGEX
        .as_ref()
        .map_err(|error| format!("Checkbox regex failed: {error}"))?;
    let rejected_regex = REJECTED_REGEX
        .as_ref()
        .map_err(|error| format!("Rejected closure regex failed: {error}"))?;

    let normalized = checkbox_regex.replace_all(body, "- [_]");
    Ok(rejected_regex.replace_all(&normalized, "$1 $2").to_string())
}

fn write_github_output(key: &str, value: &str) -> Result<(), String> {
    if let Ok(path) = env::var("GITHUB_OUTPUT") {
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .map_err(|error| format!("Failed to open GITHUB_OUTPUT at {path}: {error}"))?;
        writeln!(file, "{key}={value}")
            .map_err(|error| format!("Failed to write GITHUB_OUTPUT: {error}"))?;
    } else {
        println!("{key}={value}");
    }

    Ok(())
}

fn resolve_issue_number(args: &crate::commands::CommandArgs) -> Result<u64, String> {
    args.extract_flag_value(defaults::FLAG_GH_ISSUE)
        .map_err(|_| "Missing issue number. Use --issue <number>.".to_string())?
        .trim_start_matches('#')
        .parse::<u64>()
        .map_err(|error| format!("Invalid issue number: {error}"))
}

fn comment_marker(item_number: u64) -> String {
    format!("<!-- closure-neutralizer:{item_number} -->")
}
