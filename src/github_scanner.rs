use crate::commit_record::CommitRecord;
use crate::constants::{
    GITHUB_ACCEPT, GITHUB_API_VERSION, GITHUB_API_VERSION_HEADER, GITHUB_AUTH_SCHEME,
    GITHUB_RATE_REMAINING_HEADER, GITHUB_RETRY_AFTER_HEADER, GITHUB_SCANNER_USER_AGENT,
    GITHUB_UNREADABLE_BODY,
};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::issue_record::IssueRecord;
use crate::pull_request_record::PullRequestRecord;
use crate::scanner_error::ScannerError;
use reqwest::blocking::Client;
use reqwest::header;

use serde_json::Value;

use std::thread;
use std::time::Duration;

const RATE_LIMIT_MAX_ATTEMPTS: u32 = 5;
const RATE_LIMIT_BASE_DELAY_MS: u64 = 1_000;

// ---------------------------------------------------------------------------
// Scanner
// ---------------------------------------------------------------------------

pub(crate) struct GithubScanner {
    client: Client,
    base_url: String,
}

impl GithubScanner {
    pub(crate) fn new(base_url: &str, token: &str) -> Result<Self, ScannerError> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("{GITHUB_AUTH_SCHEME} {token}"))?,
        );
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static(GITHUB_SCANNER_USER_AGENT),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static(GITHUB_ACCEPT),
        );
        headers.insert(
            GITHUB_API_VERSION_HEADER,
            header::HeaderValue::from_static(GITHUB_API_VERSION),
        );

        let client = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(ScannerError::Http)?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }

    // -----------------------------------------------------------------------
    // Public fetchers
    // -----------------------------------------------------------------------

    pub(crate) fn fetch_issues(&self, repo: &str) -> Result<Vec<IssueRecord>, ScannerError> {
        // The /issues endpoint returns PRs too — filter them out.
        let raw = self.fetch_all(repo, "issues?state=all")?;
        Ok(raw
            .into_iter()
            .filter(|v| v.get("pull_request").is_none())
            .filter_map(IssueRecord::new)
            .collect())
    }

    pub(crate) fn fetch_pull_requests(
        &self,
        repo: &str,
    ) -> Result<Vec<PullRequestRecord>, ScannerError> {
        let raw = self.fetch_all(repo, "pulls?state=all")?;
        let mut pull_requests = Vec::new();

        for value in raw {
            let Some(mut pull_request) = PullRequestRecord::new(value) else {
                continue;
            };
            pull_request.set_commits(
                self.fetch_pull_request_commits(repo, pull_request.metadata().number())?,
            );
            pull_requests.push(pull_request);
        }

        Ok(pull_requests)
    }

    pub(crate) fn fetch_commits(&self, repo: &str) -> Result<Vec<CommitRecord>, ScannerError> {
        let raw = self.fetch_all(repo, "commits")?;
        Ok(raw.into_iter().filter_map(CommitRecord::new).collect())
    }

    fn fetch_pull_request_commits(
        &self,
        repo: &str,
        pull_request_number: u64,
    ) -> Result<Vec<CommitRecord>, ScannerError> {
        let resource = format!("pulls/{pull_request_number}/commits");
        let raw = self.fetch_all(repo, &resource)?;
        Ok(raw.into_iter().filter_map(CommitRecord::new).collect())
    }

    fn fetch_all(&self, repo: &str, resource: &str) -> Result<Vec<Value>, ScannerError> {
        let separator = if resource.contains('?') { '&' } else { '?' };
        let first_url = format!(
            "{}/repos/{}/{}{}per_page={DEFAULT_PER_PAGE}",
            self.base_url, repo, resource, separator,
        );

        let mut all_items: Vec<Value> = Vec::new();
        let mut next_url: Option<String> = Some(first_url);

        while let Some(url) = next_url {
            let (body, link_header) = self.get_with_retry(&url)?;

            match body {
                Value::Array(items) => all_items.extend(items),
                single => all_items.push(single),
            }

            next_url = link_header.and_then(|h| Self::parse_next_link(&h));
        }

        Ok(all_items)
    }
    fn get_with_retry(&self, url: &str) -> Result<(Value, Option<String>), ScannerError> {
        for attempt in 1..=RATE_LIMIT_MAX_ATTEMPTS {
            let response = self.client.get(url).send().map_err(ScannerError::Http)?;
            let status = response.status();

            if status.as_u16() == 429
                || (status.as_u16() == 403 && Self::is_rate_limited(&response))
            {
                if attempt == RATE_LIMIT_MAX_ATTEMPTS {
                    return Err(ScannerError::RateLimitExhausted {
                        attempts: RATE_LIMIT_MAX_ATTEMPTS,
                    });
                }
                let delay = Self::retry_delay(&response, attempt);
                thread::sleep(delay);
                continue;
            }

            if !status.is_success() {
                let message = response
                    .text()
                    .unwrap_or_else(|_| String::from(GITHUB_UNREADABLE_BODY));
                return Err(ScannerError::Api {
                    status: status.as_u16(),
                    message,
                });
            }

            let link_header = response
                .headers()
                .get(header::LINK)
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string);

            let body = response
                .json::<Value>()
                .map_err(ScannerError::InvalidJson)?;
            return Ok((body, link_header));
        }

        Err(ScannerError::RateLimitExhausted {
            attempts: RATE_LIMIT_MAX_ATTEMPTS,
        })
    }

    fn is_rate_limited(response: &reqwest::blocking::Response) -> bool {
        response
            .headers()
            .get(GITHUB_RATE_REMAINING_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .is_some_and(|remaining| remaining == 0)
    }

    fn retry_delay(response: &reqwest::blocking::Response, attempt: u32) -> Duration {
        if let Some(seconds) = response
            .headers()
            .get(GITHUB_RETRY_AFTER_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
        {
            return Duration::from_secs(seconds);
        }

        // Exponential back-off: 1 s × 2^(attempt-1), capped at 64 s.
        let ms = RATE_LIMIT_BASE_DELAY_MS * (1u64 << (attempt - 1).min(6));
        Duration::from_millis(ms)
    }

    /// Extract the URL tagged `rel="next"` from a GitHub `Link` response header.
    ///
    /// Example: `<https://api.github.com/repos/o/r/issues?page=2>; rel="next"`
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
