use crate::automation::SyncBranches;
use crate::commands::CommandArgs;

fn branches(source: &str, target: &str, sync: &str) -> Result<SyncBranches, String> {
    SyncBranches::new(source.to_string(), target.to_string(), sync.to_string())
}

#[test]
fn resolves_default_synchronization_branches() -> Result<(), String> {
    let args = CommandArgs::new(vec![
        "automation".to_string(),
        "automation".to_string(),
        "sync-branch".to_string(),
    ]);

    let config = SyncBranches::from_args(&args)?;

    assert_eq!(config.source(), "main");
    assert_eq!(config.target(), "dev");
    assert_eq!(config.sync(), "sync/main-into-dev");

    Ok(())
}

#[test]
fn supports_custom_synchronization_branches() -> Result<(), String> {
    let config = branches("release/1", "integration", "sync/release-1")?;

    assert_eq!(config.source(), "release/1");
    assert_eq!(config.target(), "integration");
    assert_eq!(config.sync(), "sync/release-1");

    Ok(())
}

#[test]
fn rejects_identical_source_and_target() {
    assert!(branches("dev", "dev", "sync/example").is_err());
}

#[test]
fn rejects_identical_source_and_sync() {
    assert!(branches("sync/example", "dev", "sync/example").is_err());
}

#[test]
fn rejects_identical_target_and_sync() {
    assert!(branches("main", "sync/example", "sync/example").is_err());
}

#[test]
fn rejects_protected_technical_branches() {
    for branch in ["main", "dev", "automation-branch", "feature"] {
        assert!(branches("release", "integration", branch).is_err());
    }
}

#[test]
fn rejects_main_as_automatic_target() {
    assert!(branches("dev", "main", "sync/dev-into-main").is_err());
}

#[test]
fn protects_automation_storage_branch() {
    assert!(branches("automation-branch", "dev", "sync/example").is_err());

    assert!(branches("main", "automation-branch", "sync/example").is_err());
}

#[test]
fn builds_synchronization_title() -> Result<(), String> {
    let config = branches("main", "dev", "sync/main-into-dev")?;

    assert_eq!(config.title(), "Sync main into dev");

    Ok(())
}

#[test]
fn rejects_missing_explicit_branch_value() {
    let args = CommandArgs::new(vec![
        "automation".to_string(),
        "automation".to_string(),
        "sync-branch".to_string(),
        "--source-branch".to_string(),
    ]);

    assert!(SyncBranches::from_args(&args).is_err());
}
