use std::{env, fs::OpenOptions, io::Write};

use crate::constants::GITHUB_ENV_OUTPUT;

pub(crate) struct GithubOutput;

impl GithubOutput {
    pub(crate) fn write(key: &str, value: &str) -> Result<(), String> {
        if let Ok(path) = env::var(GITHUB_ENV_OUTPUT) {
            let mut file = OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)
                .map_err(|error| format!("Failed to open GITHUB_OUTPUT at {path}: {error}"))?;

            writeln!(file, "{key}={value}")
                .map_err(|error| format!("Failed to write GITHUB_OUTPUT: {error}"))?;
        } else {
            println!("{key}={value}");
        }

        Ok(())
    }
}
