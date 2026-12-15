use serde_json::json;

use crate::actions::{Action, ActionExecutor, ActionOutcome, ActionPlan};
use crate::defaults::DEFAULT_PER_PAGE;
use crate::forges::ForgeKind;
use crate::forges::forge_config::tests::{HttpExchange, HttpServer, config};

const REPO: &str = "owner/project";
const MARKER: &str = "<!-- managed -->";
const BODY: &str = "<!-- managed -->\nUpdated";

fn executor(server: &HttpServer) -> Result<Box<dyn ActionExecutor>, String> {
    config(ForgeKind::Gitea, server.address())?.action_executor()
}

fn comments_path(number: u64) -> String {
    format!("/api/v1/repos/{REPO}/issues/{number}/comments?limit={DEFAULT_PER_PAGE}")
}

fn labels_path(number: u64) -> String {
    format!("/api/v1/repos/{REPO}/issues/{number}/labels?limit={DEFAULT_PER_PAGE}")
}

fn comment_action(number: u64) -> Action {
    Action::UpsertIssueComment {
        number,
        marker: MARKER.to_string(),
        body: BODY.to_string(),
    }
}

fn label_action() -> Action {
    Action::RemoveIssueLabel {
        number: 42,
        label: "done-in-dev".to_string(),
    }
}

#[test]
fn updates_pull_request_body() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::mutation(
            "PATCH",
            "/api/v1/repos/owner/project/pulls/42",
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
        ForgeKind::Gitea,
        vec![HttpExchange::mutation(
            "PATCH",
            "/api/v1/repos/owner/project/issues/42",
            Some(json!({ "state": "open" })),
        )],
    )?;

    executor(&server)?.execute(REPO, &Action::ReopenIssue { number: 42 })?;

    server.finish()
}

#[test]
fn creates_a_missing_managed_comment() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(&comments_path(42), json!([])),
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/issues/42/comments",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment_action(42))?;

    server.finish()
}

#[test]
fn updates_an_owned_managed_comment() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nPrevious",
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
            HttpExchange::mutation(
                "PATCH",
                "/api/v1/repos/owner/project/issues/comments/91",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment_action(42))?;

    server.finish()
}

#[test]
fn skips_identical_managed_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment_action(42))?;

    server.finish()
}

#[test]
fn preserves_comments_owned_by_other_accounts() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nCustomer comment",
                    "user": { "id": 19 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/issues/42/comments",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment_action(42))?;

    server.finish()
}

#[test]
fn finds_managed_comments_on_subsequent_pages() -> Result<(), String> {
    let next = "/api/v1/repos/owner/project/issues/42/comments?page=2";

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 10,
                    "body": "Unrelated comment",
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
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
        ],
    )?;

    executor(&server)?.execute(REPO, &comment_action(42))?;

    server.finish()
}

#[test]
fn reuses_authenticated_account_across_actions() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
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

    executor.execute(REPO, &comment_action(42))?;
    executor.execute(REPO, &comment_action(43))?;

    server.finish()
}

#[test]
fn removes_labels_by_numeric_identifier() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &labels_path(42),
                json!([
                    { "id": 10, "name": "unrelated" },
                    { "id": 17, "name": "done-in-dev" }
                ]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &label_action())?;

    server.finish()
}

#[test]
fn skips_absent_labels() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            &labels_path(42),
            json!([{ "id": 10, "name": "unrelated" }]),
        )],
    )?;

    executor(&server)?.execute(REPO, &label_action())?;

    server.finish()
}

#[test]
fn accepts_concurrently_removed_labels() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            )
            .with_status(404),
            HttpExchange::get(&labels_path(42), json!([])),
        ],
    )?;

    executor(&server)?.execute(REPO, &label_action())?;

    server.finish()
}

#[test]
fn rejects_a_label_without_a_valid_identifier() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            &labels_path(42),
            json!([{ "id": 0, "name": "done-in-dev" }]),
        )],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action());

    assert!(result.is_err());

    server.finish()
}

