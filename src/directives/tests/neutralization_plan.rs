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
