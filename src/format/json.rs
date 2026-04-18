use serde_json::{Value, from_slice};

pub(crate) fn parse_json(input: &[u8], label: &str) -> Result<Value, String> {
    from_slice(input).map_err(|error| format!("Failed to parse {label} JSON: {error}"))
}

pub(crate) fn json_string(payload: &Value, key: &str) -> String {
    payload
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub(crate) fn json_object_string_list(payload: &Value, key: &str, field: &str) -> Vec<String> {
    payload
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.get(field).and_then(Value::as_str))
        .map(ToString::to_string)
        .collect()
}

pub(crate) fn value_json() -> Value {
    Value::Object(Default::default())
}
