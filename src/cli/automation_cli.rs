use std::process;

use crate::automation::{Command, CommandContext};
use crate::cli::CommandArgs;
use crate::constants::{FLAG_HELP, FLAG_HELP_SHORT};
use crate::defaults::CREATE_PULL_REQUEST;
use crate::defaults::DONE_IN_DEV_STATUS;
use crate::defaults::HIERARCHY;
use crate::defaults::RECONCILE_HIERARCHY;
use crate::defaults::RECONCILE_ISSUE;
use crate::defaults::RECONCILE_PULL_REQUEST;
use crate::defaults::SYNC_ISSUE_PARENT;
use crate::defaults::{
    AUTO_ADD_CLOSES, AUTOMATION_BRANCH, CLOSURE_NEUTRALIZER, CLOSURE_NEUTRALIZER_REEVALUATE,
    CLOSURE_NEUTRALIZER_SKIP_CHECK, DIRECTIVE_CONFLICT_GUARD, GENERATE_PR_DESCRIPTION,
    GUARD_PR_BODY_CONTRACT, HELP, IDENTITY_LINK, REFRESH_PR_VALIDATION, REOPEN_ON_DEV,
    RESOLVE_PR_BODY_CONTEXT, RESOLVE_WORKFLOW_RUN_PR, SCAN,
};
use crate::defaults::{MERGE_SYNC_PULL_REQUEST, SYNC};
use crate::defaults::{RECONCILE_MILESTONES, RESUME_HIERARCHY};
use crate::defaults::{SYNC_BRANCH, SYNC_PULL_REQUEST, VALIDATE_MAIN_PR_SOURCE};

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

pub(crate) struct AutomationCli {
    context: CommandContext,
}

impl AutomationCli {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            context: CommandContext::new(args),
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
        use crate::automation::AutoAddCloses;
        use crate::automation::BodyContract;
        use crate::automation::ClosureNeutralizer;
        use crate::automation::CreatePullRequest;
        use crate::automation::DirectiveConflictGuard;
        use crate::automation::DoneInDevStatus;
        use crate::automation::HierarchyReport;
        use crate::automation::IdentityLink;
        use crate::automation::IssueReopenOnDev;
        use crate::automation::MergeSyncPullRequest;
        use crate::automation::ReconcileHierarchy;
        use crate::automation::ReconcileIssue;
        use crate::automation::ReconcilePullRequest;
        use crate::automation::RefreshPrValidation;
        use crate::automation::RepoScanner;
        use crate::automation::ResolveWorkflowRunPr;
        use crate::automation::Sync;
        use crate::automation::SyncBranch;
        use crate::automation::SyncIssueParent;
        use crate::automation::SyncPullRequest;
        use crate::automation::ValidateMainPrSource;
        use crate::automation::{ReconcileMilestones, ResumeHierarchy};

        match name {
            CLOSURE_NEUTRALIZER
            | CLOSURE_NEUTRALIZER_REEVALUATE
            | CLOSURE_NEUTRALIZER_SKIP_CHECK => Some(Box::new(ClosureNeutralizer::new(context))),
            DIRECTIVE_CONFLICT_GUARD => Some(Box::new(DirectiveConflictGuard::new(context))),
            GENERATE_PR_DESCRIPTION | GUARD_PR_BODY_CONTRACT | RESOLVE_PR_BODY_CONTEXT => {
                Some(Box::new(BodyContract::new(context)))
            }
            DONE_IN_DEV_STATUS => Some(Box::new(DoneInDevStatus::new(context))),
            REOPEN_ON_DEV => Some(Box::new(IssueReopenOnDev::new(context))),
            REFRESH_PR_VALIDATION => Some(Box::new(RefreshPrValidation::new(context))),
            RESOLVE_WORKFLOW_RUN_PR => Some(Box::new(ResolveWorkflowRunPr::new(context))),
            CREATE_PULL_REQUEST => Some(Box::new(CreatePullRequest::new(context))),
            HIERARCHY => Some(Box::new(HierarchyReport::new(context))),
            RECONCILE_HIERARCHY => Some(Box::new(ReconcileHierarchy::new(context))),
            SYNC_ISSUE_PARENT => Some(Box::new(SyncIssueParent::new(context))),
            RECONCILE_MILESTONES => Some(Box::new(ReconcileMilestones::new(context))),
            RESUME_HIERARCHY => Some(Box::new(ResumeHierarchy::new(context))),
            RECONCILE_ISSUE => Some(Box::new(ReconcileIssue::new(context))),
            RECONCILE_PULL_REQUEST => Some(Box::new(ReconcilePullRequest::new(context))),
            SCAN => Some(Box::new(RepoScanner::new(context))),
            SYNC => Some(Box::new(Sync::new(context))),
            MERGE_SYNC_PULL_REQUEST => Some(Box::new(MergeSyncPullRequest::new(context))),
            SYNC_BRANCH => Some(Box::new(SyncBranch::new(context))),
            SYNC_PULL_REQUEST => Some(Box::new(SyncPullRequest::new(context))),
            VALIDATE_MAIN_PR_SOURCE => Some(Box::new(ValidateMainPrSource::new(context))),
            AUTO_ADD_CLOSES => Some(Box::new(AutoAddCloses::new(context))),
            IDENTITY_LINK => Some(Box::new(IdentityLink::new(context))),
            _ => None,
        }
    }

    fn print_help(&self) {
        println!("Usage: automation <subcommand> [options]");
        println!();
        println!("Available subcommands:");
        println!("  {HIERARCHY}    Inspect issue hierarchy and milestone progress");
        println!("  {RECONCILE_HIERARCHY}    Reconcile parent and dependency states");
        println!("  {SYNC_ISSUE_PARENT}    Create a missing native issue parent link");
        println!("  {RECONCILE_MILESTONES}    Reconcile completed milestones");
        println!("  {RESUME_HIERARCHY}    Resume pending hierarchy reconciliation");
        println!("  {RECONCILE_ISSUE}    Reconcile an issue event and affected pull requests");
        println!("  {RECONCILE_PULL_REQUEST}    Reconcile a pull request and its issues");
        println!("  {SYNC}    Synchronize branches through a managed pull request");
        println!("  {MERGE_SYNC_PULL_REQUEST}    Merge or schedule a synchronization PR");
        println!("  {SYNC_BRANCH}    Synchronize a technical branch");
        println!("  {SYNC_PULL_REQUEST}    Create or synchronize the technical PR");
        println!("  {VALIDATE_MAIN_PR_SOURCE}    Validate a main pull request source");
        println!("  {CREATE_PULL_REQUEST}    Create or synchronize a pull request");
        println!("  {REFRESH_PR_VALIDATION}    Refresh the validation gate of a pull request");
        println!("  {RESOLVE_WORKFLOW_RUN_PR}    Resolve a workflow run pull request");
        println!("  {CLOSURE_NEUTRALIZER}    Neutralize invalid closure refs");
        println!("  {CLOSURE_NEUTRALIZER_REEVALUATE}    Re-evaluate refs after issue edits");
        println!(
            "  {CLOSURE_NEUTRALIZER_SKIP_CHECK}    Decide whether body edit rerun can be skipped"
        );
        println!("  {DIRECTIVE_CONFLICT_GUARD}    Guard Closes/Reopen conflicts in a PR");
        println!("  {GENERATE_PR_DESCRIPTION}    Generate or write the PR body contract");
        println!("  {GUARD_PR_BODY_CONTRACT}    Fail if the PR body is out of sync");
        println!("  {DONE_IN_DEV_STATUS}    Synchronize issue development status labels");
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
