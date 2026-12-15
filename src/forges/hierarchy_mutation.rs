use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::actions::ActionOutcome;
use crate::constants::LABEL_REQUIRED_MISSING;
use crate::forges::{ForgeError, RepoPath, Transport};
use crate::records::IssueRelationships;

pub(crate) struct HierarchyMutation;

impl HierarchyMutation {
    pub(crate) fn execute(
        transport: &Transport,
        repo: &str,
        number: u64,
        open: bool,
        expected: &IssueRelationships,
        requirements: &BTreeMap<u64, bool>,
    ) -> Result<ActionOutcome, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let repo = repo.as_str();

        if number == 0
            || requirements.is_empty()
            || requirements.contains_key(&number)
            || requirements.contains_key(&0)
        {
            return Err(ForgeError::malformed("Invalid hierarchy mutation"));
        }

        if !open && requirements.values().any(|state| *state) {
            return Err(ForgeError::malformed(
                "Cannot close an issue with open requirements",
            ));
        }

        let path = format!("repos/{repo}/issues/{number}");
        let current = transport.get(&path)?;

        let current_open = Self::verify_issue(&current, number)?;

        let body = match current.get("body") {
            Some(Value::String(body)) => body.as_str(),
            Some(Value::Null) => "",
            _ => {
                return Err(ForgeError::malformed("Missing hierarchy issue description"));
            }
        };

        let relationships = IssueRelationships::parse(body);

        if relationships.parent() != expected.parent() || relationships.tasks() != expected.tasks()
        {
            return Err(ForgeError::malformed(format!(
                "Hierarchy declaration changed for issue #{number}"
            )));
        }

        if current_open == open {
            return Ok(ActionOutcome::HierarchyIssueAlreadySynchronized);
        }

        for (required, expected_open) in requirements {
            let target = transport.get(&format!("repos/{repo}/issues/{required}"))?;

            let actual_open = Self::verify_issue(&target, *required)?;

            if actual_open != *expected_open {
                return Err(ForgeError::malformed(format!(
                    "Requirement #{required} changed before updating issue #{number}"
                )));
            }
        }

        let state = if open { "open" } else { "closed" };

        let response = transport.patch_json(&path, &json!({ "state": state }))?;

        let actual = Self::verify_issue(&response, number)?;

        if actual != open {
            return Err(ForgeError::malformed(format!(
                "The forge did not confirm the requested state for issue #{number}"
            )));
        }

        if open {
            Ok(ActionOutcome::HierarchyIssueReopened)
        } else {
            Ok(ActionOutcome::HierarchyIssueClosed)
        }
    }

    fn verify_issue(value: &Value, number: u64) -> Result<bool, ForgeError> {
        if value.get("number").and_then(Value::as_u64) != Some(number)
            || value
                .get("pull_request")
                .is_some_and(|entry| !entry.is_null())
        {
            return Err(ForgeError::malformed(format!(
                "Unexpected issue identity for #{number}"
            )));
        }

        let labels = value
            .get("labels")
            .and_then(Value::as_array)
            .ok_or_else(|| ForgeError::malformed("Missing issue labels"))?;

        for label in labels {
            let name = label
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| ForgeError::malformed("Invalid issue label"))?;

            if name == LABEL_REQUIRED_MISSING {
                return Err(ForgeError::malformed(format!(
                    "Required information is missing on issue #{number}"
                )));
            }
        }

        match value.get("state").and_then(Value::as_str) {
            Some("open") => Ok(true),
            Some("closed") => Ok(false),
            _ => Err(ForgeError::malformed("Invalid issue state")),
        }
    }
}
