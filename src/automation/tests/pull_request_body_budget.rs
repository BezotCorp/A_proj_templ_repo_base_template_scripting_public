use crate::automation::PullRequestBodyBudget;
use crate::defaults::PR_BODY_MAX_BYTES;

#[test]
fn accepts_the_exact_configured_limit() {
    let body = "a".repeat(PR_BODY_MAX_BYTES);

    assert!(PullRequestBodyBudget::validate(&body).is_ok());
}

#[test]
fn rejects_one_extra_byte() {
    let body = "a".repeat(PR_BODY_MAX_BYTES + 1);

    assert!(PullRequestBodyBudget::validate(&body).is_err());
}

#[test]
fn utf8_content_is_measured_in_bytes() {
    let body = "é".repeat(PR_BODY_MAX_BYTES / 2 + 1);

    assert!(PullRequestBodyBudget::validate(&body).is_err());
}

#[test]
fn small_descriptions_keep_every_section() {
    let body = PullRequestBodyBudget::compose(
        "### Description",
        "#### Features\n\n- Feature A",
        "Full footprint",
        "Compact footprint",
    )
    .expect("valid body");

    assert!(body.contains("Feature A"));
    assert!(body.contains("Full footprint"));
    assert!(!body.contains("Compact footprint"));
}

#[test]
fn oversized_footprint_uses_compact_statistics_first() {
    let footprint = "a".repeat(PR_BODY_MAX_BYTES);

    let body = PullRequestBodyBudget::compose(
        "### Description",
        "#### Features\n\n- Feature A",
        &footprint,
        "Compact footprint",
    )
    .expect("compact body");

    assert!(body.contains("Feature A"));
    assert!(body.contains("Compact footprint"));
    assert!(body.len() <= PR_BODY_MAX_BYTES);
}

#[test]
fn large_commit_lists_preserve_category_counts() {
    let changes = format!(
        "#### Features\n\n{}",
        "- Feature A\n".repeat(PR_BODY_MAX_BYTES / 4),
    );

    let body = PullRequestBodyBudget::compose(
        "### Description",
        &changes,
        "Full footprint",
        "Compact footprint",
    )
    .expect("compact body");

    assert!(body.contains("Features:"));
    assert!(body.contains("Compact footprint"));
    assert!(body.len() <= PR_BODY_MAX_BYTES);
}

#[test]
fn validation_gate_and_issue_decisions_are_never_truncated() {
    let required = "### Validation Gate\n\n- Breaking change\n\n### Issue Outcomes\n\n- Reopen #42";
    let footprint = "a".repeat(PR_BODY_MAX_BYTES);

    let body =
        PullRequestBodyBudget::compose(required, "#### Features", &footprint, "Compact footprint")
            .expect("compact body");

    assert!(body.contains("Breaking change"));
    assert!(body.contains("Reopen #42"));
}

#[test]
fn oversized_required_sections_fail_explicitly() {
    let required = "a".repeat(PR_BODY_MAX_BYTES);

    let result =
        PullRequestBodyBudget::compose(&required, "Changes", "Footprint", "Compact footprint");

    assert!(result.is_err());
}

#[test]
fn repeated_generation_is_deterministic() {
    let required = "### Description\n\n### Validation Gate";
    let changes = "#### Features\n\n- Customer authentication";
    let footprint = "a".repeat(PR_BODY_MAX_BYTES);

    let first = PullRequestBodyBudget::compose(required, changes, &footprint, "Statistics")
        .expect("first body");

    let second = PullRequestBodyBudget::compose(required, changes, &footprint, "Statistics")
        .expect("second body");

    assert_eq!(first, second);
}
