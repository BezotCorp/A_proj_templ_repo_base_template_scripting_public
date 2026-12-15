use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{ChangeCategory, ChangeStatistics};
use crate::commands::GitFileChange;
use crate::defaults::CHANGE_FOOTPRINT_LIMIT;

#[derive(Default)]
pub(crate) struct ChangeFootprint {
    total: ChangeStatistics,
    categories: BTreeMap<ChangeCategory, ChangeStatistics>,
    components: BTreeMap<String, ChangeStatistics>,
    previous_components: BTreeMap<String, ChangeStatistics>,
    directories: BTreeMap<String, ChangeStatistics>,
    files: BTreeMap<ChangeCategory, Vec<String>>,
}

impl ChangeFootprint {
    pub(crate) fn directories(changes: &[GitFileChange]) -> BTreeSet<String> {
        changes
            .iter()
            .map(|change| Self::directory(change.path()).to_string())
            .collect()
    }

    pub(crate) fn needs_previous_revision(changes: &[GitFileChange]) -> bool {
        changes.iter().any(|change| {
            let name = change.path().rsplit('/').next().unwrap_or(change.path());

            change.previous_path().is_some() || matches!(name, "Cargo.toml" | "package.json")
        })
    }

    pub(crate) fn previous_directories(
        changes: &[GitFileChange],
        deleted: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        changes
            .iter()
            .filter_map(|change| {
                change
                    .previous_path()
                    .or_else(|| deleted.contains(change.path()).then_some(change.path()))
            })
            .map(|path| Self::directory(path).to_string())
            .collect()
    }

    fn directory(path: &str) -> &str {
        path.rsplit_once('/').map_or("", |(directory, _)| directory)
    }

    pub(crate) fn build(changes: &[GitFileChange], components: &BTreeMap<String, String>) -> Self {
        Self::build_with_history(changes, components, &BTreeMap::new(), &BTreeSet::new())
    }

    pub(crate) fn build_with_history(
        changes: &[GitFileChange],
        components: &BTreeMap<String, String>,
        previous: &BTreeMap<String, String>,
        deleted: &BTreeSet<String>,
    ) -> Self {
        let mut footprint = Self::default();

        for change in changes {
            let path = change.path();
            let category = ChangeCategory::classify(path);
            let directory = Self::directory(path);

            footprint.total.record(change);

            footprint
                .categories
                .entry(category)
                .or_default()
                .record(change);

            footprint
                .directories
                .entry(directory.to_string())
                .or_default()
                .record(change);

            let removed = deleted.contains(path);

            let previous_directory = change
                .previous_path()
                .map(Self::directory)
                .unwrap_or(directory);

            let previous_component = previous.get(previous_directory);

            let current_component = if removed {
                previous_component
            } else {
                components.get(directory)
            };

            if let Some(component) = current_component {
                footprint
                    .components
                    .entry(component.clone())
                    .or_default()
                    .record(change);
            }

            if let Some(component) = previous_component
                && change.previous_path().is_some()
                && Some(component) != current_component
            {
                footprint
                    .previous_components
                    .entry(component.clone())
                    .or_default()
                    .record(change);
            }

            let current = Self::code(path);

            let display = match change.previous_path() {
                Some(previous) => format!("{} → {current}", Self::code(previous)),
                None => current,
            };

            let statistics = match (change.additions(), change.deletions()) {
                (Some(added), Some(removed)) => format!("+{added} / -{removed}"),
                _ => "binary".to_string(),
            };

            footprint
                .files
                .entry(category)
                .or_default()
                .push(format!("- {display} ({statistics})"));
        }

        for files in footprint.files.values_mut() {
            files.sort();
        }

        footprint
    }

    fn code(value: &str) -> String {
        let escaped = value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('|', "&#124;")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");

        format!("<code>{escaped}</code>")
    }

    fn table(title: &str) -> Vec<String> {
        vec![
            format!("| {title} | Files | Additions | Deletions | Binary |"),
            "| --- | ---: | ---: | ---: | ---: |".to_string(),
        ]
    }

