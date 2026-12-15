use crate::actions::ActionPlan;
use crate::constants::LABEL_REQUIRED_MISSING;
use crate::directives::{DirectiveSources, NeutralizationPlan};
use crate::test_support::{issue_with, pull_request_by};

fn evaluate(body: &str, missing: bool) -> String {
    let pull = pull_request_by(1, Some(5), &[], body);

    let labels: &[&str] = if missing {
        &[LABEL_REQUIRED_MISSING]
    } else {
        &[]
    };

    let issue = issue_with(12, &[], labels, true);

    NeutralizationPlan::from_body(&pull, body, |number| (number == 12).then_some(&issue))
        .expect("valid neutralization")
        .body()
        .to_string()
}

#[test]
fn missing_information_neutralizes_a_closure() {
    let body = evaluate("Closes #12", true);

    assert!(body.contains("Closes rejected #12"));
    assert!(body.contains("<!-- automation-rejected:12 -->"));
}

#[test]
fn complete_information_preserves_a_closure() {
    assert_eq!(evaluate("Closes #12", false), "Closes #12");
}

#[test]
fn repeated_neutralization_is_idempotent() {
    let first = evaluate("Closes #12", true);
    let second = evaluate(&first, true);

    assert_eq!(first, second);
}

#[test]
fn managed_neutralization_can_be_restored() {
    let rejected = evaluate("Closes #12", true);
    let restored = evaluate(&rejected, false);

    assert_eq!(restored, "Closes #12");
}

#[test]
fn repeated_restoration_is_idempotent() {
    let rejected = evaluate("Closes #12", true);
    let first = evaluate(&rejected, false);
    let second = evaluate(&first, false);

    assert_eq!(first, second);
}

#[test]
fn explicit_manual_rejection_is_preserved() {
    let body = "Closes rejected #12";

    assert_eq!(evaluate(body, false), body);
}

#[test]
fn manual_rejection_is_not_claimed_by_automation() {
    let body = "Closes rejected #12";

    assert_eq!(evaluate(body, true), body);
}

#[test]
fn unrelated_issue_numbers_are_preserved() {
    let body = evaluate("Closes #12\nCloses #123", true);

    assert!(body.contains("Closes rejected #12 "));
    assert!(body.contains("Closes #123"));
    assert!(!body.contains("rejected #123"));
}

#[test]
fn missing_issue_does_not_restore_a_rejection() {
    let body = "Closes rejected #99 <!-- automation-rejected:99 -->";

    assert_eq!(evaluate(body, false), body);
}

#[test]
fn manual_reopen_directives_are_preserved() {
    assert_eq!(evaluate("Reopen #12", true), "Reopen #12");
}

#[test]
fn legacy_cancel_directive_is_not_neutralized() {
    let body = "Cancel-Closes #12";

    assert_eq!(evaluate(body, true), body);
}

#[test]
fn unrelated_markers_are_not_restored() {
    let body = "Closes rejected #12 <!-- automation-rejected:123 -->";

    assert_eq!(evaluate(body, false), body);
}

#[test]
fn directive_analysis_recovers_automatically_rejected_intentions() {
    let body = evaluate("Closes #12", true);

    let input = DirectiveSources::inputs(&body).expect("valid input");

    assert_eq!(input, "Closes #12");
}

#[test]
fn directive_analysis_preserves_manual_rejections() {
    let input = DirectiveSources::inputs("Closes rejected #12").expect("valid input");

    assert_eq!(input, "Closes rejected #12");
}

#[test]
fn managed_marker_restoration_keeps_surrounding_text() {
    let source = "Introduction\n\n- Closes #12\n\nConclusion";
    let rejected = evaluate(source, true);
    let restored = evaluate(&rejected, false);

    assert_eq!(restored, source);
}

#[test]
fn neutralization_preserves_repeated_references() {
    let source = "Closes #12\nCloses #12";
    let rejected = evaluate(source, true);

    assert_eq!(
        rejected.matches("<!-- automation-rejected:12 -->").count(),
        2,
    );

    assert_eq!(evaluate(&rejected, false), source);
}

