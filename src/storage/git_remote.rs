use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// A remote Git repository and the credentials used to reach it.
///
/// Credentials are passed to Git through its environment, never on the command line.
#[derive(Clone)]
pub(crate) struct GitRemote {
    url: String,
    username: String,
    token: String,
}

impl GitRemote {
    pub(crate) fn new(url: String, username: &str, token: &str) -> Self {
        Self {
            url,
            username: username.to_string(),
            token: token.to_string(),
        }
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn authorization_header(&self) -> String {
        let credentials = STANDARD.encode(format!("{}:{}", self.username, self.token));
        format!("Authorization: Basic {credentials}")
    }
}
