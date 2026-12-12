// Forge selection (project being collected).
pub(crate) const FLAG_FORGE: &str = "--forge";
pub(crate) const FLAG_FORGE_URL: &str = "--forge-url";
pub(crate) const ENV_FORGE: &str = "AUTOMATION_FORGE";
pub(crate) const ENV_FORGE_URL: &str = "AUTOMATION_FORGE_URL";
pub(crate) const ENV_FORGE_TOKEN: &str = "AUTOMATION_FORGE_TOKEN";
pub(crate) const ENV_GITEA_TOKEN: &str = "GITEA_TOKEN";

pub(crate) const FORGE_GITHUB: &str = "github";
pub(crate) const FORGE_GITEA: &str = "gitea";
pub(crate) const GITHUB_WEB_URL: &str = "https://github.com";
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

// Collection / identity flags.
pub(crate) const FLAG_FULL: &str = "--full";
pub(crate) const FLAG_STRICT_IDENTITIES: &str = "--strict-identities";
pub(crate) const FLAG_INTERNAL_ID: &str = "--internal-id";
pub(crate) const FLAG_EXTERNAL_ID: &str = "--external-id";
pub(crate) const FLAG_LOGIN: &str = "--login";
