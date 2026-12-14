use serde_json::json;

use crate::actions::{Action, ActionExecutor, ActionPlan};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::ForgeKind;
use crate::forges::forge_config::tests::{HttpExchange, HttpServer, config};

const REPO: &str = "owner/project";
const MARKER: &str = "<!-- managed -->";
const BODY: &str = "<!-- managed -->\nUpdated";

fn executor(server: &HttpServer) -> Result<Box<dyn ActionExecutor>, String> {
    config(ForgeKind::Github, server.address())?.action_executor()
}

fn comments_path(number: u64) -> String {
    format!("/api/v3/repos/{REPO}/issues/{number}/comments?per_page={DEFAULT_PER_PAGE}")
}

fn comment(number: u64) -> Action {
    Action::UpsertIssueComment {
        number,
        marker: MARKER.to_string(),
        body: BODY.to_string(),
    }
}

fn account() -> HttpExchange {
    HttpExchange::get("/api/v3/user", json!({ "id": 7, "type": "User" }))
}

#[test]
fn updates_pull_request_body() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::mutation(
            "PATCH",
            "/api/v3/repos/owner/project/pulls/42",
            Some(json!({ "body": "Updated description" })),
        )],
    )?;

    executor(&server)?.execute(
        REPO,
        &Action::UpdatePullRequestBody {
            number: 42,
            body: "Updated description".to_string(),
        },
    )?;

    server.finish()
}

#[test]
fn reopens_an_issue() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::mutation(
            "PATCH",
            "/api/v3/repos/owner/project/issues/42",
            Some(json!({ "state": "open" })),
        )],
    )?;

    executor(&server)?.execute(REPO, &Action::ReopenIssue { number: 42 })?;

    server.finish()
}

#[test]
fn removes_issue_labels() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::mutation(
            "DELETE",
            "/api/v3/repos/owner/project/issues/42/labels/done-in-dev",
            None,
        )],
    )?;

    executor(&server)?.execute(
        REPO,
        &Action::RemoveIssueLabel {
            number: 42,
            label: "done-in-dev".to_string(),
        },
    )?;

    server.finish()
}

#[test]
fn accepts_already_removed_labels() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "DELETE",
                "/api/v3/repos/owner/project/issues/42/labels/done-in-dev",
                None,
            )
            .with_status(404),
        ],
    )?;

    executor(&server)?.execute(
        REPO,
        &Action::RemoveIssueLabel {
            number: 42,
            label: "done-in-dev".to_string(),
        },
    )?;

    server.finish()
}

#[test]
fn creates_a_missing_managed_comment() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(&comments_path(42), json!([])),
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/issues/42/comments",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn updates_owned_managed_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nPrevious",
                    "user": { "id": 7, "type": "User" }
                }]),
            ),
            account(),
            HttpExchange::mutation(
                "PATCH",
                "/api/v3/repos/owner/project/issues/comments/91",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn skips_identical_managed_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7, "type": "User" }
                }]),
            ),
            account(),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn preserves_comments_from_other_accounts() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nCustomer content",
                    "user": { "id": 19, "type": "User" }
                }]),
            ),
            account(),
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/issues/42/comments",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn ignores_inline_marker_mentions() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "Example marker: <!-- managed -->",
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/issues/42/comments",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn finds_managed_comments_on_later_pages() -> Result<(), String> {
    let next = "/api/v3/repos/owner/project/issues/42/comments?page=2";

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 10,
                    "body": "Ordinary comment",
                    "user": { "id": 19 }
                }]),
            )
            .with_next(next),
            HttpExchange::get(
                next,
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            account(),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn continues_after_foreign_managed_marker() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([
                    {
                        "id": 90,
                        "body": BODY,
                        "user": { "id": 19 }
                    },
                    {
                        "id": 91,
                        "body": "<!-- managed -->\nPrevious",
                        "user": { "id": 7 }
                    }
                ]),
            ),
            account(),
            HttpExchange::mutation(
                "PATCH",
                "/api/v3/repos/owner/project/issues/comments/91",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment(42))?;

    server.finish()
}

#[test]
fn reuses_authenticated_identity_across_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            account(),
            HttpExchange::get(
                &comments_path(43),
                json!([{
                    "id": 92,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
        ],
    )?;

    let executor = executor(&server)?;

    executor.execute(REPO, &comment(42))?;
    executor.execute(REPO, &comment(43))?;

    server.finish()
}

#[test]
fn refuses_invalid_authenticated_identity() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v3/user", json!({ "id": 0 })),
        ],
    )?;

    let result = executor(&server)?.execute(REPO, &comment(42));

    assert!(result.is_err());

    server.finish()
}

#[test]
fn propagates_mutation_errors() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "PATCH",
                "/api/v3/repos/owner/project/issues/42",
                Some(json!({ "state": "open" })),
            )
            .with_status(403),
        ],
    )?;

    let result = executor(&server)?.execute(REPO, &Action::ReopenIssue { number: 42 });

    assert!(result.is_err());

    server.finish()
}

#[test]
fn applies_ordered_issue_actions() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "PATCH",
                "/api/v3/repos/owner/project/issues/42",
                Some(json!({ "state": "open" })),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v3/repos/owner/project/issues/42/labels/done-in-dev",
                None,
            ),
        ],
    )?;

    let mut plan = ActionPlan::new();

    plan.reopen_issue(42);
    plan.remove_issue_label(42, "done-in-dev");

    let executor = executor(&server)?;
    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.processed(), 2);
    assert_eq!(report.reopened_issues(), 1);
    assert_eq!(report.removed_labels(), 1);

    server.finish()
}

