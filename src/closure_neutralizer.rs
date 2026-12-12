use crate::constants::{
    FLAG_GH_CURRENT_BODY, FLAG_GH_PREVIOUS_BODY, FLAG_GH_WORKTREE, GITHUB_OUTPUT_SKIP,
};
use crate::defaults::{
    CLOSURE_NEUTRALIZER, CLOSURE_NEUTRALIZER_HELP, CLOSURE_NEUTRALIZER_REEVALUATE,
    CLOSURE_NEUTRALIZER_SKIP_CHECK, DEFAULT_WORKTREE, PREFIX_ISSUE_AND_PR,
};
use crate::neutralization_plan::NeutralizationPlan;

use regex::Regex;

use crate::automation_context::AutomationContext;
use crate::command::Command;
use crate::commands::GithubCli;
use crate::common_context::CommonContext;

use crate::regex::{CHECKBOX_REGEX, REJECTED_REGEX};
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
        match self.context.args().subcommand() {
            CLOSURE_NEUTRALIZER => self.run_neutralize(),
            CLOSURE_NEUTRALIZER_REEVALUATE => self.run_reevaluate(),
            CLOSURE_NEUTRALIZER_SKIP_CHECK => self.run_skip_check(),
            other => Err(format!("Unsupported closure neutralizer command: {other}")),
        }
    }

    fn help(&self) -> &'static str {
        CLOSURE_NEUTRALIZER_HELP
    }
}

impl ClosureNeutralizer<'_> {
    fn run_neutralize(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let item_number = automation.item_number();
        let plan = NeutralizationPlan::new(item, |number| automation.issue(number))?;

        plan.apply(self.context.github(), &repo)?;
        println!("Closure neutralization evaluated for PR #{item_number}.");

        Ok(())
    }

    fn run_reevaluate(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let issue_number = self.context.args().resolve_issue_number()?;
        let issue_key = format!("{PREFIX_ISSUE_AND_PR}{issue_number}");
        let worktree = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());
        let cache = ScanCache::new(&worktree)?;
        let mut evaluated = 0usize;

        for item in cache.open_pull_requests() {
            if !Self::references_issue_in_closure_line(item.body(), &issue_key)? {
                continue;
            }

            let plan = NeutralizationPlan::new(item, |number| cache.issue(number))?;
            plan.apply(self.context.github(), &repo)?;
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
            .args()
            .extract_flag_value(FLAG_GH_PREVIOUS_BODY)
            .unwrap_or_default();
        let current = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_CURRENT_BODY)
            .unwrap_or_default();
        let skip = Self::normalize_skip_body(&previous)? == Self::normalize_skip_body(&current)?;

        GithubCli::write_output(GITHUB_OUTPUT_SKIP, if skip { "true" } else { "false" })
    }

    fn references_issue_in_closure_line(body: &str, issue: &str) -> Result<bool, String> {
        let pattern = Regex::new(&format!(
            r"(?i)(closes|fixes)[[:space:]]+(rejected[[:space:]]+)?{}",
            regex::escape(issue)
        ))
        .map_err(|error| format!("Closure reference regex failed: {error}"))?;

        Ok(pattern.is_match(body))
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
}
