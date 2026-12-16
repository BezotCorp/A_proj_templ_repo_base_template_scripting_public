use crate::actions::ActionPlan;
use crate::automation::CommandContext;
use crate::commands::Command;
use crate::defaults::{FLAG_HIERARCHY_PREVIEW, RECONCILE_MILESTONES_HELP};
use crate::forges::ForgeConfig;

pub(crate) struct ReconcileMilestones<'a> {
    context: &'a CommandContext,
}

impl<'a> ReconcileMilestones<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for ReconcileMilestones<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let preview = args.has_flag(FLAG_HIERARCHY_PREVIEW);
        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let info = forge.repository(&repo).map_err(|error| error.to_string())?;

        if !info.full_name().eq_ignore_ascii_case(&repo) {
            return Err(
                "Repository identity mismatch during milestone reconciliation.".to_string(),
            );
        }

        let candidates = forge
            .completed_milestones(&repo)
            .map_err(|error| format!("Cannot collect milestones: {error}"))?;

        let mut plan = ActionPlan::new();

        for (number, id) in &candidates {
            plan.close_milestone(*number, *id)?;
            println!("Milestone #{number} is eligible for closure.");
        }

        if preview {
            println!("Preview: {} eligible milestone(s).", candidates.len());
            return Ok(());
        }

        if plan.is_empty() {
            println!("No completed open milestones.");
            return Ok(());
        }

        let report = self.context.apply(&repo, &plan)?;

        println!(
            "Milestones: {} closed, {} preserved after verification.",
            report.closed_milestones(),
            report.preserved_milestones(),
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        RECONCILE_MILESTONES_HELP
    }
}
