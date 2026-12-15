use crate::actions::tests::RecordingExecutor;
use crate::actions::{Action, ActionPlan};

#[test]
fn empty_plan_executes_no_action() -> Result<(), String> {
    let plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    let report = plan.apply(&executor, "owner/repository")?;

    assert!(plan.is_empty());
    assert!(executor.calls().is_empty());
    assert_eq!(report.processed(), 0);

    Ok(())
}

#[test]
fn unchanged_body_produces_no_action() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.update_pull_request_body(42, "same", "same");

    let report = plan.apply(&executor, "owner/repository")?;

    assert!(plan.is_empty());
    assert!(executor.calls().is_empty());
    assert_eq!(report.processed(), 0);

    Ok(())
}

#[test]
fn changed_body_produces_one_action() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.update_pull_request_body(42, "previous", "updated");

    let report = plan.apply(&executor, "owner/repository")?;

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/repository".to_string(),
            Action::UpdatePullRequestBody {
                number: 42,
                body: "updated".to_string(),
            },
        )]
    );

    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn preserves_comment_marker_and_body() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.upsert_issue_comment(12, "<!-- managed -->", "content");

    let report = plan.apply(&executor, "owner/repository")?;

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/repository".to_string(),
            Action::UpsertIssueComment {
                number: 12,
                marker: "<!-- managed -->".to_string(),
                body: "content".to_string(),
            },
        )]
    );

    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn preserves_issue_action_order() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.reopen_issue(12);
    plan.remove_issue_label(12, "done-in-dev");

    let report = plan.apply(&executor, "owner/repository")?;

    assert_eq!(
        executor.calls(),
        vec![
            (
                "owner/repository".to_string(),
                Action::ReopenIssue { number: 12 },
            ),
            (
                "owner/repository".to_string(),
                Action::RemoveIssueLabel {
                    number: 12,
                    label: "done-in-dev".to_string(),
                },
            ),
        ]
    );

    assert_eq!(report.reopened_issues(), 1);
    assert_eq!(report.removed_labels(), 1);
    assert_eq!(report.processed(), 2);

    Ok(())
}

#[test]
fn reports_multiple_issue_mutations() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.reopen_issue(1);
    plan.reopen_issue(2);
    plan.remove_issue_label(2, "done-in-dev");
    plan.remove_issue_label(3, "done-in-dev");

    let report = plan.apply(&executor, "owner/repository")?;

    assert_eq!(report.reopened_issues(), 2);
    assert_eq!(report.removed_labels(), 2);
    assert_eq!(report.processed(), 4);

    Ok(())
}

#[test]
fn preserves_mixed_action_order() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.update_pull_request_body(7, "old", "new");
    plan.upsert_issue_comment(7, "<!-- managed -->", "comment");
    plan.reopen_issue(9);
    plan.remove_issue_label(9, "done-in-dev");

    let report = plan.apply(&executor, "owner/repository")?;
    let calls = executor.calls();

    assert_eq!(calls.len(), 4);
    assert!(matches!(
        &calls[0].1,
        Action::UpdatePullRequestBody { number: 7, .. }
    ));
    assert!(matches!(
        &calls[1].1,
        Action::UpsertIssueComment { number: 7, .. }
    ));
    assert!(matches!(&calls[2].1, Action::ReopenIssue { number: 9 }));
    assert!(matches!(
        &calls[3].1,
        Action::RemoveIssueLabel { number: 9, .. }
    ));

    assert_eq!(report.processed(), 4);

    Ok(())
}

#[test]
fn planning_performs_no_execution() {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.reopen_issue(1);
    plan.remove_issue_label(1, "done-in-dev");

    assert!(!plan.is_empty());
    assert!(executor.calls().is_empty());
}

#[test]
fn stops_at_first_failure() {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::failing_at(1);

    plan.reopen_issue(1);
    plan.reopen_issue(2);
    plan.reopen_issue(3);

    let result = plan.apply(&executor, "owner/repository");

    assert!(result.is_err());
    assert_eq!(executor.calls().len(), 2);
}

#[test]
fn reports_failed_action_position() {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::failing_at(1);

    plan.reopen_issue(1);
    plan.reopen_issue(2);
    plan.reopen_issue(3);

    let error = plan
        .apply(&executor, "owner/repository")
        .expect_err("The second action must fail.");

    assert!(error.contains("Action 2/3"));
    assert!(error.contains("1 successful action(s)"));
    assert!(error.contains("Execution failed."));
}

#[test]
fn preserves_repository_for_every_action() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.reopen_issue(1);
    plan.remove_issue_label(1, "done-in-dev");
    plan.update_pull_request_body(2, "old", "new");

    plan.apply(&executor, "organization/project")?;

    assert!(
        executor
            .calls()
            .iter()
            .all(|(repo, _)| repo == "organization/project")
    );

    Ok(())
}

