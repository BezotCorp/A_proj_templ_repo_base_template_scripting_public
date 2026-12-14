use std::collections::BTreeSet;

use crate::actions::ActionPlan;
use crate::automation::{AutomationContext, Command, CommandContext};
use crate::constants::{FLAG_GH_LABEL, LABEL_DONE_IN_DEV, PATH_ISSUES};
use crate::defaults::{DEFAULT_DEVELOPMENT_BRANCH, ISSUE_REOPEN_ON_DEV_HELP};
use crate::regex::{REOPEN_REF_REGEX, captured_numbers, compiled};

pub(crate) struct IssueReopenOnDev<'a> {
    context: &'a CommandContext,
}

impl<'a> IssueReopenOnDev<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl IssueReopenOnDev<'_> {
    fn collect_reopen_refs(context: &AutomationContext) -> Result<BTreeSet<u64>, String> {
        let payload = context.item()?.payload();
        let regex = compiled(&REOPEN_REF_REGEX, "Reopen reference")?;

        Ok(captured_numbers(regex, &payload, 1))
    }
}

impl Command for IssueReopenOnDev<'_> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let label = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_LABEL)
            .unwrap_or_else(|_| LABEL_DONE_IN_DEV.to_string());
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let item_number = automation.item_number();

        if item.base_branch() != DEFAULT_DEVELOPMENT_BRANCH {
            println!(
                "PR #{item_number} targets {}; nothing to do.",
                item.base_branch()
            );
            return Ok(());
        }

        let reopen_refs = Self::collect_reopen_refs(&automation)?;
        let mut plan = ActionPlan::new();

        for issue_number in reopen_refs {
            let Some(issue) = automation.issue(issue_number) else {
                println!("Issue #{issue_number} was referenced but is missing from {PATH_ISSUES}.");
                continue;
            };

            if !issue.metadata().is_open() {
                plan.reopen_issue(issue_number);
            }

            if issue.metadata().has_label(&label) {
                plan.remove_issue_label(issue_number, &label);
            }
        }

        let report = self.context.apply(&repo, &plan)?;
        let reopened = report.reopened_issues();
        let labels_removed = report.removed_labels();

        println!(
            "Reopen-on-dev complete for PR #{item_number}: {reopened} issue(s) reopened, {labels_removed} label(s) removed."
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        ISSUE_REOPEN_ON_DEV_HELP
    }
}
