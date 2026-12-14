use crate::automation::BranchPolicy;
use crate::storage::BranchName;

#[test]
fn accepts_development_as_main_source() {
    assert!(BranchPolicy::validate_main_source("dev").is_ok());
}

#[test]
fn accepts_hotfix_as_main_source() {
    assert!(BranchPolicy::validate_main_source("hotfix/urgent").is_ok());
}

#[test]
fn accepts_nested_hotfix_as_main_source() {
    assert!(BranchPolicy::validate_main_source("hotfix/api/urgent").is_ok());
}

#[test]
fn rejects_feature_as_main_source() {
    assert!(BranchPolicy::validate_main_source("feat/example").is_err());
}

#[test]
fn rejects_main_as_main_source() {
    assert!(BranchPolicy::validate_main_source("main").is_err());
}

#[test]
fn rejects_empty_hotfix_name() {
    assert!(BranchPolicy::validate_main_source("hotfix/").is_err());
}

#[test]
fn rejects_similar_branch_prefixes() {
    for branch in ["development", "dev-copy", "hotfixes/a", "hotfix-a"] {
        assert!(BranchPolicy::validate_main_source(branch).is_err());
    }
}

#[test]
fn rejects_malformed_branch_names() {
    for branch in [
        "",
        "@",
        ".hidden",
        "feature/.hidden",
        "refs/heads/dev",
        "dev.lock",
        "feature/test.lock/child",
        "feat//example",
        "feat/../example",
        "-option",
        "/absolute",
        "branch.",
        "invalid branch",
        "branch\nname",
        "branch:reference",
    ] {
        assert!(BranchName::validate(branch).is_err(), "{branch}");
    }
}

#[test]
fn accepts_supported_branch_names() {
    for branch in [
        "main",
        "dev",
        "automation-branch",
        "sync/main-into-dev",
        "feat/example_1",
        "release/1.2.3",
    ] {
        assert!(BranchName::validate(branch).is_ok(), "{branch}");
    }
}
