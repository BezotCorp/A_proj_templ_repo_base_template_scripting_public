use crate::{
    commands::{
        CommandArgs, GitCli, GitHubActions, GitHubCli, PrSyncApply, PrSyncContext, PrSyncEngine,
    },
    defaults,
    regex::{CHECKBOX_REGEX, REJECTED_REGEX},
};

pub(crate) struct PrClosureNeutralizer {
    pub(crate) args: CommandArgs,
    github: GitHubCli,
    git: GitCli,
    github_actions: GitHubActions,
}

impl PrClosureNeutralizer {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
            github_actions: GitHubActions,
        }
    }

    pub(crate) fn run(&self) -> Result<(), String> {
        let context = PrSyncContext::collect(&self.args, &self.github, &self.git)?;
        let plan = PrSyncEngine::build_closure_neutralizer_plan(&context)?;
        PrSyncApply::apply(&self.github, &context, &plan)?;

        println!(
            "Closure neutralization evaluated for PR #{}.",
            context.pr_number
        );
        Ok(())
    }

    pub(crate) fn reevaluate(&self) -> Result<(), String> {
        let repo = self.args.resolve_repo()?;
        let issue = self.args.resolve_issue_number(defaults::FLAG_GH_ISSUE)?;
        let issue_key = issue.show_number();
        let pr_rows = self.github.list_open_pull_request_rows(&repo)?;

        let mut evaluated_count = 0usize;

        for (pr_number, pr_body) in pr_rows {
            if references_issue_in_closure_line(&pr_body, &issue_key)? {
                let context = PrSyncContext::collect_for_existing_pr(
                    &self.github,
                    &self.git,
                    repo.clone(),
                    pr_number.clone(),
                    ".".to_string(),
                    "manual".to_string(),
                )?;
                let plan = PrSyncEngine::build_closure_neutralizer_plan(&context)?;
                PrSyncApply::apply(&self.github, &context, &plan)?;
                evaluated_count += 1;
            }
        }

        if evaluated_count == 0 {
            println!(
                "No open PRs found referencing issue {}.",
                issue.show_number()
            );
        } else {
            println!("Re-evaluation complete. {evaluated_count} PR(s) evaluated.");
        }

        Ok(())
    }

    pub(crate) fn write_skip_check_output(&self) -> Result<(), String> {
        let previous = self
            .args
            .extract_flag_value_or(defaults::FLAG_GH_PREVIOUS_BODY, "");
        let current = self
            .args
            .extract_flag_value_or(defaults::FLAG_GH_CURRENT_BODY, "");
        let skip = normalize_skip_body(previous)? == normalize_skip_body(current)?;
        self.github_actions
            .write_output("skip", if skip { "true" } else { "false" })
    }
}

fn references_issue_in_closure_line(body: &str, issue: &str) -> Result<bool, String> {
    let pattern = regex::Regex::new(&format!(
        r"(?i)(closes|fixes)[[:space:]]+(rejected[[:space:]]+)?{}",
        regex::escape(issue)
    ))
    .map_err(|e| format!("regex compile error: {e}"))?;

    Ok(pattern.is_match(body))
}

fn normalize_skip_body(body: &str) -> Result<String, String> {
    let checkbox_regex = CHECKBOX_REGEX
        .as_ref()
        .map_err(|e| format!("regex compile error: {e}"))?;
    let rejected_regex = REJECTED_REGEX
        .as_ref()
        .map_err(|e| format!("regex compile error: {e}"))?;

    let normalized = checkbox_regex.replace_all(body, "- [_]");
    Ok(rejected_regex.replace_all(&normalized, "$1 $2").to_string())
}