    pub(crate) fn render_compact(&self) -> String {
        if self.total.files() == 0 {
            return String::new();
        }

        let mut lines = vec![
            format!(
                "**{} files changed · +{} / -{}**",
                self.total.files(),
                self.total.additions(),
                self.total.deletions(),
            ),
            String::new(),
        ];

        lines.extend(Self::table("Category"));

        for (category, statistics) in &self.categories {
            lines.push(statistics.render_row(category.title()));
        }

        if !self.components.is_empty() {
            lines.push(String::new());
            lines.push(format!("Affected components: {}.", self.components.len(),));
        }

        if !self.previous_components.is_empty() {
            lines.push(String::new());
            lines.push(format!(
                "Previous components affected by moves: {}.",
                self.previous_components.len(),
            ));
        }

        lines.push(String::new());
        lines.push(format!(
            "Directories: {} · Binary files: {} · Renames: {}",
            self.directories.len(),
            self.total.binary_files(),
            self.total.renamed_files(),
        ));

        lines.push(String::new());
        lines.push(
            "Detailed file listings omitted to preserve the description size limit.".to_string(),
        );

        lines.join("\n")
    }

    pub(crate) fn render(&self) -> String {
        if self.total.files() == 0 {
            return String::new();
        }

        let mut lines = vec![
            format!(
                "**{} files changed · +{} / -{}**",
                self.total.files(),
                self.total.additions(),
                self.total.deletions(),
            ),
            String::new(),
        ];

        if self.total.binary_files() > 0 || self.total.renamed_files() > 0 {
            lines.push(format!(
                "{} binary file(s) · {} renamed file(s)",
                self.total.binary_files(),
                self.total.renamed_files(),
            ));
            lines.push(String::new());
        }

        lines.extend(Self::table("Category"));

        for (category, statistics) in &self.categories {
            lines.push(statistics.render_row(category.title()));
        }

        if !self.components.is_empty() {
            lines.push(String::new());
            lines.push("##### Affected components".to_string());
            lines.push(String::new());
            lines.extend(Self::table("Cargo / npm package"));

            for (component, statistics) in self.components.iter().take(CHANGE_FOOTPRINT_LIMIT) {
                lines.push(statistics.render_row(&Self::code(component)));
            }

            let remaining = self.components.len().saturating_sub(CHANGE_FOOTPRINT_LIMIT);

            if remaining > 0 {
                lines.push(String::new());
                lines.push(format!("{remaining} additional component(s)."));
            }
        }

        if !self.previous_components.is_empty() {
            lines.push(String::new());
            lines.push("##### Previous components affected by moves".to_string());
            lines.push(String::new());

            for (component, statistics) in
                self.previous_components.iter().take(CHANGE_FOOTPRINT_LIMIT)
            {
                lines.push(format!(
                    "- {} ({} moved file(s))",
                    Self::code(component),
                    statistics.files(),
                ));
            }

            let remaining = self
                .previous_components
                .len()
                .saturating_sub(CHANGE_FOOTPRINT_LIMIT);

            if remaining > 0 {
                lines.push(format!("- {remaining} additional component(s)."));
            }
        }

        if !self.directories.is_empty() {
            lines.push(String::new());
            lines.push("<details>".to_string());
            lines.push(format!(
                "<summary>Affected directories ({})</summary>",
                self.directories.len()
            ));
            lines.push(String::new());
            lines.extend(Self::table("Directory"));

            for (directory, statistics) in self.directories.iter().take(CHANGE_FOOTPRINT_LIMIT) {
                let directory = if directory.is_empty() {
                    ".".to_string()
                } else {
                    format!("{directory}/")
                };

                lines.push(statistics.render_row(&Self::code(&directory)));
            }

            let remaining = self
                .directories
                .len()
                .saturating_sub(CHANGE_FOOTPRINT_LIMIT);

            if remaining > 0 {
                lines.push(String::new());
                lines.push(format!("Additional directories: {remaining}."));
            }

            lines.push(String::new());
            lines.push("</details>".to_string());
        }

        for (category, files) in &self.files {
            lines.push(String::new());
            lines.push("<details>".to_string());
            lines.push(format!(
                "<summary>{} ({})</summary>",
                category.title(),
                files.len()
            ));
            lines.push(String::new());

            lines.extend(files.iter().take(CHANGE_FOOTPRINT_LIMIT).cloned());

            let remaining = files.len().saturating_sub(CHANGE_FOOTPRINT_LIMIT);

            if remaining > 0 {
                lines.push(String::new());
                lines.push(format!("{remaining} additional file(s)."));
            }

            lines.push(String::new());
            lines.push("</details>".to_string());
        }

        lines.join("\n")
    }
}
