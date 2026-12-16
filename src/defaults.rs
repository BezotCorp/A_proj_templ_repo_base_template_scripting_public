pub(crate) const DEFAULT_BRANCH: &str = "main";
pub(crate) const DEFAULT_DEVELOPMENT_BRANCH: &str = "dev";
pub(crate) const DEFAULT_REMOTE: &str = "origin";

pub(crate) const SYNC_MAIN_INTO_DEV: &str = "sync/main-into-dev";

pub(crate) const PREFIX_ISSUE_AND_PR: &str = "#";
pub(crate) const START_MARKER: &str = "<!-- directive-conflicts:start -->";
pub(crate) const END_MARKER: &str = "<!-- directive-conflicts:end -->";
pub(crate) const AUTO_CLOSES_START: &str = "<!-- auto-closes:start -->";
pub(crate) const AUTO_CLOSES_END: &str = "<!-- auto-closes:end -->";
pub(crate) const PARENT_STATUS_TITLE: &str = "### Parent Issue Status";

pub(crate) const RUSTFMT_COMMAND: &str = "rustfmt";

pub(crate) const ALL_CHILD_ISSUES_CLOSED_MESSAGE: &str =
    "All required child issues are closed. This parent can be closed.";
pub(crate) const SOME_CHILD_ISSUES_STILL_OPEN_MESSAGE: &str =
    "Some required child issues are still open:\n";
pub(crate) const GUARD_ACTION_PARENT_REOPENED_MESSAGE: &str =
    "\nGuard action: parent was reopened because required children are still open.";
pub(crate) const ALL_CHILD_ISSUES_CLOSED_AUTO_CLOSE_MESSAGE: &str =
    "All required child issues are closed. Auto-closed by parent-issue-guard.";
pub(crate) const BEGIN_MARKER_COMMENT: &str = "<!--";
pub(crate) const END_MARKER_COMMENT: &str = "-->";
pub(crate) const DIRECTIVE_CONFLICT_GUARD_EVALUATED: &str =
    "Directive conflict guard evaluated for PR #";
pub(crate) const UNABLE_TO_RESOLVE_BASE_HEAD_REFS: &str =
    "Unable to resolve base/head refs for PR #";
pub(crate) const AUTOMATION_BRANCH: &str = "automation-branch";
pub(crate) const GUARD_COMMENT_TITLE: &str = "### Directive Conflict Guard";
pub(crate) const NO_EXPLICIT_DECISION_REASON: &str =
    "Insufficient evidence to resolve conflicting intentions.";
pub(crate) const CLOSE_KEY: &str = "Closes";
pub(crate) const REOPEN_KEY: &str = "Reopen";

pub(crate) const DEFAULT_WORKTREE: &str = ".";
pub(crate) const DEFAULT_PER_PAGE: u32 = 100;
pub(crate) const PR_BODY_MAX_BYTES: usize = 60_000;
pub(crate) const CHANGE_FOOTPRINT_LIMIT: usize = 24;

pub(crate) const RESOLVE_PR_BODY_CONTEXT: &str = "resolve-pr-body-context";
pub(crate) const GENERATE_PR_DESCRIPTION: &str = "generate-pr-description";
pub(crate) const GUARD_PR_BODY_CONTRACT: &str = "guard-pr-body-contract";
pub(crate) const AUTOMATION: &str = "automation";
pub(crate) const HELP: &str = "help";
pub(crate) const CLOSURE_NEUTRALIZER: &str = "closure-neutralizer";
pub(crate) const CLOSURE_NEUTRALIZER_REEVALUATE: &str = "closure-neutralizer-reevaluate";
pub(crate) const CLOSURE_NEUTRALIZER_SKIP_CHECK: &str = "closure-neutralizer-skip-check";
pub(crate) const DIRECTIVE_CONFLICT_GUARD: &str = "directive-conflict-guard";
pub(crate) const DONE_IN_DEV_STATUS: &str = "done-in-dev-status";
pub(crate) const ON_DEV_MERGE: &str = "on-dev-merge";
pub(crate) const ON_ISSUE_CLOSED: &str = "on-issue-closed";
pub(crate) const DONE_IN_DEV_STATUS_HELP: &str = "Usage: automation done-in-dev-status --mode on-dev-merge --pr <number> [--repo <owner/repo>] [--label <label>]\n\
         Usage: automation done-in-dev-status --mode on-issue-closed --issue <number> [--repo <owner/repo>] [--label <label>]\n\
         \n\
         Mark open issues resolved by a merged development pull request.\n\
         Remove the development status label when an issue is closed.\n\
         Reads the repository automation scan before planning forge actions.";

