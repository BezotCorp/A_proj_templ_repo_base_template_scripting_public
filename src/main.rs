//! CLI binary providing automation primitives for GitHub Actions workflows.
//! Called from GitHub Actions workflows via `cargo run -- automation <subcommand>`.

mod auto_add_closes;
mod automation_cli;
mod automation_context;
mod automation_keywords;
mod body_contract;
mod cli;
mod closure_neutralizer;
mod commands;
mod common_context;
mod defaults;
mod directive_conflict_guard;
mod github_scanner;
mod issue_pr_metadata;
mod issue_reopen_on_dev;
mod manager_files;
mod regex;
mod repo_scanner;
mod scan_cache;

use std::{env, process};

use crate::automation_cli::AutomationCli;
use crate::commands::CommandArgs;

fn main() {
    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("");

    match command {
        "" | "help" | "--help" | "-h" => {
            println!("Usage: <command> [options]");
            println!();
            println!("Available commands:");
            println!("  automation    Run an automation subcommand");
            println!();
            println!("Run '<command> help' for subcommand-specific usage.");
        }
        "automation" => {
            let subcommand = args.get(2).map(String::as_str).unwrap_or("");
            let command_args = CommandArgs::new(args.clone());
            AutomationCli::new(command_args).handle_subcommand(subcommand);
        }
        unknown => {
            eprintln!("Unknown command: {unknown}");
            eprintln!("Run 'help' for available commands.");
            process::exit(1);
        }
    }
}
