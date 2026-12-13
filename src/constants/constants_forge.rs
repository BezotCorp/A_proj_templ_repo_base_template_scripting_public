// Forge selection (project being collected).
pub(crate) const ENV_FORGE: &str = "AUTOMATION_FORGE";
pub(crate) const ENV_FORGE_URL: &str = "AUTOMATION_FORGE_URL";
pub(crate) const ENV_FORGE_TOKEN: &str = "AUTOMATION_FORGE_TOKEN";
pub(crate) const ENV_GITEA_TOKEN: &str = "GITEA_TOKEN";

// TODO: to verify — these names are only used by `ForgeKind`; they may belong in forge_kind.rs.
pub(crate) const FORGE_GITHUB: &str = "github";
pub(crate) const FORGE_GITEA: &str = "gitea";
pub(crate) const GITHUB_WEB_URL: &str = "https://github.com";
pub(crate) const GITHUB_PR_COMMITS_LIMIT: usize = 250;
/// GitHub's placeholder account for deleted users.
pub(crate) const GITHUB_GHOST_LOGIN: &str = "ghost";
pub(crate) const GITHUB_GHOST_ID: u64 = 10137;
pub(crate) const GITHUB_DOTCOM_API_URL: &str = "https://api.github.com";
pub(crate) const GITHUB_ENTERPRISE_API_PATH: &str = "/api/v3";
pub(crate) const GITEA_API_PATH: &str = "/api/v1";
pub(crate) const GITEA_USER_AGENT: &str = "automation-gitea-collector";

// Central data repository holding the identity registry.
pub(crate) const ENV_DATA_REPO: &str = "AUTOMATION_DATA_REPO";
pub(crate) const ENV_DATA_BRANCH: &str = "AUTOMATION_DATA_BRANCH";
pub(crate) const ENV_DATA_URL: &str = "AUTOMATION_DATA_URL";
pub(crate) const ENV_DATA_TOKEN: &str = "AUTOMATION_DATA_TOKEN";
pub(crate) const DEFAULT_DATA_REPO: &str = "BezotCorp/automation-data";
pub(crate) const DEFAULT_DATA_BRANCH: &str = "main";

// HTTP transport.
pub(crate) const HTTP_MAX_ATTEMPTS: u32 = 5;
pub(crate) const HTTP_BASE_DELAY_MS: u64 = 1_000;
pub(crate) const HTTP_RATE_LIMIT_REMAINING_HEADER: &str = "X-RateLimit-Remaining";
pub(crate) const HTTP_RATE_LIMIT_RESET_HEADER: &str = "X-RateLimit-Reset";
pub(crate) const HTTP_RETRY_AFTER_HEADER: &str = "Retry-After";
pub(crate) const HTTP_UNREADABLE_BODY: &str = "(unreadable body)";
pub(crate) const FORGE_STATE_OPEN: &str = "open";
pub(crate) const FORGE_PULL_STATE_ALL: &str = "all";
pub(crate) const FORGE_PULL_STATE_OPEN: &str = "open";
pub(crate) const GITEA_COMMIT_LIGHT_QUERY: &str = "stat=false&verification=false&files=false";
