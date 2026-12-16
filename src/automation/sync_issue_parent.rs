use crate::actions::ActionPlan;
use crate::automation::{CommandContext, ParentLinkPlanner, RepoScanner};
use crate::commands::Command;
use crate::defaults::SYNC_ISSUE_PARENT_HELP;
use crate::forges::ForgeConfig;

pub(crate) struct SyncIssueParent<'a> {
    context: &'a CommandContext,
}

impl<'a> SyncIssueParent<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for SyncIssueParent<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let child = args.resolve_issue_number()?;

        if child == 0 {
            return Err("Issue number must be positive.".to_string());
        }

        let data = RepoScanner::new(self.context).collect()?;

        let issue = data
            .issue(child)
            .ok_or_else(|| format!("Issue #{child} is unavailable."))?;

        let declaration = issue.relationships().parent();

        if declaration.is_invalid() || declaration == crate::records::IssueParent::Unspecified {
            return Err(format!("Issue #{child} has an invalid parent declaration."));
        }

        if issue.relationships().active_parent().is_none() {
            println!("Issue #{child} requires no native parent creation.");

            return Ok(());
        }

        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;

        let Some(native) = forge
            .native_hierarchy(&repo)
            .map_err(|error| error.to_string())?
        else {
            println!("Native parent linking is unavailable. Declared relationships are preserved.");

            return Ok(());
        };

        let mut plan = ActionPlan::new();

        ParentLinkPlanner::schedule(child, data.issues(), &native, &mut plan)?;

        if plan.is_empty() {
            println!("Issue #{child} already has the requested parent.");

            return Ok(());
        }

        crate::automation::HierarchyPolicy::authorize(
            &repo,
            data.issues(),
            &std::collections::BTreeSet::from([child]),
        )?;

        let report = self.context.apply(&repo, &plan)?;

        println!(
            "Issue #{child}: {} parent link(s) created, {} already present.",
            report.linked_parents(),
            report.existing_parents(),
        );

        Ok(())
    }

    fn help(&self) -> &'static str {
        SYNC_ISSUE_PARENT_HELP
    }
}
