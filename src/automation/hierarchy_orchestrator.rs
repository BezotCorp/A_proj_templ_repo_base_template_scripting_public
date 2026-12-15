use std::collections::BTreeSet;

use crate::actions::ActionPlan;
use crate::automation::{
    CascadePlan, CommandContext, HierarchyComment, HierarchyPolicy, IssueHierarchy,
    NativeRelationships, ParentLinkPlanner, PendingHierarchy, ReconciliationExecutor, RepoScanner,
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
        pending: &PendingHierarchy,
    ) -> Result<(), String> {
        if pending.is_empty() {
            return Ok(());
        }

        let numbers = pending.numbers();
        let mut previous = BTreeSet::new();
        let mut preserved = BTreeSet::new();

        for number in &numbers {
            previous.extend(pending.owners(*number));

            if pending.preserves_open(*number) {
                preserved.insert(*number);
            }
        }

        let mut sources = previous
            .iter()
            .chain(numbers.iter())
            .copied()
            .filter(|number| data.issue(*number).is_some())
            .collect::<BTreeSet<_>>();

        let declared = IssueHierarchy::build(data.issues())?;

        sources.retain(|number| {
            previous.contains(number)
                || declared.parent(*number).is_some()
                || declared.requirements(*number).is_some()
                || declared.dependents(*number).is_some()
                || declared.problems().contains_key(number)
        });

        if sources.is_empty() {
            return RepoScanner::new(self.context).acknowledge_hierarchy(pending);
        }

        HierarchyPolicy::authorize(repo, data.issues(), &sources)?;

        let config = ForgeConfig::from_args(self.context.args())?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let mut native = forge
            .native_hierarchy(repo)
            .map_err(|error| error.to_string())?;

        if let Some(inventory) = native.as_ref() {
            let mut links = ActionPlan::new();

            for number in &numbers {
                if !pending.synchronizes_parent(*number) {
                    continue;
                }

                let Some(issue) = data.issue(*number) else {
                    continue;
                };

                if issue.relationships().active_parent().is_none() {
                    continue;
                }

                ParentLinkPlanner::schedule(*number, data.issues(), inventory, &mut links)?;
            }

            if !links.is_empty() {
                self.context.apply(repo, &links)?;

                native = Some(
                    forge
                        .native_hierarchy(repo)
                        .map_err(|error| error.to_string())?
                        .ok_or_else(|| {
                            "Native hierarchy unavailable after relationship creation.".to_string()
                        })?,
                );
            }
        }

        let comparison = native
            .as_ref()
            .map(|inventory| NativeRelationships::compare(data.issues(), inventory));

        let hierarchy = IssueHierarchy::build_with_native(data.issues(), comparison.as_ref())?;

        let cascade = CascadePlan::build_preserving(&hierarchy, &sources, &preserved)?;

        let label = self.context.args().resolve_development_label()?;
        let mut plan = ActionPlan::new();

        cascade.schedule(&hierarchy, &label, &mut plan)?;

        HierarchyComment::schedule(&cascade, &hierarchy, &previous, &mut plan);

        let processed = ReconciliationExecutor::new(self.context).execute(repo, &plan)?;

        println!(
            "Hierarchy: {} source(s), {} transition(s), {} blocked issue(s), \
             {processed} processed action(s).",
            sources.len(),
            cascade.transitions(),
            cascade.blocked(),
        );

        if cascade.blocked() > 0 {
            return Err(format!(
                "{} blocked hierarchy decision(s) remain pending.",
                cascade.blocked(),
            ));
        }

        RepoScanner::new(self.context).acknowledge_hierarchy(pending)
    }
}
