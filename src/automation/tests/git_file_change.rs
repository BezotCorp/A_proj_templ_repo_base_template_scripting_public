use crate::commands::GitFileChange;

#[test]
fn empty_diff_has_no_changes() {
    assert!(
        GitFileChange::parse_all(b"")
            .expect("empty diff")
            .is_empty()
    );
}

#[test]
fn text_statistics_are_preserved() {
    let changes = GitFileChange::parse_all(b"14\t3\tsrc/main.rs\0").expect("text diff");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].path(), "src/main.rs");
    assert_eq!(changes[0].additions(), Some(14));
    assert_eq!(changes[0].deletions(), Some(3));
    assert!(!changes[0].is_binary());
}

#[test]
fn binary_changes_have_no_line_statistics() {
    let changes = GitFileChange::parse_all(b"-\t-\tassets/logo.png\0").expect("binary diff");

    assert!(changes[0].is_binary());
    assert_eq!(changes[0].additions(), None);
    assert_eq!(changes[0].deletions(), None);
}

#[test]
fn rename_preserves_both_paths() {
    let changes = GitFileChange::parse_all(b"0\t0\t\0src/old.rs\0src/new.rs\0").expect("rename");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].previous_path(), Some("src/old.rs"));
    assert_eq!(changes[0].path(), "src/new.rs");
}

#[test]
fn renamed_file_preserves_its_modified_lines() {
    let changes = GitFileChange::parse_all(b"8\t2\t\0old.rs\0new.rs\0").expect("modified rename");

    assert_eq!(changes[0].additions(), Some(8));
    assert_eq!(changes[0].deletions(), Some(2));
}

#[test]
fn filenames_can_contain_tabs() {
    let changes = GitFileChange::parse_all(b"1\t0\tsrc/a\tb.rs\0").expect("tab in path");

    assert_eq!(changes[0].path(), "src/a\tb.rs");
}

#[test]
fn filenames_can_contain_newlines() {
    let changes = GitFileChange::parse_all(b"1\t0\tsrc/a\nb.rs\0").expect("newline in path");

    assert_eq!(changes[0].path(), "src/a\nb.rs");
}

#[test]
fn multiple_changes_are_parsed_in_order() {
    let changes = GitFileChange::parse_all(b"1\t0\ta.rs\0-\t-\tb.png\0").expect("multiple changes");

    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].path(), "a.rs");
    assert_eq!(changes[1].path(), "b.png");
}

#[test]
fn incomplete_record_is_rejected() {
    assert!(GitFileChange::parse_all(b"1\t2\ta.rs").is_err());
}

#[test]
fn partial_rename_is_rejected() {
    assert!(GitFileChange::parse_all(b"1\t2\t\0old.rs\0").is_err());
}

#[test]
fn inconsistent_binary_counts_are_rejected() {
    assert!(GitFileChange::parse_all(b"-\t2\ta.rs\0").is_err());
}

#[test]
fn invalid_line_counts_are_rejected() {
    assert!(GitFileChange::parse_all(b"invalid\t2\ta.rs\0").is_err());
}

#[test]
fn empty_rename_destination_is_rejected() {
    assert!(GitFileChange::parse_all(b"0\t0\t\0old.rs\0\0").is_err());
}
