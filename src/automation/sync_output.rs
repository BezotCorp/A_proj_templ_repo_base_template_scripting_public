use std::{env, fs::OpenOptions, io::Write};

use crate::constants::{GITHUB_KEY_GITHUB_ENV, GITHUB_OUTPUT_PR_NUMBER};
use crate::forges::GithubOutput;

pub(crate) struct SyncOutput;

impl SyncOutput {
    pub(crate) fn pull_request(number: Option<u64>) -> Result<(), String> {
        let value = number.map(|number| number.to_string()).unwrap_or_default();

        GithubOutput::write(GITHUB_OUTPUT_PR_NUMBER, &value)?;

        if let Ok(path) = env::var(GITHUB_KEY_GITHUB_ENV) {
            let mut file = OpenOptions::new()
                .append(true)
                .open(&path)
                .map_err(|error| format!("Failed to open workflow environment file: {error}"))?;

            writeln!(file, "PR_NUMBER={value}")
                .map_err(|error| format!("Failed to write workflow environment: {error}"))?;
        }

        Ok(())
    }
}
