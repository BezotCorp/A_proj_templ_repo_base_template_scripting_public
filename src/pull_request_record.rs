use crate::commit_record::CommitRecord;
use crate::defaults::DEFAULT_DEVELOPMENT_BRANCH;
use crate::format::Json;
use crate::issue_pr_metadata::IssuePrMetadata;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PullRequestRecord {
    body: String,
    #[serde(flatten)]
    metadata: IssuePrMetadata,
    base_branch: String,
    head_branch: String,
    merged: bool,
    merged_at: Option<String>,
    #[serde(default)]
    commits: Vec<CommitRecord>,
    targets_dev: bool,
    part_of_refs: Vec<String>,
}

impl PullRequestRecord {
    pub(crate) fn new(value: Value) -> Option<Self> {
        let base_branch = value["base"]["ref"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let merged_at = value["merged_at"].as_str().map(ToString::to_string);

        Some(Self {
            metadata: IssuePrMetadata::new(&value)?,
            body: Json::string(&value, "body"),
            targets_dev: base_branch == DEFAULT_DEVELOPMENT_BRANCH,
            base_branch,
            head_branch: value["head"]["ref"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            merged: merged_at.is_some(),
            merged_at,
            commits: Vec::new(),
            part_of_refs: Json::object_string_list(&value, "part_of_refs", "name"),
        })
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn head_branch(&self) -> &str {
        &self.head_branch
    }

    pub(crate) fn base_branch(&self) -> &str {
        &self.base_branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_dev
    }

    pub(crate) fn commits(&self) -> &[CommitRecord] {
        &self.commits
    }

    pub(crate) fn part_of_refs(&self) -> &[String] {
        &self.part_of_refs
    }

    pub(crate) fn set_commits(&mut self, commits: Vec<CommitRecord>) {
        self.commits = commits;
    }

    pub(crate) fn commit_messages(&self) -> String {
        self.commits
            .iter()
            .map(CommitRecord::message)
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub(crate) fn payload(&self) -> String {
        format!(
            "{}\n{}\n{}",
            self.metadata.title(),
            self.body,
            self.commit_messages()
        )
    }
}
