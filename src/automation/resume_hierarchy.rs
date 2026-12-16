use crate::automation::{CommandContext, HierarchyOrchestrator, RepoScanner};
use crate::commands::Command;
use crate::defaults::{FLAG_HIERARCHY_PREVIEW, RESUME_HIERARCHY_HELP};

pub(crate) struct ResumeHierarchy<'a> {
    context: &'a CommandContext,
}

impl<'a> ResumeHierarchy<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for ResumeHierarchy<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let scanner = RepoScanner::new(self.context);
        let (data, pending) = scanner.collect_for_issue(false, None)?;

        if pending.is_empty() {
            println!("No pending hierarchy reconciliation.");
            return Ok(());
        }

        println!("Pending hierarchy sources: {:?}", pending.numbers());

        if args.has_flag(FLAG_HIERARCHY_PREVIEW) {
            println!("Pending hierarchy preview completed.");
            return Ok(());
        }

        HierarchyOrchestrator::new(self.context).reconcile(&repo, &data, &pending)
    }

    fn help(&self) -> &'static str {
        RESUME_HIERARCHY_HELP
    }
}
