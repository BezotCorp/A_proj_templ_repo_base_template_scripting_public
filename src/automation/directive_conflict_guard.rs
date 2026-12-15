use crate::actions::ActionPlan;
use crate::automation::{AutomationContext, Command, CommandContext};
use crate::defaults::{DIRECTIVE_CONFLICT_GUARD_EVALUATED, DIRECTIVE_CONFLICT_GUARD_HELP};
use crate::directives::DirectiveReport;

pub(crate) struct DirectiveConflictGuard<'a> {
    context: &'a CommandContext,
}

impl<'a> DirectiveConflictGuard<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for DirectiveConflictGuard<'_> {
    fn run(&self) -> Result<(), String> {
        let repo = self.context.args().resolve_repo()?;
        let automation = AutomationContext::new(self.context.args())?;
        let item_number = automation.item_number();
        let item = automation.item()?;
        let development_label = self.context.args().resolve_development_label()?;
        let report = DirectiveReport::new(&automation, &development_label)?;
        let next_body = report.updated_body(item.body())?;
        let mut plan = ActionPlan::new();

        plan.update_pull_request_body(item_number, item.body(), &next_body);

        if let Some(comment_body) = report.comment_body(item_number) {
            let marker = DirectiveReport::comment_marker(item_number);

            plan.upsert_issue_comment(item_number, &marker, &comment_body);
        }

        self.context.apply(&repo, &plan)?;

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
