use std::{env, fs};

use crate::automation::{CommandContext, WorkflowPullRequest};
use crate::commands::Command;
use crate::constants::{FLAG_EVENT_PATH, GITHUB_ENV_EVENT_PATH, GITHUB_OUTPUT_PR_NUMBER};
use crate::defaults::RESOLVE_WORKFLOW_RUN_PR_HELP;
use crate::forges::GithubOutput;

pub(crate) struct ResolveWorkflowRunPr<'a> {
    context: &'a CommandContext,
}

impl<'a> ResolveWorkflowRunPr<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }

    fn event_path(&self) -> Result<String, String> {
        let args = self.context.args();

        let path = if args.has_flag(FLAG_EVENT_PATH) {
            args.extract_flag_value(FLAG_EVENT_PATH)
                .map_err(|_| format!("Missing value for {FLAG_EVENT_PATH}."))?
        } else {
            env::var(GITHUB_ENV_EVENT_PATH)
                .map_err(|_| format!("Missing {FLAG_EVENT_PATH} and {GITHUB_ENV_EVENT_PATH}."))?
        };

        if path.trim().is_empty() {
            return Err("Workflow event path cannot be empty.".to_string());
        }

        Ok(path)
    }
}

impl Command for ResolveWorkflowRunPr<'_> {
    fn run(&self) -> Result<(), String> {
        let path = self.event_path()?;

        let payload = fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read workflow event '{path}': {error}"))?;

        let number = WorkflowPullRequest::resolve(&payload)?;

        match number {
            Some(number) => {
                GithubOutput::write(GITHUB_OUTPUT_PR_NUMBER, &number.to_string())?;
                println!("Resolved pull request #{number}.");
            }
            None => {
                GithubOutput::write(GITHUB_OUTPUT_PR_NUMBER, "")?;
                println!("No pull request associated with this workflow run.");
            }
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        RESOLVE_WORKFLOW_RUN_PR_HELP
    }
}
