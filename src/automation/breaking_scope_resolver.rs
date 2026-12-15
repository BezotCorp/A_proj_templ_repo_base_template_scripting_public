use std::collections::{BTreeMap, BTreeSet};

use crate::records::CommitRecord;
use crate::storage::GitStore;

pub(crate) struct BreakingScopeResolver<'a> {
    store: Option<&'a GitStore>,
    manifests: BTreeMap<(String, String), Option<String>>,
}

impl<'a> BreakingScopeResolver<'a> {
    pub(crate) fn new(store: &'a GitStore) -> Self {
        Self {
            store: Some(store),
            manifests: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn unavailable() -> Self {
        Self {
            store: None,
            manifests: BTreeMap::new(),
        }
    }

    pub(crate) fn resolve(&mut self, commit: &CommitRecord) -> (BTreeSet<String>, bool) {
        let mut scopes = BTreeSet::new();

        if commit.parents().len() > 1 {
            return (scopes, false);
        }

        let Some(store) = self.store else {
            return (scopes, false);
        };

        let Ok(files) = store.commit_changed_files(commit.sha()) else {
            return (scopes, false);
        };

        if files.is_empty() {
            return (scopes, false);
        }

        let directories = files
            .iter()
            .map(|file| file.rsplit_once('/').map_or("", |(parent, _)| parent))
            .collect::<BTreeSet<_>>();

        let mut complete = true;

        for directory in directories {
            match self.find_component(commit.sha(), directory) {
                Ok(Some(scope)) => {
                    scopes.insert(scope);
                }
                Ok(None) => complete = false,
                Err(_) => return (scopes, false),
            }
        }

        (scopes, complete)
    }

    pub(crate) fn components_for_directories(
        &mut self,
        head: &str,
        directories: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, String>, String> {
        self.resolve_directories(head, directories)
    }

    fn resolve_directories(
        &mut self,
        revision: &str,
        directories: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut components = BTreeMap::new();

        for directory in directories {
            if directory.contains(['\n', '\r']) {
                continue;
            }

            if let Some(component) = self.find_component(revision, directory)? {
                components.insert(directory.clone(), component);
            }
        }

        Ok(components)
    }

    pub(crate) fn component_revisions(
        &mut self,
        base: &str,
        head: &str,
        previous_directories: &BTreeSet<String>,
        current_directories: &BTreeSet<String>,
    ) -> Result<(BTreeMap<String, String>, BTreeMap<String, String>), String> {
        if previous_directories.is_empty() && current_directories.is_empty() {
            return Ok((BTreeMap::new(), BTreeMap::new()));
        }

        let previous = self.resolve_directories(base, previous_directories)?;
        let current = self.resolve_directories(head, current_directories)?;

        Ok((previous, current))
    }

    fn find_component(
        &mut self,
        revision: &str,
        directory: &str,
    ) -> Result<Option<String>, String> {
        let mut current = directory;

        loop {
            for manifest in ["Cargo.toml", "package.json"] {
                let path = if current.is_empty() {
                    manifest.to_string()
                } else {
                    format!("{current}/{manifest}")
                };

                if let Some(component) = self.component(revision, &path)? {
                    return Ok(Some(component));
                }
            }

            if current.is_empty() {
                return Ok(None);
            }

            current = current.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
    }

    fn component(&mut self, revision: &str, path: &str) -> Result<Option<String>, String> {
        let key = (revision.to_string(), path.to_string());

        if let Some(component) = self.manifests.get(&key) {
            return Ok(component.clone());
        }

        let store = self
            .store
            .ok_or_else(|| "Forge repository analysis is unavailable.".to_string())?;

        let component = store.manifest(revision, path)?.and_then(|content| {
            if path.ends_with("Cargo.toml") {
                Self::cargo_package_name(&content)
            } else {
                Self::npm_package_name(&content)
            }
        });

        self.manifests.insert(key, component.clone());

        Ok(component)
    }

    fn cargo_package_name(content: &str) -> Option<String> {
        let mut package = false;

        for line in content.lines() {
            let line = line.split('#').next().unwrap_or_default().trim();

            if line.starts_with('[') {
                package = line == "[package]";
                continue;
            }

            if !package {
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            if key.trim() != "name" {
                continue;
            }

            let value = value.trim();

            let name = value
                .strip_prefix('"')
                .and_then(|name| name.strip_suffix('"'))
                .or_else(|| {
                    value
                        .strip_prefix('\'')
                        .and_then(|name| name.strip_suffix('\''))
                })?;

            return Self::valid_component(name).then(|| name.to_string());
        }

        None
    }

    fn npm_package_name(content: &str) -> Option<String> {
        let value = serde_json::from_str::<serde_json::Value>(content).ok()?;
        let name = value.get("name")?.as_str()?;

        Self::valid_component(name).then(|| name.to_string())
    }

    fn valid_component(value: &str) -> bool {
        !value.is_empty()
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'@' | b'/')
            })
    }
}
