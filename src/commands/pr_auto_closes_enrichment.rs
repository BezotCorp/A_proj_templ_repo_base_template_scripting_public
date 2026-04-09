use crate::commands::{CommandArgs, GitCli, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine};

pub(crate) struct PrAutoClosesEnrichment {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
}

impl PrAutoClosesEnrichment {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }

    pub(crate) fn run(&self) -> Result<(), String> {
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;
        let pr_number = &context.pr_number;

        if self
            .github
            .read_pull_request_field(&context.repo, pr_number, "state")?
            != "OPEN"
        {
            println!("PR #{} is not open; skipping.", pr_number);
            return Ok(());
        }

        if context.target_branch != "dev" {
            println!("PR #{} does not target dev; skipping.", pr_number);
            return Ok(());
        }

        let payload = context.payload();
        let has_part_of_refs = payload
            .lines()
            .any(|line| line.to_ascii_lowercase().contains("part of"));

        if !has_part_of_refs {
            println!(
                "PR #{}: no Part of refs detected; nothing to enrich.",
                pr_number
            );
            return Ok(());
        }

        let plan = PrSyncEngine::build_auto_closes_enrichment_plan(&context, &self.github)?;
        if plan.next_body.is_none() {
            println!(
                "PR #{}: no qualifying single-assignee issue found; nothing to enrich.",
                pr_number
            );
            return Ok(());
        }

        PrSyncApply::apply(&self.github, &context, &plan)?;
        println!(
            "PR #{}: updated body with auto-managed Closes refs.",
            pr_number
        );
        Ok(())
    }
}
