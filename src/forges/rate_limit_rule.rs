use reqwest::StatusCode;
use reqwest::header::HeaderMap;

pub(crate) type RateLimitRule = fn(StatusCode, &HeaderMap) -> bool;
