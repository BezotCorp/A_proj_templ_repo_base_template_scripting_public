use crate::defaults::DEFAULT_DEVELOPMENT_BRANCH;
use crate::directives::{DirectiveHistory, IssueOutcomes};
use crate::forges::RawPullRequest;
use crate::identity::ResolvedIdentities;
use crate::records::CommitRecord;
use crate::records::IssuePrMetadata;
use crate::records::{IssueConflictBaseline, IssueRecord};
use crate::regex::{LazyRegex, captured_numbers, compiled};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static PART_OF_REF_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\bpart\s+of\b[^#\r\n]*#([0-9]+)"));

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PullRequestRecord {
    body: String,
    metadata: IssuePrMetadata,
    base_branch: String,
    /// Base commit the `commits` list was collected against.
    base_sha: String,
    head_branch: String,
    /// Head commit the `commits` list was collected for.
    head_sha: String,
    merged: bool,
    merged_at: Option<String>,
    commits: Vec<CommitRecord>,
    /// `false` when `commits` is not the full list: the forge could not provide it, or
    /// cut it short. An empty list then does not mean the pull request has no commit.
    commits_complete: bool,
    targets_dev: bool,
    part_of_refs: Vec<String>,
    directive_conflicts: BTreeMap<String, IssueConflictBaseline>,
}

impl PullRequestRecord {
    pub(crate) fn from_raw(
        raw: &RawPullRequest,
        commits: Vec<CommitRecord>,
        commits_complete: bool,
        users: &ResolvedIdentities,
    ) -> Result<Self, String> {
        Ok(Self {
            metadata: IssuePrMetadata::from_raw(raw.meta(), users)?,
            body: raw.body().to_string(),
            targets_dev: raw.base_branch() == DEFAULT_DEVELOPMENT_BRANCH,
            base_branch: raw.base_branch().to_string(),
            base_sha: raw.base_sha().to_string(),
            head_branch: raw.head_branch().to_string(),
            head_sha: raw.head_sha().to_string(),
            merged: raw.is_merged(),
            merged_at: raw.merged_at().map(ToString::to_string),
            part_of_refs: Self::collect_part_of_refs(raw, &commits)?,
            directive_conflicts: BTreeMap::new(),
            commits,
            commits_complete,
        })
    }

    /// Update everything but the commits from fresh data, keeping the stored commits
    /// (see [`Self::commits_reusable_for`]). Tells whether anything changed.
    pub(crate) fn refresh(
        mut self,
        raw: &RawPullRequest,
        users: &ResolvedIdentities,
    ) -> Result<(Self, bool), String> {
        let commits = std::mem::take(&mut self.commits);
        let baselines = std::mem::take(&mut self.directive_conflicts);
        let mut fresh = Self::from_raw(raw, Vec::new(), self.commits_complete, users)?;
        fresh.part_of_refs = Self::collect_part_of_refs(raw, &commits)?;
        let changed = fresh != self;
        fresh.commits = commits;
        fresh.directive_conflicts = baselines;

        Ok((fresh, changed))
    }

    /// Whether the stored commits are still those of `current`.
    ///
    /// The list is what is reachable from the head and not from the base, so it is only
    /// valid for the same head and base branch, and, while the pull request is not merged
    /// (the base can still move), for the same, known, base commit. Incomplete lists are never reused.
    pub(crate) fn commits_reusable_for(&self, current: &RawPullRequest) -> bool {
        self.commits_complete
            && self.head_sha == current.head_sha()
            && self.base_branch == current.base_branch()
            && self.merged == current.is_merged()
            && (self.merged || (!self.base_sha.is_empty() && self.base_sha == current.base_sha()))
    }

    pub(crate) fn metadata(&self) -> &IssuePrMetadata {
        &self.metadata
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn head_branch(&self) -> &str {
        &self.head_branch
    }

    pub(crate) fn base_branch(&self) -> &str {
        &self.base_branch
    }

    pub(crate) fn is_merged(&self) -> bool {
        self.merged
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_dev
    }

    pub(crate) fn base_sha(&self) -> &str {
        &self.base_sha
    }

    pub(crate) fn head_sha(&self) -> &str {
        &self.head_sha
    }

    pub(crate) fn directive_conflicts(&self) -> &BTreeMap<String, IssueConflictBaseline> {
        &self.directive_conflicts
    }

    pub(crate) fn refresh_directive_conflicts(
        &mut self,
        previous: Option<&Self>,
        issues: &BTreeMap<u64, IssueRecord>,
    ) -> Result<(), String> {
        let mut baselines = BTreeMap::new();

        if !self.commits_complete {
            self.directive_conflicts.clear();
            return Ok(());
        }

        let mut outcomes = IssueOutcomes::default();
        let history = DirectiveHistory::collect(&self.commits, &mut outcomes)?;

        for reference in outcomes.conflicting() {
            if history.latest(&reference).is_some() || history.ambiguous_commit(&reference) {
                continue;
            }

            let sources = history.sources(&reference);

            if sources.len() < 2 {
                continue;
            }

            let existing = previous
                .filter(|item| item.base_branch == self.base_branch)
                .and_then(|item| item.directive_conflicts.get(&reference))
                .or_else(|| self.directive_conflicts.get(&reference))
                .filter(|baseline| baseline.matches(&sources));

            if let Some(existing) = existing {
                baselines.insert(reference, existing.clone());
                continue;
            }

            let number = reference
                .trim_start_matches('#')
                .parse::<u64>()
                .map_err(|error| format!("Invalid issue reference {reference}: {error}"))?;

            if let Some(issue) = issues.get(&number) {
                baselines.insert(reference, IssueConflictBaseline::capture(issue, sources));
            }
        }

        self.directive_conflicts = baselines;

        Ok(())
    }

    pub(crate) fn retain_matching_baselines(&mut self, previous: &Self) {
        if self.base_branch != previous.base_branch {
            return;
        }

        for (reference, baseline) in &mut self.directive_conflicts {
            if let Some(existing) = previous.directive_conflicts.get(reference)
                && existing.matches_source_of(baseline)
            {
                *baseline = existing.clone();
            }
        }
    }

    pub(crate) fn commits_complete(&self) -> bool {
        self.commits_complete
    }

    pub(crate) fn commits(&self) -> &[CommitRecord] {
        &self.commits
    }

    pub(crate) fn part_of_refs(&self) -> &[String] {
        &self.part_of_refs
    }

    fn collect_part_of_refs(
        raw: &RawPullRequest,
        commits: &[CommitRecord],
    ) -> Result<Vec<String>, String> {
        let regex = compiled(&PART_OF_REF_REGEX, "Part of reference")?;

        let references = std::iter::once(raw.meta().title())
            .chain(std::iter::once(raw.body()))
            .chain(commits.iter().map(CommitRecord::message))
            .flat_map(|text| captured_numbers(regex, text, 1))
            .collect::<BTreeSet<_>>();

        Ok(references
            .into_iter()
            .map(|number| format!("#{number}"))
            .collect())
    }
}
