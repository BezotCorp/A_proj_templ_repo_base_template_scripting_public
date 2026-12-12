use crate::forges::{ForgeError, RepoPath};

fn parses(repo: &str) -> bool {
    RepoPath::parse(repo).is_ok()
}

#[test]
fn accepts_an_owner_and_a_name() {
    let repo = RepoPath::parse("octo-org/my_repo.rs").expect("valid repository");

    assert_eq!(repo.as_str(), "octo-org/my_repo.rs");
}

#[test]
fn refuses_a_path_without_exactly_an_owner_and_a_name() {
    assert!(!parses("repo"));
    assert!(!parses("/repo"));
    assert!(!parses("owner/"));
    assert!(!parses("a/b/c"));
    assert!(!parses(""));
}

#[test]
fn refuses_dot_segments_that_escape_the_path() {
    assert!(!parses("../repo"));
    assert!(!parses("owner/.."));
    assert!(!parses("./repo"));
}

#[test]
fn refuses_characters_that_do_not_belong_in_a_url_path() {
    assert!(!parses("owner/re po"));
    assert!(!parses("owner/repo?x=1"));
    assert!(!parses("ow#ner/repo"));
}

#[test]
fn the_error_names_the_repository() {
    let error = RepoPath::parse("nope").err().expect("invalid repository");

    assert!(matches!(error, ForgeError::InvalidRepository(ref repo) if repo == "nope"));
    assert_eq!(
        error.to_string(),
        "Invalid repository 'nope': expected <owner>/<name>."
    );
}
