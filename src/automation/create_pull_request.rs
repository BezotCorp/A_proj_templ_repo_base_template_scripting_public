use crate::actions::ActionPlan;
use crate::automation::{
    BodyContract, Command, CommandContext, PullRequestDescription, PullRequestMatch,
};
use crate::constants::{FLAG_GH_BASE, FLAG_GH_HEAD, FLAG_GH_TITLE, FLAG_GH_WORKTREE};
use crate::defaults::{AUTOMATED_PULL_REQUEST_LABEL, CREATE_PULL_REQUEST_HELP, DEFAULT_WORKTREE};
use crate::forges::{Forge, ForgeConfig, PullScope, RawPullRequest};

pub(crate) struct CreatePullRequest<'a> {
    context: &'a CommandContext,
}

impl<'a> CreatePullRequest<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    fn required(&self, flag: &str) -> Result<String, String> {
        self.context
            .args()
            .extract_flag_value(flag)
            .ok()
            .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
            .ok_or_else(|| format!("Missing required value for {flag}."))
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

    fn tip(forge: &dyn Forge, repo: &str, branch: &str) -> Result<String, String> {
        forge
            .branch_tip(repo, branch)
            .map_err(|error| format!("Failed to resolve branch '{branch}': {error}"))?
            .ok_or_else(|| format!("Branch '{branch}' does not exist."))
    }

    fn ensure_labels(
        &self,
        repo: &str,
        pull: &RawPullRequest,
        labels: &[&str],
    ) -> Result<(), String> {
        let mut plan = ActionPlan::new();

        plan.ensure_issue_labels(pull.meta().number(), pull.meta().labels(), labels);

        self.context.apply(repo, &plan)?;

        Ok(())
    }

    fn generated_body(body: &str) -> bool {
        crate::directives::DirectiveSources::generated(body)
    }
}

impl CreatePullRequest<'_> {
    pub(crate) fn synchronize(
        &self,
        title: &str,
        base: &str,
        head: &str,
        labels: &[&str],
    ) -> Result<Option<u64>, String> {
        let args = self.context.args();
        let repo = args.resolve_repo()?;

        if base == head {
            return Err("Pull request branches must be different.".to_string());
        }

        if base.contains(['\n', '\r', ':']) || head.contains(['\n', '\r', ':']) {
            return Err("Invalid same-repository branch reference.".to_string());
        }

        let worktree = args
            .extract_flag_value(FLAG_GH_WORKTREE)
            .unwrap_or_else(|_| DEFAULT_WORKTREE.to_string());

        let config = ForgeConfig::from_args(args)?;
        let forge = config.connect().map_err(|error| error.to_string())?;
        let forge = forge.as_ref();

        let existing = Self::find(forge, &repo, base, head)?;

        let (base_sha, head_sha) = match &existing {
            Some(pull) => (pull.base_sha().to_string(), pull.head_sha().to_string()),
            None => (
                Self::tip(forge, &repo, base)?,
                Self::tip(forge, &repo, head)?,
            ),
        };

        let commits = self
            .context
            .git()
            .pull_request_commits(&worktree, &base_sha, &head_sha)?;

        if commits.is_empty() {
            println!("No commits to merge from '{head}' into '{base}'.");
            return Ok(None);
        }

        let effective_title = existing.as_ref().map_or(title, |pull| pull.meta().title());

        let previous_body = existing.as_ref().map_or("", RawPullRequest::body);

        let development_label = args.resolve_development_label()?;

        let mut directives = crate::directives::DirectiveReport::analyze(
            effective_title,
            previous_body,
            &commits,
            &std::collections::BTreeMap::new(),
            &development_label,
        )?;

        if directives.has_unresolved()
            && let Some(pull) = existing.as_ref()
        {
            let cache = crate::scan::ScanLoader::load(args)?;

            if let Some(stored) = cache.pull_request(pull.meta().number())
                && stored.base_branch() == base
                && stored.head_sha() == head_sha
                && stored.commits_complete()
            {
                directives = crate::directives::DirectiveReport::analyze(
                    effective_title,
                    previous_body,
                    &commits,
                    stored.directive_conflicts(),
                    &development_label,
                )?;
            }
        }

        let body = BodyContract::new(self.context).render(&PullRequestDescription::new(
            base,
            head,
            &base_sha,
            &head_sha,
            &commits,
            &directives,
        ))?;

        if let Some(pull) = existing {
            let number = pull.meta().number();

            let current = forge
                .pull_request(&repo, number)
                .map_err(|error| format!("Failed to refresh PR #{number}: {error}"))?;

            if !current.meta().is_open()
                || current.is_merged()
                || current.base_sha() != base_sha
                || current.head_sha() != head_sha
                || current.base_branch() != base
                || current.head_branch() != head
                || current.body() != pull.body()
                || current.meta().title() != pull.meta().title()
                || !current
                    .head_repository()
                    .is_some_and(|source| source.eq_ignore_ascii_case(&repo))
            {
                return Err(format!(
                    "PR #{number} changed during preparation; retry synchronization."
                ));
            }

            if current.body() != body
                && !current.body().trim().is_empty()
                && !Self::generated_body(current.body())
            {
                println!("PR #{number} contains a custom description; preserving it.");
                self.ensure_labels(&repo, &current, labels)?;
                return Ok(Some(number));
            }

            let mut plan = ActionPlan::new();

            plan.update_pull_request_body(number, current.body(), &body);

            plan.ensure_issue_labels(number, current.meta().labels(), labels);

            if plan.is_empty() {
                println!("PR #{number} is already up-to-date.");
                return Ok(Some(number));
            }

            self.context.apply(&repo, &plan)?;

            println!("Synchronized PR #{number}.");

            return Ok(Some(number));
        }

        let current_base = Self::tip(forge, &repo, base)?;
        let current_head = Self::tip(forge, &repo, head)?;

        if current_base != base_sha || current_head != head_sha {
            return Err(
                "Branches changed during pull request preparation; retry creation.".to_string(),
            );
        }

        let mut plan = ActionPlan::new();

        plan.create_pull_request(title, base, head, &body)?;

        let report = self.context.apply(&repo, &plan)?;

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
            || !created
                .head_repository()
                .is_some_and(|source| source.eq_ignore_ascii_case(&repo))
        {
            return Err(format!(
                "PR #{number} was created with unexpected repository, branches or revisions."
            ));
        }

        self.ensure_labels(&repo, &created, labels)?;

        println!("Created PR #{number} from '{head}' into '{base}'.");

        Ok(Some(number))
    }
}

impl Command for CreatePullRequest<'_> {
    fn run(&self) -> Result<(), String> {
        let title = self.required(FLAG_GH_TITLE)?;
        let base = self.required(FLAG_GH_BASE)?;
        let head = self.required(FLAG_GH_HEAD)?;

        self.synchronize(&title, &base, &head, &[AUTOMATED_PULL_REQUEST_LABEL])?;

        Ok(())
    }

    fn help(&self) -> &'static str {
        CREATE_PULL_REQUEST_HELP
    }
}
