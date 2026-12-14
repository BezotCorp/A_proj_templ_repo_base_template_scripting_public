use std::collections::{BTreeMap, BTreeSet};

use crate::automation::BreakingScopeResolver;
use crate::defaults::{BREAKING_CHANGE_GATE, NO_BREAKING_CHANGE_GATE};
use crate::records::CommitRecord;
use crate::regex::{
    BREAKING_CHANGE_CHECKBOX_REGEX, BREAKING_CHANGE_DISABLED_REGEX, BREAKING_CHANGE_LABEL_REGEX,
    BREAKING_CHANGE_MARKER_REGEX, BREAKING_CHANGE_NEGATIVE_REGEX,
    BREAKING_CONVENTIONAL_COMMIT_REGEX, BREAKING_SCOPE_SUBJECT_REGEX, compiled,
};

#[derive(Default)]
pub(crate) struct BreakingChangeAnalysis {
    scopes: BTreeSet<String>,
    sources: BTreeMap<String, String>,
    unresolved: BTreeSet<String>,
}

impl BreakingChangeAnalysis {
    pub(crate) fn analyze(
        commits: &[CommitRecord],
        resolver: &mut BreakingScopeResolver<'_>,
    ) -> Result<Self, String> {
        let mut analysis = Self::default();

        for commit in commits {
            if analysis.sources.contains_key(commit.sha()) {
                continue;
            }

            let Some(mut scopes) = Self::classify(commit.message())? else {
                continue;
            };

            analysis
                .sources
                .insert(commit.sha().to_string(), commit.short_sha().to_string());

            if scopes.is_empty() {
                let (inferred, complete) = resolver.resolve(commit);

                scopes.extend(inferred);

                if !complete || scopes.is_empty() {
                    analysis.unresolved.insert(commit.short_sha().to_string());
                }
            }

            analysis.scopes.extend(scopes);
        }

        Ok(analysis)
    }

    fn classify(message: &str) -> Result<Option<BTreeSet<String>>, String> {
        let normalized = message.replace("\\n", "\n");
        let subject = normalized.lines().next().unwrap_or_default().trim();

        let conventional = compiled(
            &BREAKING_CONVENTIONAL_COMMIT_REGEX,
            "breaking conventional commit",
        )?;

        let checkbox = compiled(&BREAKING_CHANGE_CHECKBOX_REGEX, "breaking change checkbox")?;

        let label = compiled(&BREAKING_CHANGE_LABEL_REGEX, "breaking change label")?;

        let marker = compiled(&BREAKING_CHANGE_MARKER_REGEX, "breaking change marker")?;

        let negative = compiled(&BREAKING_CHANGE_NEGATIVE_REGEX, "breaking change negation")?;

        let disabled = compiled(&BREAKING_CHANGE_DISABLED_REGEX, "disabled breaking change")?;

        let breaking = conventional.is_match(subject)
            || normalized.lines().any(|line| {
                let line = line.trim();

                if line.is_empty() || disabled.is_match(line) {
                    return false;
                }

                if let Some(prefix) = label.find(line) {
                    let declaration = line[prefix.end()..].trim();

                    return !declaration.is_empty()
                        && !negative
                            .find(declaration)
                            .is_some_and(|matched| matched.start() == 0);
                }

                if negative.is_match(line) {
                    return false;
                }

                checkbox.is_match(line) || marker.is_match(line)
            });

        if !breaking {
            return Ok(None);
        }

        let scope_pattern = compiled(&BREAKING_SCOPE_SUBJECT_REGEX, "breaking change scope")?;

        let scopes = scope_pattern
            .captures(subject)
            .and_then(|capture| capture.get(1))
            .map(|group| {
                group
                    .as_str()
                    .split(',')
                    .map(str::trim)
                    .filter(|scope| !scope.is_empty())
                    .map(str::to_string)
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();

        Ok(Some(scopes))
    }

    pub(crate) fn render(&self) -> String {
        if self.sources.is_empty() {
            return NO_BREAKING_CHANGE_GATE.to_string();
        }

        let mut lines = vec![
            BREAKING_CHANGE_GATE.to_string(),
            "- Breaking scope:".to_string(),
        ];

        if !self.scopes.is_empty() {
            lines.push(format!(
                "  - component(s): {}",
                Self::inline_values(self.scopes.iter()),
            ));
        }

        if !self.unresolved.is_empty() {
            lines.push(format!(
                "  - unresolved scope for commit(s): {}",
                Self::inline_values(self.unresolved.iter()),
            ));
        }

        lines.push(format!(
            "  - source commit(s): {}",
            Self::inline_values(self.sources.values()),
        ));

        lines.join("\n")
    }

    fn inline_values<'a>(values: impl Iterator<Item = &'a String>) -> String {
        values
            .map(|value| format!("`{value}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
