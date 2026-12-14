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
