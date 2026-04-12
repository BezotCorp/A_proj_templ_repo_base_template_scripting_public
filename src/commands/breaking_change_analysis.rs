use std::collections::{BTreeMap, BTreeSet};

use crate::commands::GitCli;
use crate::defaults;
use crate::regex::{
    BREAKING_CHANGE_CHECKBOX_REGEX, BREAKING_CHANGE_LABEL_REGEX, BREAKING_CHANGE_NEGATIVE_REGEX,
    BREAKING_CONVENTIONAL_COMMIT_REGEX,
};

#[derive(Default)]
pub(crate) struct BreakingChangeAnalysis {
    is_breaking: bool,
    affected_crates: Vec<BreakingChangeCrateImpact>,
    commits: Vec<String>,
}

#[derive(Clone, Default)]
pub(crate) struct BreakingChangeCrateImpact {
    crate_name: String,
    commits: Vec<String>,
    files: Vec<String>,
}

impl BreakingChangeCrateImpact {
    pub(crate) fn crate_name(&self) -> &str {
        &self.crate_name
    }

    pub(crate) fn commits(&self) -> &[String] {
        &self.commits
    }

    pub(crate) fn files(&self) -> &[String] {
        &self.files
    }
}

impl BreakingChangeAnalysis {
    pub(crate) fn analyze(
        git: &GitCli,
        worktree: &str,
        base_ref: &str,
        head_ref: &str,
    ) -> Result<Self, String> {
        let key_name_gh_branch = defaults::DEFAULT_REMOTE;
        let range = format!("{key_name_gh_branch}/{base_ref}..{key_name_gh_branch}/{head_ref}");
        let commit_records = git.log_commit_records(worktree, &range)?;
        let mut analysis = Self::default();
        let mut impacted_crates: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> =
            BTreeMap::new();

        for (full_hash, subject, body) in commit_records {
            let combined_text = if body.is_empty() {
                subject.clone()
            } else {
                format!("{subject}\n{body}")
            };

            if !Self::text_indicates_breaking_change(&combined_text) {
                continue;
            }

            analysis.is_breaking = true;
            let short_hash = full_hash.chars().take(7).collect::<String>();
            if !short_hash.is_empty() && !analysis.commits.contains(&short_hash) {
                analysis.commits.push(short_hash.clone());
            }

            let files = git.show_commit_files(worktree, &full_hash)?;
            for file in files {
                let Some(crate_name) = Self::infer_crate_from_path(&file) else {
                    continue;
                };
                let (commits, files) = impacted_crates
                    .entry(crate_name)
                    .or_insert_with(|| (BTreeSet::new(), BTreeSet::new()));
                if !short_hash.is_empty() {
                    commits.insert(short_hash.clone());
                }
                files.insert(file);
            }
        }

        if analysis.is_breaking {
            analysis.affected_crates = impacted_crates
                .into_iter()
                .map(|(crate_name, (commits, files))| BreakingChangeCrateImpact {
                    crate_name,
                    commits: commits.into_iter().collect(),
                    files: files.into_iter().collect(),
                })
                .collect();
        }

        Ok(analysis)
    }

    pub(crate) fn is_breaking(&self) -> bool {
        self.is_breaking
    }

    pub(crate) fn affected_crates(&self) -> &[BreakingChangeCrateImpact] {
        &self.affected_crates
    }

    pub(crate) fn commits(&self) -> &[String] {
        &self.commits
    }

    fn text_indicates_breaking_change(text: &str) -> bool {
        let (
            Ok(negative_pattern),
            Ok(checkbox_pattern),
            Ok(label_pattern),
            Ok(conventional_pattern),
        ) = (
            &*BREAKING_CHANGE_NEGATIVE_REGEX,
            &*BREAKING_CHANGE_CHECKBOX_REGEX,
            &*BREAKING_CHANGE_LABEL_REGEX,
            &*BREAKING_CONVENTIONAL_COMMIT_REGEX,
        )
        else {
            return false;
        };

        if negative_pattern.is_match(text) {
            return false;
        }

        checkbox_pattern.is_match(text)
            || label_pattern.is_match(text)
            || text
                .lines()
                .next()
                .is_some_and(|line| conventional_pattern.is_match(line))
    }

    fn infer_crate_from_path(file: &str) -> Option<String> {
        if let Some(prefix) = file.strip_suffix("/Cargo.toml") {
            return prefix
                .rsplit('/')
                .next()
                .filter(|segment| !segment.is_empty())
                .map(ToString::to_string);
        }

        if let Some((prefix, _)) = file.split_once("/src/") {
            return prefix
                .rsplit('/')
                .next()
                .filter(|segment| !segment.is_empty())
                .map(ToString::to_string);
        }

        None
    }
}
