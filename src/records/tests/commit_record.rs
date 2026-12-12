use crate::test_support::commit;

const AT: &str = "2026-01-01T00:00:00Z";

#[test]
fn subject_is_the_first_line_of_the_message() {
    let record = commit("abc", AT, "feat: add scan\n\nLonger explanation.");

    assert_eq!(record.subject(), "feat: add scan");
}

#[test]
fn subject_of_a_single_line_message_is_the_message() {
    assert_eq!(commit("abc", AT, "fix: typo").subject(), "fix: typo");
}

#[test]
fn subject_is_trimmed() {
    assert_eq!(
        commit("abc", AT, "  fix: typo  \nbody").subject(),
        "fix: typo"
    );
}

#[test]
fn subject_stops_at_an_escaped_newline() {
    assert_eq!(commit("abc", AT, "fix: typo\\nbody").subject(), "fix: typo");
}

#[test]
fn subject_of_an_empty_message_is_empty() {
    assert_eq!(commit("abc", AT, "").subject(), "");
}

#[test]
fn short_sha_is_the_first_seven_characters() {
    assert_eq!(commit("0123456789abcdef", AT, "m").short_sha(), "0123456");
}
