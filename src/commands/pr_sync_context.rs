use std::collections::HashMap;

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{
    CommandArgs, DirectiveDecision, GitCli, GitHubCli, PrSyncIssueSnapshot, PrSyncRefs, PrSyncScan,
    PrSyncScanCollector, PullRequestCommit, ReferenceKind, ReferenceNumber,
};
use crate::defaults;

pub(crate) struct PrSyncContext {
    pub(crate) repo: String,
    pub(crate) pr_number: String,
    pub(crate) origin_branch: String,
    pub(crate) target_branch: String,
    #[allow(dead_code)]
    pub(crate) trigger_kind: String,
    pub(crate) state: String,
    pub(crate) author_login: String,
    #[allow(dead_code)]
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) commits: Vec<PullRequestCommit>,
    pub(crate) worktree: String,
    pub(crate) scan: PrSyncScan,
}

impl PrSyncContext {
    fn read_pr_refs(
        github: &GitHubCli,
        repo: &str,
        pr_number: &str,
    ) -> Result<(String, String), String> {
        let details = github.read_pull_request_details(repo, pr_number)?;
        Ok((details.base_ref_name, details.head_ref_name))
    }

    pub(crate) fn resolve_refs(
        args: &CommandArgs,
        github: &GitHubCli,
    ) -> Result<PrSyncRefs, String> {
        let repo = args.resolve_repo()?;
        let pr = args
            .extract_reference_number(defaults::FLAG_GH_PR, Some(ReferenceKind::PullRequest))
            .ok_or_else(|| "Invalid or missing pr.".to_string())?;
        let pr_number = pr.as_string();
        let mut target_branch = args
            .extract_flag_value_or(defaults::FLAG_GH_BASE, "")
            .to_string();
        let mut origin_branch = args
            .extract_flag_value_or(defaults::FLAG_GH_HEAD, "")
            .to_string();

        if target_branch.is_empty() || origin_branch.is_empty() {
            let (resolved_target_branch, resolved_origin_branch) =
                Self::read_pr_refs(github, &repo, &pr_number)?;
            if target_branch.is_empty() {
                target_branch = resolved_target_branch;
            }
            if origin_branch.is_empty() {
                origin_branch = resolved_origin_branch;
            }
        }

        if target_branch.is_empty() || origin_branch.is_empty() {
            return Err(format!(
                "{}#{}.",
                defaults::UNABLE_TO_RESOLVE_BASE_HEAD_REFS,
                pr_number
            ));
        }

        Ok(PrSyncRefs {
            repo,
            pr_number,
            origin_branch,
            target_branch,
        })
    }

    pub(crate) fn collect_for_pr(
        github: &GitHubCli,
        git: &GitCli,
        refs: PrSyncRefs,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let _ = git.fetch_branches(&worktree, &refs.target_branch, &refs.origin_branch);

        let pr_details = github.read_pull_request_details(&refs.repo, &refs.pr_number)?;
        let title = pr_details.title;
        let body = pr_details.body;
        let state = pr_details.state;
        let author_login = pr_details.author_login;
        let commits = github.read_pull_request_commits(&refs.repo, &refs.pr_number)?;
        let (commits, scan) =
            PrSyncScanCollector::collect(github, &refs.repo, &title, &body, commits)?;

        Ok(Self {
            repo: refs.repo,
            pr_number: refs.pr_number,
            origin_branch: refs.origin_branch,
            target_branch: refs.target_branch,
            trigger_kind,
            state,
            author_login,
            title,
            body,
            commits,
            worktree,
            scan,
        })
    }

    pub(crate) fn collect_for_existing_pr(
        github: &GitHubCli,
        git: &GitCli,
        repo: String,
        pr_number: String,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let (target_branch, origin_branch) = Self::read_pr_refs(github, &repo, &pr_number)?;

        Self::collect_for_pr(
            github,
            git,
            PrSyncRefs {
                repo,
                pr_number,
                origin_branch,
                target_branch,
            },
            worktree,
            trigger_kind,
        )
    }

    pub(crate) fn collect(
        args: &CommandArgs,
        github: &GitHubCli,
        git: &GitCli,
    ) -> Result<Self, String> {
        let refs = Self::resolve_refs(args, github)?;
        let worktree = args
            .extract_flag_value_or(defaults::FLAG_GH_WORKTREE, ".")
            .to_string();
        let trigger_kind = args
            .extract_flag_value_or("--trigger-kind", "manual")
            .to_string();

        Self::collect_for_pr(github, git, refs, worktree, trigger_kind)
    }

    pub(crate) fn directives(&self) -> &ParsedPrDirectives {
        &self.scan.directives
    }

    pub(crate) fn conflicting_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.conflicting_issue_numbers
    }

    pub(crate) fn close_only_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.close_only_issue_numbers
    }

    pub(crate) fn reopen_only_issue_numbers(&self) -> &[String] {
        &self.scan.directive_facts.reopen_only_issue_numbers
    }

    pub(crate) fn inferred_decisions(&self) -> &HashMap<String, DirectiveDecision> {
        &self.scan.directive_facts.inferred_decisions
    }

    pub(crate) fn source_branch_count(&self) -> usize {
        self.scan.directive_facts.source_branch_count
    }

    pub(crate) fn part_of_refs(&self) -> &[ReferenceNumber] {
        &self.scan.part_of_refs
    }

    pub(crate) fn closing_refs(&self) -> &[ReferenceNumber] {
        &self.scan.closing_refs
    }

    pub(crate) fn reopening_refs(&self) -> &[ReferenceNumber] {
        &self.scan.reopening_refs
    }

    pub(crate) fn issue_snapshot(&self, issue_number: &str) -> Option<&PrSyncIssueSnapshot> {
        self.scan.touched_issues.get(issue_number)
    }

    pub(crate) fn targets_branch(&self, branch: &str) -> bool {
        self.target_branch == branch
    }

    pub(crate) fn targets_dev(&self) -> bool {
        self.targets_branch(defaults::DEFAULT_DEVELOPMENT_BRANCH)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.state == "OPEN"
    }

    pub(crate) fn is_merged(&self) -> bool {
        self.state == "MERGED"
    }
}
