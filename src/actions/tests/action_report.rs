use crate::actions::{Action, ActionOutcome, ActionReport};

fn creation() -> Action {
    Action::CreatePullRequest {
        title: "Feature".to_string(),
        base: "dev".to_string(),
        head: "feat/example".to_string(),
        body: "Complete description".to_string(),
        allow_to_merge: false,
    }
}

#[test]
fn accepts_created_pull_request_identifier() -> Result<(), String> {
    let mut report = ActionReport::default();

    report.record(
        &creation(),
        ActionOutcome::PullRequestCreated { number: 42 },
    )?;

    assert_eq!(report.processed(), 1);
    assert_eq!(report.created_pull_requests(), &[42]);

    Ok(())
}

#[test]
fn rejects_missing_creation_result() {
    let mut report = ActionReport::default();

    assert!(
        report
            .record(&creation(), ActionOutcome::Completed)
            .is_err()
    );

    assert_eq!(report.processed(), 0);
}

#[test]
fn rejects_zero_creation_identifier() {
    let mut report = ActionReport::default();

    assert!(
        report
            .record(&creation(), ActionOutcome::PullRequestCreated { number: 0 },)
            .is_err()
    );

    assert!(report.created_pull_requests().is_empty());
    assert_eq!(report.processed(), 0);
}

#[test]
fn rejects_creation_result_for_an_unrelated_action() {
    let mut report = ActionReport::default();

    assert!(
        report
            .record(
                &Action::ReopenIssue { number: 42 },
                ActionOutcome::PullRequestCreated { number: 18 },
            )
            .is_err()
    );

    assert_eq!(report.processed(), 0);
    assert_eq!(report.reopened_issues(), 0);
}

#[test]
fn preserves_previous_results_after_invalid_outcome() -> Result<(), String> {
    let mut report = ActionReport::default();

    report.record(&creation(), ActionOutcome::PullRequestCreated { number: 7 })?;

    assert!(
        report
            .record(&creation(), ActionOutcome::Completed)
            .is_err()
    );

    assert_eq!(report.created_pull_requests(), &[7]);
    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn records_immediate_merges() -> Result<(), String> {
    let mut report = ActionReport::default();

    let action = Action::MergePullRequest {
        number: 42,
        expected_head: "a".repeat(40),
    };

    report.record(&action, ActionOutcome::PullRequestMerged)?;

    assert_eq!(report.merged_pull_requests(), &[42]);
    assert!(report.scheduled_pull_requests().is_empty());
    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn records_scheduled_merges() -> Result<(), String> {
    let mut report = ActionReport::default();

    let action = Action::MergePullRequest {
        number: 42,
        expected_head: "a".repeat(40),
    };

    report.record(&action, ActionOutcome::PullRequestMergeScheduled)?;

    assert_eq!(report.scheduled_pull_requests(), &[42]);
    assert!(report.merged_pull_requests().is_empty());
    assert_eq!(report.processed(), 1);

    Ok(())
}

#[test]
fn rejects_generic_completion_for_a_merge() {
    let mut report = ActionReport::default();

    let action = Action::MergePullRequest {
        number: 42,
        expected_head: "a".repeat(40),
    };

    assert!(report.record(&action, ActionOutcome::Completed).is_err());
    assert_eq!(report.processed(), 0);
}

#[test]
fn rejects_merge_outcome_for_an_issue() {
    let mut report = ActionReport::default();

    let action = Action::ReopenIssue { number: 42 };

    assert!(
        report
            .record(&action, ActionOutcome::PullRequestMerged)
            .is_err()
    );

    assert_eq!(report.processed(), 0);
}
