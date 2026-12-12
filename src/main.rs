//! CLI binary providing automation primitives for GitHub Actions workflows.
//! Called from GitHub Actions workflows via `cargo run -- automation <subcommand>`.

mod auto_add_closes;
mod automation_cli;
mod automation_context;
mod automation_keywords;
mod body_contract;
mod cli;
mod closure_neutralizer;
mod command;
mod commands;
mod commit_record;
mod common_context;
mod constants;
mod decision_origin;
mod defaults;
mod directive_conflict;
mod directive_conflict_guard;
mod directive_decision;
mod directive_report;
mod directive_resolution;
mod directive_scan;
mod format;
mod github_scanner;
mod issue_pr_metadata;
mod issue_record;
mod issue_reopen_on_dev;
mod latest_entry;
mod latest_index;
mod manager_files;
mod neutralization_plan;
mod pull_request_record;
mod regex;
mod repo_scanner;
mod scan_cache;
mod scanner_error;

use std::{env, process};

use crate::automation_cli::AutomationCli;
use crate::commands::CommandArgs;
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