#[test]
fn stops_plan_after_failed_mutation() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "PATCH",
                "/api/v3/repos/owner/project/issues/42",
                Some(json!({ "state": "open" })),
            )
            .with_status(403),
        ],
    )?;

    let mut plan = ActionPlan::new();

    plan.reopen_issue(42);
    plan.remove_issue_label(42, "done-in-dev");

    let executor = executor(&server)?;
    let result = plan.apply(executor.as_ref(), REPO);

    assert!(result.is_err());

    server.finish()
}

#[test]
fn creates_pull_request_with_complete_body() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/pulls",
                Some(json!({
                    "title": "Feature",
                    "base": "dev",
                    "head": "feat/example",
                    "body": "Complete description"
                })),
            )
            .with_status(201)
            .with_response(json!({
                "id": 987654,
                "number": 42
            })),
        ],
    )?;

    let mut plan = ActionPlan::new();

    plan.create_pull_request("Feature", "dev", "feat/example", "Complete description")?;

    let executor = executor(&server)?;
    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.processed(), 1);
    assert_eq!(report.created_pull_requests(), &[42]);

    server.finish()
}

#[test]
fn adds_label_by_name() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::mutation(
            "POST",
            "/api/v3/repos/owner/project/issues/42/labels",
            Some(json!({ "labels": ["pull-request"] })),
        )],
    )?;

    executor(&server)?.execute(
        REPO,
        &Action::AddIssueLabel {
            number: 42,
            label: "pull-request".to_string(),
        },
    )?;

    server.finish()
}

#[test]
fn propagates_pull_request_creation_conflict() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/pulls",
                Some(json!({
                    "title": "Feature",
                    "base": "dev",
                    "head": "feat/example",
                    "body": "Complete description"
                })),
            )
            .with_status(422),
        ],
    )?;

    let result = executor(&server)?.execute(
        REPO,
        &Action::CreatePullRequest {
            title: "Feature".to_string(),
            base: "dev".to_string(),
            head: "feat/example".to_string(),
            body: "Complete description".to_string(),
        },
    );

    assert!(result.is_err());

    server.finish()
}

#[test]
fn rejects_creation_response_without_pull_request_number() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/pulls",
                Some(json!({
                    "title": "Feature",
                    "base": "dev",
                    "head": "feat/example",
                    "body": "Complete description"
                })),
            )
            .with_status(201)
            .with_response(json!({ "id": 123456 })),
        ],
    )?;

    let mut plan = ActionPlan::new();

    plan.create_pull_request("Feature", "dev", "feat/example", "Complete description")?;

    let executor = executor(&server)?;
    let result = plan.apply(executor.as_ref(), REPO);

    assert!(result.is_err());

    server.finish()
}

#[test]
fn rejects_creation_response_with_zero_number() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v3/repos/owner/project/pulls",
                Some(json!({
                    "title": "Feature",
                    "base": "dev",
                    "head": "feat/example",
                    "body": "Complete description"
                })),
            )
            .with_status(201)
            .with_response(json!({ "number": 0 })),
        ],
    )?;

    let executor = executor(&server)?;

    let result = executor.execute(
        REPO,
        &Action::CreatePullRequest {
            title: "Feature".to_string(),
            base: "dev".to_string(),
            head: "feat/example".to_string(),
            body: "Complete description".to_string(),
        },
    );

    assert!(result.is_err());

    server.finish()
}

#[test]
fn merges_clean_pull_request_with_expected_revision() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![
            HttpExchange::get(
                "/api/v3/repos/owner/project/pulls/42",
                json!({
                    "state": "open",
                    "merged": false,
                    "draft": false,
                    "mergeable": true,
                    "mergeable_state": "clean",
                    "head": { "sha": sha }
                }),
            ),
            HttpExchange::mutation(
                "PUT",
                "/api/v3/repos/owner/project/pulls/42/merge",
                Some(json!({
                    "sha": sha,
                    "merge_method": "merge"
                })),
            )
            .with_response(json!({ "merged": true })),
        ],
    )?;

    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &sha)?;

    let executor = executor(&server)?;
    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.merged_pull_requests(), &[42]);

    server.finish()
}

#[test]
fn rejects_changed_pull_request_head_before_merge() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(
            "/api/v3/repos/owner/project/pulls/42",
            json!({
                "state": "open",
                "head": { "sha": "b".repeat(40) }
            }),
        )],
    )?;

    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &"a".repeat(40))?;

    let executor = executor(&server)?;

    assert!(plan.apply(executor.as_ref(), REPO).is_err());

    server.finish()
}

#[test]
fn rejects_draft_pull_request_merge() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(
            "/api/v3/repos/owner/project/pulls/42",
            json!({
                "state": "open",
                "draft": true,
                "head": { "sha": sha }
            }),
        )],
    )?;

    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &sha)?;

    let executor = executor(&server)?;

    assert!(plan.apply(executor.as_ref(), REPO).is_err());

    server.finish()
}

#[test]
fn rejects_conflicting_pull_request_merge() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(
            "/api/v3/repos/owner/project/pulls/42",
            json!({
                "state": "open",
                "mergeable": false,
                "head": { "sha": sha }
            }),
        )],
    )?;

    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &sha)?;

    let executor = executor(&server)?;

    assert!(plan.apply(executor.as_ref(), REPO).is_err());

    server.finish()
}

#[test]
fn recognizes_existing_auto_merge() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Github,
        vec![HttpExchange::get(
            "/api/v3/repos/owner/project/pulls/42",
            json!({
                "state": "open",
                "auto_merge": { "merge_method": "merge" },
                "head": { "sha": sha }
            }),
        )],
    )?;

    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &sha)?;

    let executor = executor(&server)?;
    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.scheduled_pull_requests(), &[42]);

    server.finish()
}
