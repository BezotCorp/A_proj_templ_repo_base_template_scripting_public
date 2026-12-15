use crate::automation::ChangeCategory;

#[test]
fn rust_sources_are_identified() {
    assert_eq!(
        ChangeCategory::classify("crates/automation/src/lib.rs"),
        ChangeCategory::Rust
    );
}

#[test]
fn cargo_manifests_are_workspace_files() {
    assert_eq!(
        ChangeCategory::classify("crates/automation/Cargo.toml"),
        ChangeCategory::Workspace
    );
}

#[test]
fn npm_manifests_are_workspace_files() {
    assert_eq!(
        ChangeCategory::classify("extension/package.json"),
        ChangeCategory::Workspace
    );
}

#[test]
fn documentation_takes_priority_over_source_extensions() {
    assert_eq!(
        ChangeCategory::classify("docs/examples/example.rs"),
        ChangeCategory::Documentation
    );
}

#[test]
fn github_workflows_are_identified() {
    assert_eq!(
        ChangeCategory::classify(".github/workflows/ci.yml"),
        ChangeCategory::Workflows
    );
}

#[test]
fn gitea_workflows_are_identified() {
    assert_eq!(
        ChangeCategory::classify(".gitea/workflows/ci.yml"),
        ChangeCategory::Workflows
    );
}

#[test]
fn shell_scripts_are_identified() {
    assert_eq!(
        ChangeCategory::classify("scripts/release.sh"),
        ChangeCategory::Shell
    );
}

#[test]
fn typescript_sources_are_identified() {
    assert_eq!(
        ChangeCategory::classify("extension/src/main.ts"),
        ChangeCategory::JavaScript
    );
}

#[test]
fn unknown_files_have_a_fallback_category() {
    assert_eq!(
        ChangeCategory::classify("unknown.custom"),
        ChangeCategory::Other
    );
}
