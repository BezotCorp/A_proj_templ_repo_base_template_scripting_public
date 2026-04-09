use std::process::Command;

use crate::defaults::RUSTFMT_COMMAND;

pub(crate) struct RustfmtCli;

impl RustfmtCli {
    pub(crate) fn rustfmt_command() -> Command {
        Command::new(RUSTFMT_COMMAND)
    }

    pub(crate) fn rustfmt_files(
        &self,
        worktree: &str,
        files: &[String],
        check_only: bool,
    ) -> Result<bool, String> {
        if files.is_empty() {
            return Ok(true);
        }

        let mut args = vec!["--edition", "2024"];
        if check_only {
            args.push("--check");
        }
        for file in files {
            args.push(file);
        }

        let output = Self::rustfmt_command()
            .args(args)
            .current_dir(worktree)
            .output()
            .map_err(|error| format!("Failed to execute rustfmt: {error}"))?;

        Ok(output.status.success())
    }
}
