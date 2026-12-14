use serde_json::Value;

use crate::forges::ForgeError;

/// Validated identifier returned by a pull request creation endpoint.
pub(crate) struct CreatedPullRequest {
    number: u64,
}

impl CreatedPullRequest {
    pub(crate) fn from_json(value: &Value) -> Result<Self, ForgeError> {
        let number = value
            .get("number")
            .and_then(Value::as_u64)
            .filter(|number| *number > 0)
            .ok_or_else(|| {
                ForgeError::malformed("Pull request creation response without a positive number")
            })?;

        Ok(Self { number })
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }
}
