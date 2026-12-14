use crate::actions::ActionPlan;
use crate::automation::Command;
use crate::automation::CommandContext;
use crate::defaults::AUTO_ADD_CLOSES_HELP;
use crate::directives::ManagedClosesBlock;
use crate::scan::ScanLoader;

pub(crate) struct AutoAddCloses<'a> {
    context: &'a CommandContext,
}

impl<'a> AutoAddCloses<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl<'a> Command for AutoAddCloses<'a> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let pr_number = args.resolve_item_number()?;
        let repo = args.resolve_repo()?;

        let scan_cache = ScanLoader::load(args)?;

        let Some(pr) = scan_cache.pull_request(pr_number) else {
            println!("PR #{pr_number} not found in scan cache.");
            return Ok(());
        };

        if !pr.metadata().is_open() {
            println!("PR #{pr_number} is not open; skipping.");
            return Ok(());
        }

        if !pr.targets_dev() {
            println!("PR #{pr_number} does not target dev; skipping.");
            return Ok(());
        }

        if pr.part_of_refs().is_empty() {
            println!("PR #{pr_number}: no Part of refs detected; nothing to enrich.");
            return Ok(());
        }

        let block = ManagedClosesBlock::for_pull_request(pr, |number| scan_cache.issue(number));
        if block.is_empty() {
            println!(
                "PR #{pr_number}: no qualifying single-assignee issue found; nothing to enrich."
            );
            return Ok(());
        }

        let updated = block.apply_to(pr.body())?;
        let mut plan = ActionPlan::new();

        plan.update_pull_request_body(pr_number, pr.body(), &updated);

        if plan.is_empty() {
            println!("PR #{pr_number}: body already up-to-date.");
            return Ok(());
        }

        self.context.apply(&repo, &plan)?;
        println!("PR #{pr_number}: updated body with auto-managed Closes refs.");

        Ok(())
    }

    fn help(&self) -> &'static str {
        AUTO_ADD_CLOSES_HELP
    }
}
