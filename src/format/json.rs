use serde_json::Value;

use crate::format::Timestamp;

/// Typed access to the fields of a forge payload. A missing required field is an error,
/// never a silent default.
pub(crate) struct Json;

impl Json {
    pub(crate) fn required_str(value: &Value, path: &[&str]) -> Result<String, String> {
        path.iter()
            .try_fold(value, |current, key| current.get(key))
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| format!("missing string field `{}`", path.join(".")))
    }

    pub(crate) fn optional_str(value: &Value, key: &str) -> Option<String> {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(ToString::to_string)
    }

    /// A required RFC 3339 field, normalized to UTC.
    pub(crate) fn required_time(value: &Value, path: &[&str]) -> Result<String, String> {
        Timestamp::normalize(&Self::required_str(value, path)?)
    }

    pub(crate) fn optional_time(value: &Value, key: &str) -> Result<Option<String>, String> {
        Self::optional_str(value, key)
            .map(|raw| Timestamp::normalize(&raw))
            .transpose()
    }

    /// The elements of an array field; absent or `null` means empty.
    pub(crate) fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
        value
            .get(key)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
}
