use crate::forges::ForgeRuntime;

#[test]
fn gitea_marker_wins_over_github_compatibility_marker() {
    assert_eq!(ForgeRuntime::from_markers(true, true), ForgeRuntime::Gitea);
}

#[test]
fn github_marker_selects_github_without_gitea() {
    assert_eq!(
        ForgeRuntime::from_markers(false, true),
        ForgeRuntime::Github
    );
}

#[test]
fn no_workflow_marker_means_local_execution() {
    assert_eq!(
        ForgeRuntime::from_markers(false, false),
        ForgeRuntime::Local
    );
}
