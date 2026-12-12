use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};
use reqwest::header::{self, HeaderMap};
use serde_json::Value;

use crate::constants::{
    GITHUB_RATE_REMAINING_HEADER, GITHUB_RETRY_AFTER_HEADER, GITHUB_UNREADABLE_BODY,
};
use crate::forge::error::ForgeError;
use crate::format::Url;

const MAX_ATTEMPTS: u32 = 5;
const BASE_DELAY_MS: u64 = 1_000;
const RATE_LIMIT_RESET_HEADER: &str = "X-RateLimit-Reset";

/// Forge-specific rule telling whether a response is a rate-limit answer to retry.
pub(super) type RateLimitRule = fn(StatusCode, &HeaderMap) -> bool;

/// Shared HTTP plumbing: retries, rate limiting and `Link` pagination.
///
/// Everything API-specific (authentication, URL layout, payload shape) is supplied by the
/// forge implementation that owns the transport.
pub(super) struct Transport {
    client: Client,
    api_base: String,
    rate_limited: RateLimitRule,
}

impl Transport {
    pub(super) fn new(client: Client, api_base: &str, rate_limited: RateLimitRule) -> Self {
        Self {
            client,
            api_base: api_base.trim_end_matches('/').to_string(),
            rate_limited,
        }
    }

    pub(super) fn url(&self, path_and_query: &str) -> String {
        format!(
            "{}/{}",
            self.api_base,
            path_and_query.trim_start_matches('/')
        )
    }

    pub(super) fn get(&self, path_and_query: &str) -> Result<Value, ForgeError> {
        self.get_url(&self.url(path_and_query))
            .map(|(body, _)| body)
    }

    /// Walk every page of a listing, handing each page to `visit`.
    /// `visit` may stop the walk early; otherwise the walk ends with the last page.
    pub(super) fn pages(
        &self,
        path_and_query: &str,
        visit: &mut dyn FnMut(Vec<Value>) -> Result<ControlFlow<()>, ForgeError>,
    ) -> Result<(), ForgeError> {
        let mut next_url = Some(self.url(path_and_query));

        while let Some(url) = next_url {
            let (body, headers) = self.get_url(&url)?;
            let Value::Array(items) = body else {
                return Err(ForgeError::malformed(format!(
                    "{url} did not return a JSON array"
                )));
            };

            if visit(items)?.is_break() {
                return Ok(());
            }

            next_url = match headers
                .get(header::LINK)
                .and_then(|value| value.to_str().ok())
                .and_then(Self::parse_next_link)
            {
                Some(next) if Url::origin(&next) == Url::origin(&self.api_base) => Some(next),
                Some(next) => return Err(ForgeError::ForeignPagination { url: next }),
                None => None,
            };
        }

        Ok(())
    }

    pub(super) fn all(&self, path_and_query: &str) -> Result<Vec<Value>, ForgeError> {
        let mut all = Vec::new();
        self.pages(path_and_query, &mut |items| {
            all.extend(items);
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(all)
    }

    fn get_url(&self, url: &str) -> Result<(Value, HeaderMap), ForgeError> {
        for attempt in 1..=MAX_ATTEMPTS {
            let response = self.client.get(url).send().map_err(ForgeError::Http)?;
            let status = response.status();

            let transient = matches!(status.as_u16(), 502..=504);
            if transient || (self.rate_limited)(status, response.headers()) {
                if attempt == MAX_ATTEMPTS {
                    return Err(ForgeError::RateLimitExhausted {
                        attempts: MAX_ATTEMPTS,
                    });
                }
                thread::sleep(Self::retry_delay(&response, attempt));
                continue;
            }

            if !status.is_success() {
                let message = response
                    .text()
                    .unwrap_or_else(|_| String::from(GITHUB_UNREADABLE_BODY));
                return Err(ForgeError::Api {
                    status: status.as_u16(),
                    message,
                });
            }

            let headers = response.headers().clone();
            let body = response.json::<Value>().map_err(ForgeError::InvalidJson)?;
            return Ok((body, headers));
        }

        Err(ForgeError::RateLimitExhausted {
            attempts: MAX_ATTEMPTS,
        })
    }

    fn retry_delay(response: &Response, attempt: u32) -> Duration {
        let headers = response.headers();

        if let Some(seconds) = Self::header_u64(headers, GITHUB_RETRY_AFTER_HEADER) {
            return Duration::from_secs(seconds);
        }

        // Quota exhausted: wait for the announced reset instead of guessing.
        if Self::header_u64(headers, GITHUB_RATE_REMAINING_HEADER) == Some(0)
            && let Some(reset) = Self::header_u64(headers, RATE_LIMIT_RESET_HEADER)
            && let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH)
        {
            return Duration::from_secs(reset.saturating_sub(now.as_secs()) + 1);
        }

        // Exponential back-off: 1 s x 2^(attempt-1), capped at 64 s.
        Duration::from_millis(BASE_DELAY_MS * (1u64 << (attempt - 1).min(6)))
    }

    pub(super) fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
    }

    /// Extract the URL tagged `rel="next"` from a `Link` response header.
    fn parse_next_link(link_header: &str) -> Option<String> {
        for segment in link_header.split(',') {
            let mut url: Option<&str> = None;
            let mut is_next = false;

            for part in segment.split(';') {
                let part = part.trim();
                if part.starts_with('<') && part.ends_with('>') {
                    url = Some(&part[1..part.len() - 1]);
                } else if part == r#"rel="next""# {
                    is_next = true;
                }
            }

            if is_next {
                return url.map(ToString::to_string);
            }
        }

        None
    }
}
