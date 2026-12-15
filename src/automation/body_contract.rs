use std::collections::{BTreeMap, BTreeSet};

use crate::actions::ActionPlan;
use crate::automation::{
    AutomationContext, BreakingScopeResolver, ChangeFootprint, Command, CommandContext,
    PullRequestDescription, ValidationGate,
};
use crate::commands::GitFileChange;
use crate::constants::{
    FLAG_GH_BASE, FLAG_GH_HEAD, FLAG_GH_WRITE_PR, GITHUB_OUTPUT_BASE_REF, GITHUB_OUTPUT_HEAD_REF,
    GITHUB_OUTPUT_PR_NUMBER, GITHUB_OUTPUT_SKIP,
};
use crate::defaults::{
    BODY_CONTRACT_HELP, GENERATE_PR_DESCRIPTION, GUARD_PR_BODY_CONTRACT, MERGE_PR_PREFIX,
    NO_CHANGED_FILES, NO_KEY_CHANGES, PR_BODY_MISMATCH, RESOLVE_PR_BODY_CONTEXT,
};
use crate::directives::DirectiveReport;
use crate::forges::{ForgeConfig, GithubOutput};
use crate::records::{CommitRecord, PullRequestRecord};
use crate::storage::GitStore;

pub(crate) struct BodyContract<'a> {
    context: &'a CommandContext,
}

impl<'a> BodyContract<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for BodyContract<'_> {
    fn run(&self) -> Result<(), String> {
        match self.context.args().subcommand() {
            RESOLVE_PR_BODY_CONTEXT => self.resolve_context(),
            GENERATE_PR_DESCRIPTION => self.generate_description(),
            GUARD_PR_BODY_CONTRACT => self.guard_contract(),
            other => Err(format!("Unsupported body contract command: {other}")),
        }
    }

    fn help(&self) -> &'static str {
        BODY_CONTRACT_HELP
    }
}

