use std::process;

use crate::constants::{FLAG_HELP, FLAG_HELP_SHORT};
use crate::defaults::{
    AUTO_ADD_CLOSES, AUTOMATION_BRANCH, CLOSURE_NEUTRALIZER, CLOSURE_NEUTRALIZER_REEVALUATE,
    CLOSURE_NEUTRALIZER_SKIP_CHECK, DIRECTIVE_CONFLICT_GUARD, GENERATE_PR_DESCRIPTION,
    GUARD_PR_BODY_CONTRACT, HELP, IDENTITY_LINK, REOPEN_ON_DEV, RESOLVE_PR_BODY_CONTEXT, SCAN,
};
use crate::{command::Command, commands::CommandArgs, common_context::CommonContext};

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

pub(crate) struct AutomationCli {
    context: CommonContext,
}

impl AutomationCli {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            context: CommonContext::new(args),
        }
    }

    pub(crate) fn handle_subcommand(&self) {
        match self.context.args().subcommand() {
            "" | HELP | FLAG_HELP | FLAG_HELP_SHORT => {
                self.print_help();
            }
            name => {
                let Some(command) = self.resolve(name) else {
                    eprintln!("Unknown automation subcommand: {name}");
                    eprintln!("Run 'automation help' for available commands.");
                    process::exit(1);
                };

                if self.context.args().has_flag(FLAG_HELP)
                    || self.context.args().has_flag(FLAG_HELP_SHORT)
                {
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
    fn resolve(&self, name: &str) -> Option<Box<dyn Command + '_>> {
        let context = &self.context;
        // Import commands locally to keep this function readable.
        use crate::auto_add_closes::AutoAddCloses;
        use crate::body_contract::BodyContract;
        use crate::closure_neutralizer::ClosureNeutralizer;
        use crate::directive_conflict_guard::DirectiveConflictGuard;
        use crate::identity_link::IdentityLink;
        use crate::issue_reopen_on_dev::IssueReopenOnDev;
        use crate::repo_scanner::RepoScanner;

        match name {
            CLOSURE_NEUTRALIZER
            | CLOSURE_NEUTRALIZER_REEVALUATE
            | CLOSURE_NEUTRALIZER_SKIP_CHECK => Some(Box::new(ClosureNeutralizer::new(context))),
            DIRECTIVE_CONFLICT_GUARD => Some(Box::new(DirectiveConflictGuard::new(context))),
            GENERATE_PR_DESCRIPTION | GUARD_PR_BODY_CONTRACT | RESOLVE_PR_BODY_CONTEXT => {
                Some(Box::new(BodyContract::new(context)))
            }
            REOPEN_ON_DEV => Some(Box::new(IssueReopenOnDev::new(context))),
            SCAN => Some(Box::new(RepoScanner::new(context))),
            AUTO_ADD_CLOSES => Some(Box::new(AutoAddCloses::new(context))),
            IDENTITY_LINK => Some(Box::new(IdentityLink::new(context))),
            _ => None,
        }
    }

    fn print_help(&self) {
        println!("Usage: automation <subcommand> [options]");
        println!();
        println!("Available subcommands:");
        println!("  {CLOSURE_NEUTRALIZER}    Neutralize invalid closure refs");
        println!("  {CLOSURE_NEUTRALIZER_REEVALUATE}    Re-evaluate refs after issue edits");
        println!(
            "  {CLOSURE_NEUTRALIZER_SKIP_CHECK}    Decide whether body edit rerun can be skipped"
        );
        println!("  {DIRECTIVE_CONFLICT_GUARD}    Guard Closes/Reopen conflicts in a PR");
        println!("  {GENERATE_PR_DESCRIPTION}    Generate or write the PR body contract");
        println!("  {GUARD_PR_BODY_CONTRACT}    Fail if the PR body is out of sync");
        println!("  {REOPEN_ON_DEV}    Reopen issues referenced by a PR targeting dev");
        println!("  {RESOLVE_PR_BODY_CONTEXT}    Resolve body sync context for GitHub Actions");
        println!("  {IDENTITY_LINK}    Link a forge account to an existing internal identity");
        println!(
            "  {SCAN}    Collect repo data incrementally and publish RON files to {AUTOMATION_BRANCH}"
        );
        println!();
        println!("Run 'automation <subcommand> --help' for subcommand-specific usage.");
    }
}
