use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// A remote Git repository and the authorization header used to reach it.
///
/// The caller chooses the forge-specific credentials. `GitStore` only transports
/// the resulting header to the exact remote URL.
#[derive(Clone)]
pub(crate) struct GitRemote {
    url: String,
    authorization_header: String,
}

impl GitRemote {
    pub(crate) fn basic(url: String, username: &str, password: &str) -> Self {
        let credentials = STANDARD.encode(format!("{username}:{password}"));

        Self {
            url,
            authorization_header: format!("Authorization: Basic {credentials}"),
        }
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn authorization_header(&self) -> &str {
        &self.authorization_header
    }
}
