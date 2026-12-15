use std::collections::BTreeMap;
use std::process::Command;

use crate::constants::GIT_COMMAND;
use crate::forges::ForgeKind;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RemoteCandidate {
    name: String,
    host: String,
    web_url: Option<String>,
    repository: String,
    kind_hint: Option<ForgeKind>,
}

impl RemoteCandidate {
    pub(crate) fn discover() -> Result<Vec<Self>, String> {
        let output = Command::new(GIT_COMMAND)
            .args(["remote", "-v"])
            .output()
            .map_err(|error| format!("Failed to inspect Git remotes: {error}"))?;

        if !output.status.success() {
            return Err(format!(
                "Failed to inspect Git remotes: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|error| format!("Git remote listing is not valid UTF-8: {error}"))?;

        let mut candidates = BTreeMap::new();

        for line in stdout.lines() {
            let fields = line.split_whitespace().collect::<Vec<_>>();

            if fields.len() != 3 || fields[2] != "(fetch)" {
                continue;
            }

            let candidate = Self::parse(fields[0], fields[1])?;
            candidates.insert(candidate.name.clone(), candidate);
        }

        Ok(candidates.into_values().collect())
    }

    pub(crate) fn parse(name: &str, url: &str) -> Result<Self, String> {
        let name = name.trim();

        if name.is_empty() {
            return Err("Git remote name cannot be empty.".to_string());
        }

        let location = Self::location(url)?;

        let kind_hint = if location.host.eq_ignore_ascii_case("github.com") {
            Some(ForgeKind::Github)
        } else if location.host.eq_ignore_ascii_case("gitea.com") {
            Some(ForgeKind::Gitea)
        } else {
            None
        };

        Ok(Self {
            name: name.to_string(),
            host: location.host,
            web_url: location.web_url,
            repository: location.repository,
            kind_hint,
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn host(&self) -> &str {
        &self.host
    }

    pub(crate) fn web_url(&self) -> Option<&str> {
        self.web_url.as_deref()
    }

    pub(crate) fn repository(&self) -> &str {
        &self.repository
    }

    pub(crate) fn kind_hint(&self) -> Option<ForgeKind> {
        self.kind_hint
    }

    pub(crate) fn display(&self) -> String {
        match self.web_url() {
            Some(url) => format!("{}  {}  {}", self.name(), url, self.repository()),
            None => format!("{}  {}  {}", self.name(), self.host(), self.repository()),
        }
    }

    fn location(url: &str) -> Result<RemoteLocation, String> {
        let url = url.trim();

        if let Some(rest) = url.strip_prefix("https://") {
            return Self::http_location("https", rest);
        }

        if let Some(rest) = url.strip_prefix("http://") {
            return Self::http_location("http", rest);
        }

        if let Some(rest) = url.strip_prefix("ssh://") {
            return Self::ssh_location(rest);
        }

        Self::scp_location(url)
    }

    fn http_location(scheme: &str, rest: &str) -> Result<RemoteLocation, String> {
        let (authority, path) = rest
            .split_once('/')
            .ok_or_else(|| "Git remote URL has no repository path.".to_string())?;

        let authority = authority
            .rsplit('@')
            .next()
            .ok_or_else(|| "Git remote URL has no host.".to_string())?;

        let host = Self::host_without_port(authority)?;
        let (prefix, repository) = Self::repository_path(path)?;

        let mut web_url = format!("{scheme}://{authority}");

        if !prefix.is_empty() {
            web_url.push('/');
            web_url.push_str(&prefix);
        }

        Ok(RemoteLocation {
            host,
            web_url: Some(web_url),
            repository,
        })
    }

    fn ssh_location(rest: &str) -> Result<RemoteLocation, String> {
        let (authority, path) = rest
            .split_once('/')
            .ok_or_else(|| "SSH Git remote has no repository path.".to_string())?;

        let authority = authority
            .rsplit('@')
            .next()
            .ok_or_else(|| "SSH Git remote has no host.".to_string())?;

        let host = Self::host_without_port(authority)?;
        let (_, repository) = Self::repository_path(path)?;

        let web_url = Self::known_web_url(&host);

        Ok(RemoteLocation {
            host,
            web_url,
            repository,
        })
    }

    fn scp_location(url: &str) -> Result<RemoteLocation, String> {
        let without_user = url
            .rsplit('@')
            .next()
            .ok_or_else(|| "Git remote has no host.".to_string())?;

        let (host, path) = without_user
            .split_once(':')
            .ok_or_else(|| format!("Unsupported Git remote URL '{url}'."))?;

        let host = Self::host_without_port(host)?;
        let (_, repository) = Self::repository_path(path)?;

        let web_url = Self::known_web_url(&host);

        Ok(RemoteLocation {
            host,
            web_url,
            repository,
        })
    }

    fn repository_path(path: &str) -> Result<(String, String), String> {
        let path = path
            .trim_matches('/')
            .strip_suffix(".git")
            .unwrap_or(path.trim_matches('/'));

        let segments = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>();

        if segments.len() < 2 {
            return Err("Git remote path must contain an owner and repository.".to_string());
        }

        let owner = segments[segments.len() - 2];
        let repository = segments[segments.len() - 1];

        if owner.is_empty() || repository.is_empty() {
            return Err("Invalid Git remote repository path.".to_string());
        }

        let prefix = segments[..segments.len() - 2].join("/");

        Ok((prefix, format!("{owner}/{repository}")))
    }

    fn host_without_port(authority: &str) -> Result<String, String> {
        let host = authority.split(':').next().unwrap_or_default().trim();

        if host.is_empty() {
            return Err("Git remote host cannot be empty.".to_string());
        }

        Ok(host.to_string())
    }

    fn known_web_url(host: &str) -> Option<String> {
        if host.eq_ignore_ascii_case("github.com") {
            return Some("https://github.com".to_string());
        }

        if host.eq_ignore_ascii_case("gitea.com") {
            return Some("https://gitea.com".to_string());
        }

        None
    }
}

struct RemoteLocation {
    host: String,
    web_url: Option<String>,
    repository: String,
}