#[test]
fn propagates_forge_permission_errors() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::mutation(
                "PATCH",
                "/api/v1/repos/owner/project/issues/42",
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
fn rejects_invalid_repository_before_network_access() -> Result<(), String> {
    let executor = config(ForgeKind::Gitea, "http://127.0.0.1:1")?.action_executor()?;

    for repo in ["", "../project", "owner/../project", "owner/project?x=1"] {
        let result = executor.execute(repo, &Action::ReopenIssue { number: 42 });

        assert!(result.is_err(), "{repo}");
    }

    Ok(())
}

#[test]
fn rejects_unmarked_managed_comment() -> Result<(), String> {
    let executor = config(ForgeKind::Gitea, "http://127.0.0.1:1")?.action_executor()?;

    let result = executor.execute(
        REPO,
        &Action::UpsertIssueComment {
            number: 42,
            marker: MARKER.to_string(),
            body: "Missing marker".to_string(),
        },
    );

    assert!(result.is_err());

    Ok(())
}

#[test]
fn applies_an_ordered_action_plan() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::mutation(
                "PATCH",
                "/api/v1/repos/owner/project/issues/42",
                Some(json!({ "state": "open" })),
            ),
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            ),
        ],
    )?;

    let executor = executor(&server)?;

    let mut plan = ActionPlan::new();

    plan.reopen_issue(42);
    plan.remove_issue_label(42, "done-in-dev");

    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.processed(), 2);
    assert_eq!(report.reopened_issues(), 1);
    assert_eq!(report.removed_labels(), 1);

    server.finish()
}

#[test]
fn creates_pull_request_with_complete_body() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/pulls",
                Some(json!({
                    "title": "WIP: Feature",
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

    plan.create_pull_request(
        "Feature",
        "dev",
        "feat/example",
        "Complete description",
        false,
    )?;

    let executor = executor(&server)?;
    let report = plan.apply(executor.as_ref(), REPO)?;

    assert_eq!(report.processed(), 1);
    assert_eq!(report.created_pull_requests(), &[42]);

    server.finish()
}

#[test]
fn adds_label_by_numeric_identifier() -> Result<(), String> {
    let listing = format!("/api/v1/repos/owner/project/labels?limit={DEFAULT_PER_PAGE}");

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &listing,
                json!([
                    { "id": 10, "name": "unrelated" },
                    { "id": 27, "name": "pull-request" }
                ]),
            ),
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/issues/42/labels",
                Some(json!({ "labels": [27] })),
            ),
        ],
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
fn rejects_missing_repository_label() -> Result<(), String> {
    let listing = format!("/api/v1/repos/owner/project/labels?limit={DEFAULT_PER_PAGE}");

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(&listing, json!([]))],
    )?;

    let result = executor(&server)?.execute(
        REPO,
        &Action::AddIssueLabel {
            number: 42,
            label: "pull-request".to_string(),
        },
    );

    assert!(result.is_err());

    server.finish()
}

#[test]
fn rejects_creation_response_without_pull_request_number() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/pulls",
                Some(json!({
                    "title": "WIP: Feature",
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

    plan.create_pull_request(
        "Feature",
        "dev",
        "feat/example",
        "Complete description",
        false,
    )?;

    let executor = executor(&server)?;
    let result = plan.apply(executor.as_ref(), REPO);

    assert!(result.is_err());

    server.finish()
}

#[test]
fn rejects_creation_response_with_zero_number() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/pulls",
                Some(json!({
                    "title": "WIP: Feature",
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
            allow_to_merge: false,
        },
    );

    assert!(result.is_err());

    server.finish()
}

#[test]
fn requests_revision_pinned_merge() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                "/api/v1/repos/owner/project/pulls/42",
                json!({
                    "state": "open",
                    "merged": false,
                    "mergeable": true,
                    "head": { "sha": sha }
                }),
            ),
            HttpExchange::mutation(
                "POST",
                "/api/v1/repos/owner/project/pulls/42/merge",
                Some(json!({
                    "Do": "merge",
                    "head_commit_id": sha,
                    "merge_when_checks_succeed": true,
                    "delete_branch_after_merge": false,
                    "force_merge": false
                })),
            ),
            HttpExchange::get(
                "/api/v1/repos/owner/project/pulls/42",
                json!({
                    "state": "closed",
                    "merged": true,
                    "head": { "sha": sha }
                }),
            ),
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
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            "/api/v1/repos/owner/project/pulls/42",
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
fn rejects_conflicting_pull_request_merge() -> Result<(), String> {
    let sha = "a".repeat(40);

    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            "/api/v1/repos/owner/project/pulls/42",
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

fn existing_comment_action(number: u64) -> Action {
    Action::UpdateExistingIssueComment {
        number,
        marker: MARKER.to_string(),
        body: BODY.to_string(),
    }
}

#[test]
fn existing_comment_update_never_creates_a_missing_comment() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(&comments_path(42), json!([]))],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_preserves_foreign_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nForeign comment",
                    "user": { "id": 8 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
        ],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_patches_an_owned_comment() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": "<!-- managed -->\nPrevious",
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
            HttpExchange::mutation(
                "PATCH",
                "/api/v1/repos/owner/project/issues/comments/91",
                Some(json!({ "body": BODY })),
            ),
        ],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_skips_identical_content() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &comments_path(42),
                json!([{
                    "id": 91,
                    "body": BODY,
                    "user": { "id": 7 }
                }]),
            ),
            HttpExchange::get("/api/v1/user", json!({ "id": 7 })),
        ],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_skips_unrelated_comments() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            &comments_path(42),
            json!([{
                "id": 91,
                "body": "Ordinary discussion",
                "user": { "id": 7 }
            }]),
        )],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_skips_comments_without_author() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(
            &comments_path(42),
            json!([{
                "id": 91,
                "body": "<!-- managed -->\nPrevious",
                "user": null
            }]),
        )],
    )?;

    executor(&server)?.execute(REPO, &existing_comment_action(42))?;

    server.finish()
}