#[test]
fn empty_prepared_description_is_supported() {
    assert_eq!(evaluate("", false), "");
}

#[test]
fn external_repository_reference_is_not_a_local_closure() {
    let source = "Closes other/project#12";

    assert_eq!(evaluate(source, true), source);
    assert!(!NeutralizationPlan::references(source, 12).unwrap());
}

#[test]
fn external_url_is_not_a_local_closure() {
    let source = "Closes https://github.com/other/project/issues/12";

    assert_eq!(evaluate(source, true), source);
    assert!(!NeutralizationPlan::references(source, 12).unwrap());
}

#[test]
fn manual_rejection_does_not_create_an_automatic_rejection() {
    let source = "Closes rejected #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[LABEL_REQUIRED_MISSING], true);

    let plan = NeutralizationPlan::from_body(&pull, source, |_| Some(&issue)).unwrap();

    assert!(!plan.has_rejections());
    assert_eq!(plan.body(), source);
}

#[test]
fn manual_rejection_does_not_trigger_issue_reconciliation() {
    assert!(!NeutralizationPlan::references("Closes rejected #12", 12).unwrap());
}

#[test]
fn managed_rejection_triggers_issue_reconciliation() {
    let source = "Closes rejected #12 <!-- automation-rejected:12 -->";

    assert!(NeutralizationPlan::references(source, 12).unwrap());
}

#[test]
fn mismatched_marker_does_not_trigger_issue_reconciliation() {
    let source = "Closes rejected #12 <!-- automation-rejected:123 -->";

    assert!(!NeutralizationPlan::references(source, 12).unwrap());
    assert_eq!(evaluate(source, true), source);
    assert_eq!(evaluate(source, false), source);
}

#[test]
fn ordinary_closure_triggers_issue_reconciliation() {
    assert!(NeutralizationPlan::references("Closes #12", 12).unwrap());
}

#[test]
fn issue_reconciliation_matches_exact_numbers() {
    assert!(!NeutralizationPlan::references("Closes #123", 12).unwrap());
    assert!(!NeutralizationPlan::references("Closes #12", 123).unwrap());
}

#[test]
fn external_and_local_closures_are_distinguished() {
    let source = "Closes other/project#12\nCloses #12";
    let changed = evaluate(source, true);

    assert_eq!(
        changed,
        "Closes other/project#12\nCloses rejected #12 <!-- automation-rejected:12 -->",
    );

    assert_eq!(evaluate(&changed, false), source);
}

#[test]
fn mixed_manual_and_managed_rejections_remain_independent() {
    let source = "Closes rejected #12\nCloses #12";
    let changed = evaluate(source, true);

    assert_eq!(
        changed,
        "Closes rejected #12\nCloses rejected #12 <!-- automation-rejected:12 -->",
    );

    assert_eq!(evaluate(&changed, false), source);
}

#[test]
fn repeated_references_require_one_issue_lookup() {
    use std::cell::Cell;

    let source = "Closes #12\nCloses #12\nCloses #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[LABEL_REQUIRED_MISSING], true);
    let calls = Cell::new(0);

    let plan = NeutralizationPlan::from_body(&pull, source, |number| {
        calls.set(calls.get() + 1);
        (number == 12).then_some(&issue)
    })
    .unwrap();

    assert_eq!(calls.get(), 1);
    assert_eq!(plan.body().matches("automation-rejected:12").count(), 3);
}

#[test]
fn manual_and_external_references_require_no_issue_lookup() {
    use std::cell::Cell;

    let source = "Closes rejected #12\nCloses other/project#12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let calls = Cell::new(0);

    let plan = NeutralizationPlan::from_body(&pull, source, |_| {
        calls.set(calls.get() + 1);
        None
    })
    .unwrap();

    assert_eq!(calls.get(), 0);
    assert_eq!(plan.body(), source);
}