pub(crate) const REOPEN_ON_DEV: &str = "reopen-on-dev";
pub(crate) const RECONCILE_ISSUE: &str = "reconcile-issue";
pub(crate) const FLAG_ISSUE_EVENT: &str = "--issue-event";
pub(crate) const FLAG_CHANGED_LABEL: &str = "--changed-label";
pub(crate) const RECONCILE_ISSUE_HELP: &str = "Usage: automation reconcile-issue --issue <number> --issue-event <event> [--enable-hierarchy] [--changed-label <label>] [--repo <owner/repo>] [--worktree <path>] [--label <label>]\n\
         \n\
         Supported events: opened, edited, reopened, closed, deleted, transferred, assigned, unassigned, labeled, unlabeled.\n\
         Refresh repository data and reconcile affected issue and pull request state.";

pub(crate) const RECONCILE_PULL_REQUEST: &str = "reconcile-pr";
pub(crate) const RECONCILE_PULL_REQUEST_HELP: &str = "Usage: automation reconcile-pr --pr <number> [--repo <owner/repo>] [--worktree <path>] [--label <label>] [--full] [--recover-directives] [--recover-closures]\n\
         \n\
         Collect repository data, resolve directives and reconcile the pull request.\n\
         Publish eligible description and issue mutations through a shared action plan.\n\
         Refresh the repository scan after mutations.";

pub(crate) const SCAN: &str = "scan";
pub(crate) const IDENTITY_LINK: &str = "identity-link";
pub(crate) const AUTO_ADD_CLOSES: &str = "auto-add-closes";
pub(crate) const BODY_CONTRACT_HELP: &str = "Usage:\n\
         automation resolve-pr-body-context --pr <number> [--base <branch>] [--head <branch>]\n\
         automation generate-pr-description --pr <number> [--repo <owner/repo>] [--write-pr]\n\
         automation guard-pr-body-contract --pr <number> [--repo <owner/repo>]";
pub(crate) const CLOSURE_NEUTRALIZER_HELP: &str = "Usage:\n\
         automation closure-neutralizer --pr <number> [--repo <owner/repo>]\n\
         automation closure-neutralizer-reevaluate --issue <number> [--repo <owner/repo>]\n\
         automation closure-neutralizer-skip-check --previous-body <text> --current-body <text>";
pub(crate) const AUTO_ADD_CLOSES_HELP: &str =
    "Usage: automation auto-add-closes --pr <number> [--repo <owner/repo>]";
