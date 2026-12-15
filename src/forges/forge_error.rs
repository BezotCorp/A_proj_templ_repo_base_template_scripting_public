use reqwest::header;
use std::{error, fmt};

#[derive(Debug)]
pub(crate) enum ForgeError {
    Http(reqwest::Error),
    Api {
        status: u16,
        message: String,
    },
    RateLimitExhausted {
        attempts: u32,
    },
    InvalidJson(reqwest::Error),
    InvalidHeader(header::InvalidHeaderValue),
    /// The forge answered with a payload that does not match its documented contract.
    Malformed(String),
    /// A pagination link pointed outside the configured API origin.
    ForeignPagination {
        url: String,
    },
    InvalidRepository(String),
}

impl ForgeError {
    pub(crate) fn malformed(message: impl Into<String>) -> Self {
        Self::Malformed(message.into())
    }

    /// The forge answered "not found" (HTTP 404).
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Api { status: 404, .. })
    }

    pub(crate) fn is_gone(&self) -> bool {
        matches!(self, Self::Api { status: 410, .. })
    }

    /// For a payload field error reported as text.
    pub(crate) fn field(message: String) -> Self {
        Self::Malformed(message)
    }
}

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "HTTP error: {e}"),
            Self::Api { status, message } => write!(f, "Forge API error {status}: {message}"),
            Self::RateLimitExhausted { attempts } => {
                write!(f, "Rate limit exceeded after {attempts} attempts")
            }
            Self::InvalidJson(e) => write!(f, "Failed to parse response as JSON: {e}"),
            Self::InvalidHeader(e) => write!(f, "Invalid header value: {e}"),
            Self::Malformed(message) => write!(f, "Unexpected forge response: {message}"),
            Self::ForeignPagination { url } => {
                write!(
                    f,
                    "Refusing to follow pagination link outside the API origin: {url}"
                )
            }
            Self::InvalidRepository(repo) => {
                write!(f, "Invalid repository '{repo}': expected <owner>/<name>.")
            }
        }
    }
}

impl error::Error for ForgeError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Http(e) | Self::InvalidJson(e) => Some(e),
            Self::InvalidHeader(e) => Some(e),
            _ => None,
        }
    }
}

impl From<header::InvalidHeaderValue> for ForgeError {
    fn from(e: header::InvalidHeaderValue) -> Self {
        Self::InvalidHeader(e)
    }
}
