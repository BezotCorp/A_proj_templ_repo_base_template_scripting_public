use crate::automation::{BreakingChangeAnalysis, BreakingScopeResolver};
use crate::commands::GitCli;
use crate::records::CommitRecord;
use serde_json::json;

fn commit(sha: &str, message: &str) -> Result<CommitRecord, String> {
    serde_json::from_value(json!({
        "sha": sha,
        "short_sha": sha.chars().take(7).collect::<String>(),
        "message": message,
        "author": null,
        "authored_at": "2026-01-01T00:00:00Z",
        "committed_at": "2026-01-01T00:00:00Z",
        "url": "https://example.invalid/commit",
        "parents": []
    }))
    .map_err(|error| error.to_string())
}

fn render(commits: &[CommitRecord]) -> Result<String, String> {
    let git = GitCli::new();
    let mut resolver = BreakingScopeResolver::new(&git, ".");

    BreakingChangeAnalysis::analyze(commits, &mut resolver).map(|analysis| analysis.render())
}

#[test]
fn renders_empty_analysis() -> Result<(), String> {
    assert_eq!(render(&[])?, "### Validation Gate\n\n- No breaking change");

    Ok(())
}

#[test]
fn detects_conventional_breaking_commits() -> Result<(), String> {
    for message in [
        "feat(core)!: replace configuration",
        "fix(api-v2)!: remove a response field",
        "chore(runtime)!: upgrade the minimum supported version",
    ] {
        let record = commit("abcdef0", message)?;
        let gate = render(&[record])?;

        assert!(gate.contains("- Breaking change"), "{message}");
        assert!(gate.contains("`abcdef0`"), "{message}");
    }

    Ok(())
}

#[test]
fn detects_unscoped_conventional_commits() -> Result<(), String> {
    for message in [
        "feat!: replace the public API",
        "fix!: remove legacy behavior",
        "chore!: change the runtime",
    ] {
        let record = commit("abcdef0", message)?;
        let gate = render(&[record])?;

        assert!(gate.contains("- Breaking change"), "{message}");
        assert!(gate.contains("unresolved scope"), "{message}");
    }

    Ok(())
}

#[test]
fn extracts_explicit_scope() -> Result<(), String> {
    let record = commit("abcdef0", "feat(core)!: replace API")?;
    let gate = render(&[record])?;

    assert!(gate.contains("component(s): `core`"));
    assert!(!gate.contains("unresolved scope"));

    Ok(())
}

#[test]
fn extracts_multiple_scopes_without_duplicates() -> Result<(), String> {
    let record = commit("abcdef0", "feat(api,core,api)!: replace API")?;
    let gate = render(&[record])?;

    assert!(gate.contains("component(s): `api`, `core`"));

    Ok(())
}

#[test]
fn detects_explicit_breaking_footers() -> Result<(), String> {
    for message in [
        "feat(api): replace endpoint\n\nBREAKING CHANGE: remove v1",
        "fix(api): update schema\n\nBREAKING-CHANGE: remove field",
        "chore(api): update dependencies\n\nbreaking_change: new runtime",
        "feat(api): update endpoint\n\n- [x] Breaking change",
        "feat(api): update endpoint\n\n[breaking]",
        "feat(api): update endpoint\n\nBREAKING CHANGE",
        "feat(api): update endpoint\\n\\nBREAKING CHANGE: new payload",
    ] {
        let record = commit("abcdef0", message)?;
        let gate = render(&[record])?;

        assert!(gate.contains("- Breaking change"), "{message}");
        assert!(gate.contains("`api`"), "{message}");
    }

    Ok(())
}

#[test]
fn preserves_subject_scope_for_breaking_footer() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(storage): update format\n\nBREAKING CHANGE: incompatible data",
    )?;

    let gate = render(&[record])?;

    assert!(gate.contains("component(s): `storage`"));

    Ok(())
}

#[test]
fn ignores_negative_and_disabled_markers() -> Result<(), String> {
    for message in [
        "feat: add support without breaking changes",
        "fix: no breaking change",
        "chore: update documentation\n\nNo breaking changes",
        "feat: update API\n\nBreaking change: no",
        "feat: update API\n\nBreaking change: false",
        "feat: update API\n\nBreaking change: none",
        "feat: update API\n\n- [ ] Breaking change",
        "chore: document breaking changes",
        "fix: improve breaking change detection",
        "feat(core): add support",
    ] {
        let record = commit("abcdef0", message)?;

        assert_eq!(
            render(&[record])?,
            "### Validation Gate\n\n- No breaking change",
            "{message}"
        );
    }

    Ok(())
}

#[test]
fn preserves_positive_marker_on_an_independent_line() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(api): replace API\n\nNo breaking changes in storage\nBREAKING CHANGE: remove v1",
    )?;

    assert!(render(&[record])?.contains("- Breaking change"));

    Ok(())
}

#[test]
fn conventional_marker_has_priority_over_negative_prose() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(core)!: replace API\n\nNo breaking changes in other components",
    )?;

    assert!(render(&[record])?.contains("- Breaking change"));

    Ok(())
}

#[test]
fn ignores_empty_messages() -> Result<(), String> {
    for message in ["", "  \n  "] {
        let record = commit("abcdef0", message)?;

        assert_eq!(
            render(&[record])?,
            "### Validation Gate\n\n- No breaking change"
        );
    }

    Ok(())
}

