use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::actions::{Action, ActionOutcome};
use crate::forges::ForgeKind;
use crate::forges::forge_config::tests::{HttpExchange, HttpServer, config};
use crate::records::IssueRelationships;

const REPO: &str = "owner/project";
const BODY: &str = "## Hierarchy\n\nParent:\n\nbase";

fn issue(number: u64, open: bool) -> Value {
    json!({
        "number": number,
        "body": BODY,
        "state": if open { "open" } else { "closed" },
        "labels": [],
    })
}

fn action(open: bool) -> Action {
    Action::TransitionHierarchyIssue {
        number: 1,
        open,
        relationships: IssueRelationships::parse(BODY),
        requirements: BTreeMap::from([(2, open)]),
    }
}

fn lookup(api: &str, number: u64, open: bool) -> HttpExchange {
    HttpExchange::get(
        &format!("/api/{api}/repos/{REPO}/issues/{number}"),
        issue(number, open),
    )
}

fn update(api: &str, open: bool) -> HttpExchange {
    HttpExchange::mutation(
        "PATCH",
        &format!("/api/{api}/repos/{REPO}/issues/1"),
        Some(json!({
            "state": if open { "open" } else { "closed" }
        })),
    )
    .with_response(issue(1, open))
}

#[test]
fn github_closes_a_verified_parent() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, true),
            lookup("v3", 2, false),
            update("v3", false),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action(false))?,
        ActionOutcome::HierarchyIssueClosed,
    );

    server.finish()
}

#[test]
fn github_reopens_a_verified_parent() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, false),
            lookup("v3", 2, true),
            update("v3", true),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action(true))?,
        ActionOutcome::HierarchyIssueReopened,
    );

    server.finish()
}

#[test]
fn gitea_closes_a_verified_parent() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            lookup("v1", 1, true),
            lookup("v1", 2, false),
            update("v1", false),
        ],
    )?;

    let executor = config(ForgeKind::Gitea, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action(false))?,
        ActionOutcome::HierarchyIssueClosed,
    );

    server.finish()
}

#[test]
fn gitea_reopens_a_verified_parent() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            lookup("v1", 1, false),
            lookup("v1", 2, true),
            update("v1", true),
        ],
    )?;

    let executor = config(ForgeKind::Gitea, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action(true))?,
        ActionOutcome::HierarchyIssueReopened,
    );

    server.finish()
}

#[test]
fn already_closed_parent_requires_no_patch() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Github, vec![lookup("v3", 1, false)])?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action(false))?,
        ActionOutcome::HierarchyIssueAlreadySynchronized,
    );

    server.finish()
}

#[test]
fn reopened_requirement_prevents_parent_closure() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![lookup("v3", 1, true), lookup("v3", 2, true)],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn deleted_requirement_prevents_parent_mutation() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, true),
            lookup("v3", 2, false).with_status(410),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn changed_parent_description_prevents_mutation() -> Result<(), String> {
    let mut changed = issue(1, true);

    changed["body"] = json!("## Hierarchy\n\nParent:\n\n#99");

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![lookup("v3", 1, true).with_response(changed)],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn changed_required_information_label_prevents_mutation() -> Result<(), String> {
    let mut changed = issue(2, false);

    changed["labels"] = json!([{
        "name": crate::constants::LABEL_REQUIRED_MISSING
    }]);

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, true),
            lookup("v3", 2, false).with_response(changed),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn unexpected_patch_state_is_rejected() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, true),
            lookup("v3", 2, false),
            update("v3", false).with_response(issue(1, true)),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn forbidden_mutation_is_propagated() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            lookup("v3", 1, true),
            lookup("v3", 2, false),
            update("v3", false).with_status(403),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}

#[test]
fn pull_request_cannot_be_mutated_as_hierarchy_issue() -> Result<(), String> {
    let mut pull = issue(1, true);

    pull["pull_request"] = json!({});

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![lookup("v3", 1, true).with_response(pull)],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action(false)).is_err());

    server.finish()
}
