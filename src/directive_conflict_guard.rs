use crate::automation_context::AutomationContext;
use crate::command::Command;
use crate::common_context::CommonContext;
use crate::defaults::{DIRECTIVE_CONFLICT_GUARD_EVALUATED, DIRECTIVE_CONFLICT_GUARD_HELP};
use crate::directive_report::DirectiveReport;

pub(crate) struct DirectiveConflictGuard<'a> {
    context: &'a CommonContext,
}

impl<'a> DirectiveConflictGuard<'a> {
    pub(crate) fn new(context: &'a CommonContext) -> Self {
        Self { context }
    }
}

impl Command for DirectiveConflictGuard<'_> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item_number = automation.item_number();
        let item = automation.item()?;
        let report = DirectiveReport::new(&automation)?;
        let next_body = report.updated_body(item.body());

        if next_body != item.body() {
            self.context
                .github()
                .update_pull_request_body(&repo, item_number, &next_body)?;
        }

        if let Some(comment_body) = report.comment_body(item_number) {
            let marker = DirectiveReport::comment_marker(item_number);
            self.context.github().upsert_issue_comment_by_marker(
                &repo,
                item_number,
                &marker,
                &comment_body,
            )?;
        }

        println!("{DIRECTIVE_CONFLICT_GUARD_EVALUATED}{item_number}.");

        if report.has_unresolved() {
            return Err(format!(
                "Unresolved directive conflicts detected for PR #{item_number}."
            ));
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        DIRECTIVE_CONFLICT_GUARD_HELP
    }
}
