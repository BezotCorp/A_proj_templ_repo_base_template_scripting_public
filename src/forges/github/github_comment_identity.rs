use crate::constants::GITHUB_ENV_AUTOMATION_BOT_ID;
use crate::forges::{ForgeError, Transport};

/// Account identity used to authorize managed comment updates.
pub(in crate::forges::github) enum GithubCommentIdentity {
    User(u64),
    Bot(u64),
}

impl GithubCommentIdentity {
    pub(in crate::forges::github) fn resolve(transport: &Transport) -> Result<Self, ForgeError> {
        match transport.get("user") {
            Ok(account) => {
                let id = account
                    .get("id")
                    .and_then(serde_json::Value::as_u64)
                    .filter(|id| *id > 0)
                    .ok_or_else(|| {
                        ForgeError::malformed("Authenticated GitHub account without a positive id")
                    })?;

                Ok(Self::User(id))
            }
            Err(error @ ForgeError::Api { status: 403, .. }) => {
                let Some(value) = std::env::var_os(GITHUB_ENV_AUTOMATION_BOT_ID) else {
                    return Err(error);
                };

                let id = value
                    .to_str()
                    .and_then(|value| value.parse::<u64>().ok())
                    .filter(|id| *id > 0)
                    .ok_or_else(|| {
                        ForgeError::malformed(format!(
                            "{GITHUB_ENV_AUTOMATION_BOT_ID} must contain a positive account id"
                        ))
                    })?;

                Ok(Self::Bot(id))
            }
            Err(error) => Err(error),
        }
    }

    pub(in crate::forges::github) fn matches(&self, id: u64, account_type: Option<&str>) -> bool {
        match self {
            Self::User(expected) => id == *expected,
            Self::Bot(expected) => id == *expected && account_type == Some("Bot"),
        }
    }
}
