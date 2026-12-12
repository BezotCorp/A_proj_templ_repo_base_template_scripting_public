use crate::forges::ForgeError;

fn api(status: u16) -> ForgeError {
    ForgeError::Api {
        status,
        message: "message".to_string(),
    }
}

#[test]
fn only_a_404_api_error_is_not_found() {
    assert!(api(404).is_not_found());
    assert!(!api(403).is_not_found());
    assert!(!api(500).is_not_found());
}

#[test]
fn other_errors_are_not_not_found() {
    assert!(!ForgeError::malformed("payload").is_not_found());
    assert!(!ForgeError::RateLimitExhausted { attempts: 3 }.is_not_found());
}

#[test]
fn field_errors_are_reported_as_malformed_responses() {
    assert_eq!(
        ForgeError::field("missing `title`".to_string()).to_string(),
        "Unexpected forge response: missing `title`"
    );
}