#[test]
fn existing_comment_update_rejects_missing_marker() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Gitea, vec![])?;

    let result = executor(&server)?.execute(
        REPO,
        &Action::UpdateExistingIssueComment {
            number: 42,
            marker: MARKER.to_string(),
            body: "Unmarked content".to_string(),
        },
    );

    assert!(result.is_err());

    server.finish()
}

#[test]
fn missing_gitea_label_has_a_distinct_outcome() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(&labels_path(42), json!([]))],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action())?;

    assert_eq!(result, ActionOutcome::IssueLabelAlreadyAbsent);

    server.finish()
}

#[test]
fn gitea_label_removed_concurrently_is_verified() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            )
            .with_status(404),
            HttpExchange::get(&labels_path(42), json!([])),
        ],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action())?;

    assert_eq!(result, ActionOutcome::IssueLabelAlreadyAbsent);

    server.finish()
}

#[test]
fn gitea_missing_issue_is_not_treated_as_an_absent_label() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![HttpExchange::get(&labels_path(42), json!([])).with_status(404)],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action());

    assert!(result.is_err());

    server.finish()
}

#[test]
fn gitea_failed_removal_with_remaining_label_is_an_error() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            )
            .with_status(404),
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
        ],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action());

    assert!(result.is_err());

    server.finish()
}

#[test]
fn gitea_forbidden_removal_is_not_retried() -> Result<(), String> {
    let server = HttpServer::start(
        ForgeKind::Gitea,
        vec![
            HttpExchange::get(
                &labels_path(42),
                json!([{ "id": 17, "name": "done-in-dev" }]),
            ),
            HttpExchange::mutation(
                "DELETE",
                "/api/v1/repos/owner/project/issues/42/labels/17",
                None,
            )
            .with_status(403),
        ],
    )?;

    let result = executor(&server)?.execute(REPO, &label_action());

    assert!(result.is_err());

    server.finish()
}

#[test]
fn gitea_hierarchy_does_not_infer_deletion_from_missing_inventory() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Gitea, vec![])?;

    let configuration = config(ForgeKind::Gitea, server.address())?;
    let forge = configuration.connect().map_err(|error| error.to_string())?;

    let availability = forge
        .issue_availability(REPO, 42)
        .map_err(|error| error.to_string())?;

    assert_eq!(availability, crate::forges::IssueAvailability::Unsupported,);

    server.finish()
}

#[test]
fn gitea_does_not_conflate_dependencies_with_parent_relationships() -> Result<(), String> {
    let server = HttpServer::start(ForgeKind::Gitea, vec![])?;

    let configuration = config(ForgeKind::Gitea, server.address())?;
    let forge = configuration.connect().map_err(|error| error.to_string())?;

    assert!(
        forge
            .native_hierarchy(REPO)
            .map_err(|error| error.to_string())?
            .is_none()
    );

    server.finish()
}
