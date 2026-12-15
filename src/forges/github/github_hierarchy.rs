use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::forges::{ForgeError, NativeHierarchy, NativeIssue, NativeParent, RepoPath, Transport};

pub(crate) struct GithubHierarchy;

impl GithubHierarchy {
    const QUERY: &'static str = include_str!("graphql/issue_hierarchy.graphql");

    pub(crate) fn collect(
        transport: &Transport,
        repo: &str,
    ) -> Result<NativeHierarchy, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let repo = repo.as_str();

        let (owner, name) = repo
            .split_once('/')
            .ok_or_else(|| ForgeError::malformed("Invalid GitHub repository"))?;

        let mut hierarchy = NativeHierarchy::default();
        let mut cursor: Option<String> = None;
        let mut cursors = BTreeSet::new();
        let mut expected = None;

        loop {
            let response = transport.post_graphql(&json!({
                "query": Self::QUERY,
                "variables": {
                    "owner": owner,
                    "name": name,
                    "after": cursor.as_deref(),
                }
            }))?;

            let repository = response
                .pointer("/data/repository")
                .filter(|value| value.is_object())
                .ok_or_else(|| ForgeError::malformed("Missing GitHub repository"))?;

            let actual = Self::text(repository, "nameWithOwner")?;

            if !actual.eq_ignore_ascii_case(repo) {
                return Err(ForgeError::malformed(
                    "Unexpected repository in GitHub hierarchy response",
                ));
            }

            let issues = repository
                .get("issues")
                .ok_or_else(|| ForgeError::malformed("Missing GitHub issue connection"))?;

            let total = Self::integer(issues, "totalCount")?;

            if let Some(previous) = expected
                && previous != total
            {
                return Err(ForgeError::malformed(
                    "GitHub issue inventory changed during pagination",
                ));
            }

            expected = Some(total);

            let nodes = issues
                .get("nodes")
                .and_then(Value::as_array)
                .ok_or_else(|| ForgeError::malformed("Missing GitHub issue nodes"))?;

            for node in nodes {
                hierarchy.insert(Self::parse_issue(repo, node)?)?;
            }

            if hierarchy.len() as u64 > total {
                return Err(ForgeError::malformed(
                    "GitHub returned more issues than advertised",
                ));
            }

            let page = issues
                .get("pageInfo")
                .ok_or_else(|| ForgeError::malformed("Missing GitHub page information"))?;

            let more = page
                .get("hasNextPage")
                .and_then(Value::as_bool)
                .ok_or_else(|| ForgeError::malformed("Invalid GitHub pagination state"))?;

            if !more {
                if hierarchy.len() as u64 != total {
                    return Err(ForgeError::malformed("Incomplete GitHub issue hierarchy"));
                }

                return Ok(hierarchy);
            }

            if nodes.is_empty() || hierarchy.len() as u64 >= total {
                return Err(ForgeError::malformed(
                    "Inconsistent GitHub hierarchy pagination",
                ));
            }

            let next = Self::text(page, "endCursor")?.to_string();

            if !cursors.insert(next.clone()) {
                return Err(ForgeError::malformed("Repeated GitHub hierarchy cursor"));
            }

            cursor = Some(next);
        }
    }

    fn parse_issue(repo: &str, value: &Value) -> Result<NativeIssue, ForgeError> {
        let number = Self::integer(value, "number")?;
        let node_id = Self::text(value, "id")?.to_string();

        let open = match Self::text(value, "state")? {
            "OPEN" => true,
            "CLOSED" => false,
            _ => return Err(ForgeError::malformed("Unsupported native issue state")),
        };

        let parent = match value.get("parent") {
            Some(Value::Null) => NativeParent::None,
            Some(parent) => {
                let parent_number = Self::integer(parent, "number")?;

                let repository = parent
                    .get("repository")
                    .ok_or_else(|| ForgeError::malformed("Missing parent repository"))?;

                let full_name = Self::text(repository, "nameWithOwner")?;

                RepoPath::parse(full_name)?;

                if full_name.eq_ignore_ascii_case(repo) {
                    NativeParent::Local(parent_number)
                } else {
                    NativeParent::External {
                        repository: full_name.to_string(),
                        number: parent_number,
                    }
                }
            }
            None => {
                return Err(ForgeError::malformed("Missing native parent field"));
            }
        };

        let summary = value
            .get("subIssuesSummary")
            .ok_or_else(|| ForgeError::malformed("Missing sub-issue summary"))?;

        NativeIssue::new(
            number,
            node_id,
            parent,
            Self::integer(summary, "total")?,
            Self::integer(summary, "completed")?,
            open,
        )
    }

    fn integer(value: &Value, field: &str) -> Result<u64, ForgeError> {
        value
            .get(field)
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed(format!("Invalid GitHub field {field}")))
    }

    fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str, ForgeError> {
        value
            .get(field)
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| ForgeError::malformed(format!("Invalid GitHub field {field}")))
    }
}
