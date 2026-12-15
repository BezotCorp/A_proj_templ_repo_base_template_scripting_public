use crate::forges::{ForgeKind, RemoteCandidate};

#[test]
fn parses_github_https_remote() -> Result<(), String> {
    let remote = RemoteCandidate::parse("origin", "https://github.com/BezotCorp/example.git")?;

    assert_eq!(remote.name(), "origin");
    assert_eq!(remote.host(), "github.com");
    assert_eq!(remote.web_url(), Some("https://github.com"));
    assert_eq!(remote.repository(), "BezotCorp/example");
    assert_eq!(remote.kind_hint(), Some(ForgeKind::Github));

    Ok(())
}

#[test]
fn parses_github_scp_remote() -> Result<(), String> {
    let remote = RemoteCandidate::parse("origin", "git@github.com:BezotCorp/example.git")?;

    assert_eq!(remote.host(), "github.com");
    assert_eq!(remote.web_url(), Some("https://github.com"));
    assert_eq!(remote.repository(), "BezotCorp/example");
    assert_eq!(remote.kind_hint(), Some(ForgeKind::Github));

    Ok(())
}

#[test]
fn parses_gitea_dot_com_remote() -> Result<(), String> {
    let remote = RemoteCandidate::parse("gitea", "https://gitea.com/BezotCorp/example.git")?;

    assert_eq!(remote.host(), "gitea.com");
    assert_eq!(remote.web_url(), Some("https://gitea.com"));
    assert_eq!(remote.repository(), "BezotCorp/example");
    assert_eq!(remote.kind_hint(), Some(ForgeKind::Gitea));

    Ok(())
}

#[test]
fn preserves_self_hosted_https_instance_path() -> Result<(), String> {
    let remote = RemoteCandidate::parse(
        "company",
        "https://git.example.test/code/BezotCorp/example.git",
    )?;

    assert_eq!(remote.host(), "git.example.test");
    assert_eq!(remote.web_url(), Some("https://git.example.test/code"));
    assert_eq!(remote.repository(), "BezotCorp/example");
    assert_eq!(remote.kind_hint(), None);

    Ok(())
}

#[test]
fn unknown_ssh_host_requires_provider_and_url_resolution() -> Result<(), String> {
    let remote = RemoteCandidate::parse("company", "git@git.example.test:BezotCorp/example.git")?;

    assert_eq!(remote.host(), "git.example.test");
    assert_eq!(remote.web_url(), None);
    assert_eq!(remote.repository(), "BezotCorp/example");
    assert_eq!(remote.kind_hint(), None);

    Ok(())
}

#[test]
fn credentials_are_not_exposed_in_https_instance() -> Result<(), String> {
    let remote = RemoteCandidate::parse(
        "origin",
        "https://secret-user:secret-token@github.com/BezotCorp/example.git",
    )?;

    assert_eq!(remote.web_url(), Some("https://github.com"));
    assert!(!remote.display().contains("secret-user"));
    assert!(!remote.display().contains("secret-token"));

    Ok(())
}