#[test]
fn repeated_missing_issues_require_one_lookup() {
    use std::cell::Cell;

    let source = "Closes #12\nCloses #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let calls = Cell::new(0);

    let plan = NeutralizationPlan::from_body(&pull, source, |_| {
        calls.set(calls.get() + 1);
        None
    })
    .unwrap();

    assert_eq!(calls.get(), 1);
    assert_eq!(plan.body(), source);
}

#[test]
fn closure_keyword_case_is_preserved() {
    let source = "CLOSES #12";

    assert_eq!(evaluate(&evaluate(source, true), false), source);
}

#[test]
fn closure_whitespace_is_preserved() {
    let source = "Closes\t  #12";

    assert_eq!(evaluate(&evaluate(source, true), false), source);
}

#[test]
fn closure_line_endings_are_preserved() {
    let source = "Title\r\n\r\nCloses #12\r\n";

    assert_eq!(evaluate(&evaluate(source, true), false), source);
}

#[test]
fn zero_is_not_an_issue_reference() {
    assert!(!NeutralizationPlan::references("Closes #0", 0).unwrap());
}

#[test]
fn overflowing_issue_numbers_are_ignored() {
    let source = "Closes #18446744073709551616";

    assert_eq!(evaluate(source, true), source);
    assert!(!NeutralizationPlan::references(source, 12).unwrap());
}

#[test]
fn legacy_cancel_is_not_an_actionable_closure() {
    assert!(!NeutralizationPlan::references("Cancel-Closes #12", 12).unwrap());
}

#[test]
fn ordinary_text_is_not_an_actionable_closure() {
    assert!(!NeutralizationPlan::references("Encloses #12", 12).unwrap());
}

#[test]
fn repeated_synchronization_preserves_manual_decisions() {
    let source = "Closes rejected #12\nCloses #12\nReopen #13";
    let mut body = source.to_string();

    for _ in 0..10 {
        body = evaluate(&body, true);
        body = evaluate(&body, false);
    }

    assert_eq!(body, source);
}

