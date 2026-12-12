pub(crate) const GITHUB_COMMAND: &str = "gh";
pub(crate) const GITHUB_ENV_GH_REPO: &str = "GH_REPO";
pub(crate) const GITHUB_GH_SUBCOMMAND_PR: &str = "pr";
pub(crate) const GITHUB_GH_PR_ACTION_EDIT: &str = "edit";
pub(crate) const GITHUB_GH_PR_ACTION_MERGE: &str = "merge";
pub(crate) const GITHUB_GH_SUBCOMMAND_ISSUE: &str = "issue";
pub(crate) const GITHUB_KEY_GITHUB_ENV: &str = "GITHUB_ENV";
pub(crate) const GITHUB_API_URL: &str = "https://api.github.com";
pub(crate) const GITHUB_API_VERSION: &str = "2022-11-28";
pub(crate) const GITHUB_API_VERSION_HEADER: &str = "X-GitHub-Api-Version";
pub(crate) const GITHUB_ACCEPT: &str = "application/vnd.github+json";
pub(crate) const GITHUB_ENV_REPOSITORY: &str = "GITHUB_REPOSITORY";
pub(crate) const GITHUB_ENV_APP_TOKEN: &str = "APP_GH_TOKEN";
pub(crate) const GITHUB_ENV_TOKEN: &str = "GH_TOKEN";
pub(crate) const GITHUB_ENV_OUTPUT: &str = "GITHUB_OUTPUT";
pub(crate) const GITHUB_OUTPUT_SKIP: &str = "skip";
pub(crate) const GITHUB_STATE_OPEN: &str = "open";
pub(crate) const GITHUB_UNREADABLE_BODY: &str = "(unreadable body)";
pub(crate) const GITHUB_AUTH_SCHEME: &str = "Bearer";
pub(crate) const GITHUB_OUTPUT_PR_NUMBER: &str = "pr_number";
pub(crate) const GITHUB_OUTPUT_BASE_REF: &str = "base_ref";
pub(crate) const GITHUB_OUTPUT_HEAD_REF: &str = "head_ref";

pub(crate) const GITHUB_CLI_USER_AGENT: &str = "repo-base-template-scripting";
pub(crate) const GITHUB_MISSING_TOKEN: &str =
    "Missing APP_GH_TOKEN or GH_TOKEN environment variable.";

pub(crate) const GITHUB_MISSING_APP_TOKEN: &str = "Missing APP_GH_TOKEN environment variable.";

pub(crate) const GITHUB_SCANNER_USER_AGENT: &str = "github-scanner";
pub(crate) const GITHUB_RATE_REMAINING_HEADER: &str = "X-RateLimit-Remaining";
pub(crate) const GITHUB_RETRY_AFTER_HEADER: &str = "Retry-After";
pub(crate) const GITHUB_API_ERROR: &str = "GitHub API returned";