pub(crate) const REPO_SCANNER_HELP: &str = "Usage: automation scan [--repo <owner/repo>] [--forge github|gitea] [--forge-url <url>] [--full] [--strict-identities]\n\
         \n\
         Collects issues, pull requests and commits and publishes them as RON files\n\
         on the automation-branch of the repository. The first run collects everything;\n\
         later runs only fetch what changed since the data already published.\n\
         \n\
         Contributors are stored as internal identifiers resolved through the central\n\
         identity registry (the private automation-data repository).\n\
         \n\
         Options:\n\
           --full                Rebuild everything from the forge instead of updating\n\
           --strict-identities   Never create identities: fail if an account is unknown\n\
                                 (use during forge migrations)\n\
         \n\
         Forge selection:\n\
           --forge / AUTOMATION_FORGE         explicit github | gitea override\n\
           --forge-url / AUTOMATION_FORGE_URL explicit instance URL override\n\
           otherwise the workflow runtime or local Git remote is detected automatically\n\
         \n\
         Environment variables:\n\
           AUTOMATION_FORGE_TOKEN   Token for the forge (or APP_GH_TOKEN / GITEA_TOKEN)\n\
           GH_REPO                  Repository in owner/repo format (fallback for --repo)\n\
           AUTOMATION_DATA_TOKEN    Token for the central data repository (or APP_GH_TOKEN)\n\
           AUTOMATION_DATA_REPO     Central data repository (default BezotCorp/automation-data)\n\
           AUTOMATION_DATA_BRANCH   Branch of the registry (default main)\n\
           AUTOMATION_DATA_URL      Base URL hosting it (default https://github.com)";
pub(crate) const IDENTITY_LINK_HELP: &str = "Usage: automation identity-link --internal-id <id> (--external-id <id> | --login <login>) [--forge github|gitea] [--forge-url <url>]\n\
         \n\
         Declares that an account of the selected forge (and instance) is the existing\n\
         internal identity <id>. Use it before migrating a project to another forge so that\n\
         known contributors keep their identity. A login is resolved to its numeric id\n\
         through the forge API; nothing is ever deduced from names or e-mail addresses.\n\
         Refuses to relink an account that already belongs to another identity.";
pub(crate) const DIRECTIVE_CONFLICT_GUARD_HELP: &str = "Usage: automation directive-conflict-guard --pr <number> [--repo <owner/repo>]\n\
         \n\
         Reads scan/*.ron from one revision of the repository's automation-branch.\n\
         Detects issues referenced by both Closes and Reopen in the PR\n\
         title, body, or PR commit messages. Writes a managed decision block\n\
         into the PR body and fails when conflicts remain unresolved.";
pub(crate) const ISSUE_REOPEN_ON_DEV_HELP: &str = "Usage: automation reopen-on-dev --pr <number> [--repo <owner/repo>] [--label <label>]\n\
         \n\
         Read the repository automation scan and evaluate development PR directives.\n\
         Reopen referenced issues when necessary and remove their development status label.\n\
         Rejected directives are ignored. Unresolved conflicts require an explicit decision.";

pub(crate) const FLAG_VALUE_REQUIRED: &str = "flag requires a value";
pub(crate) const FLAG_REQUIRED: &str = "flag is required";
pub(crate) const MISSING_REPOSITORY: &str =
    "Missing repository. Use --repo or GH_REPO/GITHUB_REPOSITORY.";
pub(crate) const INVALID_PR_NUMBER: &str = "Invalid PR number";
pub(crate) const MISSING_ISSUE_NUMBER: &str = "Missing issue number. Use --issue <number>.";
pub(crate) const MISSING_PR_NUMBER: &str = "Missing PR number. Use --pr <number>.";

pub(crate) const PR_BODY_MISMATCH: &str = "PR body contract mismatch after auto-sync.";
pub(crate) const BREAKING_CHANGE_GATE: &str = "### Validation Gate\n\n- Breaking change";
pub(crate) const NO_BREAKING_CHANGE_GATE: &str = "### Validation Gate\n\n- No breaking change";
pub(crate) const CLOSED_ISSUES_HEADING: &str = "#### Closes";
pub(crate) const REOPENED_ISSUES_HEADING: &str = "#### Reopen";
pub(crate) const NO_KEY_CHANGES: &str = "- No significant items detected.";
pub(crate) const NO_CHANGED_FILES: &str = "- No changed files detected for this branch range.";
pub(crate) const MERGE_PR_PREFIX: &str = "Merge pull request #";

