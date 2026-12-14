use serde_json::json;

use crate::forges::CreatedPullRequest;

#[test]
fn reads_pull_request_number() -> Result<(), String> {
    let response = json!({
        "id": 987654,
        "number": 42,
        "title": "Feature"
    });

    let created = CreatedPullRequest::from_json(&response).map_err(|error| error.to_string())?;

    assert_eq!(created.number(), 42);

    Ok(())
}

#[test]
fn rejects_database_identifier_without_pull_request_number() {
    let response = json!({ "id": 987654 });

    assert!(CreatedPullRequest::from_json(&response).is_err());
}

#[test]
fn rejects_invalid_pull_request_numbers() {
    for response in [
        json!({ "number": 0 }),
        json!({ "number": -1 }),
        json!({ "number": null }),
        json!({ "number": "42" }),
        json!({ "number": 1.5 }),
        json!({}),
        json!([]),
        json!(null),
    ] {
        assert!(
            CreatedPullRequest::from_json(&response).is_err(),
            "{response}"
        );
    }
}

#[test]
fn accepts_large_pull_request_numbers() -> Result<(), String> {
    let response = json!({ "number": 4294967296_u64 });

    let created = CreatedPullRequest::from_json(&response).map_err(|error| error.to_string())?;

    assert_eq!(created.number(), 4294967296_u64);

    Ok(())
}