#[test]
fn deduplicates_source_commits() -> Result<(), String> {
    let record = commit("abcdef0", "feat(core)!: replace API")?;
    let gate = render(&[record.clone(), record])?;

    assert_eq!(gate.matches("`abcdef0`").count(), 1);

    Ok(())
}

#[test]
fn excludes_non_breaking_commits_from_sources() -> Result<(), String> {
    let breaking = commit("abcdef0", "feat(core)!: replace API")?;
    let ordinary = commit("1234567", "fix(storage): preserve ordering")?;

    let gate = render(&[breaking, ordinary])?;

    assert!(gate.contains("`abcdef0`"));
    assert!(!gate.contains("`1234567`"));
    assert!(!gate.contains("`storage`"));

    Ok(())
}

#[test]
fn renders_multiple_components_deterministically() -> Result<(), String> {
    let storage = commit("abcdef0", "feat(storage)!: replace format")?;
    let api = commit("1234567", "fix(api)!: remove endpoint")?;

    let first = render(&[storage.clone(), api.clone()])?;
    let second = render(&[api, storage])?;

    assert_eq!(first, second);
    assert!(first.contains("component(s): `api`, `storage`"));
    assert!(first.contains("source commit(s): `1234567`, `abcdef0`"));

    Ok(())
}

#[test]
fn reports_unresolved_scope_without_losing_breaking_status() -> Result<(), String> {
    let record = commit("abcdef0", "feat!: replace API")?;
    let gate = render(&[record])?;

    assert!(gate.contains("- Breaking change"));
    assert!(gate.contains("unresolved scope for commit(s): `abcdef0`"));
    assert!(gate.contains("source commit(s): `abcdef0`"));

    Ok(())
}

#[test]
fn ignores_negative_breaking_footers() -> Result<(), String> {
    for message in [
        "feat(api): extend API\n\nBREAKING CHANGE: no breaking changes",
        "feat(api): extend API\n\nBREAKING CHANGE: no breaking change.",
        "feat(api): extend API\n\nBREAKING CHANGE: not a breaking change",
        "feat(api): extend API\n\nBREAKING-CHANGE: without breaking changes",
        "feat(api): extend API\n\nBREAKING CHANGE: not applicable",
        "feat(api): extend API\n\nBREAKING CHANGE: FALSE",
        "feat(api): extend API\n\nBREAKING CHANGE: 0",
        "feat(api): extend API\n\nBREAKING CHANGE: N/A",
        "feat(api): extend API\n\nBREAKING CHANGE:",
    ] {
        let record = commit("abcdef0", message)?;

        assert_eq!(
            render(&[record])?,
            "### Validation Gate\n\n- No breaking change",
            "{message}"
        );
    }

    Ok(())
}

#[test]
fn preserves_breaking_footer_with_independent_negative_context() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(api): replace endpoint\n\nBREAKING CHANGE: remove v1 without breaking changes to storage",
    )?;

    let gate = render(&[record])?;

    assert!(gate.contains("- Breaking change"));
    assert!(gate.contains("component(s): `api`"));

    Ok(())
}

#[test]
fn preserves_positive_footer_after_negative_footer() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(api): replace endpoint\n\nBREAKING CHANGE: none\nBREAKING CHANGE: remove v1",
    )?;

    let gate = render(&[record])?;

    assert!(gate.contains("- Breaking change"));
    assert!(gate.contains("component(s): `api`"));

    Ok(())
}

#[test]
fn ignores_breaking_mentions_in_ordinary_prose() -> Result<(), String> {
    for message in [
        "chore: document the breaking change policy",
        "fix: improve reporting of breaking change markers",
        "feat: support breaking change analysis",
        "chore: explain how to avoid breaking changes",
        "fix: recognize the BREAKING CHANGE: footer",
    ] {
        let record = commit("abcdef0", message)?;

        assert_eq!(
            render(&[record])?,
            "### Validation Gate\n\n- No breaking change",
            "{message}"
        );
    }

    Ok(())
}

#[test]
fn preserves_conventional_marker_with_disabled_footer() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(api)!: remove endpoint\n\nBREAKING CHANGE: false",
    )?;

    let gate = render(&[record])?;

    assert!(gate.contains("- Breaking change"));
    assert!(gate.contains("component(s): `api`"));

    Ok(())
}

#[test]
fn handles_windows_line_endings() -> Result<(), String> {
    let record = commit(
        "abcdef0",
        "feat(storage): replace format\r\n\r\nBREAKING CHANGE: remove old format\r\n",
    )?;

    let gate = render(&[record])?;

    assert!(gate.contains("- Breaking change"));
    assert!(gate.contains("component(s): `storage`"));

    Ok(())
}

#[test]
fn preserves_distinct_breaking_and_non_breaking_commits() -> Result<(), String> {
    let first = commit("1234567", "feat(api)!: replace endpoint")?;
    let second = commit(
        "2345678",
        "fix(storage): preserve format\n\nBREAKING CHANGE: no breaking changes",
    )?;
    let third = commit("3456789", "chore(runtime)!: upgrade runtime")?;

    let gate = render(&[first, second, third])?;

    assert!(gate.contains("component(s): `api`, `runtime`"));
    assert!(gate.contains("source commit(s): `1234567`, `3456789`"));
    assert!(!gate.contains("`2345678`"));
    assert!(!gate.contains("`storage`"));

    Ok(())
}
