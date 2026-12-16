use crate::automation::{CommandContext, IssueLifecycle};
use crate::commands::Command;
use crate::constants::FLAG_GH_MODE;
use crate::defaults::{DONE_IN_DEV_STATUS_HELP, ON_DEV_MERGE, ON_ISSUE_CLOSED};

pub(crate) struct DoneInDevStatus<'a> {
    context: &'a CommandContext,
}

impl<'a> DoneInDevStatus<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for DoneInDevStatus<'_> {
    fn run(&self) -> Result<(), String> {
        let mode = self
            .context
            .args()
            .extract_flag_value(FLAG_GH_MODE)
            .map_err(|_| {
                format!("Missing --mode. Expected {ON_DEV_MERGE} or {ON_ISSUE_CLOSED}.")
            })?;

        let lifecycle = IssueLifecycle::new(self.context)?;

        match mode.as_str() {
            ON_DEV_MERGE => lifecycle.on_dev_merge(),
            ON_ISSUE_CLOSED => lifecycle.on_issue_closed(),
            _ => Err(format!(
                "Unknown mode '{mode}'. Expected {ON_DEV_MERGE} or {ON_ISSUE_CLOSED}."
            )),
        }
    }

    fn help(&self) -> &'static str {
        DONE_IN_DEV_STATUS_HELP
    }
}
