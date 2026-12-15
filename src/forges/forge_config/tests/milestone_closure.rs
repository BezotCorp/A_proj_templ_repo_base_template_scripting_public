use serde_json::{Value, json};

use crate::actions::{Action, ActionOutcome, ActionPlan, ActionReport};
use crate::forges::forge_config::tests::{HttpExchange, HttpServer, config};
use crate::forges::{ForgeKind, MilestoneClosure};

const REPO: &str = "owner/project";

fn milestone(number: u64, id: u64, open: u64, closed: u64) -> Value {
    json!({
        "number": number,
        "id": id,
        "state": "open",
        "open_issues": open,
        "closed_issues": closed,
    })
}

#[test]
fn empty_milestone_remains_open() {
    assert!(!MilestoneClosure::eligible(&milestone(1, 10, 0, 0)).unwrap());
}

#[test]
fn incomplete_milestone_remains_open() {
    assert!(!MilestoneClosure::eligible(&milestone(1, 10, 1, 3)).unwrap());
}

#[test]
fn completed_milestone_is_eligible() {
    assert!(MilestoneClosure::eligible(&milestone(1, 10, 0, 3)).unwrap());
}

#[test]
fn closed_milestone_is_preserved() {
    let mut value = milestone(1, 10, 0, 3);
    value["state"] = json!("closed");

    assert!(!MilestoneClosure::eligible(&value).unwrap());
}

#[test]
fn missing_milestone_counters_are_rejected() {
    assert!(MilestoneClosure::eligible(&json!({"state": "open"})).is_err());
}

#[test]
fn negative_milestone_counters_are_rejected() {
    let mut value = milestone(1, 10, 0, 3);
    value["open_issues"] = json!(-1);

    assert!(MilestoneClosure::eligible(&value).is_err());
}

#[test]
fn unknown_milestone_state_is_rejected() {
    let mut value = milestone(1, 10, 0, 3);
    value["state"] = json!("unknown");

    assert!(MilestoneClosure::eligible(&value).is_err());
}

#[test]
fn github_closes_a_verified_milestone() -> Result<(), String> {
    let current = milestone(4, 100, 0, 3);
    let mut closed = current.clone();
    closed["state"] = json!("closed");

    let path = format!("/api/v3/repos/{REPO}/milestones/4");

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(&path, current),
            HttpExchange::mutation("PATCH", &path, Some(json!({"state": "closed"})))
                .with_response(closed),
        ],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &Action::CloseMilestone { number: 4, id: 100 })?,
        ActionOutcome::MilestoneClosed,
    );

    server.finish()
}

#[test]
fn gitea_closes_a_verified_milestone() -> Result<(), String> {
    let current = milestone(8, 8, 0, 2);
    let mut closed = current.clone();
    closed["state"] = json!("closed");

    let path = format!("/api/v1/repos/{REPO}/milestones/8");

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(&path, current),
            HttpExchange::mutation("PATCH", &path, Some(json!({"state": "closed"})))
                .with_response(closed),
        ],
    )?;

    let executor = config(ForgeKind::Gitea, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &Action::CloseMilestone { number: 8, id: 8 })?,
        ActionOutcome::MilestoneClosed,
    );

    server.finish()
}

#[test]
fn newly_open_work_prevents_milestone_closure() -> Result<(), String> {
    let path = format!("/api/v3/repos/{REPO}/milestones/4");

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(&path, milestone(4, 100, 1, 3))],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert_eq!(
        executor.execute(REPO, &Action::CloseMilestone { number: 4, id: 100 })?,
        ActionOutcome::MilestonePreserved,
    );

    server.finish()
}

#[test]
fn unexpected_milestone_identity_prevents_mutation() -> Result<(), String> {
    let path = format!("/api/v3/repos/{REPO}/milestones/4");

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(&path, milestone(4, 999, 0, 3))],
    )?;

    let executor = config(ForgeKind::Github, server.address())?.action_executor()?;

    assert!(
        executor
            .execute(REPO, &Action::CloseMilestone { number: 4, id: 100 })
            .is_err()
    );

    server.finish()
}

#[test]
fn milestone_plan_rejects_zero_identifiers() {
    let mut plan = ActionPlan::new();

    assert!(plan.close_milestone(0, 1).is_err());
    assert!(plan.close_milestone(1, 0).is_err());
}

#[test]
fn conflicting_milestone_identifiers_are_rejected() {
    let mut plan = ActionPlan::new();

    plan.close_milestone(1, 2).unwrap();

    assert!(plan.close_milestone(1, 3).is_err());
    assert!(plan.close_milestone(4, 2).is_err());
}

#[test]
fn milestone_reports_distinguish_preserved_and_closed_items() {
    let mut report = ActionReport::default();

    report
        .record(
            &Action::CloseMilestone { number: 1, id: 10 },
            ActionOutcome::MilestoneClosed,
        )
        .unwrap();

    report
        .record(
            &Action::CloseMilestone { number: 2, id: 11 },
            ActionOutcome::MilestonePreserved,
        )
        .unwrap();

    assert_eq!(report.closed_milestones(), 1);
    assert_eq!(report.preserved_milestones(), 1);
    assert_eq!(report.processed(), 2);
}
