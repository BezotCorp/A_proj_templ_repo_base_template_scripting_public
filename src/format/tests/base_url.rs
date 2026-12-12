use crate::format::BaseUrl;

fn normalized(raw: &str) -> String {
    BaseUrl::parse(raw).expect("valid url").to_string()
}

fn error(raw: &str) -> String {
    BaseUrl::parse(raw).err().expect("invalid url")
}

#[test]
fn parse_lowercases_scheme_and_host() {
    assert_eq!(
        normalized("HTTPS://Git.Example.ORG"),
        "https://git.example.org"
    );
}

#[test]
fn parse_drops_trailing_slashes_but_keeps_the_path() {
    assert_eq!(
        normalized("https://example.org/gitea//"),
        "https://example.org/gitea"
    );
    assert_eq!(normalized("https://example.org/"), "https://example.org");
}

#[test]
fn parse_drops_the_default_port_only() {
    assert_eq!(normalized("https://example.org:443"), "https://example.org");
    assert_eq!(
        normalized("https://example.org:8443"),
        "https://example.org:8443"
    );
}

#[test]
fn parse_trims_surrounding_whitespace() {
    assert_eq!(
        normalized("  https://example.org \n"),
        "https://example.org"
    );
}

#[test]
fn clear_text_http_is_only_accepted_towards_the_local_machine() {
    assert_eq!(normalized("http://localhost:3000"), "http://localhost:3000");
    assert_eq!(normalized("http://127.0.0.1"), "http://127.0.0.1");
    assert!(error("http://example.org").contains("localhost"));
}

#[test]
fn parse_rejects_what_is_not_a_plain_base_url() {
    assert!(error("example.org").contains("expected https://host"));
    assert!(error("ftp://example.org").contains("only http and https"));
    assert!(error("https://user:secret@example.org").contains("credentials"));
    assert!(error("https://example.org?x=1").contains("query"));
    assert!(error("https://example.org/#top").contains("fragment"));
    assert!(error("https://exa mple.org").contains("whitespace"));
    assert!(error("https://").contains("missing host"));
    assert!(error("https://example.org:notaport").contains("malformed"));
}

#[test]
fn is_github_dot_com_follows_the_normalized_spelling() {
    assert!(
        BaseUrl::parse("https://GitHub.com/")
            .expect("valid url")
            .is_github_dot_com()
    );
    assert!(
        !BaseUrl::parse("https://github.example.org")
            .expect("valid url")
            .is_github_dot_com()
    );
}

#[test]
fn as_str_and_display_agree() {
    let url = BaseUrl::parse("https://example.org").expect("valid url");

    assert_eq!(url.as_str(), url.to_string());
}