#[test]
fn preserves_empty_desired_body() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.update_pull_request_body(42, "previous", "");

    plan.apply(&executor, "owner/repository")?;

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/repository".to_string(),
            Action::UpdatePullRequestBody {
                number: 42,
                body: String::new(),
            },
        )]
    );

    Ok(())
}

#[test]
fn plans_complete_pull_request_creation() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.create_pull_request(
        "Introduce a feature",
        "dev",
        "feat/example",
        "Complete description",
        false,
    )?;

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 1);

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/project".to_string(),
            Action::CreatePullRequest {
                title: "Introduce a feature".to_string(),
                base: "dev".to_string(),
                head: "feat/example".to_string(),
                body: "Complete description".to_string(),
                allow_to_merge: false,
            },
        )]
    );

    Ok(())
}

#[test]
fn plans_ready_pull_request_creation() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.create_pull_request(
        "Release",
        "main",
        "release/example",
        "Complete description",
        true,
    )?;

    plan.apply(&executor, "owner/project")?;

    assert!(matches!(
        &executor.calls()[0].1,
        Action::CreatePullRequest {
            allow_to_merge: true,
            ..
        }
    ));

    Ok(())
}

#[test]
fn plans_pull_request_ready_transition() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();
    let sha = "a".repeat(40);

    plan.mark_pull_request_ready(42, &sha)?;
    plan.apply(&executor, "owner/project")?;

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/project".to_string(),
            Action::MarkPullRequestReady {
                number: 42,
                expected_head: sha,
            },
        )]
    );

    Ok(())
}

#[test]
fn rejects_empty_pull_request_creation_fields() {
    for (title, base, head, body) in [
        ("", "dev", "feature", "body"),
        ("title", "", "feature", "body"),
        ("title", "dev", "", "body"),
        ("title", "dev", "feature", ""),
        ("title", "dev", "feature", "  "),
    ] {
        let mut plan = ActionPlan::new();

        assert!(
            plan.create_pull_request(title, base, head, body, false)
                .is_err()
        );
        assert!(plan.is_empty());
    }
}

#[test]
fn rejects_identical_pull_request_branches() {
    let mut plan = ActionPlan::new();

    assert!(
        plan.create_pull_request("title", "dev", "dev", "body", false)
            .is_err()
    );

    assert!(plan.is_empty());
}

#[test]
fn plans_label_addition() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.add_issue_label(42, "pull-request");

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 1);

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/project".to_string(),
            Action::AddIssueLabel {
                number: 42,
                label: "pull-request".to_string(),
            },
        )]
    );

    Ok(())
}

#[test]
fn preserves_body_and_label_action_order() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.update_pull_request_body(42, "previous", "updated");
    plan.add_issue_label(42, "pull-request");

    let report = plan.apply(&executor, "owner/project")?;
    let calls = executor.calls();

    assert_eq!(report.processed(), 2);

    assert!(matches!(
        &calls[0].1,
        Action::UpdatePullRequestBody { number: 42, .. }
    ));

    assert!(matches!(
        &calls[1].1,
        Action::AddIssueLabel { number: 42, .. }
    ));

    Ok(())
}

#[test]
fn reports_created_pull_request_number() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.create_pull_request(
        "Feature",
        "dev",
        "feat/example",
        "Complete description",
        false,
    )?;

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.created_pull_requests(), &[1]);
    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn preserves_multiple_creation_results_in_order() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.create_pull_request("First", "dev", "feat/first", "First body", false)?;
    plan.reopen_issue(42);
    plan.create_pull_request("Second", "dev", "feat/second", "Second body", false)?;

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.created_pull_requests(), &[1, 3]);
    assert_eq!(report.reopened_issues(), 1);
    assert_eq!(report.processed(), 3);

    Ok(())
}

#[test]
fn ordinary_mutations_do_not_create_pull_request_results() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.reopen_issue(42);
    plan.add_issue_label(42, "pull-request");
    plan.remove_issue_label(42, "done-in-dev");

    let report = plan.apply(&executor, "owner/project")?;

    assert!(report.created_pull_requests().is_empty());
    assert_eq!(report.processed(), 3);

    Ok(())
}

#[test]
fn skips_labels_already_present() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.ensure_issue_labels(
        42,
        &["automation".to_string(), "pull-request".to_string()],
        &["automation", "pull-request"],
    );

    let report = plan.apply(&executor, "owner/project")?;

    assert!(plan.is_empty());
    assert_eq!(report.processed(), 0);

    Ok(())
}

#[test]
fn schedules_only_missing_labels() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.ensure_issue_labels(
        42,
        &["automation".to_string()],
        &["automation", "pull-request"],
    );

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 1);

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/project".to_string(),
            Action::AddIssueLabel {
                number: 42,
                label: "pull-request".to_string(),
            },
        )]
    );

    Ok(())
}

