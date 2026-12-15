use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::{Client, Response};
use reqwest::header::{self, HeaderMap};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::constants::{
    HTTP_BASE_DELAY_MS, HTTP_MAX_ATTEMPTS, HTTP_RATE_LIMIT_REMAINING_HEADER,
    HTTP_RATE_LIMIT_RESET_HEADER, HTTP_RETRY_AFTER_HEADER, HTTP_UNREADABLE_BODY,
};
use crate::forges::{ForgeError, RateLimitRule};
use crate::format::Url;

/// Shared HTTP plumbing for forge APIs.
///
/// Authentication and API-specific payload interpretation remain owned by the
/// forge implementation. This type owns the configured client, API origin,
/// redirect policy, read retries, rate-limit handling and pagination.
pub(crate) struct Transport {
    client: Client,
    api_base: String,
    rate_limited: RateLimitRule,
}

impl Transport {
    /// `headers` carry the credentials. Redirects are never followed: a redirect
    /// could move credentials to another host, and a moved repository must be noticed.
    pub(crate) fn new(
        headers: HeaderMap,
        api_base: &str,
        rate_limited: RateLimitRule,
    ) -> Result<Self, ForgeError> {
        let client = Client::builder()
            .default_headers(headers)
            .redirect(Policy::none())
            .build()
            .map_err(ForgeError::Http)?;

        Ok(Self {
            client,
            api_base: api_base.trim_end_matches('/').to_string(),
            rate_limited,
        })
    }

    pub(crate) fn get(&self, path_and_query: &str) -> Result<Value, ForgeError> {
        self.get_url(&self.url(path_and_query))
            .map(|(body, _)| body)
    }

    /// Walk every page of a listing, handing each page to `visit`.
    ///
    /// `visit` may stop the walk early; otherwise the walk ends with the last page.
    pub(crate) fn pages(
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
                Some(next) if self.same_origin(&next) => Some(next),
                Some(next) => return Err(ForgeError::ForeignPagination { url: next }),
                None => None,
            };
        }

        Ok(())
    }

    pub(crate) fn all(&self, path_and_query: &str) -> Result<Vec<Value>, ForgeError> {
        let mut all = Vec::new();

        self.pages(path_and_query, &mut |items| {
            all.extend(items);
            Ok(ControlFlow::Continue(()))
        })?;

        Ok(all)
    }

    pub(crate) fn post(&self, path: &str, body: &Value) -> Result<(), ForgeError> {
        self.mutate(Method::POST, path, Some(body), false)
            .map(|_| ())
    }

    /// Submit a mutation and decode its successful JSON response.
    pub(crate) fn post_json(&self, path: &str, body: &Value) -> Result<Value, ForgeError> {
        self.mutate(Method::POST, path, Some(body), false)?
            .json::<Value>()
            .map_err(ForgeError::InvalidJson)
    }

    pub(crate) fn put_json(&self, path: &str, body: &Value) -> Result<Value, ForgeError> {
        self.mutate(Method::PUT, path, Some(body), false)?
            .json::<Value>()
            .map_err(ForgeError::InvalidJson)
    }

    pub(crate) fn post_graphql(&self, body: &Value) -> Result<Value, ForgeError> {
        let endpoint = if let Some(base) = self.api_base.strip_suffix("/api/v3") {
            format!("{base}/api/graphql")
        } else {
            format!("{}/graphql", self.api_base)
        };

        if !self.same_origin(&endpoint) {
            return Err(ForgeError::malformed("Invalid GraphQL endpoint origin"));
        }

        let response = self
            .mutate_url(Method::POST, &endpoint, Some(body), false)?
            .json::<Value>()
            .map_err(ForgeError::InvalidJson)?;

        if let Some(errors) = response.get("errors")
            && !errors.is_null()
            && !errors.as_array().is_some_and(Vec::is_empty)
        {
            return Err(ForgeError::malformed(format!(
                "GraphQL operation failed: {errors}"
            )));
        }

        Ok(response)
    }

    pub(crate) fn patch(&self, path: &str, body: &Value) -> Result<(), ForgeError> {
        self.mutate(Method::PATCH, path, Some(body), false)
            .map(|_| ())
    }

    pub(crate) fn patch_json(&self, path: &str, body: &Value) -> Result<Value, ForgeError> {
        self.mutate(Method::PATCH, path, Some(body), false)?
            .json::<Value>()
            .map_err(ForgeError::InvalidJson)
    }

    pub(crate) fn delete(&self, path: &str) -> Result<(), ForgeError> {
        self.mutate(Method::DELETE, path, None, false).map(|_| ())
    }

    pub(crate) fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
    }

    fn mutate(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        allow_not_found: bool,
    ) -> Result<Response, ForgeError> {
        let url = self.url(path);

        self.mutate_url(method, &url, body, allow_not_found)
    }

    fn mutate_url(
        &self,
        method: Method,
        url: &str,
        body: Option<&Value>,
        allow_not_found: bool,
    ) -> Result<Response, ForgeError> {
        let mut request = self.client.request(method, url);

        if let Some(body) = body {
            request = request.json(body);
        }

        let response = request.send().map_err(ForgeError::Http)?;
        let status = response.status();

        if status.is_success() || (allow_not_found && status == StatusCode::NOT_FOUND) {
            return Ok(response);
        }

        let message = response
            .text()
            .unwrap_or_else(|_| HTTP_UNREADABLE_BODY.to_string());

        Err(ForgeError::Api {
            status: status.as_u16(),
            message,
        })
    }

    fn url(&self, path_and_query: &str) -> String {
        format!(
            "{}/{}",
            self.api_base,
            path_and_query.trim_start_matches('/')
        )
    }

    fn same_origin(&self, url: &str) -> bool {
        match (Url::origin(url), Url::origin(&self.api_base)) {
            (Some(candidate), Some(origin)) => candidate.eq_ignore_ascii_case(origin),
            _ => false,
        }
    }

    fn get_url(&self, url: &str) -> Result<(Value, HeaderMap), ForgeError> {
        for attempt in 1..=HTTP_MAX_ATTEMPTS {
            let response = self.client.get(url).send().map_err(ForgeError::Http)?;
            let status = response.status();

            let transient = matches!(status.as_u16(), 502..=504);
            if transient || (self.rate_limited)(status, response.headers()) {
                if attempt == HTTP_MAX_ATTEMPTS {
                    return Err(ForgeError::RateLimitExhausted {
                        attempts: HTTP_MAX_ATTEMPTS,
                    });
                }

                thread::sleep(Self::retry_delay(&response, attempt));
                continue;
            }

            if !status.is_success() {
                let message = response
                    .text()
                    .unwrap_or_else(|_| HTTP_UNREADABLE_BODY.to_string());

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
            attempts: HTTP_MAX_ATTEMPTS,
        })
    }

    fn retry_delay(response: &Response, attempt: u32) -> Duration {
        let headers = response.headers();

        if let Some(seconds) = Self::header_u64(headers, HTTP_RETRY_AFTER_HEADER) {
            return Duration::from_secs(seconds);
        }

        if Self::header_u64(headers, HTTP_RATE_LIMIT_REMAINING_HEADER) == Some(0)
            && let Some(reset) = Self::header_u64(headers, HTTP_RATE_LIMIT_RESET_HEADER)
            && let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH)
        {
            return Duration::from_secs(reset.saturating_sub(now.as_secs()) + 1);
        }

        Duration::from_millis(HTTP_BASE_DELAY_MS * (1u64 << (attempt - 1).min(6)))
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
