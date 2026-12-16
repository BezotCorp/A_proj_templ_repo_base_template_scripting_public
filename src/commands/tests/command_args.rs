use crate::commands::CommandArgs;

fn args(values: &[&str]) -> CommandArgs {
    CommandArgs::new(values.iter().map(ToString::to_string).collect())
}

#[test]
fn extract_flag_value_returns_what_follows_the_flag() {
    let args = args(&["automation", "scan", "--repo", "o/r"]);

    assert_eq!(
        args.extract_flag_value("--repo").ok(),
        Some("o/r".to_string())
    );
}

#[test]
fn extract_flag_value_fails_when_the_flag_is_absent() {
    let error = args(&["automation"])
        .extract_flag_value("--repo")
        .err()
        .expect("absent flag");

    assert_eq!(error.to_string(), "flag is required");
}

#[test]
fn extract_flag_value_fails_when_the_flag_is_last() {
    let error = args(&["automation", "--repo"])
        .extract_flag_value("--repo")
        .err()
        .expect("flag without value");

    assert_eq!(error.to_string(), "flag requires a value");
}

#[test]
fn extract_flag_value_uses_the_first_occurrence() {
    let args = args(&["--repo", "first/one", "--repo", "second/two"]);

    assert_eq!(
        args.extract_flag_value("--repo").ok(),
        Some("first/one".to_string())
    );
}

#[test]
fn has_flag_looks_at_every_argument() {
    let args = args(&["automation", "scan", "--full"]);

    assert!(args.has_flag("--full"));
    assert!(!args.has_flag("--strict"));
}

#[test]
fn subcommand_is_the_third_argument() {
    assert_eq!(args(&["bin", "automation", "scan"]).subcommand(), "scan");
}

#[test]
fn subcommand_is_empty_when_there_is_none() {
    assert_eq!(args(&["bin", "automation"]).subcommand(), "");
}

#[test]
fn resolve_repo_prefers_the_flag() {
    let args = args(&["--repo", "octo/repo"]);

    assert_eq!(args.resolve_repo(), Ok("octo/repo".to_string()));
}

#[test]
fn resolve_issue_number_accepts_a_hash_prefix() {
    assert_eq!(args(&["--issue", "#42"]).resolve_issue_number(), Ok(42));
    assert_eq!(args(&["--issue", "42"]).resolve_issue_number(), Ok(42));
}

#[test]
fn resolve_issue_number_explains_what_is_missing_or_invalid() {
    assert_eq!(
        args(&[]).resolve_issue_number(),
        Err("Missing issue number. Use --issue <number>.".to_string())
    );
    assert!(
        args(&["--issue", "abc"])
            .resolve_issue_number()
            .err()
            .expect("not a number")
            .starts_with("Invalid issue number")
    );
}

#[test]
fn resolve_item_number_accepts_either_flag() {
    assert_eq!(args(&["--pr", "7"]).resolve_item_number(), Ok(7));
    assert_eq!(args(&["--pr-number", "8"]).resolve_item_number(), Ok(8));
}

#[test]
fn resolve_item_number_prefers_pr_over_pr_number() {
    let args = args(&["--pr-number", "8", "--pr", "7"]);

    assert_eq!(args.resolve_item_number(), Ok(7));
}

#[test]
fn resolve_item_number_explains_what_is_missing_or_invalid() {
    assert_eq!(
        args(&[]).resolve_item_number(),
        Err("Missing PR number. Use --pr <number>.".to_string())
    );
    assert!(
        args(&["--pr", "x"])
            .resolve_item_number()
            .err()
            .expect("not a number")
            .starts_with("Invalid PR number")
    );
}
