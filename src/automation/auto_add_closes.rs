use crate::automation::Command;
use crate::automation::CommandContext;
use crate::defaults::AUTO_ADD_CLOSES_HELP;
use crate::scan::ScanLoader;

const AUTO_CLOSES_START: &str = "<!-- auto-closes:start -->";
const AUTO_CLOSES_END: &str = "<!-- auto-closes:end -->";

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
        let pr_number = self.context.args().pr_number().map_err(|e| e.to_string())?;
        let repo = self.context.args().repo().map_err(|e| e.to_string())?;

        let scan_cache = ScanLoader::load(self.context.args())?;

        if let Some(pr) = scan_cache.pull_request(pr_number) {
            if !pr.metadata().is_open() {
                println!("PR #{} is not open; skipping.", pr_number);
                return Ok(());
            }

            if !pr.targets_dev() {
                println!("PR #{} does not target dev; skipping.", pr_number);
                return Ok(());
            }

            if pr.part_of_refs().is_empty() {
                println!(
                    "PR #{}: no Part of refs detected; nothing to enrich.",
                    pr_number
                );
                return Ok(());
            }

            let closes = pr
                .part_of_refs()
                .iter()
                .filter_map(|reference| reference.strip_prefix('#'))
                .filter_map(|number| number.parse::<u64>().ok())
                .filter(|number| {
                    let Some(issue) = scan_cache.issue(*number) else {
                        return false;
                    };

                    let Some(author) = pr.metadata().author() else {
                        return false;
                    };

                    let assignees = issue.metadata().assignees();

                    assignees.len() == 1 && assignees[0] == author
                })
                .collect::<Vec<_>>();

            if closes.is_empty() {
                println!(
                    "PR #{}: no qualifying single-assignee issue found; nothing to enrich.",
                    pr_number,
                );

                return Ok(());
            }

            let managed = format!(
                "{AUTO_CLOSES_START}\n### Auto-managed Issue Closures\n{}{AUTO_CLOSES_END}",
                closes
                    .iter()
                    .map(|issue| { format!("Closes #{issue}\n") },)
                    .collect::<String>(),
            );

            let current = pr.body();

            let updated = match (
                current.find(AUTO_CLOSES_START),
                current.find(AUTO_CLOSES_END),
            ) {
                (Some(start), Some(end)) if end >= start => {
                    let end = end + AUTO_CLOSES_END.len();

                    format!("{}{}{}", &current[..start], managed, &current[end..],)
                }

                (None, None) if current.trim().is_empty() => managed,

                (None, None) => {
                    format!("{}\n\n{}", current.trim_end(), managed,)
                }

                _ => {
                    return Err(
                        "PR body contains an incomplete auto-closes managed block; refusing to overwrite it."
                            .to_string(),
                    );
                }
            };

            if updated == current {
                println!("PR #{}: body already up-to-date.", pr_number,);

                return Ok(());
            }

            self.context
                .github()
                .update_pull_request_body(&repo, pr_number, &updated)?;

            println!(
                "PR #{}: updated body with auto-managed Closes refs.",
                pr_number
            );
        } else {
            println!("PR #{} not found in scan cache.", pr_number);
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        AUTO_ADD_CLOSES_HELP
    }
}
