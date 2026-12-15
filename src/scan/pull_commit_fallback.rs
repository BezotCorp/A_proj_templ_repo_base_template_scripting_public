use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

use crate::forges::{Forge, RawCommit, RawPullCommits, RawPullRequest};
use crate::storage::GitStore;

/// Completes pull request commit listings when the forge cannot provide
/// the entire list through its dedicated pull request endpoint.
pub(crate) struct PullCommitFallback<'a> {
    forge: &'a dyn Forge,
    repo: &'a str,
    store: Option<GitStore>,
    commits: BTreeMap<String, RawCommit>,
}

impl<'a> PullCommitFallback<'a> {
    pub(crate) fn new(forge: &'a dyn Forge, repo: &'a str) -> Self {
        Self {
            forge,
            repo,
            store: None,
            commits: BTreeMap::new(),
        }
    }

    pub(crate) fn complete(
        &mut self,
        pull: &RawPullRequest,
        listing: RawPullCommits,
    ) -> Result<RawPullCommits, String> {
        if pull.is_merged() || !pull.meta().is_open() {
            return Ok(listing);
        }

        let partial = match listing {
            RawPullCommits::Complete(commits) => {
                return Ok(RawPullCommits::Complete(commits));
            }
            RawPullCommits::Truncated(commits) => commits,
            RawPullCommits::Unavailable => Vec::new(),
        };

        let number = pull.meta().number();

        self.reconstruct(pull, partial).map_err(|error| {
            format!("Failed to reconstruct commits of pull request #{number}: {error}")
        })
    }

    pub(crate) fn recover_merged(
        &mut self,
        pull: &RawPullRequest,
        listing: RawPullCommits,
    ) -> Result<RawPullCommits, String> {
        if !pull.is_merged() || pull.base_sha().is_empty() || pull.head_sha().is_empty() {
            return Err("Missing verified merged pull request revisions.".to_string());
        }

        if listing.is_complete() {
            return Ok(listing);
        }

        let partial = listing.commits().to_vec();

        match self.reconstruct(pull, partial) {
            Ok(complete) => Ok(complete),
            Err(error) => {
                eprintln!(
                    "PR #{}: merged commit reconstruction unavailable: {error}",
                    pull.meta().number(),
                );

                Ok(listing)
            }
        }
    }

    fn reconstruct(
        &mut self,
        pull: &RawPullRequest,
        partial: Vec<RawCommit>,
    ) -> Result<RawPullCommits, String> {
        let revisions = self
            .store()?
            .commit_range(pull.base_sha(), pull.head_sha())?;

        if revisions.is_empty() {
            return Err(
                "An incomplete pull request listing produced an empty Git range.".to_string(),
            );
        }

        let expected = revisions
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();

        if expected.len() != revisions.len() {
            return Err("Git returned duplicate commit identifiers.".to_string());
        }

        for commit in partial {
            if !expected.contains(commit.sha()) {
                return Err(format!(
                    "Commit '{}' returned by the forge is absent from the Git range.",
                    commit.sha()
                ));
            }

            self.commits.insert(commit.sha().to_string(), commit);
        }

        let mut missing = expected
            .into_iter()
            .filter(|sha| !self.commits.contains_key(*sha))
            .collect::<BTreeSet<_>>();

        if !missing.is_empty() {
            self.collect_missing(pull.head_sha(), &mut missing)?;
        }

        let commits = revisions
            .iter()
            .map(|sha| {
                self.commits
                    .get(sha)
                    .cloned()
                    .ok_or_else(|| format!("Missing commit '{sha}' after reconstruction."))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(RawPullCommits::Complete(commits))
    }

    fn collect_missing(&mut self, head: &str, missing: &mut BTreeSet<&str>) -> Result<(), String> {
        self.forge
            .walk_commits(self.repo, head, &mut |page| {
                for commit in page {
                    if missing.remove(commit.sha()) {
                        self.commits.insert(commit.sha().to_string(), commit);
                    }

                    if missing.is_empty() {
                        return Ok(ControlFlow::Break(()));
                    }
                }

                Ok(ControlFlow::Continue(()))
            })
            .map_err(|error| format!("Failed to retrieve missing commit metadata: {error}"))?;

        if !missing.is_empty() {
            return Err(format!(
                "The forge did not return {} required commit(s).",
                missing.len()
            ));
        }

        Ok(())
    }

    fn store(&mut self) -> Result<&GitStore, String> {
        if self.store.is_none() {
            let remote = self
                .forge
                .git_remote(self.repo)
                .map_err(|error| format!("Failed to resolve Git remote: {error}"))?;

            self.store = Some(GitStore::open(remote)?);
        }

        self.store
            .as_ref()
            .ok_or_else(|| "Git store initialization failed.".to_string())
    }
}
