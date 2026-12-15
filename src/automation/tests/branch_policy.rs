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

#[test]
fn routes_development_to_main() -> Result<(), String> {
    assert_eq!(BranchPolicy::pull_request_target("dev")?, Some("main"));
    Ok(())
}

#[test]
fn routes_hotfix_to_main() -> Result<(), String> {
    assert_eq!(
        BranchPolicy::pull_request_target("hotfix/urgent")?,
        Some("main")
    );
    Ok(())
}

#[test]
fn routes_work_branches_to_development() -> Result<(), String> {
    for branch in [
        "feat/example",
        "fix/example",
        "chore/example",
        "release/1.2.3",
    ] {
        assert_eq!(
            BranchPolicy::pull_request_target(branch)?,
            Some("dev"),
            "{branch}"
        );
    }

    Ok(())
}

#[test]
fn excludes_non_candidate_branches_from_automatic_pull_requests() -> Result<(), String> {
    for branch in ["main", "automation-branch", "sync/main-into-dev"] {
        assert_eq!(BranchPolicy::pull_request_target(branch)?, None, "{branch}");
    }

    Ok(())
}

#[test]
fn derives_conventional_pull_request_titles() -> Result<(), String> {
    assert_eq!(
        BranchPolicy::pull_request_title("feat/automatic-draft-pr")?,
        "feat: automatic draft pr"
    );
    assert_eq!(
        BranchPolicy::pull_request_title("fix/api_failure")?,
        "fix: api failure"
    );
    assert_eq!(
        BranchPolicy::pull_request_title("hotfix/security")?,
        "fix: security"
    );
    assert_eq!(
        BranchPolicy::pull_request_title("dev")?,
        "chore: promote dev to main"
    );

    Ok(())
}
