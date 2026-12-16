use crate::actions::ActionPlan;
use crate::automation::{CommandContext, PullRequestContextResolver, PullRequestMatch};
use crate::commands::Command;
use crate::constants::{FLAG_ALLOW_TO_MERGE, FLAG_GH_HEAD};
use crate::defaults::{
    AUTOMATED_PULL_REQUEST_LABEL, CREATE_PULL_REQUEST_HELP, PULL_REQUEST_BOOTSTRAP_BODY,
};
use crate::forges::{Forge, ForgeConfig, PullScope, RawPullRequest};
use crate::storage::BranchName;

pub(crate) struct CreatePullRequest<'a> {
    context: &'a CommandContext,
}

impl<'a> CreatePullRequest<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    fn optional(&self, flag: &str) -> Option<String> {
        self.context
            .args()
            .extract_flag_value(flag)
            .ok()
            .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
    }

    fn find(
        forge: &dyn Forge,
        repo: &str,
        base: &str,
        head: &str,
    ) -> Result<Option<RawPullRequest>, String> {
        let pulls = forge
            .pull_requests(repo, PullScope::Open)
            .map_err(|error| format!("Failed to list open pull requests: {error}"))?;

        PullRequestMatch::find(pulls, repo, base, head)
    }

    fn valid_sha(value: &str) -> bool {
        matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    fn ensure_labels(
        &self,
        config: &ForgeConfig,
        repo: &str,
        pull: &RawPullRequest,
        labels: &[&str],
    ) -> Result<(), String> {
        let mut plan = ActionPlan::new();

        plan.ensure_issue_labels(pull.meta().number(), pull.meta().labels(), labels);

        self.context.apply_with_config(config, repo, &plan)?;

        Ok(())
    }

    pub(crate) fn ensure(
        &self,
        title: &str,
        base: &str,
        head: &str,
        allow_to_merge: bool,
        expected_head: Option<&str>,
        labels: &[&str],
    ) -> Result<Option<u64>, String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let config = ForgeConfig::from_args(args)?;

        self.ensure_on(
            &config,
            &repo,
            title,
            base,
            head,
            allow_to_merge,
            expected_head,
            labels,
        )
    }

    fn ensure_on(
        &self,
        config: &ForgeConfig,
        repo: &str,
        title: &str,
        base: &str,
        head: &str,
        allow_to_merge: bool,
        expected_head: Option<&str>,
        labels: &[&str],
    ) -> Result<Option<u64>, String> {
        BranchName::validate(base)?;
        BranchName::validate(head)?;

        if base == head {
            return Err("Pull request branches must be different.".to_string());
        }

        if title.trim().is_empty() {
            return Err("Pull request title cannot be empty.".to_string());
        }

        if let Some(expected) = expected_head
            && !Self::valid_sha(expected)
        {
            return Err("Invalid expected pull request head.".to_string());
        }

        let forge = config.connect().map_err(|error| error.to_string())?;
        let forge = forge.as_ref();

        let Some(head_sha) = forge
            .branch_tip(&repo, head)
            .map_err(|error| format!("Failed to resolve branch '{head}': {error}"))?
        else {
            println!("Branch '{head}' no longer exists on the forge; skipping.");
            return Ok(None);
        };

        if let Some(expected) = expected_head
            && head_sha != expected
        {
            println!(
                "Ignoring stale publication of '{head}': expected {expected}, current forge head is {head_sha}."
            );
            return Ok(None);
        }

        let base_sha = forge
            .branch_tip(&repo, base)
            .map_err(|error| format!("Failed to resolve branch '{base}': {error}"))?
            .ok_or_else(|| format!("Base branch '{base}' does not exist on the forge."))?;

        if base_sha == head_sha {
            println!("No commits to merge from '{head}' into '{base}'.");
            return Ok(None);
        }

        if let Some(existing) = Self::find(forge, &repo, base, head)? {
            let number = existing.meta().number();

            if !existing.meta().is_open()
                || existing.is_merged()
                || existing.base_branch() != base
                || existing.head_branch() != head
                || existing.head_sha() != head_sha
                || !existing
                    .head_repository()
                    .is_some_and(|source| source.eq_ignore_ascii_case(&repo))
            {
                return Err(format!(
                    "Existing PR #{number} does not match the current forge branches."
                ));
            }

            let mut plan = ActionPlan::new();

            plan.ensure_issue_labels(number, existing.meta().labels(), labels);

            if allow_to_merge && existing.is_draft() {
                plan.mark_pull_request_ready(number, &head_sha)?;
            }

            if plan.is_empty() {
                println!(
                    "PR #{number} already tracks '{head}' into '{base}'{}.",
                    if existing.is_draft() {
                        " as a draft"
                    } else {
                        ""
                    }
                );
            } else {
                self.context.apply_with_config(config, repo, &plan)?;

                println!("Synchronized PR #{number} from '{head}' into '{base}'.");
            }

            return Ok(Some(number));
        }

        let mut plan = ActionPlan::new();

        plan.create_pull_request(
            title,
            base,
            head,
            PULL_REQUEST_BOOTSTRAP_BODY,
            allow_to_merge,
        )?;

        let report = self.context.apply_with_config(config, repo, &plan)?;

        let [number] = report.created_pull_requests() else {
            return Err("Expected exactly one created pull request identifier.".to_string());
        };

        let number = *number;

        let created = forge.pull_request(&repo, number).map_err(|error| {
            format!("PR #{number} was created but could not be verified: {error}")
        })?;

        if created.meta().number() != number
            || !created.meta().is_open()
            || created.is_merged()
            || created.base_branch() != base
            || created.head_branch() != head
            || created.base_sha() != base_sha
            || created.head_sha() != head_sha
            || created.is_draft() == allow_to_merge
            || !created
                .head_repository()
                .is_some_and(|source| source.eq_ignore_ascii_case(&repo))
        {
            return Err(format!(
                "PR #{number} was created with unexpected repository, branches, revisions or draft state."
            ));
        }

        self.ensure_labels(config, repo, &created, labels)?;

        println!(
            "Created {} PR #{number} from '{head}' into '{base}'.",
            if allow_to_merge { "ready" } else { "draft" }
        );

        Ok(Some(number))
    }
}

impl Command for CreatePullRequest<'_> {
    fn run(&self) -> Result<(), String> {
        let resolver = PullRequestContextResolver::new(self.context.args());

        let Some(resolved) = resolver.resolve()? else {
            let branch = self
                .optional(FLAG_GH_HEAD)
                .unwrap_or_else(|| "current branch".to_string());

            println!("Branch '{branch}' does not require automatic pull request creation.");

            return Ok(());
        };

        let allow_to_merge = self.context.args().has_flag(FLAG_ALLOW_TO_MERGE);

        self.ensure_on(
            resolved.forge(),
            resolved.repository(),
            resolved.title(),
            resolved.base(),
            resolved.head(),
            allow_to_merge,
            resolved.expected_head(),
            &[AUTOMATED_PULL_REQUEST_LABEL],
        )?;

        Ok(())
    }

    fn help(&self) -> &'static str {
        CREATE_PULL_REQUEST_HELP
    }
}
