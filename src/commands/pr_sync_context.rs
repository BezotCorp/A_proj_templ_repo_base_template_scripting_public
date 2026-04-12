use std::collections::HashMap;

use crate::commands::pr_directive::ParsedPrDirectives;
use crate::commands::{
    CommandArgs, DirectiveDecision, GitCli, GitHubCli, PrSyncContextCollector, PrSyncIssueSnapshot,
    PrSyncRefsResolver, PrSyncScan, PullRequestCommit, ReferenceNumber,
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
    pub(crate) fn resolve_refs(
        args: &CommandArgs,
        github: &GitHubCli,
    ) -> Result<crate::commands::PrSyncRefs, String> {
        PrSyncRefsResolver::resolve(args, github)
    }

    pub(crate) fn collect_for_pr(
        github: &GitHubCli,
        git: &GitCli,
        refs: crate::commands::PrSyncRefs,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        PrSyncContextCollector::collect_for_pr(github, git, refs, worktree, trigger_kind)
    }

    pub(crate) fn collect_for_existing_pr(
        github: &GitHubCli,
        git: &GitCli,
        repo: String,
        pr_number: String,
        worktree: String,
        trigger_kind: String,
    ) -> Result<Self, String> {
        let (target_branch, origin_branch) =
            PrSyncRefsResolver::read_pr_refs(github, &repo, &pr_number)?;

        Self::collect_for_pr(
            github,
            git,
            crate::commands::PrSyncRefs {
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
