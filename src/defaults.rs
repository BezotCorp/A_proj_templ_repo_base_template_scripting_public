#![allow(dead_code)]

pub(crate) const DEFAULT_BRANCH: &str = "main";
pub(crate) const DEFAULT_DEVELOPMENT_BRANCH: &str = "dev";
pub(crate) const DEFAULT_REMOTE: &str = "origin";
pub(crate) const KEY_GITHUB_ENV: &str = "GITHUB_ENV";
pub(crate) const FLAG_SOURCE_BRANCH: &str = "--source-branch";
pub(crate) const FLAG_TARGET_BRANCH: &str = "--target-branch";
pub(crate) const FLAG_SYNC_BRANCH: &str = "--sync-branch";
pub(crate) const FLAG_PR_NUMBER: &str = "--pr-number";
pub(crate) const FLAG_GH_BASE: &str = "--base";
pub(crate) const FLAG_GH_HEAD: &str = "--head";
pub(crate) const FLAG_GH_TITLE: &str = "--title";
pub(crate) const FLAG_GH_WORKTREE: &str = "--worktree";
pub(crate) const FLAG_GH_LABELS: &str = "--labels";
pub(crate) const FLAG_GH_LABEL: &str = "--label";
pub(crate) const FLAG_GH_BODY: &str = "--body";
pub(crate) const FLAG_GH_REPO: &str = "--repo";
pub(crate) const SYNC_MAIN_INTO_DEV: &str = "sync/main-into-dev";
pub(crate) const GIT_COMMAND: &str = "git";
pub(crate) const GITHUB_COMMAND: &str = "gh";
pub(crate) const RUSTFMT_COMMAND: &str = "rustfmt";
pub(crate) const PREFIX_ISSUE_AND_PR: &str = "#";
pub(crate) const START_MARKER: &str = "<!-- directive-conflicts:start -->";
pub(crate) const END_MARKER: &str = "<!-- directive-conflicts:end -->";
pub(crate) const AUTO_CLOSES_START: &str = "<!-- auto-closes:start -->";
pub(crate) const AUTO_CLOSES_END: &str = "<!-- auto-closes:end -->";
pub(crate) const PARENT_STATUS_TITLE: &str = "### Parent Issue Status";
pub(crate) const DONE_IN_DEV_LABEL: &str = "done-in-dev";
pub(crate) const RUST_CARGO_TOML: &str = "Cargo.toml";
pub(crate) const RUST_CARGO_LOCK: &str = "Cargo.lock";
pub(crate) const ENV_GH_REPO: &str = "GH_REPO";
pub(crate) const FLAG_GH_ISSUE: &str = "--issue";
pub(crate) const FLAG_GIT_NAME_ONLY: &str = "--name-only";
pub(crate) const REQUIRED_MISSING_LABEL: &str = "issue-required-missing";
pub(crate) const AUTOMATION_FAILED_LABEL: &str = "automation-failed";
pub(crate) const FLAG_GH_PREVIOUS_BODY: &str = "--previous-body";
pub(crate) const FLAG_GH_CURRENT_BODY: &str = "--current-body";
pub(crate) const FLAG_GH_MODE: &str = "--mode";
pub(crate) const FLAG_GH_CHILD: &str = "--child";
pub(crate) const FLAG_GH_STRICT_GUARD: &str = "--strict-guard";
pub(crate) const FLAG_GH_METHOD: &str = "--method";
pub(crate) const FLAG_GH_REMOVE_LABEL: &str = "--remove-label";
pub(crate) const FLAG_GH_PAGINATE: &str = "--paginate";
pub(crate) const FLAG_GH_ADD_LABEL: &str = "--add-label";
pub(crate) const FLAG_GH_COMMENT: &str = "--comment";
pub(crate) const FLAG_GH_REASON: &str = "--reason";
pub(crate) const FLAG_GH_MERGE: &str = "--merge";
pub(crate) const FLAG_GH_DELETE_BRANCH: &str = "--delete-branch";
pub(crate) const FLAG_GH_STATE: &str = "--state";
pub(crate) const GH_SUBCOMMAND_PR: &str = "pr";
pub(crate) const GH_PR_ACTION_EDIT: &str = "edit";
pub(crate) const GH_PR_ACTION_MERGE: &str = "merge";
pub(crate) const GH_SUBCOMMAND_ISSUE: &str = "issue";
pub(crate) const FLAG_GH_PR: &str = "--pr";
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
pub(crate) const FLAG_GH_WRITE_PR: &str = "--write-pr";
pub(crate) const DIRECTIVE_CONFLICT_GUARD_EVALUATED: &str =
    "Directive conflict guard evaluated for PR #";
pub(crate) const UNABLE_TO_RESOLVE_BASE_HEAD_REFS: &str =
    "Unable to resolve base/head refs for PR #";
pub(crate) const CLOSES_REOPEN_DETECTED_ACROSS_MULTIPLE_SOURCE_BRANCHES: &str =
    "Closes + Reopen detected across multiple source branches; explicit decision required.";
pub(crate) const CLOSES_REOPEN_DETECTED_WITHOUT_EXPLICIT_DECISION: &str =
    "Closes + Reopen detected without explicit decision.";
pub(crate) const AUTOMATION_BRANCH: &str = "automation-branch";
pub(crate) const ISSUES_PATH: &str = "scan/issues.ron";
pub(crate) const PRS_PATH: &str = "scan/prs.ron";
pub(crate) const COMMITS_PATH: &str = "scan/commits.ron";
pub(crate) const SCAN_DIR: &str = "scan";
pub(crate) const LATEST_PATH: &str = "scan/latest.ron";
