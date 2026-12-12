use crate::storage::PublishOutcome;

fn published(revision: &str) -> PublishOutcome {
    PublishOutcome::Published(revision.to_string())
}

#[test]
fn revision_is_only_known_once_published() {
    assert_eq!(published("abc").revision(), Some("abc"));
    assert_eq!(PublishOutcome::Unchanged.revision(), None);
    assert_eq!(PublishOutcome::Conflict.revision(), None);
}

#[test]
fn short_revision_keeps_seven_characters() {
    assert_eq!(
        published("0123456789abcdef").short_revision(),
        Some("0123456")
    );
}

#[test]
fn short_revision_keeps_a_revision_shorter_than_seven_characters() {
    assert_eq!(published("abc").short_revision(), Some("abc"));
}

#[test]
fn short_revision_is_none_without_a_publication() {
    assert_eq!(PublishOutcome::Conflict.short_revision(), None);
}

#[test]
fn require_change_returns_the_revision_when_published() {
    let revision = published("abc").require_change(|| "unchanged".into());

    assert_eq!(revision, Ok(Some("abc".to_string())));
}

#[test]
fn require_change_signals_a_conflict_with_none() {
    let revision = PublishOutcome::Conflict.require_change(|| "unchanged".into());

    assert_eq!(revision, Ok(None));
}

#[test]
fn require_change_fails_with_the_given_error_when_nothing_changed() {
    let revision = PublishOutcome::Unchanged.require_change(|| "nothing changed".into());

    assert_eq!(revision, Err("nothing changed".to_string()));
}
