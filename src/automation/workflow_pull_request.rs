use std::collections::BTreeSet;

use serde_json::Value;

/// Resolves pull request associations from a workflow event.
pub(crate) struct WorkflowPullRequest;

impl WorkflowPullRequest {
    pub(crate) fn resolve(payload: &str) -> Result<Option<u64>, String> {
        let event: Value = serde_json::from_str(payload)
            .map_err(|error| format!("Invalid workflow event JSON: {error}"))?;

        if !event.is_object() {
            return Err("Workflow event must be a JSON object.".to_string());
        }

        if let Some(run) = event.get("workflow_run") {
            if !run.is_object() {
                return Err("Invalid workflow_run object.".to_string());
            }

            return Self::from_associations(run.get("pull_requests"));
        }

        if let Some(pull) = event.get("pull_request") {
            return Self::number(pull).map(Some);
        }

        if let Some(associations) = event.get("pull_requests") {
            return Self::from_associations(Some(associations));
        }

        Ok(None)
    }

    fn from_associations(value: Option<&Value>) -> Result<Option<u64>, String> {
        let Some(value) = value else {
            return Ok(None);
        };

        if value.is_null() {
            return Ok(None);
        }

        let associations = value
            .as_array()
            .ok_or_else(|| "Invalid pull_requests collection.".to_string())?;

        let numbers = associations
            .iter()
            .map(Self::number)
            .collect::<Result<BTreeSet<_>, _>>()?;

        if numbers.len() > 1 {
            return Err(format!(
                "Workflow run is associated with multiple pull requests: {}.",
                numbers
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }

        Ok(numbers.into_iter().next())
    }

    fn number(value: &Value) -> Result<u64, String> {
        value
            .get("number")
            .and_then(Value::as_u64)
            .filter(|number| *number > 0)
            .ok_or_else(|| "Pull request association without a positive number.".to_string())
    }
}