impl BodyContract<'_> {
    fn resolve_context(&self) -> Result<(), String> {
        let automation = AutomationContext::new(self.context.args())?;
        let item = match automation.item() {
            Ok(item) => item,
            Err(error) => {
                println!("{error}; skipping.");
                GithubOutput::write(GITHUB_OUTPUT_SKIP, "true")?;
                return Ok(());
            }
        };
        let (base_ref, head_ref) = self.branch_refs(item);

        GithubOutput::write(
            GITHUB_OUTPUT_PR_NUMBER,
            &automation.item_number().to_string(),
        )?;
        GithubOutput::write(GITHUB_OUTPUT_BASE_REF, &base_ref)?;
        GithubOutput::write(GITHUB_OUTPUT_HEAD_REF, &head_ref)?;
        GithubOutput::write(GITHUB_OUTPUT_SKIP, "false")
    }

    fn generate_description(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let body = self.build_body(&automation)?;

        if self.context.args().has_flag(FLAG_GH_WRITE_PR) {
            let mut plan = ActionPlan::new();

            plan.update_pull_request_body(automation.item_number(), item.body(), &body);

            if plan.is_empty() {
                println!("PR body already up-to-date: #{}", automation.item_number());
            } else {
                self.context.apply(&repo, &plan)?;
                println!("Updated PR body: #{}", automation.item_number());
            }
        } else {
            println!("{body}");
        }

        Ok(())
    }

    fn guard_contract(&self) -> Result<(), String> {
        let automation = AutomationContext::new(self.context.args())?;
        let item = automation.item()?;
        let expected = self.build_body(&automation)?;

        if expected != item.body() {
            return Err(PR_BODY_MISMATCH.to_string());
        }

        Ok(())
    }

    fn branch_refs(&self, item: &PullRequestRecord) -> (String, String) {
        let args = self.context.args();
        let base_ref = args
            .extract_flag_value(FLAG_GH_BASE)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.base_branch().to_owned());
        let head_ref = args
            .extract_flag_value(FLAG_GH_HEAD)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| item.head_branch().to_owned());
        (base_ref, head_ref)
    }

    fn build_body(&self, automation: &AutomationContext) -> Result<String, String> {
        let item = automation.item()?;

        if !item.commits_complete() {
            return Err("Complete commit data is required for pull request reporting.".to_string());
        }

        let input = if item.targets_dev() {
            let block = crate::directives::ManagedClosesBlock::for_pull_request(item, |number| {
                automation.issue(number)
            });

            block.synchronize(item.body())?
        } else {
            item.body().to_string()
        };

        let directives = DirectiveReport::analyze(
            item.metadata().title(),
            &input,
            item.commits(),
            item.directive_conflicts(),
            &self.context.args().resolve_development_label()?,
        )?;

        let rendered = self.render_report(item, &directives)?;

        let neutralization =
            crate::directives::NeutralizationPlan::from_body(item, &rendered, |number| {
                automation.issue(number)
            })?;

        Ok(neutralization.body().to_string())
    }

    pub(crate) fn render_report(
        &self,
        item: &PullRequestRecord,
        directives: &DirectiveReport,
    ) -> Result<String, String> {
        if !item.commits_complete() {
            return Err("Complete commit data is required for pull request reporting.".to_string());
        }

        let (base_ref, head_ref) = self.branch_refs(item);

        self.render(&PullRequestDescription::new(
            &base_ref,
            &head_ref,
            item.base_sha(),
            item.head_sha(),
            item.commits(),
            directives,
        ))
    }

    pub(crate) fn render(
        &self,
        description: &PullRequestDescription<'_>,
    ) -> Result<String, String> {
        let base_ref = description.base_branch();
        let head_ref = description.head_branch();

        let args = self.context.args();
        let repo = args.resolve_repo()?;
        let configuration = ForgeConfig::from_args(args)?;
        let forge = configuration.connect().map_err(|error| error.to_string())?;
        let remote = forge
            .git_remote(&repo)
            .map_err(|error| format!("Failed to resolve forge Git remote: {error}"))?;
        let store = GitStore::open(remote)?;

        store.prepare_analysis(&[
            (base_ref, description.base_sha()),
            (head_ref, description.head_sha()),
        ])?;

        let validation_gate = ValidationGate::render(description.commits(), &store)?;

        let issue_outcomes = description.directives().render_outcomes();
        let key_changes = Self::render_key_changes(description.commits())?;

        let (footprint, compact_footprint) =
            self.render_change_footprint(&store, description.base_sha(), description.head_sha())?;

        let required = format!(
            "### Description\n\nThis pull request merges the `{head_ref}` branch into `{base_ref}` and summarizes resolved issues and notable changes.\n\n{validation_gate}\n\n### Issue Outcomes\n\n{issue_outcomes}"
        );

        crate::automation::PullRequestBodyBudget::compose(
            &required,
            &key_changes,
            &footprint,
            &compact_footprint,
        )
    }

    fn render_key_changes(commits: &[CommitRecord]) -> Result<String, String> {
        let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut seen = BTreeSet::new();

        let directive = crate::regex::compiled(
            &crate::regex::ISSUE_DIRECTIVE_EVENT_REGEX,
            "Issue directive event",
        )?;

        for commit in commits {
            if !seen.insert(commit.sha()) {
                continue;
            }

            let subject = commit.subject().trim();

            if subject.is_empty() || subject.starts_with(MERGE_PR_PREFIX) {
                continue;
            }

            if directive
                .find(subject)
                .is_some_and(|matched| matched.as_str() == subject)
            {
                continue;
            }

            let lowered = subject.to_ascii_lowercase();

            let bucket = if lowered.starts_with("sync")
                || lowered.contains("merge main into dev")
                || lowered.contains("merge dev into main")
            {
                "Synchronization"
            } else if lowered.starts_with("feat") {
                "Features"
            } else if lowered.starts_with("fix")
                || lowered.starts_with("bugfix")
                || lowered.starts_with("hotfix")
            {
                "Bug Fixes"
            } else if lowered.starts_with("refactor")
                || lowered.starts_with("chore")
                || lowered.starts_with("cleanup")
            {
                "Maintenance"
            } else {
                "Other"
            };

            groups.entry(bucket).or_default().push(subject.to_string());
        }

        let mut sections = Vec::new();

        for bucket in [
            "Synchronization",
            "Features",
            "Bug Fixes",
            "Maintenance",
            "Other",
        ] {
            let Some(items) = groups.get(bucket) else {
                continue;
            };

            sections.push(format!("#### {bucket}"));
            sections.push(String::new());
            sections.extend(items.iter().map(|item| format!("- {item}")));
            sections.push(String::new());
        }

        if sections.is_empty() {
            Ok(NO_KEY_CHANGES.to_string())
        } else {
            Ok(sections.join("\n").trim_end().to_string())
        }
    }

    fn render_change_footprint(
        &self,
        store: &GitStore,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<(String, String), String> {
        let numstat = store.pull_request_numstat(base_sha, head_sha)?;
        let changes = GitFileChange::parse_all(&numstat)?;

        if changes.is_empty() {
            return Ok((NO_CHANGED_FILES.to_string(), NO_CHANGED_FILES.to_string()));
        }

        let directories = ChangeFootprint::directories(&changes);
        let mut resolver = BreakingScopeResolver::new(store);

        let footprint = if ChangeFootprint::needs_previous_revision(&changes) {
            let ancestor = store.pull_request_merge_base(base_sha, head_sha)?;
            let deleted = store.deleted_paths(&ancestor, head_sha)?;

            let previous_directories = ChangeFootprint::previous_directories(&changes, &deleted);

            let (previous, current) = resolver.component_revisions(
                &ancestor,
                head_sha,
                &previous_directories,
                &directories,
            )?;

            ChangeFootprint::build_with_history(&changes, &current, &previous, &deleted)
        } else {
            let components = resolver.components_for_directories(head_sha, &directories)?;

            ChangeFootprint::build(&changes, &components)
        };

        Ok((footprint.render(), footprint.render_compact()))
    }
}
