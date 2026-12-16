use crate::actions::ActionPlan;
use crate::automation::{
    BodyContract, CommandContext, IssueEvent, IssueLifecycle, ReconcilePullRequest,
    ReconciliationExecutor, ReconciliationMode, RepoScanner,
};
use crate::commands::Command;
use crate::defaults::{FLAG_CHANGED_LABEL, FLAG_ISSUE_EVENT, RECONCILE_ISSUE_HELP};
use crate::directives::{
    DirectiveReport, DirectiveSources, ManagedClosesBlock, NeutralizationPlan,
};
use crate::records::PullRequestRecord;
use crate::scan::ScanData;

pub(crate) struct ReconcileIssue<'a> {
    context: &'a CommandContext,
}

impl<'a> ReconcileIssue<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl ReconcileIssue<'_> {
    fn relevant(item: &PullRequestRecord, event: IssueEvent, number: u64) -> Result<bool, String> {
        let mode = ReconciliationMode::resolve(
            item.base_branch(),
            item.head_branch(),
            item.metadata().is_open(),
            item.is_merged(),
        )?;

        if !mode.writes_description() {
            return Ok(false);
        }

        if event.refreshes_assignments() {
            let reference = format!("#{number}");

            if mode == ReconciliationMode::Development
                && item.part_of_refs().iter().any(|value| value == &reference)
            {
                return Ok(true);
            }
        }

        if event.refreshes_closures() {
            return NeutralizationPlan::references(item.body(), number);
        }

        Ok(false)
    }

    fn schedule_pull_request(
        &self,
        repo: &str,
        cache: &ScanData,
        item: &PullRequestRecord,
        event: IssueEvent,
        plan: &mut ActionPlan,
    ) -> Result<(), String> {
        let number = item.metadata().number();

        if !ReconcilePullRequest::new(self.context).verify_current(repo, item)? {
            return Ok(());
        }

        if !item.commits_complete() {
            return Err(format!("PR #{number} has incomplete commit history."));
        }

        let mut input = item.body().to_string();

        if event.refreshes_assignments() && item.base_branch() != crate::defaults::DEFAULT_BRANCH {
            let block =
                ManagedClosesBlock::for_pull_request(item, |reference| cache.issue(reference));

            input = block.synchronize(&input)?;
        }

        let report = if DirectiveSources::generated(item.body()) {
            let label = self.context.args().resolve_development_label()?;

            let report = DirectiveReport::analyze(
                item.metadata().title(),
                &input,
                item.commits(),
                item.directive_conflicts(),
                &label,
            )?;

            Some(report)
        } else {
            None
        };

        let body = match report.as_ref() {
            Some(report) => BodyContract::new(self.context).render_report(item, report)?,
            None => input,
        };

        let neutralization =
            NeutralizationPlan::from_body(item, &body, |reference| cache.issue(reference))?;

        let changed = neutralization.body() != item.body();

        if !changed
            && !neutralization.has_rejections()
            && !neutralization.has_unavailable_issues()
            && !event.requires_rebuild()
        {
            return Ok(());
        }

        if !ReconcilePullRequest::new(self.context).verify_current(repo, item)? {
            return Ok(());
        }

        if let Some(report) = report {
            report.schedule_comment(number, item.body(), plan)?;
        }

        if event.requires_rebuild() {
            neutralization.schedule_with_recovery(plan, true)?;
        } else {
            neutralization.schedule_reconciliation(plan)?;
        }

        Ok(())
    }
}

impl Command for ReconcileIssue<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();

        let event_name = args
            .extract_flag_value(FLAG_ISSUE_EVENT)
            .map_err(|_| "Missing --issue-event.".to_string())?;

        let event = IssueEvent::parse(&event_name)?;

        let changed_label = args.extract_flag_value(FLAG_CHANGED_LABEL).ok();

        if !event.requires_scan(changed_label.as_deref()) {
            println!("Issue event does not require repository reconciliation.");
            return Ok(());
        }

        let number = args.resolve_issue_number()?;

        if number == 0 {
            return Err("Issue number must be positive.".to_string());
        }

        let repo = args.resolve_repo()?;
        let hierarchy_enabled =
            args.has_flag(crate::defaults::FLAG_ENABLE_HIERARCHY) && event.refreshes_hierarchy();

        let (cache, pending) = RepoScanner::new(self.context).collect_for_issue(
            event.requires_rebuild(),
            hierarchy_enabled.then_some((number, event)),
        )?;
        let mut plan = ActionPlan::new();

        if cache.issue(number).is_none() {
            eprintln!("Issue #{number} is unavailable after repository collection.");

            if !event.requires_rebuild() {
                println!("No issue mutation will be attempted.");

                return Ok(());
            }
        }

        if event == IssueEvent::Closed {
            IssueLifecycle::new(self.context)?.schedule_closed(&cache, number, &mut plan)?;
        } else if event.refreshes_assignments() || event.refreshes_closures() {
            for item in cache.open_pull_requests() {
                if Self::relevant(item, event, number)? {
                    self.schedule_pull_request(&repo, &cache, item, event, &mut plan)?;
                }
            }
        }

        let (processed, refreshed) =
            ReconciliationExecutor::new(self.context).execute_with_inventory(&repo, &plan)?;

        println!("Issue #{number}: {processed} reconciliation action(s) processed.");

        if hierarchy_enabled {
            crate::automation::HierarchyOrchestrator::new(self.context).reconcile(
                &repo,
                refreshed.as_ref().unwrap_or(&cache),
                &pending,
            )?;
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        RECONCILE_ISSUE_HELP
    }
}
