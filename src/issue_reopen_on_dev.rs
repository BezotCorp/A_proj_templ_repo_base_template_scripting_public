use std::collections::BTreeSet;

use crate::automation_context::AutomationContext;
use crate::command::Command;
use crate::common_context::CommonContext;
use crate::constants::{FLAG_GH_LABEL, LABEL_DONE_IN_DEV, PATH_ISSUES};
use crate::defaults::{DEFAULT_DEVELOPMENT_BRANCH, ISSUE_REOPEN_ON_DEV_HELP};
use crate::regex::REOPEN_REF_REGEX;

pub(crate) struct IssueReopenOnDev<'a> {
    context: &'a CommonContext,
}

impl<'a> IssueReopenOnDev<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl IssueReopenOnDev<'_> {
    fn collect_reopen_refs(context: &AutomationContext) -> Result<BTreeSet<u64>, String> {
        let payload = context.item()?.payload();
        let reopen_ref_regex = REOPEN_REF_REGEX
            .as_ref()
            .map_err(|error| format!("Reopen reference regex failed: {error}"))?;

        Ok(reopen_ref_regex
            .captures_iter(&payload)
            .filter_map(|capture| capture.get(1))
            .filter_map(|number| number.as_str().parse::<u64>().ok())
            .collect())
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
        let mut reopened = 0usize;
        let mut labels_removed = 0usize;

        for issue_number in reopen_refs {
            let Some(issue) = automation.issue(issue_number) else {
                println!("Issue #{issue_number} was referenced but is missing from {PATH_ISSUES}.");
                continue;
            };

            if !issue.metadata().is_open() {
                self.context.github().reopen_issue(&repo, issue_number)?;
                reopened += 1;
            }

            if issue.metadata().has_label(&label) {
                self.context
                    .github()
                    .remove_issue_label(&repo, issue_number, &label)?;
                labels_removed += 1;
            }
        }

        println!(
            "Reopen-on-dev complete for PR #{item_number}: {reopened} issue(s) reopened, {labels_removed} label(s) removed."
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        ISSUE_REOPEN_ON_DEV_HELP
    }
}