pub(crate) const DIRECTIVE_DECISIONS_HEADING: &str = "#### Directive decisions";
pub(crate) const RESOLVED_DECISIONS_HEADING: &str = "##### Resolved conflicts";
pub(crate) const UNRESOLVED_CONFLICTS_HEADING: &str = "##### Unresolved conflicts (merge blocked)";
pub(crate) const DECISION_FORMAT_HEADING: &str = "Required decision format:";
pub(crate) const CLOSE_DECISION_EXAMPLE: &str = "- `Directive Decision: #<issue> => close`";
pub(crate) const REOPEN_DECISION_EXAMPLE: &str = "- `Directive Decision: #<issue> => reopen`";

pub(crate) const MISSING_LABEL_REASON: &str = "label issue-required-missing is set on issue";

pub(crate) const AUTO_CLOSES_UPDATED_BODY: &str = "Updated body with auto-managed Closes refs.";
pub(crate) const GUARD_UNRESOLVED_MESSAGE: &str =
    "Unresolved Closes/Reopen conflicts detected. Add explicit directive decisions in PR body.";
pub(crate) const GUARD_RESOLVED_MESSAGE: &str = "Directive conflicts resolved using developer decisions, commit ancestry or recorded issue state.";
pub(crate) const NEUTRALIZATION_HEADING: &str = "### Closure Neutralization Status";
pub(crate) const NO_NEUTRALIZATION_MESSAGE: &str =
    "No non-compliant closure refs detected. No neutralization applied.";
pub(crate) const NEUTRALIZATION_MESSAGE: &str =
    "Non-compliant issue references were neutralized to prevent incorrect auto-close.";
pub(crate) const RESTORE_AUTO_CLOSE_HELP: &str = "\nHow to restore standard auto-close:\n- Fix issue required fields/title contract if applicable.\n- Remove or adjust `Reopen #...` for issues that should close now.\n- Remove `rejected` from closure lines in the PR body.";

pub(crate) const REFRESH_PR_VALIDATION: &str = "refresh-pr-validation";
pub(crate) const RESOLVE_WORKFLOW_RUN_PR: &str = "resolve-workflow-run-pr";

pub(crate) const REFRESH_PR_VALIDATION_HELP: &str = "Usage: automation refresh-pr-validation --pr <number> [--repo <owner/repo>] [--worktree <path>]";

pub(crate) const RESOLVE_WORKFLOW_RUN_PR_HELP: &str =
    "Usage: automation resolve-workflow-run-pr [--event-path <path>]";

pub(crate) const CREATE_PULL_REQUEST: &str = "create-pull-request";

pub(crate) const CREATE_PULL_REQUEST_HELP: &str = "Usage: automation create-pull-request [--head <branch>] [--base <branch>] [--title <title>] [--expected-head <sha>] [--allow-to-merge] [--repo <owner/repo>] [--forge github|gitea] [--forge-url <url>] [--remote <name>]\n\
         \n\
         Ensure that the resolved source branch has a pull request.\n\
         Workflow runs automatically resolve their forge, repository and source branch.\n\
         Local runs resolve Git remotes and the current branch; an interactive terminal asks only when multiple valid choices remain.\n\
         Explicit flags always override detected context.\n\
         Pull requests are created as drafts by default.\n\
         --allow-to-merge creates a ready pull request or promotes an existing draft.";

pub(crate) const AUTOMATED_PULL_REQUEST_LABEL: &str = "pull-request";

pub(crate) const PULL_REQUEST_BOOTSTRAP_BODY: &str = "<!-- automation:pull-request-bootstrap -->\n\n     This pull request was created automatically from a branch published on the forge.";

pub(crate) const SYNC_BRANCH: &str = "sync-branch";
pub(crate) const SYNC_PULL_REQUEST: &str = "sync-pull-request";
pub(crate) const VALIDATE_MAIN_PR_SOURCE: &str = "validate-main-pr-source";

pub(crate) const SYNC_AUTOMATION_LABEL: &str = "automation";
pub(crate) const HOTFIX_BRANCH_PREFIX: &str = "hotfix/";

