use crate::actions::ActionPlan;
use crate::automation::{
    BodyContract, Command, CommandContext, IssueEvent, IssueLifecycle, ReconcilePullRequest,
    ReconciliationExecutor, ReconciliationMode, RepoScanner,
};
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

            return Ok(mode == ReconciliationMode::Development
                && item.part_of_refs().iter().any(|value| value == &reference));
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

        if event.refreshes_assignments() {
            let block =
                ManagedClosesBlock::for_pull_request(item, |reference| cache.issue(reference));

            input = block.synchronize(&input)?;
        }

        let body = if DirectiveSources::generated(item.body()) {
            let label = self.context.args().resolve_development_label()?;

            let report = DirectiveReport::analyze(
                item.metadata().title(),
                &input,
                item.commits(),
                item.directive_conflicts(),
                &label,
            )?;

            BodyContract::new(self.context).render_report(item, &report)?
        } else {
            input
        };

        let neutralization =
            NeutralizationPlan::from_body(item, &body, |reference| cache.issue(reference))?;

        let changed = neutralization.body() != item.body();

        if !changed && !neutralization.has_rejections() {
            return Ok(());
        }

        if !ReconcilePullRequest::new(self.context).verify_current(repo, item)? {
            return Ok(());
        }

        plan.update_pull_request_body(number, item.body(), neutralization.body());

        if neutralization.has_rejections() || event.refreshes_closures() {
            neutralization.append_comment(plan);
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
        let cache = RepoScanner::new(self.context).collect()?;
        let mut plan = ActionPlan::new();

        if cache.issue(number).is_none() {
            return Err(format!(
                "Issue #{number} is missing from the repository scan."
            ));
        }

        if event == IssueEvent::Closed {
            IssueLifecycle::new(self.context)?.schedule_closed(&cache, number, &mut plan)?;
        } else {
            for item in cache.open_pull_requests() {
                if Self::relevant(item, event, number)? {
                    self.schedule_pull_request(&repo, &cache, item, event, &mut plan)?;
                }
            }
        }

        let processed = ReconciliationExecutor::new(self.context).execute(&repo, &plan)?;

        println!("Issue #{number}: {processed} reconciliation action(s) processed.");

        Ok(())
    }

    fn help(&self) -> &'static str {
        RECONCILE_ISSUE_HELP
    }
}
