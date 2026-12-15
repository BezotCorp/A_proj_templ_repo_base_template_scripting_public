use serde_json::{Value, json};

use crate::actions::ActionOutcome;
use crate::forges::{ForgeError, RepoPath, Transport};
use crate::records::{IssueParent, IssueRelationships};

pub(crate) struct GithubParentLink;

impl GithubParentLink {
    const VERIFY: &'static str = include_str!("graphql/issue_parent.graphql");
    const LINK: &'static str = include_str!("graphql/add_sub_issue.graphql");

    pub(crate) fn execute(
        transport: &Transport,
        repo: &str,
        child: u64,
        parent: u64,
        child_id: &str,
        parent_id: &str,
    ) -> Result<ActionOutcome, ForgeError> {
        let repo = RepoPath::parse(repo)?;

        if child == 0
            || parent == 0
            || child == parent
            || child_id.trim().is_empty()
            || parent_id.trim().is_empty()
            || child_id == parent_id
        {
            return Err(ForgeError::malformed("Invalid parent link request"));
        }

        let variables = json!({
            "child": child_id,
            "parent": parent_id,
        });

        let verify = || -> Result<bool, ForgeError> {
            let response = transport.post_graphql(&json!({
                "query": Self::VERIFY,
                "variables": &variables,
            }))?;

            Self::verify(&response, repo.as_str(), child, parent, child_id, parent_id)
        };

        if verify()? {
            return Ok(ActionOutcome::IssueParentAlreadyLinked);
        }

        let response = transport.post_graphql(&json!({
            "query": Self::LINK,
            "variables": &variables,
        }))?;

        if !response
            .pointer("/data/addSubIssue")
            .is_some_and(Value::is_object)
        {
            return Err(ForgeError::malformed(
                "Missing GitHub parent mutation result",
            ));
        }

        if !verify()? {
            return Err(ForgeError::malformed(
                "GitHub did not confirm the requested parent relationship",
            ));
        }

        Ok(ActionOutcome::IssueParentLinked)
    }

    fn verify(
        response: &Value,
        repo: &str,
        child: u64,
        parent: u64,
        child_id: &str,
        parent_id: &str,
    ) -> Result<bool, ForgeError> {
        let child_node = response
            .pointer("/data/child")
            .ok_or_else(|| ForgeError::malformed("Missing child issue"))?;

        let parent_node = response
            .pointer("/data/parent")
            .ok_or_else(|| ForgeError::malformed("Missing parent issue"))?;

        Self::verify_identity(child_node, repo, child, child_id)?;
        Self::verify_identity(parent_node, repo, parent, parent_id)?;

        let body = child_node
            .get("body")
            .and_then(Value::as_str)
            .ok_or_else(|| ForgeError::malformed("Missing child issue description"))?;

        let relationships = IssueRelationships::parse(body);

        if relationships.parent() != IssueParent::Issue(parent) {
            return Err(ForgeError::malformed(format!(
                "Issue #{child} no longer explicitly requests parent #{parent}"
            )));
        }

        match child_node.get("parent") {
            Some(Value::Null) => Ok(false),
            Some(current) => {
                Self::verify_identity(current, repo, parent, parent_id).map_err(|error| {
                    ForgeError::malformed(format!(
                        "Issue #{child} already has another parent: {error}"
                    ))
                })?;

                Ok(true)
            }
            None => Err(ForgeError::malformed("Missing current parent information")),
        }
    }

    fn verify_identity(
        issue: &Value,
        repo: &str,
        number: u64,
        node_id: &str,
    ) -> Result<(), ForgeError> {
        let repository = issue
            .pointer("/repository/nameWithOwner")
            .and_then(Value::as_str)
            .ok_or_else(|| ForgeError::malformed("Missing issue repository"))?;

        if !repository.eq_ignore_ascii_case(repo)
            || issue.get("number").and_then(Value::as_u64) != Some(number)
            || issue.get("id").and_then(Value::as_str) != Some(node_id)
        {
            return Err(ForgeError::malformed(format!(
                "Unexpected repository or identity for issue #{number}"
            )));
        }

        Ok(())
    }
}
