use crate::format::Url;

#[test]
fn encode_component_keeps_unreserved_characters() {
    assert_eq!(Url::encode_component("Az09-._~"), "Az09-._~");
}

#[test]
fn encode_component_escapes_everything_else() {
    assert_eq!(Url::encode_component("feature/a b"), "feature%2Fa%20b");
    assert_eq!(Url::encode_component("a&b=c"), "a%26b%3Dc");
}

#[test]
fn encode_component_escapes_non_ascii_bytes() {
    assert_eq!(Url::encode_component("é"), "%C3%A9");
}

#[test]
fn origin_stops_before_the_path() {
    assert_eq!(
        Url::origin("https://example.org:8443/api/v1?page=2"),
        Some("https://example.org:8443")
    );
}

#[test]
fn origin_of_a_url_without_path_is_the_url() {
    assert_eq!(
        Url::origin("https://example.org"),
        Some("https://example.org")
    );
}

#[test]
fn origin_is_none_for_a_relative_url() {
    assert_eq!(Url::origin("/api/v1"), None);
}
