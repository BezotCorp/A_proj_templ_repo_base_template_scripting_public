//! CLI binary providing automation primitives for GitHub Actions workflows.
//! Called from GitHub Actions workflows via `cargo run -- automation <subcommand>`.
mod actions;
mod automation;
mod cli;
mod commands;
mod constants;
mod defaults;
mod directives;
mod forges;
mod format;
mod identity;
mod records;
mod regex;
mod scan;
mod storage;
#[cfg(test)]
mod test_support;

use std::{env, process};

use crate::cli::AutomationCli;
use crate::cli::CommandArgs;
use crate::constants::{FLAG_HELP, FLAG_HELP_SHORT};
use crate::defaults::{AUTOMATION, HELP};

fn main() {
    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("");

    match command {
        "" | HELP | FLAG_HELP | FLAG_HELP_SHORT => {
            println!("Usage: <command> [options]");
            println!();
            println!("Available commands:");
            println!("  {AUTOMATION}    Run an automation subcommand");
            println!();
            println!("Run '<command> help' for subcommand-specific usage.");
        }
        AUTOMATION => {
            AutomationCli::new(CommandArgs::new(args)).handle_subcommand();
        }
        unknown => {
            eprintln!("Unknown command: {unknown}");
            eprintln!("Run 'help' for available commands.");
            process::exit(1);
        }
    }
}
