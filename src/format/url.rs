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
}
