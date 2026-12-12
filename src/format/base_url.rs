use std::fmt;

use crate::constants::GITHUB_WEB_URL;

/// A validated, normalized base URL of a forge or git host.
///
/// Normalization makes two spellings of the same instance equal: lowercase scheme and
/// host, default port removed, no trailing slash. Credentials in the URL, queries and
/// fragments are rejected, and clear-text HTTP is only accepted towards the local machine
/// so that tokens never travel unencrypted.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct BaseUrl(String);

impl BaseUrl {
    pub(crate) fn parse(raw: &str) -> Result<Self, String> {
        let invalid = |reason: &str| format!("Invalid URL '{raw}': {reason}.");
        let trimmed = raw.trim();

        let (scheme, rest) = trimmed
            .split_once("://")
            .ok_or_else(|| invalid("expected https://host[/path]"))?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "https" && scheme != "http" {
            return Err(invalid("only http and https are supported"));
        }
        if rest.contains(['?', '#']) || rest.chars().any(char::is_whitespace) {
            return Err(invalid("no query, fragment or whitespace allowed"));
        }

        let (authority, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
        if authority.contains('@') {
            return Err(invalid("credentials in the URL are not allowed"));
        }

        let (host, port) =
            Self::split_host_port(authority).ok_or_else(|| invalid("malformed host or port"))?;
        let host = host.to_ascii_lowercase();
        if host.is_empty() {
            return Err(invalid("missing host"));
        }
        if scheme == "http" && !Self::is_loopback(&host) {
            return Err(invalid("clear-text http is only allowed for localhost"));
        }

        let default_port = if scheme == "https" { 443 } else { 80 };
        let port = port.filter(|port| *port != default_port);
        let path = path.trim_end_matches('/');

        Ok(Self(match port {
            Some(port) => format!("{scheme}://{host}:{port}{path}"),
            None => format!("{scheme}://{host}{path}"),
        }))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn is_github_dot_com(&self) -> bool {
        self.0 == GITHUB_WEB_URL
    }

    fn split_host_port(authority: &str) -> Option<(&str, Option<u16>)> {
        let (host, port) = if authority.starts_with('[') {
            let end = authority.find(']')? + 1;
            (&authority[..end], authority[end..].strip_prefix(':'))
        } else {
            match authority.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            }
        };

        let port = port
            .map(|port| port.parse::<u16>().ok())
            .map_or(Some(None), |p| p.map(Some))?;
        Some((host, port))
    }

    fn is_loopback(host: &str) -> bool {
        host == "localhost" || host == "[::1]" || host.starts_with("127.")
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
