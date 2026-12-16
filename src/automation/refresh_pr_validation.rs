use crate::actions::ActionPlan;
use crate::automation::{AutomationContext, CommandContext, ValidationGate};
use crate::commands::Command;
use crate::constants::FLAG_GH_WORKTREE;
use crate::defaults::{DEFAULT_WORKTREE, REFRESH_PR_VALIDATION_HELP};
use crate::forges::ForgeConfig;

pub(crate) struct RefreshPrValidation<'a> {
    context: &'a CommandContext,
}

impl<'a> RefreshPrValidation<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for RefreshPrValidation<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let automation = AutomationContext::new(args)?;
        let item = automation.item()?;
        let number = automation.item_number();

        if !item.metadata().is_open() {
            println!("PR #{number} is not open; skipping.");
            return Ok(());
        }

        if !item.commits_complete() {
            return Err(format!(
                "Cannot refresh PR #{number} from an incomplete commit list."
            ));
        }

        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let worktree = args
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());

        let gate = ValidationGate::render(item.commits(), self.context.git(), &worktree)?;

        let current = forge
            .pull_request(&repo, number)
            .map_err(|error| format!("Failed to refresh PR #{number}: {error}"))?;

        if !current.meta().is_open() || current.is_merged() {
            println!("PR #{number} is no longer open; skipping.");
            return Ok(());
        }

        if current.head_sha() != item.head_sha()
            || current.base_sha() != item.base_sha()
            || current.head_branch() != item.head_branch()
            || current.base_branch() != item.base_branch()
        {
            return Err(format!(
                "PR #{number} revisions changed since collection; refresh the scan before retrying."
            ));
        }

        let updated = ValidationGate::replace(current.body(), &gate)?;

        let mut plan = ActionPlan::new();

        plan.update_pull_request_body(number, current.body(), &updated);

        if plan.is_empty() {
            println!("PR #{number} validation gate is already up-to-date.");
            return Ok(());
        }

        self.context.apply(&repo, &plan)?;

        println!("Updated validation gate for PR #{number}.");

        Ok(())
    }

    fn help(&self) -> &'static str {
        REFRESH_PR_VALIDATION_HELP
    }
}
