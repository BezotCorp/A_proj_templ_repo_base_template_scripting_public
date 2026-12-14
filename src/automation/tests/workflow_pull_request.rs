use crate::automation::WorkflowPullRequest;

#[test]
fn resolves_workflow_run_pull_request() -> Result<(), String> {
    let payload = r#"{"workflow_run":{"pull_requests":[{"number":42}]}}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, Some(42));

    Ok(())
}

#[test]
fn resolves_direct_pull_request_event() -> Result<(), String> {
    let payload = r#"{"pull_request":{"number":19}}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, Some(19));

    Ok(())
}

#[test]
fn resolves_root_associations() -> Result<(), String> {
    let payload = r#"{"pull_requests":[{"number":12}]}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, Some(12));

    Ok(())
}

#[test]
fn ignores_unrelated_numbers() -> Result<(), String> {
    let payload = r#"{
        "number": 123,
        "issue": {"number": 55},
        "workflow_run": {
            "run_number": 99,
            "pull_requests": [{"number": 42}]
        }
    }"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, Some(42));

    Ok(())
}

#[test]
fn ignores_empty_associations() -> Result<(), String> {
    let payload = r#"{"workflow_run":{"pull_requests":[]}}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, None);

    Ok(())
}

#[test]
fn ignores_missing_associations() -> Result<(), String> {
    let payload = r#"{"workflow_run":{"id":123}}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, None);

    Ok(())
}

#[test]
fn ignores_null_associations() -> Result<(), String> {
    let payload = r#"{"workflow_run":{"pull_requests":null}}"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, None);

    Ok(())
}

#[test]
fn deduplicates_identical_associations() -> Result<(), String> {
    let payload = r#"{
        "workflow_run": {
            "pull_requests": [{"number":42},{"number":42}]
        }
    }"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, Some(42));

    Ok(())
}

#[test]
fn rejects_ambiguous_associations() {
    let payload = r#"{
        "workflow_run": {
            "pull_requests": [{"number":42},{"number":43}]
        }
    }"#;

    assert!(WorkflowPullRequest::resolve(payload).is_err());
}

#[test]
fn rejects_invalid_json() {
    assert!(WorkflowPullRequest::resolve("{").is_err());
}

#[test]
fn rejects_invalid_root() {
    assert!(WorkflowPullRequest::resolve("[]").is_err());
}

#[test]
fn rejects_zero_pull_request_number() {
    let payload = r#"{"pull_request":{"number":0}}"#;

    assert!(WorkflowPullRequest::resolve(payload).is_err());
}

#[test]
fn rejects_negative_pull_request_number() {
    let payload = r#"{"pull_request":{"number":-1}}"#;

    assert!(WorkflowPullRequest::resolve(payload).is_err());
}

#[test]
fn rejects_missing_pull_request_number() {
    let payload = r#"{"workflow_run":{"pull_requests":[{}]}}"#;

    assert!(WorkflowPullRequest::resolve(payload).is_err());
}

#[test]
fn rejects_invalid_association_type() {
    let payload = r#"{"workflow_run":{"pull_requests":"invalid"}}"#;

    assert!(WorkflowPullRequest::resolve(payload).is_err());
}

#[test]
fn never_extracts_numbers_from_event_text() -> Result<(), String> {
    let payload = r#"{
        "message": "pull_requests: [{number: 123}]",
        "number": 456
    }"#;

    assert_eq!(WorkflowPullRequest::resolve(payload)?, None);

    Ok(())
}
