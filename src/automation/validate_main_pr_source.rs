use crate::automation::{BranchPolicy, CommandContext};
use crate::commands::Command;
use crate::constants::FLAG_HEAD_REF;
use crate::defaults::VALIDATE_MAIN_PR_SOURCE_HELP;

pub(crate) struct ValidateMainPrSource<'a> {
    context: &'a CommandContext,
}

impl<'a> ValidateMainPrSource<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for ValidateMainPrSource<'_> {
    fn run(&self) -> Result<(), String> {
        let source = self
            .context
            .args()
            .extract_flag_value(FLAG_HEAD_REF)
            .map_err(|_| format!("Missing {FLAG_HEAD_REF}."))?;

        BranchPolicy::validate_main_source(&source)?;

        println!("Branch '{source}' is an allowed source for main.");

        Ok(())
    }

    fn help(&self) -> &'static str {
        VALIDATE_MAIN_PR_SOURCE_HELP
    }
}