pub(crate) const SYNC_BRANCH_HELP: &str = "Usage: automation sync-branch [--repo <owner/repo>] [--source-branch <branch>] [--target-branch <branch>] [--sync-branch <branch>]";

pub(crate) const SYNC_PULL_REQUEST_HELP: &str = "Usage: automation sync-pull-request [--repo <owner/repo>] [--source-branch <branch>] [--target-branch <branch>] [--sync-branch <branch>] [--worktree <path>]";

pub(crate) const VALIDATE_MAIN_PR_SOURCE_HELP: &str =
    "Usage: automation validate-main-pr-source --head-ref <branch>";

pub(crate) const SYNC: &str = "sync";
pub(crate) const MERGE_SYNC_PULL_REQUEST: &str = "merge-sync-pull-request";

pub(crate) const SYNC_HELP: &str = "Usage: automation sync [--repo <owner/repo>] [--source-branch <branch>] [--target-branch <branch>] [--sync-branch <branch>] [--worktree <path>]";

pub(crate) const MERGE_SYNC_PULL_REQUEST_HELP: &str = "Usage: automation merge-sync-pull-request [--repo <owner/repo>] [--pr-number <number>] [--source-branch <branch>] [--target-branch <branch>] [--sync-branch <branch>]";

pub(crate) const GUARD_CLEARED_MESSAGE: &str =
    "No conflicting issue directives remain in the current pull request.";

pub(crate) const FLAG_RECOVER_DIRECTIVES: &str = "--recover-directives";
pub(crate) const FLAG_RECOVER_CLOSURES: &str = "--recover-closures";

pub(crate) const UNAVAILABLE_ISSUE_REASON: &str =
    "issue unavailable in the current repository scan, eligibility cannot be verified";

pub(crate) const UNAVAILABLE_CLOSURE_MESSAGE: &str =
    "Some closure references could not be verified against the current repository scan.";

pub(crate) const HIERARCHY: &str = "hierarchy";
pub(crate) const FLAG_STRICT_HIERARCHY: &str = "--strict-hierarchy";
pub(crate) const HIERARCHY_HELP: &str = "Usage: automation hierarchy [--repo <owner/repo>] [--native] [--strict-hierarchy]\n\
Inspect collected issue relationships, parent progress and milestone consistency.";

pub(crate) const FLAG_NATIVE_HIERARCHY: &str = "--native";

pub(crate) const SYNC_ISSUE_PARENT: &str = "sync-issue-parent";
pub(crate) const SYNC_ISSUE_PARENT_HELP: &str = "Usage: automation sync-issue-parent --issue <number> [--repo <owner/repo>]\n\
Create a validated missing native parent relationship without replacing an existing parent.";

pub(crate) const RECONCILE_HIERARCHY: &str = "reconcile-hierarchy";
pub(crate) const FLAG_ENABLE_HIERARCHY: &str = "--enable-hierarchy";
pub(crate) const FLAG_HIERARCHY_PREVIEW: &str = "--preview";
pub(crate) const RECONCILE_HIERARCHY_HELP: &str = "Usage: automation reconcile-hierarchy --issue <number> [--repo <owner/repo>] [--label <label>] [--preview]\n\
Reconcile affected parent issues and functional dependencies.";

pub(crate) const RECONCILE_MILESTONES: &str = "reconcile-milestones";
pub(crate) const RECONCILE_MILESTONES_HELP: &str = "Usage: automation reconcile-milestones [--repo <owner/repo>] [--preview]\n\
     Verify completed milestones and close eligible non-empty milestones.";

pub(crate) const RESUME_HIERARCHY: &str = "resume-hierarchy";
pub(crate) const RESUME_HIERARCHY_HELP: &str = "Usage: automation resume-hierarchy [--repo <owner/repo>] [--preview]\n\
     Resume pending hierarchy reconciliation after an interrupted execution.";
