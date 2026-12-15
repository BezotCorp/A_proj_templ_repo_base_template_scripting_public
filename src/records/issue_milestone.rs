use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IssueMilestone {
    id: u64,
    title: String,
    closed: bool,
}

impl IssueMilestone {
    pub(crate) fn from_json(value: &Value) -> Result<Option<Self>, String> {
        let Some(milestone) = value.get("milestone") else {
            return Ok(None);
        };

        if milestone.is_null() {
            return Ok(None);
        }

        let id = milestone
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| "Milestone without a positive identifier.".to_string())?;

        let title = milestone
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .ok_or_else(|| "Milestone without a title.".to_string())?
            .to_string();

        let state = milestone
            .get("state")
            .and_then(Value::as_str)
            .ok_or_else(|| "Milestone without a state.".to_string())?;

        let closed = if state.eq_ignore_ascii_case("closed") {
            true
        } else if state.eq_ignore_ascii_case("open") {
            false
        } else {
            return Err(format!("Unsupported milestone state: {state}."));
        };

        Ok(Some(Self { id, title, closed }))
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }
}
