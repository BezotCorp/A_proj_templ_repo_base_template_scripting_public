use crate::automation::{CommandContext, IssueLifecycle};
use crate::commands::Command;
use crate::defaults::ISSUE_REOPEN_ON_DEV_HELP;

pub(crate) struct IssueReopenOnDev<'a> {
    context: &'a CommandContext,
}

impl<'a> IssueReopenOnDev<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for IssueReopenOnDev<'_> {
    fn run(&self) -> Result<(), String> {
        IssueLifecycle::new(self.context)?.on_reopen()
    }

    fn help(&self) -> &'static str {
        ISSUE_REOPEN_ON_DEV_HELP
    }
}
