use crate::issue_pr_metadata::IssuePrMetadata;
use reqwest::blocking::Client;
use reqwest::header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::thread;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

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

impl std::error::Error for ScannerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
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

// ---------------------------------------------------------------------------
// Domain structs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IssueRecord {
    #[serde(flatten)]
    pub metadata: IssuePrMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PullRequestRecord {
    pub body: String,
    #[serde(flatten)]
    pub metadata: IssuePrMetadata,
    pub base_branch: String,
    pub head_branch: String,
    pub merged: bool,
    pub merged_at: Option<String>,
    #[serde(default)]
    pub commits: Vec<CommitRecord>,
    pub targets_dev: bool,
    pub part_of_refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CommitRecord {
    pub sha: String,
    pub short_sha: String,
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub committed_at: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LatestEntry {
    /// ISO 8601 timestamp of the item.
    pub timestamp: String,
    /// Human-readable reference: issue/PR number or short SHA for commits.
    pub reference: String,
    /// Path of the full data file on `automation-branch`.
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LatestIndex {
    pub issue: Option<LatestEntry>,
    pub pull_request: Option<LatestEntry>,
    pub commit: Option<LatestEntry>,
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

const DEFAULT_PER_PAGE: u32 = 100;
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
            header::HeaderValue::from_str(&format!("Bearer {token}"))?,
        );
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static("github-scanner"),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "X-GitHub-Api-Version",
            header::HeaderValue::from_static("2022-11-28"),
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
            .filter_map(parse_issue)
            .collect())
    }

    pub(crate) fn fetch_pull_requests(
        &self,
        repo: &str,
    ) -> Result<Vec<PullRequestRecord>, ScannerError> {
        let raw = self.fetch_all(repo, "pulls?state=all")?;
        let mut pull_requests = Vec::new();

        for value in raw {
            let Some(mut pull_request) = parse_pull_request(value) else {
                continue;
            };
            pull_request.commits =
                self.fetch_pull_request_commits(repo, pull_request.metadata.number)?;
            pull_requests.push(pull_request);
        }

        Ok(pull_requests)
    }

    pub(crate) fn fetch_commits(&self, repo: &str) -> Result<Vec<CommitRecord>, ScannerError> {
        let raw = self.fetch_all(repo, "commits")?;
        Ok(raw.into_iter().filter_map(parse_commit).collect())
    }

    fn fetch_pull_request_commits(
        &self,
        repo: &str,
        pull_request_number: u64,
    ) -> Result<Vec<CommitRecord>, ScannerError> {
        let resource = format!("pulls/{pull_request_number}/commits");
        let raw = self.fetch_all(repo, &resource)?;
        Ok(raw.into_iter().filter_map(parse_commit).collect())
    }

    /// Build the latest index from already-fetched slices.
    ///
    /// GitHub returns items newest-first so `first()` is always the most recent.
    pub(crate) fn build_latest_index(
        &self,
        issues: &[IssueRecord],
        prs: &[PullRequestRecord],
        commits: &[CommitRecord],
    ) -> LatestIndex {
        LatestIndex {
            issue: issues.first().map(|i| LatestEntry {
                timestamp: i.metadata.created_at.clone(),
                reference: i.metadata.number.to_string(),
                file: "scan/issues.ron".to_string(),
            }),
            pull_request: prs.first().map(|pr| LatestEntry {
                timestamp: pr.metadata.created_at.clone(),
                reference: pr.metadata.number.to_string(),
                file: "scan/prs.ron".to_string(),
            }),
            commit: commits.first().map(|c| LatestEntry {
                timestamp: c.committed_at.clone(),
                reference: c.short_sha.clone(),
                file: "scan/commits.ron".to_string(),
            }),
        }
    }

    // -----------------------------------------------------------------------
    // Pagination
    // -----------------------------------------------------------------------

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

            next_url = link_header.and_then(|h| parse_next_link(&h));
        }

        Ok(all_items)
    }

    // -----------------------------------------------------------------------
    // HTTP with retry
    // -----------------------------------------------------------------------

    fn get_with_retry(&self, url: &str) -> Result<(Value, Option<String>), ScannerError> {
        for attempt in 1..=RATE_LIMIT_MAX_ATTEMPTS {
            let response = self.client.get(url).send().map_err(ScannerError::Http)?;
            let status = response.status();

            if status.as_u16() == 429 || (status.as_u16() == 403 && is_rate_limited(&response)) {
                if attempt == RATE_LIMIT_MAX_ATTEMPTS {
                    return Err(ScannerError::RateLimitExhausted {
                        attempts: RATE_LIMIT_MAX_ATTEMPTS,
                    });
                }
                let delay = retry_delay(&response, attempt);
                thread::sleep(delay);
                continue;
            }

            if !status.is_success() {
                let message = response
                    .text()
                    .unwrap_or_else(|_| String::from("(unreadable body)"));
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
}

// ---------------------------------------------------------------------------
// Parsers (raw JSON → domain structs)
// ---------------------------------------------------------------------------

fn str_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn string_array(value: &Value, key: &str, sub_key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item[sub_key].as_str())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_metadata(value: &Value) -> Option<IssuePrMetadata> {
    Some(IssuePrMetadata {
        number: value["number"].as_u64()?,
        title: str_field(value, "title").to_string(),
        author: value["user"]["login"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        labels: string_array(value, "labels", "name"),
        assignees: string_array(value, "assignees", "login"),
        created_at: str_field(value, "created_at").to_string(),
        updated_at: str_field(value, "updated_at").to_string(),
        closed_at: value["closed_at"].as_str().map(ToString::to_string),
        url: str_field(value, "html_url").to_string(),
        is_open: value["state"].as_str() == Some("open"),
    })
}

fn parse_issue(value: Value) -> Option<IssueRecord> {
    Some(IssueRecord {
        metadata: parse_metadata(&value)?,
    })
}

fn parse_pull_request(value: Value) -> Option<PullRequestRecord> {
    let base_branch = value["base"]["ref"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let merged_at = value["merged_at"].as_str().map(ToString::to_string);

    Some(PullRequestRecord {
        metadata: parse_metadata(&value)?,
        body: str_field(&value, "body").to_string(),
        targets_dev: base_branch == crate::defaults::DEFAULT_DEVELOPMENT_BRANCH,
        base_branch,
        head_branch: value["head"]["ref"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        merged: merged_at.is_some(),
        merged_at,
        commits: Vec::new(),
        part_of_refs: string_array(&value, "part_of_refs", "name"),
    })
}

fn parse_commit(value: Value) -> Option<CommitRecord> {
    let sha = value["sha"].as_str()?;
    let commit = &value["commit"];

    Some(CommitRecord {
        sha: sha.to_string(),
        short_sha: sha.chars().take(7).collect(),
        message: commit["message"].as_str().unwrap_or_default().to_string(),
        author_name: commit["author"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        author_email: commit["author"]["email"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        committed_at: commit["author"]["date"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        url: value["html_url"].as_str().unwrap_or_default().to_string(),
    })
}

// ---------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------

fn is_rate_limited(response: &reqwest::blocking::Response) -> bool {
    response
        .headers()
        .get("X-RateLimit-Remaining")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|remaining| remaining == 0)
}

fn retry_delay(response: &reqwest::blocking::Response, attempt: u32) -> Duration {
    if let Some(seconds) = response
        .headers()
        .get("Retry-After")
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
