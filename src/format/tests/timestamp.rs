use crate::format::Timestamp;

#[test]
fn normalize_converts_to_utc() {
    assert_eq!(
        Timestamp::normalize("2026-03-01T23:30:00-02:00"),
        Ok("2026-03-02T01:30:00Z".to_string())
    );
}

#[test]
fn normalize_drops_fractional_seconds() {
    assert_eq!(
        Timestamp::normalize("2026-03-01T12:00:00.987Z"),
        Ok("2026-03-01T12:00:00Z".to_string())
    );
}

#[test]
fn normalize_refuses_a_malformed_timestamp() {
    let error = Timestamp::normalize("2026-03-01")
        .err()
        .expect("not RFC 3339");

    assert!(error.starts_with("Invalid RFC 3339 timestamp '2026-03-01'"));
}

#[test]
fn normalized_timestamps_sort_chronologically() {
    let earlier = Timestamp::normalize("2026-03-01T10:00:00+02:00").expect("valid");
    let later = Timestamp::normalize("2026-03-01T09:00:00Z").expect("valid");

    assert!(earlier < later);
}

#[test]
fn minus_minutes_crosses_day_boundaries() {
    assert_eq!(
        Timestamp::minus_minutes("2026-01-01T00:10:00Z", 15),
        Ok("2025-12-31T23:55:00Z".to_string())
    );
}

#[test]
fn now_is_a_normalized_timestamp() {
    let now = Timestamp::now().expect("clock");

    assert_eq!(Timestamp::normalize(&now), Ok(now));
}
