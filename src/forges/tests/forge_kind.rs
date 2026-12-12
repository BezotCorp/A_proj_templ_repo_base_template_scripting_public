use crate::constants::{ENV_FORGE_TOKEN, GITEA_API_PATH, GITHUB_DOTCOM_API_URL};
use crate::forges::ForgeKind;
use crate::format::BaseUrl;

fn url(raw: &str) -> BaseUrl {
    BaseUrl::parse(raw).expect("valid url")
}

#[test]
fn parse_defaults_to_github() {
    assert_eq!(ForgeKind::parse(None), Ok(ForgeKind::Github));
}

#[test]
fn parse_reads_both_forges() {
    assert_eq!(ForgeKind::parse(Some("github")), Ok(ForgeKind::Github));
    assert_eq!(ForgeKind::parse(Some("gitea")), Ok(ForgeKind::Gitea));
}

#[test]
fn parse_rejects_an_unknown_forge_and_lists_the_supported_ones() {
    let error = ForgeKind::parse(Some("gitlab")).expect_err("unsupported forge");

    assert!(error.contains("'gitlab'"));
    assert!(error.contains("github"));
    assert!(error.contains("gitea"));
}

#[test]
fn only_github_has_a_default_instance() {
    assert!(ForgeKind::Github.default_web_url().is_some());
    assert!(ForgeKind::Gitea.default_web_url().is_none());
}

#[test]
fn github_dot_com_uses_its_dedicated_api_host() {
    assert_eq!(
        ForgeKind::Github.api_url(&url("https://github.com")),
        GITHUB_DOTCOM_API_URL
    );
}

#[test]
fn github_enterprise_and_gitea_serve_the_api_under_their_own_instance() {
    let instance = url("https://git.example.org");

    let enterprise = ForgeKind::Github.api_url(&instance);
    let gitea = ForgeKind::Gitea.api_url(&instance);

    assert!(enterprise.starts_with("https://git.example.org/"));
    assert_eq!(gitea, format!("https://git.example.org{GITEA_API_PATH}"));
}

#[test]
fn the_missing_token_message_names_the_variables_that_could_provide_it() {
    let github = ForgeKind::Github.missing_token_message();
    let gitea = ForgeKind::Gitea.missing_token_message();

    assert!(github.contains(ENV_FORGE_TOKEN));
    assert!(github.contains(ForgeKind::Github.native_token_env()));
    assert!(gitea.contains(ENV_FORGE_TOKEN));
    assert!(gitea.contains(ForgeKind::Gitea.native_token_env()));
}