#[test]
fn deduplicates_required_labels() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.ensure_issue_labels(42, &[], &["automation", "automation", "automation"]);

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn deduplicates_labels_across_planning_calls() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.ensure_issue_labels(42, &[], &["automation"]);
    plan.ensure_issue_labels(42, &[], &["automation"]);

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn keeps_labels_for_distinct_issues() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let executor = RecordingExecutor::default();

    plan.ensure_issue_labels(42, &[], &["automation"]);
    plan.ensure_issue_labels(43, &[], &["automation"]);

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.processed(), 2);

    Ok(())
}

#[test]
fn plans_a_revision_pinned_merge() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();
    let sha = "a".repeat(40);

    plan.merge_pull_request(42, &sha)?;

    let report = plan.apply(&executor, "owner/project")?;

    assert_eq!(report.merged_pull_requests(), &[42]);
    assert!(report.scheduled_pull_requests().is_empty());
    assert_eq!(report.processed(), 1);

    assert_eq!(
        executor.calls(),
        vec![(
            "owner/project".to_string(),
            Action::MergePullRequest {
                number: 42,
                expected_head: sha,
            },
        )]
    );

    Ok(())
}

#[test]
fn rejects_an_empty_merge_revision() {
    let mut plan = ActionPlan::new();

    assert!(plan.merge_pull_request(42, "").is_err());
    assert!(plan.is_empty());
}

#[test]
fn rejects_an_abbreviated_merge_revision() {
    let mut plan = ActionPlan::new();

    assert!(plan.merge_pull_request(42, "abcdef0").is_err());
    assert!(plan.is_empty());
}

#[test]
fn rejects_a_non_hexadecimal_merge_revision() {
    let mut plan = ActionPlan::new();

    assert!(plan.merge_pull_request(42, &"z".repeat(40)).is_err());
    assert!(plan.is_empty());
}

#[test]
fn rejects_a_zero_merge_number() {
    let mut plan = ActionPlan::new();

    assert!(plan.merge_pull_request(0, &"a".repeat(40)).is_err());
    assert!(plan.is_empty());
}

#[test]
fn accepts_sha256_merge_revisions() -> Result<(), String> {
    let mut plan = ActionPlan::new();

    plan.merge_pull_request(42, &"a".repeat(64))?;

    assert!(!plan.is_empty());

    Ok(())
}

#[test]
fn rejects_duplicate_merge_requests() -> Result<(), String> {
    let mut plan = ActionPlan::new();
    let sha = "a".repeat(40);

    plan.merge_pull_request(42, &sha)?;

    assert!(plan.merge_pull_request(42, &sha).is_err());

    Ok(())
}

#[test]
fn applies_labels_before_merge() -> Result<(), String> {
    let executor = RecordingExecutor::default();
    let mut plan = ActionPlan::new();

    plan.ensure_issue_labels(42, &[], &["automation", "pull-request"]);
    plan.merge_pull_request(42, &"a".repeat(40))?;

    let report = plan.apply(&executor, "owner/project")?;
    let calls = executor.calls();

    assert_eq!(calls.len(), 3);
    assert!(matches!(&calls[0].1, Action::AddIssueLabel { .. }));
    assert!(matches!(&calls[1].1, Action::AddIssueLabel { .. }));
    assert!(matches!(&calls[2].1, Action::MergePullRequest { .. }));
    assert_eq!(report.processed(), 3);

    Ok(())
}

#[test]
fn failed_label_assignment_prevents_merge() -> Result<(), String> {
    let executor = RecordingExecutor::failing_at(0);
    let mut plan = ActionPlan::new();

    plan.add_issue_label(42, "automation");
    plan.merge_pull_request(42, &"a".repeat(40))?;

    assert!(plan.apply(&executor, "owner/project").is_err());
    assert_eq!(executor.calls().len(), 1);

    Ok(())
}

#[test]
fn comment_only_plan_preserves_repository_inventory() {
    let mut plan = crate::actions::ActionPlan::new();

    plan.upsert_issue_comment(1, "<!-- managed -->", "<!-- managed -->\nProgress");

    assert!(!plan.changes_inventory());
}

#[test]
fn existing_comment_update_preserves_repository_inventory() {
    let mut plan = crate::actions::ActionPlan::new();

    plan.update_existing_issue_comment(1, "<!-- managed -->", "<!-- managed -->\nProgress");

    assert!(!plan.changes_inventory());
}

#[test]
fn issue_reopening_requires_inventory_refresh() {
    let mut plan = crate::actions::ActionPlan::new();

    plan.reopen_issue(42);

    assert!(plan.changes_inventory());
}

#[test]
fn reopening_targets_are_deduplicated() {
    let mut plan = crate::actions::ActionPlan::new();

    plan.reopen_issue(42);
    plan.reopen_issue(42);
    plan.reopen_issue(43);

    assert_eq!(
        plan.reopening_issues(),
        std::collections::BTreeSet::from([42, 43]),
    );
}

#[test]
fn comments_do_not_create_reopening_targets() {
    let mut plan = crate::actions::ActionPlan::new();

    plan.upsert_issue_comment(1, "<!-- managed -->", "<!-- managed -->\nProgress");

    assert!(plan.reopening_issues().is_empty());
}
