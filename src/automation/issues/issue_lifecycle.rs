use crate::actions::ActionPlan;
use crate::automation::{AutomationContext, CommandContext, IssueTransition};
use crate::constants::PATH_ISSUES;
use crate::directives::DirectiveReport;
use crate::scan::ScanLoader;

pub(crate) struct IssueLifecycle<'a> {
    context: &'a CommandContext,
    label: String,
}

impl<'a> IssueLifecycle<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Result<Self, String> {
        Ok(Self {
            context,
            label: context.args().resolve_development_label()?,
        })
    }

    pub(crate) fn on_dev_merge(&self) -> Result<(), String> {
        self.process_pull_request(true)
    }

    pub(crate) fn on_reopen(&self) -> Result<(), String> {
        self.process_pull_request(false)
    }

    pub(crate) fn on_issue_closed(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let number = args.resolve_issue_number()?;

        if number == 0 {
            return Err("Issue number must be positive.".to_string());
        }

        let cache = ScanLoader::load(args)?;
        let mut plan = ActionPlan::new();

        self.schedule_closed(&cache, number, &mut plan)?;

        self.apply(&repo, &plan)
    }

    pub(crate) fn schedule_closed(
        &self,
        cache: &crate::scan::ScanData,
        number: u64,
        plan: &mut ActionPlan,
    ) -> Result<(), String> {
        if number == 0 {
            return Err("Issue number must be positive.".to_string());
        }

        let Some(issue) = cache.issue(number) else {
            eprintln!(
                "Issue #{number} is unavailable in {PATH_ISSUES}. Skipping its lifecycle transition."
            );

            return Ok(());
        };

        let metadata = issue.metadata();

        let transition =
            IssueTransition::closed(metadata.is_open(), metadata.has_label(&self.label));

        transition.schedule(plan, number, &self.label);

        Ok(())
    }

    fn process_pull_request(&self, merged: bool) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let automation = AutomationContext::new(args)?;
        let item = automation.item()?;
        let number = automation.item_number();

        if !item.targets_dev() {
            println!(
                "PR #{number} targets {}. Nothing to do.",
                item.base_branch()
            );
            return Ok(());
        }

        if merged && !item.is_merged() {
            println!("PR #{number} is not merged. Nothing to do.");
            return Ok(());
        }

        if !item.commits_complete() {
            return Err(format!(
                "PR #{number} has incomplete commit data. Refresh the scan before updating issues."
            ));
        }

        let report = DirectiveReport::new(&automation, &self.label)?;
        let outcomes = report.actionable()?;
        let mut plan = ActionPlan::new();

        self.schedule(&automation, outcomes, merged, &mut plan)?;

        self.apply(&repo, &plan)
    }

    pub(crate) fn schedule(
        &self,
        automation: &AutomationContext,
        outcomes: &crate::directives::IssueOutcomes,
        merged: bool,
        plan: &mut ActionPlan,
    ) -> Result<(), String> {
        let number = automation.item_number();

        let references = if merged {
            outcomes.closing()
        } else {
            outcomes.reopening()
        };

        for reference in references {
            let Some(issue) = automation.issue_ref(reference) else {
                eprintln!(
                    "PR #{number}: issue {reference} is unavailable in {PATH_ISSUES}. Skipping its lifecycle transition."
                );

                continue;
            };

            let metadata = issue.metadata();
            let is_open = metadata.is_open();
            let has_label = metadata.has_label(&self.label);

            let transition = if merged {
                IssueTransition::development_status(
                    is_open,
                    has_label,
                    metadata.has_label(crate::constants::LABEL_REQUIRED_MISSING),
                )
            } else {
                IssueTransition::reopened(is_open, has_label)
            };

            transition.schedule(plan, metadata.number(), &self.label);
        }

        Ok(())
    }

    fn apply(&self, repo: &str, plan: &ActionPlan) -> Result<(), String> {
        if plan.is_empty() {
            println!("Issue lifecycle is already synchronized.");
            return Ok(());
        }

        let report = self.context.apply(repo, plan)?;

        println!(
            "Issue lifecycle synchronized: {} action(s), {} issue(s) reopened, {} label(s) removed, {} label(s) already absent, {} action(s) skipped after deletion.",
            report.processed(),
            report.reopened_issues(),
            report.removed_labels(),
            report.already_absent_labels(),
            report.deleted_issue_actions(),
        );

        Ok(())
    }
}
