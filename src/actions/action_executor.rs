use crate::actions::{Action, ActionOutcome};

/// Forge-specific execution of repository mutations.
pub(crate) trait ActionExecutor {
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String>;
}
