use serde_json::{Value, json};

use crate::actions::{Action, ActionOutcome};
use crate::forges::forge_config::tests::{HttpExchange, HttpServer, config};
use crate::forges::{ForgeKind, NativeParent};

const REPO: &str = "owner/project";
const ENDPOINT: &str = "/api/graphql";
const INVENTORY: &str = include_str!("../../github/graphql/issue_hierarchy.graphql");
const VERIFY: &str = include_str!("../../github/graphql/issue_parent.graphql");
const LINK: &str = include_str!("../../github/graphql/add_sub_issue.graphql");

fn graphql(query: &str, variables: Value, response: Value) -> HttpExchange {
    HttpExchange::mutation(
        "POST",
        ENDPOINT,
        Some(json!({
            "query": query,
            "variables": variables,
        })),
    )
    .with_response(response)
}

fn page(after: Option<&str>, next: Option<&str>, total: u64, nodes: Vec<Value>) -> HttpExchange {
    graphql(
        INVENTORY,
        json!({
            "owner": "owner",
            "name": "project",
            "after": after,
        }),
        json!({
            "data": {
                "repository": {
                    "nameWithOwner": REPO,
                    "issues": {
                        "totalCount": total,
                        "pageInfo": {
                            "hasNextPage": next.is_some(),
                            "endCursor": next,
                        },
                        "nodes": nodes,
                    }
                }
            }
        }),
    )
}

fn node(number: u64) -> Value {
    json!({
        "number": number,
        "id": format!("node-{number}"),
        "state": "OPEN",
        "parent": null,
        "subIssuesSummary": {
            "total": 0,
            "completed": 0,
        }
    })
}

fn verification(body: &str, parent: Value) -> HttpExchange {
    graphql(
        VERIFY,
        json!({
            "child": "node-2",
            "parent": "node-1",
        }),
        json!({
            "data": {
                "child": {
                    "id": "node-2",
                    "number": 2,
                    "body": body,
                    "repository": { "nameWithOwner": REPO },
                    "parent": parent,
                },
                "parent": {
                    "id": "node-1",
                    "number": 1,
                    "repository": { "nameWithOwner": REPO },
                }
            }
        }),
    )
}

fn parent(number: u64) -> Value {
    json!({
        "id": format!("node-{number}"),
        "number": number,
        "repository": { "nameWithOwner": REPO },
    })
}

fn link() -> HttpExchange {
    graphql(
        LINK,
        json!({
            "child": "node-2",
            "parent": "node-1",
        }),
        json!({
            "data": {
                "addSubIssue": {
                    "__typename": "AddSubIssuePayload"
                }
            }
        }),
    )
}

fn action() -> Action {
    Action::LinkIssueParent {
        child: 2,
        parent: 1,
        child_id: "node-2".to_string(),
        parent_id: "node-1".to_string(),
    }
}

#[test]
fn empty_native_inventory_is_supported() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Github, vec![page(None, None, 0, vec![])])?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    let inventory = forge
        .native_hierarchy(REPO)
        .map_err(|error| error.to_string())?
        .unwrap();

    assert_eq!(inventory.len(), 0);

    server.finish()
}

#[test]
fn native_inventory_follows_pagination() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            page(None, Some("next"), 2, vec![node(1)]),
            page(Some("next"), None, 2, vec![node(2)]),
        ],
    )?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    let inventory = forge
        .native_hierarchy(REPO)
        .map_err(|error| error.to_string())?
        .unwrap();

    assert_eq!(inventory.len(), 2);

    server.finish()
}

#[test]
fn incomplete_native_inventory_is_rejected() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Github, vec![page(None, None, 2, vec![node(1)])])?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    assert!(forge.native_hierarchy(REPO).is_err());

    server.finish()
}

#[test]
fn duplicate_native_nodes_are_rejected() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![page(None, None, 2, vec![node(1), node(1)])],
    )?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    assert!(forge.native_hierarchy(REPO).is_err());

    server.finish()
}

#[test]
fn repeated_native_cursor_is_rejected() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            page(None, Some("next"), 3, vec![node(1)]),
            page(Some("next"), Some("next"), 3, vec![node(2)]),
        ],
    )?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    assert!(forge.native_hierarchy(REPO).is_err());

    server.finish()
}

#[test]
fn changing_native_total_is_rejected() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            page(None, Some("next"), 2, vec![node(1)]),
            page(Some("next"), None, 3, vec![node(2)]),
        ],
    )?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    assert!(forge.native_hierarchy(REPO).is_err());

    server.finish()
}

#[test]
fn native_external_parent_is_preserved() -> Result<(), String> {
    let mut child = node(2);

    child["parent"] = json!({
        "number": 1,
        "repository": { "nameWithOwner": "other/project" },
    });

    let server = HttpServer::start(ForgeKind::Github, vec![page(None, None, 1, vec![child])])?;

    let forge = config(ForgeKind::Github, server.address())?
        .connect()
        .map_err(|error| error.to_string())?;

    let inventory = forge
        .native_hierarchy(REPO)
        .map_err(|error| error.to_string())?
        .unwrap();

    assert!(matches!(
        inventory.issue(2).unwrap().parent(),
        NativeParent::External { .. }
    ));

    server.finish()
}

#[test]
fn parent_link_is_verified_before_and_after_creation() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            verification("## Hierarchy\n\nParent:\n\n#1", Value::Null),
            link(),
            verification("## Hierarchy\n\nParent:\n\n#1", parent(1)),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action())?,
        ActionOutcome::IssueParentLinked,
    );

    server.finish()
}

#[test]
fn existing_parent_does_not_trigger_a_mutation() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![verification("## Hierarchy\n\nParent:\n\n#1", parent(1))],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &action())?,
        ActionOutcome::IssueParentAlreadyLinked,
    );

    server.finish()
}

#[test]
fn changed_parent_declaration_prevents_mutation() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![verification("## Hierarchy\n\nParent:\n\n#3", Value::Null)],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action()).is_err());

    server.finish()
}

#[test]
fn concurrent_parent_assignment_is_preserved() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![verification("## Hierarchy\n\nParent:\n\n#1", parent(3))],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action()).is_err());

    server.finish()
}

#[test]
fn missing_post_mutation_confirmation_is_an_error() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            verification("## Hierarchy\n\nParent:\n\n#1", Value::Null),
            link(),
            verification("## Hierarchy\n\nParent:\n\n#1", Value::Null),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action()).is_err());

    server.finish()
}

#[test]
fn graphql_mutation_errors_are_propagated() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            verification("## Hierarchy\n\nParent:\n\n#1", Value::Null),
            link().with_response(json!({
                "errors": [{ "message": "Mutation rejected" }]
            })),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(executor.execute(REPO, &action()).is_err());

    server.finish()
}

#[test]
fn parent_mutation_disables_parent_replacement() {
    assert!(LINK.contains("replaceParent: false"));
}