#[test]
fn clean_closure_does_not_schedule_a_neutralization_comment() {
    let source = "Closes #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[], true);
    let neutralization = NeutralizationPlan::from_body(&pull, source, |_| Some(&issue)).unwrap();

    let mut plan = ActionPlan::new();

    neutralization.schedule_reconciliation(&mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn manual_rejection_does_not_schedule_a_comment() {
    let source = "Closes rejected #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[LABEL_REQUIRED_MISSING], true);
    let neutralization = NeutralizationPlan::from_body(&pull, source, |_| Some(&issue)).unwrap();

    let mut plan = ActionPlan::new();

    neutralization.schedule_reconciliation(&mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn removed_managed_rejection_schedules_reconciliation() {
    let previous = "Closes rejected #12 <!-- automation-rejected:12 -->";
    let pull = pull_request_by(1, Some(5), &[], previous);
    let issue = issue_with(12, &[], &[], true);
    let neutralization =
        NeutralizationPlan::from_body(&pull, "Closes #12", |_| Some(&issue)).unwrap();

    let mut plan = ActionPlan::new();

    neutralization.schedule_reconciliation(&mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn unrelated_manual_marker_does_not_schedule_recovery() {
    let source = "Closes rejected #12 <!-- automation-rejected:123 -->";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[], true);
    let neutralization = NeutralizationPlan::from_body(&pull, source, |_| Some(&issue)).unwrap();

    let mut plan = ActionPlan::new();

    neutralization.schedule_reconciliation(&mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn unavailable_local_issue_is_reported() {
    let source = "Closes #99";
    let pull = pull_request_by(1, Some(5), &[], source);
    let result = NeutralizationPlan::from_body(&pull, source, |_| None).unwrap();

    assert!(result.has_unavailable_issues());
    assert!(!result.has_rejections());
    assert_eq!(result.body(), source);
}

#[test]
fn unavailable_managed_rejection_remains_rejected() {
    let source = "Closes rejected #99 <!-- automation-rejected:99 -->";
    let pull = pull_request_by(1, Some(5), &[], source);
    let result = NeutralizationPlan::from_body(&pull, source, |_| None).unwrap();

    assert!(result.has_unavailable_issues());
    assert!(result.has_rejections());
    assert_eq!(result.body(), source);
}

#[test]
fn regenerated_body_preserves_unverified_managed_rejection() {
    let previous = "Closes rejected #99 <!-- automation-rejected:99 -->";
    let pull = pull_request_by(1, Some(5), &[], previous);
    let result = NeutralizationPlan::from_body(&pull, "Closes #99", |_| None).unwrap();

    assert_eq!(result.body(), previous);
    assert!(result.has_unavailable_issues());
    assert!(result.has_rejections());
}

#[test]
fn unavailable_issue_does_not_prevent_other_neutralizations() {
    let source = "Closes #99\nCloses #12";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[LABEL_REQUIRED_MISSING], true);

    let result =
        NeutralizationPlan::from_body(&pull, source, |number| (number == 12).then_some(&issue))
            .unwrap();

    assert!(result.has_unavailable_issues());
    assert!(result.has_rejections());
    assert!(result.body().contains("Closes #99"));
    assert!(result.body().contains("Closes rejected #12"));
}

#[test]
fn unavailable_issue_does_not_prevent_other_restorations() {
    let source = "Closes #99\nCloses rejected #12 <!-- automation-rejected:12 -->";
    let pull = pull_request_by(1, Some(5), &[], source);
    let issue = issue_with(12, &[], &[], true);

    let result =
        NeutralizationPlan::from_body(&pull, source, |number| (number == 12).then_some(&issue))
            .unwrap();

    assert_eq!(result.body(), "Closes #99\nCloses #12");
    assert!(result.has_unavailable_issues());
}

#[test]
fn unavailable_issue_schedules_a_warning() {
    let source = "Closes #99";
    let pull = pull_request_by(1, Some(5), &[], source);
    let result = NeutralizationPlan::from_body(&pull, source, |_| None).unwrap();
    let mut plan = ActionPlan::new();

    result.schedule_reconciliation(&mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn manual_rejection_never_requires_availability_validation() {
    let source = "Closes rejected #99";
    let pull = pull_request_by(1, Some(5), &[], source);
    let result = NeutralizationPlan::from_body(&pull, source, |_| None).unwrap();

    assert!(!result.has_unavailable_issues());
    assert!(!result.has_rejections());
}

#[test]
fn unavailable_external_issue_is_not_reported_as_local() {
    let source = "Closes other/project#99";
    let pull = pull_request_by(1, Some(5), &[], source);
    let result = NeutralizationPlan::from_body(&pull, source, |_| None).unwrap();

    assert!(!result.has_unavailable_issues());
}

#[test]
fn explicit_closure_recovery_checks_an_existing_comment() {
    let pull = pull_request_by(1, Some(5), &[], "");
    let result = NeutralizationPlan::from_body(&pull, "", |_| None).unwrap();
    let mut plan = ActionPlan::new();

    result.schedule_with_recovery(&mut plan, true).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn ordinary_clean_reconciliation_avoids_recovery_requests() {
    let pull = pull_request_by(1, Some(5), &[], "");
    let result = NeutralizationPlan::from_body(&pull, "", |_| None).unwrap();
    let mut plan = ActionPlan::new();

    result.schedule_with_recovery(&mut plan, false).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn missing_issue_recovery_is_idempotent() {
    let previous = "Closes rejected #99 <!-- automation-rejected:99 -->";
    let pull = pull_request_by(1, Some(5), &[], previous);

    let first = NeutralizationPlan::from_body(&pull, "Closes #99", |_| None).unwrap();

    let second = NeutralizationPlan::from_body(&pull, first.body(), |_| None).unwrap();

    assert_eq!(first.body(), second.body());
    assert!(second.has_unavailable_issues());
    assert!(second.has_rejections());
}
