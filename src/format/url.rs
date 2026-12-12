pub(crate) struct Url;

impl Url {
    /// Percent-encode a value so it can be used as a path segment or a query value.
    pub(crate) fn encode_component(value: &str) -> String {
        let mut encoded = String::new();

        for byte in value.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    encoded.push(byte as char);
                }
                _ => encoded.push_str(&format!("%{byte:02X}")),
            }
        }

        encoded
    }

    /// Return `scheme://host[:port]` of an absolute URL.
    pub(crate) fn origin(url: &str) -> Option<&str> {
        let scheme_end = url.find("://")? + 3;
        let host_end = url[scheme_end..]
            .find('/')
            .map_or(url.len(), |index| scheme_end + index);
        Some(&url[..host_end])
    }

    /// Normalize a base URL: trimmed, no trailing slash, lowercase scheme and host.
    pub(crate) fn normalize_base(url: &str) -> Result<String, String> {
        let trimmed = url.trim().trim_end_matches('/');
        let origin = Self::origin(trimmed)
            .filter(|origin| origin.starts_with("https://") || origin.starts_with("http://"))
            .ok_or_else(|| format!("Invalid forge URL '{url}': expected http(s)://host[/path]."))?;
        let path = &trimmed[origin.len()..];

        Ok(format!("{}{path}", origin.to_ascii_lowercase()))
    }
}
