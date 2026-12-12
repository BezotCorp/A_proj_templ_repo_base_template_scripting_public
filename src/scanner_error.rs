use reqwest::header;
use std::{error, fmt};

#[derive(Debug)]
pub(crate) enum ScannerError {
    Http(reqwest::Error),
    Api { status: u16, message: String },
    RateLimitExhausted { attempts: u32 },
    InvalidJson(reqwest::Error),
    InvalidHeader(header::InvalidHeaderValue),
}

impl fmt::Display for ScannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "HTTP error: {e}"),
            Self::Api { status, message } => write!(f, "GitHub API error {status}: {message}"),
            Self::RateLimitExhausted { attempts } => {
                write!(f, "Rate limit exceeded after {attempts} attempts")
            }
            Self::InvalidJson(e) => write!(f, "Failed to parse response as JSON: {e}"),
            Self::InvalidHeader(e) => write!(f, "Invalid header value: {e}"),
        }
    }
}

impl error::Error for ScannerError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Http(e) | Self::InvalidJson(e) => Some(e),
            Self::InvalidHeader(e) => Some(e),
            Self::Api { .. } | Self::RateLimitExhausted { .. } => None,
        }
    }
}

impl From<header::InvalidHeaderValue> for ScannerError {
    fn from(e: header::InvalidHeaderValue) -> Self {
        Self::InvalidHeader(e)
    }
}
