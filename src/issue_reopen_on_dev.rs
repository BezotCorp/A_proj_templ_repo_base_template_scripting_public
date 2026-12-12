use std::collections::BTreeSet;

use crate::automation_cli::Command;
use crate::automation_context::AutomationContext;
use crate::common_context::CommonContext;
use crate::defaults;
use crate::regex::REOPEN_REF_REGEX;

pub(crate) struct IssueReopenOnDev<'a> {
    context: &'a CommonContext,
}

impl<'a> IssueReopenOnDev<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl Command for IssueReopenOnDev<'_> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args.resolve_repo()?;
        let label = self
            .context
            .args
            .extract_flag_value("--label")
            .unwrap_or_else(|_| defaults::DONE_IN_DEV_LABEL.to_string());
        let automation = AutomationContext::load(&self.context.args)?;
        let item = automation.item()?;
        let item_number = automation.item_number();

        if item.base_branch != defaults::DEFAULT_DEVELOPMENT_BRANCH {
            println!(
                "PR #{item_number} targets {}; nothing to do.",
                item.base_branch
            );
            return Ok(());
        }

        let reopen_refs = collect_reopen_refs(&automation)?;
        let mut reopened = 0usize;
        let mut labels_removed = 0usize;

        for issue_number in reopen_refs {
            let Some(issue) = automation.issue(issue_number) else {
                println!(
                    "Issue #{issue_number} was referenced but is missing from scan/issues.ron."
                );
                continue;
            };

            if !issue.metadata.is_open {
                self.context.github.reopen_issue(&repo, issue_number)?;
                reopened += 1;
            }

            if issue
                .metadata
                .labels
                .iter()
                .any(|existing| existing == &label)
            {
                self.context
                    .github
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
        "Usage: automation reopen-on-dev --pr <number> [--repo <owner/repo>] [--label <label>] [--worktree <path>]\n\
         \n\
         Reads scan/*.ron from the local worktree or origin/automation-branch.\n\
         If the PR targets dev, every `reopen #N` reference in the PR title,\n\
         body, or PR commit messages reopens the issue and removes done-in-dev."
    }
}

fn collect_reopen_refs(context: &AutomationContext) -> Result<BTreeSet<u64>, String> {
    let payload = context.payload()?;
    let reopen_ref_regex = REOPEN_REF_REGEX
        .as_ref()
        .map_err(|error| format!("Reopen reference regex failed: {error}"))?;

    Ok(reopen_ref_regex
        .captures_iter(&payload)
        .filter_map(|capture| capture.get(1))
        .filter_map(|number| number.as_str().parse::<u64>().ok())
        .collect())
}
