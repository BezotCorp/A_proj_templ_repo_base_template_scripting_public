use std::collections::BTreeSet;

use crate::actions::ActionPlan;
use crate::automation::{
    CascadePlan, CommandContext, HierarchyComment, IssueEvent, IssueHierarchy, NativeRelationships,
    ParentLinkPlanner, ReconciliationExecutor,
};
use crate::forges::ForgeConfig;
use crate::scan::ScanData;

pub(crate) struct HierarchyOrchestrator<'a> {
    context: &'a CommandContext,
}

impl<'a> HierarchyOrchestrator<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl HierarchyOrchestrator<'_> {
    pub(crate) fn reconcile(
        &self,
        repo: &str,
        data: &ScanData,
        number: u64,
        event: IssueEvent,
        previous: &BTreeSet<u64>,
    ) -> Result<(), String> {
        if !event.refreshes_hierarchy() {
            return Ok(());
        }

        let mut sources = previous
            .iter()
            .copied()
            .filter(|source| data.issue(*source).is_some())
            .collect::<BTreeSet<_>>();

        if data.issue(number).is_some() {
            sources.insert(number);
        }

        if sources.is_empty() {
            println!("No surviving hierarchy sources for issue #{number}.");
            return Ok(());
        }

        let declared = IssueHierarchy::build(data.issues())?;

        let relevant = !previous.is_empty()
            || declared.parent(number).is_some()
            || declared.requirements(number).is_some()
            || declared.dependents(number).is_some()
            || declared.problems().contains_key(&number);

        if !relevant {
            return Ok(());
        }

        let config = ForgeConfig::from_args(self.context.args())?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let mut native = forge
            .native_hierarchy(repo)
            .map_err(|error| error.to_string())?;

        let explicit_parent = data
            .issue(number)
            .and_then(|issue| issue.relationships().active_parent());

        if event.synchronizes_parent()
            && explicit_parent.is_some()
            && let Some(inventory) = native.as_ref()
        {
            let mut links = ActionPlan::new();

            ParentLinkPlanner::schedule(number, data.issues(), inventory, &mut links)?;

            if !links.is_empty() {
                self.context.apply(repo, &links)?;

                native = Some(
                    forge
                        .native_hierarchy(repo)
                        .map_err(|error| error.to_string())?
                        .ok_or_else(|| {
                            "Native hierarchy became unavailable after parent synchronization."
                                .to_string()
                        })?,
                );
            }
        }

        let comparison = native
            .as_ref()
            .map(|inventory| NativeRelationships::compare(data.issues(), inventory));

        let hierarchy = IssueHierarchy::build_with_native(data.issues(), comparison.as_ref())?;

        let preserve = event.preserves_open_state().then_some(number);

        let cascade = CascadePlan::build_for(&hierarchy, &sources, preserve)?;

        let label = self.context.args().resolve_development_label()?;
        let mut plan = ActionPlan::new();

        cascade.schedule(&hierarchy, &label, &mut plan)?;

        HierarchyComment::schedule(&cascade, &hierarchy, previous, &mut plan);

        let processed = ReconciliationExecutor::new(self.context).execute(repo, &plan)?;

        println!(
            "Hierarchy for #{number}: {} source(s), {} transition(s), \
             {} blocked issue(s), {processed} processed action(s).",
            sources.len(),
            cascade.transitions(),
            cascade.blocked(),
        );

        if cascade.blocked() > 0 {
            return Err(format!(
                "Hierarchy reconciliation encountered {} blocked issue(s).",
                cascade.blocked(),
            ));
        }

        Ok(())
    }
}
