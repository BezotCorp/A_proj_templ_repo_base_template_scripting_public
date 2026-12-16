use crate::actions::ActionPlan;
use crate::automation::{
    CascadePlan, CommandContext, IssueHierarchy, NativeRelationships, ReconciliationExecutor,
    RepoScanner,
};
use crate::commands::Command;
use crate::defaults::{FLAG_HIERARCHY_PREVIEW, RECONCILE_HIERARCHY_HELP};
use crate::forges::ForgeConfig;

pub(crate) struct ReconcileHierarchy<'a> {
    context: &'a CommandContext,
}

impl<'a> ReconcileHierarchy<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for ReconcileHierarchy<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let number = args.resolve_issue_number()?;
        let preview = args.has_flag(FLAG_HIERARCHY_PREVIEW);

        if number == 0 {
            return Err("Issue number must be positive.".to_string());
        }

        let data = RepoScanner::new(self.context).collect()?;

        if data.issue(number).is_none() {
            return Err(format!("Issue #{number} is unavailable."));
        }

        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let native = forge
            .native_hierarchy(&repo)
            .map_err(|error| error.to_string())?;

        let relationships = native
            .as_ref()
            .map(|inventory| NativeRelationships::compare(data.issues(), inventory));

        let hierarchy = IssueHierarchy::build_with_native(data.issues(), relationships.as_ref())?;

        let cascade = CascadePlan::build(&hierarchy, number)?;

        for decision in cascade.decisions() {
            println!(
                "Issue #{}: {:?}, {}",
                decision.number(),
                decision.transition(),
                decision.progress().summary(),
            );
        }

        println!(
            "Hierarchy: {} planned transition(s), {} blocked issue(s).",
            cascade.transitions(),
            cascade.blocked(),
        );

        if preview {
            println!("Preview completed without issue mutations.");
            return Ok(());
        }

        crate::automation::HierarchyPolicy::authorize(
            &repo,
            data.issues(),
            &std::collections::BTreeSet::from([number]),
        )?;

        let label = args.resolve_development_label()?;
        let mut plan = ActionPlan::new();

        cascade.schedule(&hierarchy, &label, &mut plan)?;

        crate::automation::HierarchyComment::schedule(
            &cascade,
            &hierarchy,
            &std::collections::BTreeSet::from([number]),
            &mut plan,
        );

        let processed = ReconciliationExecutor::new(self.context).execute(&repo, &plan)?;

        println!("Hierarchy reconciliation processed {processed} action(s).");

        if cascade.blocked() > 0 {
            return Err(format!(
                "Hierarchy reconciliation encountered {} blocked issue(s).",
                cascade.blocked(),
            ));
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        RECONCILE_HIERARCHY_HELP
    }
}
