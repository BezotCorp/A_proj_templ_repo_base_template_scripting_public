use std::{env, fs};

use serde_json::Value;

use crate::forges::ForgeKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ForgeRuntime {
    Github,
    Gitea,
    Local,
}

impl ForgeRuntime {
    pub(crate) fn detect() -> Self {
        Self::from_markers(
            Self::enabled("GITEA_ACTIONS"),
            Self::enabled("GITHUB_ACTIONS"),
        )
    }

    pub(crate) fn from_markers(gitea: bool, github: bool) -> Self {
        if gitea {
            return Self::Gitea;
        }

        if github {
            return Self::Github;
        }

        Self::Local
    }

    pub(crate) fn kind(self) -> Option<ForgeKind> {
        match self {
            Self::Github => Some(ForgeKind::Github),
            Self::Gitea => Some(ForgeKind::Gitea),
            Self::Local => None,
        }
    }

    pub(crate) fn server_url(self) -> Option<String> {
        if self == Self::Local {
            return None;
        }

        Self::variable("GITHUB_SERVER_URL")
    }

    pub(crate) fn repository(self) -> Option<String> {
        if self == Self::Local {
            return None;
        }

        Self::variable("GITHUB_REPOSITORY")
    }

    pub(crate) fn source_branch(self) -> Option<String> {
        if self == Self::Local {
            return None;
        }

        let event = Self::event();

        event
            .as_ref()
            .and_then(|value| {
                value
                    .pointer("/workflow_run/head_branch")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        value
                            .pointer("/pull_request/head/ref")
                            .and_then(Value::as_str)
                    })
                    .or_else(|| value.get("ref").and_then(Value::as_str))
            })
            .and_then(Self::branch_from_ref)
            .or_else(|| Self::variable("GITHUB_HEAD_REF"))
            .or_else(|| {
                if Self::variable("GITHUB_REF_TYPE").as_deref() == Some("branch") {
                    Self::variable("GITHUB_REF_NAME")
                } else {
                    None
                }
            })
    }

    pub(crate) fn expected_head(self) -> Option<String> {
        if self == Self::Local {
            return None;
        }

        let event = Self::event();

        event
            .as_ref()
            .and_then(|value| {
                value
                    .pointer("/workflow_run/head_sha")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        value
                            .pointer("/pull_request/head/sha")
                            .and_then(Value::as_str)
                    })
                    .or_else(|| value.get("after").and_then(Value::as_str))
            })
            .map(str::to_string)
            .or_else(|| {
                if Self::variable("GITHUB_EVENT_NAME").as_deref() == Some("push") {
                    Self::variable("GITHUB_SHA")
                } else {
                    None
                }
            })
            .filter(|value| Self::valid_sha(value))
    }

    fn enabled(name: &str) -> bool {
        Self::variable(name).is_some_and(|value| value.eq_ignore_ascii_case("true"))
    }

    fn variable(name: &str) -> Option<String> {
        env::var(name)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    fn event() -> Option<Value> {
        let path = Self::variable("GITHUB_EVENT_PATH")?;
        let content = fs::read_to_string(path).ok()?;

        serde_json::from_str(&content).ok()
    }

    fn branch_from_ref(value: &str) -> Option<String> {
        let value = value.trim();

        if value.is_empty() {
            return None;
        }

        Some(
            value
                .strip_prefix("refs/heads/")
                .unwrap_or(value)
                .to_string(),
        )
    }

    fn valid_sha(value: &str) -> bool {
        matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}
