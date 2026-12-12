use std::process;

use crate::{commands::CommandArgs, common_context::CommonContext};

// ---------------------------------------------------------------------------
// Trait
// ---------------------------------------------------------------------------

pub(crate) trait Command {
    fn run(&self) -> Result<(), String>;
    fn help(&self) -> &'static str;
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

pub(crate) struct AutomationCli {
    args: CommandArgs,
}

impl AutomationCli {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self { args }
    }

    pub(crate) fn handle_subcommand(&self, subcommand: &str) {
        let context = CommonContext::new(self.args.clone());

        match subcommand {
            "" | "help" | "--help" | "-h" => {
                self.print_help();
            }
            name => {
                let Some(command) = self.resolve(name, &context) else {
                    eprintln!("Unknown automation subcommand: {name}");
                    eprintln!("Run 'automation help' for available commands.");
                    process::exit(1);
                };

                if self.args.has_flag("--help") || self.args.has_flag("-h") {
                    println!("{}", command.help());
                    return;
                }

                if let Err(error) = command.run() {
                    eprintln!("{error}");
                    process::exit(1);
                }
            }
        }
    }

    /// Map a subcommand name to its implementation.
    ///
    /// Returns `None` for unknown subcommands.
    fn resolve<'a>(&self, name: &str, context: &'a CommonContext) -> Option<Box<dyn Command + 'a>> {
        // Import commands locally to keep this function readable.
        use crate::auto_add_closes::AutoAddCloses;
        use crate::body_contract::BodyContract;
        use crate::closure_neutralizer::ClosureNeutralizer;
        use crate::directive_conflict_guard::DirectiveConflictGuard;
        use crate::issue_reopen_on_dev::IssueReopenOnDev;
        use crate::repo_scanner::RepoScanner;

        match name {
            "closure-neutralizer" => Some(Box::new(ClosureNeutralizer::new(context))),
            "closure-neutralizer-reevaluate" => Some(Box::new(ClosureNeutralizer::new(context))),
            "closure-neutralizer-skip-check" => Some(Box::new(ClosureNeutralizer::new(context))),
            "directive-conflict-guard" => Some(Box::new(DirectiveConflictGuard::new(context))),
            "generate-pr-description" => Some(Box::new(BodyContract::new(context))),
            "guard-pr-body-contract" => Some(Box::new(BodyContract::new(context))),
            "reopen-on-dev" => Some(Box::new(IssueReopenOnDev::new(context))),
            "resolve-pr-body-context" => Some(Box::new(BodyContract::new(context))),
            "scan" => Some(Box::new(RepoScanner::new(context))),
            "auto-add-closes" => Some(Box::new(AutoAddCloses::new(context))),
            _ => None,
        }
    }

    fn print_help(&self) {
        println!("Usage: automation <subcommand> [options]");
        println!();
        println!("Available subcommands:");
        println!("  closure-neutralizer    Neutralize invalid closure refs");
        println!("  closure-neutralizer-reevaluate    Re-evaluate refs after issue edits");
        println!(
            "  closure-neutralizer-skip-check    Decide whether body edit rerun can be skipped"
        );
        println!("  directive-conflict-guard    Guard Closes/Reopen conflicts in a PR");
        println!("  generate-pr-description    Generate or write the PR body contract");
        println!("  guard-pr-body-contract    Fail if the PR body is out of sync");
        println!("  reopen-on-dev    Reopen issues referenced by a PR targeting dev");
        println!("  resolve-pr-body-context    Resolve body sync context for GitHub Actions");
        println!("  scan    Fetch repo data and publish RON files to automation-branch");
        println!();
        println!("Run 'automation <subcommand> --help' for subcommand-specific usage.");
    }
}
