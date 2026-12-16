use crate::actions::ActionPlan;
use crate::automation::{AutomationContext, CommandContext};
use crate::commands::Command;
use crate::constants::{FLAG_GH_CURRENT_BODY, FLAG_GH_PREVIOUS_BODY, GITHUB_OUTPUT_SKIP};
use crate::defaults::{
    CLOSURE_NEUTRALIZER, CLOSURE_NEUTRALIZER_HELP, CLOSURE_NEUTRALIZER_REEVALUATE,
    CLOSURE_NEUTRALIZER_SKIP_CHECK, PREFIX_ISSUE_AND_PR,
};
use crate::directives::NeutralizationPlan;
use crate::forges::GithubOutput;
use crate::regex::{CHECKBOX_REGEX, CLOSURE_REFERENCE_REGEX, REJECTED_REGEX, compiled};
use crate::scan::ScanLoader;

pub(crate) struct ClosureNeutralizer<'a> {
    context: &'a CommandContext,
}

impl<'a> ClosureNeutralizer<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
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
        let neutralization = NeutralizationPlan::new(item, |number| automation.issue(number))?;
        let mut plan = ActionPlan::new();

        neutralization.append_actions(&mut plan);
        self.context.apply(&repo, &plan)?;
        println!("Closure neutralization evaluated for PR #{item_number}.");

        Ok(())
    }

    fn run_reevaluate(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let issue_number = self.context.args().resolve_issue_number()?;
        let issue_key = format!("{PREFIX_ISSUE_AND_PR}{issue_number}");
        let cache = ScanLoader::load(self.context.args())?;
        let mut plan = ActionPlan::new();
        let mut evaluated = 0usize;

        for item in cache.open_pull_requests() {
            if !Self::references_issue_in_closure_line(item.body(), &issue_key)? {
                continue;
            }

            let neutralization = NeutralizationPlan::new(item, |number| cache.issue(number))?;

            neutralization.append_actions(&mut plan);
            evaluated += 1;
        }

        self.context.apply(&repo, &plan)?;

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

        GithubOutput::write(GITHUB_OUTPUT_SKIP, if skip { "true" } else { "false" })
    }

    fn references_issue_in_closure_line(body: &str, issue: &str) -> Result<bool, String> {
        let pattern = compiled(&CLOSURE_REFERENCE_REGEX, "Closure reference")?;

        Ok(pattern.captures_iter(body).any(|captures| {
            captures
                .get(1)
                .is_some_and(|reference| reference.as_str() == issue)
        }))
    }

    fn normalize_skip_body(body: &str) -> Result<String, String> {
        let checkbox_regex = compiled(&CHECKBOX_REGEX, "Checkbox")?;
        let rejected_regex = compiled(&REJECTED_REGEX, "Rejected closure")?;

        let normalized = checkbox_regex.replace_all(body, "- [_]");
        Ok(rejected_regex.replace_all(&normalized, "$1 $2").to_string())
    }
}
