use crate::forges::{ForgeConfigResolver, ForgeKind, ForgeRuntime};

#[test]
fn explicit_forge_wins_over_runtime_and_remote() -> Result<(), String> {
    assert_eq!(
        ForgeConfigResolver::resolve_kind(
            Some(ForgeKind::Gitea),
            ForgeRuntime::Github,
            Some(ForgeKind::Github),
        )?,
        Some(ForgeKind::Gitea),
    );

    Ok(())
}

#[test]
fn workflow_runtime_wins_over_local_remote_hint() -> Result<(), String> {
    assert_eq!(
        ForgeConfigResolver::resolve_kind(None, ForgeRuntime::Gitea, Some(ForgeKind::Github),)?,
        Some(ForgeKind::Gitea),
    );

    assert_eq!(
        ForgeConfigResolver::resolve_kind(None, ForgeRuntime::Github, Some(ForgeKind::Gitea),)?,
        Some(ForgeKind::Github),
    );

    Ok(())
}

#[test]
fn local_execution_uses_remote_hint() -> Result<(), String> {
    assert_eq!(
        ForgeConfigResolver::resolve_kind(None, ForgeRuntime::Local, Some(ForgeKind::Github),)?,
        Some(ForgeKind::Github),
    );

    assert_eq!(
        ForgeConfigResolver::resolve_kind(None, ForgeRuntime::Local, Some(ForgeKind::Gitea),)?,
        Some(ForgeKind::Gitea),
    );

    Ok(())
}

#[test]
fn unresolved_local_provider_remains_ambiguous() -> Result<(), String> {
    assert_eq!(
        ForgeConfigResolver::resolve_kind(None, ForgeRuntime::Local, None,)?,
        None,
    );

    Ok(())
}
