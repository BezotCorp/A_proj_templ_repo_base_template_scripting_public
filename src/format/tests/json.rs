use serde_json::json;

use crate::format::Json;

#[test]
fn required_str_follows_the_path() {
    let value = json!({ "commit": { "message": "hello" } });

    assert_eq!(
        Json::required_str(&value, &["commit", "message"]),
        Ok("hello".to_string())
    );
}

#[test]
fn required_str_names_the_missing_field() {
    let value = json!({ "commit": {} });

    assert_eq!(
        Json::required_str(&value, &["commit", "message"]),
        Err("missing string field `commit.message`".to_string())
    );
}

#[test]
fn required_str_refuses_a_value_that_is_not_a_string() {
    assert!(Json::required_str(&json!({ "id": 7 }), &["id"]).is_err());
}

#[test]
fn optional_str_is_none_when_absent_or_not_a_string() {
    let value = json!({ "body": "text", "n": 1, "nothing": null });

    assert_eq!(Json::optional_str(&value, "body"), Some("text".to_string()));
    assert_eq!(Json::optional_str(&value, "n"), None);
    assert_eq!(Json::optional_str(&value, "nothing"), None);
    assert_eq!(Json::optional_str(&value, "absent"), None);
}

#[test]
fn required_time_is_normalized_to_utc() {
    let value = json!({ "at": "2026-03-01T12:00:00+02:00" });

    assert_eq!(
        Json::required_time(&value, &["at"]),
        Ok("2026-03-01T10:00:00Z".to_string())
    );
}

#[test]
fn required_time_refuses_a_malformed_timestamp() {
    assert!(Json::required_time(&json!({ "at": "yesterday" }), &["at"]).is_err());
}

#[test]
fn optional_time_distinguishes_absent_from_malformed() {
    assert_eq!(Json::optional_time(&json!({}), "at"), Ok(None));
    assert_eq!(Json::optional_time(&json!({ "at": null }), "at"), Ok(None));
    assert!(Json::optional_time(&json!({ "at": "yesterday" }), "at").is_err());
}

#[test]
fn array_is_empty_when_absent_or_null() {
    assert!(Json::array(&json!({}), "labels").is_empty());
    assert!(Json::array(&json!({ "labels": null }), "labels").is_empty());
    assert_eq!(Json::array(&json!({ "labels": [1, 2] }), "labels").len(), 2);
}
