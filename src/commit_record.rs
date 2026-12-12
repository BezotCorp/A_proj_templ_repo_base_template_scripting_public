use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CommitRecord {
    sha: String,
    short_sha: String,
    message: String,
    author_name: String,
    author_email: String,
    committed_at: String,
    url: String,
}

impl CommitRecord {
    pub(crate) fn new(value: Value) -> Option<Self> {
        let sha = value["sha"].as_str()?;
        let commit = &value["commit"];

        Some(Self {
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

    pub(crate) fn sha(&self) -> &str {
        &self.sha
    }

    pub(crate) fn short_sha(&self) -> &str {
        &self.short_sha
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn committed_at(&self) -> &str {
        &self.committed_at
    }

    pub(crate) fn subject(&self) -> &str {
        let message = self.message();
        message
            .split('\n')
            .next()
            .unwrap_or(message)
            .split("\\n")
            .next()
            .unwrap_or(message)
            .trim()
    }
}
