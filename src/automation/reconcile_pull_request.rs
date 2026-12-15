use crate::actions::ActionPlan;
use crate::automation::{
    AutomationContext, BodyContract, BranchPolicy, Command, CommandContext, IssueLifecycle,
    ReconciliationMode, RepoScanner,
};
use crate::defaults::{DEFAULT_BRANCH, RECONCILE_PULL_REQUEST_HELP};
use crate::directives::{DirectiveReport, ManagedClosesBlock};
use crate::forges::ForgeConfig;
use crate::records::PullRequestRecord;

pub(crate) struct ReconcilePullRequest<'a> {
    context: &'a CommandContext,
}

impl<'a> ReconcilePullRequest<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl ReconcilePullRequest<'_> {
    pub(crate) fn verify_current(
        &self,
        repo: &str,
        item: &PullRequestRecord,
    ) -> Result<bool, String> {
        let configuration = ForgeConfig::from_args(self.context.args())?;

        let forge = configuration.connect().map_err(|error| error.to_string())?;

        let number = item.metadata().number();

        let current = forge
            .pull_request(repo, number)
            .map_err(|error| format!("Cannot refresh PR #{number}: {error}"))?;

        if !current
            .head_repository()
            .is_some_and(|source| source.eq_ignore_ascii_case(repo))
        {
            println!("PR #{number} originates outside the target repository. Skipping.");
            return Ok(false);
        }

        if current.head_sha() != item.head_sha()
            || current.base_sha() != item.base_sha()
            || current.head_branch() != item.head_branch()
            || current.base_branch() != item.base_branch()
            || current.meta().is_open() != item.metadata().is_open()
            || current.is_merged() != item.is_merged()
            || current.body() != item.body()
            || current.meta().title() != item.metadata().title()
        {
            return Err(format!(
                "PR #{number} changed during reconciliation. Retry with a fresh scan."
            ));
        }

        Ok(true)
    }

    fn input_body(
        &self,
        automation: &AutomationContext,
        mode: ReconciliationMode,
    ) -> Result<String, String> {
        let item = automation.item()?;

        if mode != ReconciliationMode::Development {
            return Ok(item.body().to_string());
        }

        let block = ManagedClosesBlock::for_pull_request(item, |number| automation.issue(number));

        block.synchronize(item.body())
    }

    fn plan(
        &self,
        automation: &AutomationContext,
        mode: ReconciliationMode,
        report: &DirectiveReport,
    ) -> Result<ActionPlan, String> {
        let item = automation.item()?;
        let number = automation.item_number();
        let mut plan = ActionPlan::new();

        if mode.writes_description() {
            let body = BodyContract::new(self.context).render_report(item, report)?;

            let neutralization =
                crate::directives::NeutralizationPlan::from_body(item, &body, |issue| {
                    automation.issue(issue)
                })?;

            plan.update_pull_request_body(number, item.body(), neutralization.body());

            if neutralization.has_rejections() {
                neutralization.append_comment(&mut plan);
            }

            if let Some(comment) = report.comment_body(number) {
                let marker = DirectiveReport::comment_marker(number);

                plan.upsert_issue_comment(number, &marker, &comment);
            }
        }

        if report.has_unresolved() {
            return Ok(plan);
        }

        if mode.reopens_issues() {
            let lifecycle = IssueLifecycle::new(self.context)?;
            let outcomes = report.actionable()?;

            lifecycle.schedule(automation, outcomes, false, &mut plan)?;

            if mode.marks_development_status() {
                lifecycle.schedule(automation, outcomes, true, &mut plan)?;
            }
        }

        Ok(plan)
    }
}

impl Command for ReconcilePullRequest<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let number = args.resolve_item_number()?;

        if number == 0 {
            return Err("Pull request number must be positive.".to_string());
        }

        let scanner = RepoScanner::new(self.context);
        let snapshot = scanner.collect()?;

        let automation = AutomationContext::collected(args, snapshot)?;
        let item = automation.item()?;

        let mode = ReconciliationMode::resolve(
            item.base_branch(),
            item.head_branch(),
            item.metadata().is_open(),
            item.is_merged(),
        )?;

        if mode == ReconciliationMode::Ignore {
            println!("PR #{number} requires no reconciliation.");
            return Ok(());
        }

        if !self.verify_current(&repo, item)? {
            return Ok(());
        }

        if item.base_branch() == DEFAULT_BRANCH {
            BranchPolicy::validate_main_source(item.head_branch())?;
        }

        if !item.commits_complete() {
            return Err(format!("PR #{number} has incomplete commit history."));
        }

        let label = args.resolve_development_label()?;
        let input = self.input_body(&automation, mode)?;

        let report = DirectiveReport::analyze(
            item.metadata().title(),
            &input,
            item.commits(),
            item.directive_conflicts(),
            &label,
        )?;

        let plan = self.plan(&automation, mode, &report)?;

        if !plan.is_empty() {
            if !self.verify_current(&repo, item)? {
                return Ok(());
            }

            let executor = crate::automation::ReconciliationExecutor::new(self.context);

            let processed = executor.execute(&repo, &plan)?;

            println!("PR #{number}: {processed} action(s) processed.");
        } else {
            println!("PR #{number} is already synchronized.");
        }

        if report.has_unresolved() {
            return Err(format!(
                "PR #{number} requires a developer decision before issue mutations."
            ));
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        RECONCILE_PULL_REQUEST_HELP
    }
}
