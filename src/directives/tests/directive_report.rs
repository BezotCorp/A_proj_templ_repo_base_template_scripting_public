use std::collections::BTreeMap;

use crate::actions::ActionPlan;
use crate::constants::LABEL_DONE_IN_DEV;
use crate::defaults::{END_MARKER, START_MARKER};
use crate::directives::DirectiveReport;
use crate::records::{CommitRecord, IssueConflictBaseline};
use crate::test_support::issue_with;

fn commit(sha: &str, parents: &[&str], message: &str) -> CommitRecord {
    CommitRecord::from_git(
        sha.to_string(),
        parents.iter().map(|parent| parent.to_string()).collect(),
        message.to_string(),
        "2026-01-01T00:00:00Z".to_string(),
        "2026-01-01T00:00:00Z".to_string(),
    )
}

fn analyze_with_baselines(
    title: &str,
    body: &str,
    commits: &[CommitRecord],
    baselines: &BTreeMap<String, IssueConflictBaseline>,
) -> Result<DirectiveReport, String> {
    DirectiveReport::analyze(title, body, commits, baselines, LABEL_DONE_IN_DEV)
}

fn analyze(title: &str, body: &str, commits: &[CommitRecord]) -> DirectiveReport {
    analyze_with_baselines(title, body, commits, &BTreeMap::new()).expect("valid report")
}

fn independent() -> Vec<CommitRecord> {
    vec![
        commit("a", &["root"], "Closes #12"),
        commit("b", &["root"], "Reopen #12"),
    ]
}

fn baseline(open: bool, labels: &[&str]) -> BTreeMap<String, IssueConflictBaseline> {
    let issue = issue_with(12, &[], labels, open);

    BTreeMap::from([(
        "#12".to_string(),
        IssueConflictBaseline::capture(&issue, vec!["a".to_string(), "b".to_string()]),
    )])
}

#[test]
fn footer_directives_are_collected() {
    let commits = [commit("a", &[], "feat: change behavior\n\nCloses #12")];
    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
}

#[test]
fn latest_descendant_can_reopen_a_pending_closure() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("b", &["a"], "Reopen #12"),
    ];

    let report = analyze("", "", &commits);
    let outcomes = report.actionable().expect("resolved");

    assert!(outcomes.closing().is_empty());
    assert!(outcomes.reopening().contains("#12"));
}

#[test]
fn latest_descendant_can_close_a_reopened_issue() {
    let commits = [
        commit("a", &[], "Reopen #12"),
        commit("b", &["a"], "Closes #12"),
    ];

    let report = analyze("", "", &commits);
    let outcomes = report.actionable().expect("resolved");

    assert!(outcomes.reopening().is_empty());
    assert!(outcomes.closing().contains("#12"));
}

#[test]
fn forge_order_does_not_determine_the_winner() {
    let commits = [
        commit("b", &["a"], "Reopen #12"),
        commit("a", &[], "Closes #12"),
    ];

    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn unrelated_intermediate_commits_preserve_ancestry() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("b", &["a"], "chore: update documentation"),
        commit("c", &["b"], "Reopen #12"),
    ];

    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn latest_of_three_intentions_wins() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("b", &["a"], "Reopen #12"),
        commit("c", &["b"], "Closes #12"),
    ];

    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
}

#[test]
fn independent_branches_without_evidence_require_arbitration() {
    let report = analyze("", "", &independent());

    assert!(report.has_unresolved());
    assert!(report.actionable().is_err());
}

#[test]
fn independent_branches_use_initially_closed_issue_state() {
    let report = analyze_with_baselines("", "", &independent(), &baseline(false, &[]))
        .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
    assert!(report.render_outcomes().contains("Issue initially closed"));
}

#[test]
fn independent_branches_use_initial_development_status() {
    let report = analyze_with_baselines(
        "",
        "",
        &independent(),
        &baseline(true, &[LABEL_DONE_IN_DEV]),
    )
    .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
    assert!(
        report
            .render_outcomes()
            .contains("initially marked with the development status label")
    );
}

#[test]
fn independent_branches_use_initial_pending_state() {
    let report =
        analyze_with_baselines("", "", &independent(), &baseline(true, &[])).expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
    assert!(
        report
            .render_outcomes()
            .contains("initially open and pending")
    );
}

#[test]
fn stale_baseline_does_not_resolve_new_intentions() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("c", &[], "Reopen #12"),
    ];

    let report =
        analyze_with_baselines("", "", &commits, &baseline(false, &[])).expect("valid report");

    assert!(report.has_unresolved());
}

#[test]
fn unrelated_commit_does_not_invalidate_baseline() {
    let mut commits = independent();
    commits.push(commit("c", &["b"], "chore: update documentation"));

    let report =
        analyze_with_baselines("", "", &commits, &baseline(false, &[])).expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn commit_ancestry_takes_priority_over_issue_state() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("b", &["a"], "Reopen #12"),
    ];

    let report =
        analyze_with_baselines("", "", &commits, &baseline(true, &[])).expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
    assert!(report.render_outcomes().contains("Latest intention"));
}

#[test]
fn explicit_decision_takes_priority_over_issue_state() {
    let report = analyze_with_baselines(
        "",
        "Directive Decision: #12 => close",
        &independent(),
        &baseline(false, &[]),
    )
    .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
    assert!(
        report
            .render_outcomes()
            .contains("Explicit developer decision")
    );
}

#[test]
fn merge_commit_without_an_intention_does_not_arbitrate() {
    let mut commits = independent();
    commits.push(commit("merge", &["a", "b"], "Merge branches"));

    assert!(analyze("", "", &commits).has_unresolved());
}

#[test]
fn common_descendant_can_arbitrate_two_branches() {
    let mut commits = independent();
    commits.push(commit("merge", &["a", "b"], "Merge branches\n\nReopen #12"));

    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn contradictory_directives_in_one_commit_require_arbitration() {
    let commits = [commit("a", &[], "Closes #12\nReopen #12")];

    let report = analyze("", "", &commits);

    assert!(report.has_unresolved());
}

#[test]
fn rejected_latest_intention_does_not_override_an_earlier_one() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("b", &["a"], "Reopen rejected #12"),
    ];

    let report = analyze("", "", &commits);

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
}

#[test]
fn independent_issues_do_not_interfere() {
    let commits = [
        commit("a", &[], "Closes #12\nCloses #123"),
        commit("b", &["a"], "Reopen #12"),
    ];

    let report = analyze("", "", &commits);
    let outcomes = report.actionable().expect("resolved");

    assert!(outcomes.reopening().contains("#12"));
    assert!(outcomes.closing().contains("#123"));
}

#[test]
fn one_unresolved_issue_blocks_the_action_plan() {
    let commits = [
        commit("a", &[], "Closes #12\nCloses #13"),
        commit("b", &[], "Reopen #12"),
    ];

    let report = analyze("", "", &commits);

    assert!(report.actionable().is_err());

    let rendered = report.render_outcomes();

    assert!(rendered.contains("Closes #13"));
    assert!(!rendered.contains("- Closes #12"));
    assert!(!rendered.contains("- Reopen #12"));
}

#[test]
fn unresolved_conflicts_are_visible() {
    let report = analyze("", "Closes #12\nReopen #12", &[]);
    let rendered = report.render_outcomes();

    assert!(rendered.contains("Unresolved conflicts"));
    assert!(rendered.contains("Directive Decision:"));
}

#[test]
fn empty_report_has_no_placeholder_sections() {
    let report = analyze("", "", &[]);

    assert!(report.render_outcomes().is_empty());
}

#[test]
fn generated_results_are_not_reinterpreted_as_inputs() {
    let previous = "### Description\n\nThis pull request merges the `feature` branch into `dev`.\n\n### Validation Gate\n\n- No breaking change\n\n### Issue Outcomes\n\n#### Closes\n\n- Closes #12\n\n### Key Changes\n\n#### Change Footprint\n\n- src/main.rs";

    let commits = [commit("a", &[], "Reopen #12")];

    let report = analyze("", previous, &commits);

    assert!(!report.has_unresolved());
    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn repeated_guard_updates_do_not_duplicate_the_decision_block() {
    let report = analyze("", "Closes #12\nReopen #12", &[]);

    let first = report
        .updated_body("Closes #12\nReopen #12")
        .expect("first update");
    let second = report.updated_body(&first).expect("second update");

    assert_eq!(first, second);
    assert_eq!(second.matches(START_MARKER).count(), 1);
    assert_eq!(second.matches(END_MARKER).count(), 1);
}

#[test]
fn incomplete_managed_blocks_are_rejected() {
    let body = format!("Closes #12\n{START_MARKER}");

    assert!(analyze_with_baselines("", &body, &[], &BTreeMap::new()).is_err());
}

#[test]
fn explicit_decision_does_not_create_an_issue_reference() {
    let report = analyze("", "Directive Decision: #12 => close", &[]);

    let outcomes = report.actionable().expect("resolved");

    assert!(outcomes.closing().is_empty());
    assert!(outcomes.reopening().is_empty());
}

#[test]
fn duplicate_commit_identifiers_are_rejected() {
    let commits = [
        commit("a", &[], "Closes #12"),
        commit("a", &[], "Reopen #12"),
    ];

    assert!(analyze_with_baselines("", "", &commits, &BTreeMap::new()).is_err());
}

#[test]
fn baseline_survives_ron_round_trip() {
    let initial = baseline(true, &[LABEL_DONE_IN_DEV]);

    let serialized = ron::to_string(&initial).expect("serialize baseline");

    let restored: BTreeMap<String, IssueConflictBaseline> =
        ron::from_str(&serialized).expect("deserialize baseline");

    assert_eq!(initial, restored);
}

#[test]
fn baseline_source_order_is_canonical() {
    let issue = issue_with(12, &[], &[], true);

    let first = IssueConflictBaseline::capture(&issue, vec!["a".to_string(), "b".to_string()]);

    let second = IssueConflictBaseline::capture(&issue, vec!["b".to_string(), "a".to_string()]);

    assert_eq!(first, second);
}

#[test]
fn custom_development_label_resolves_initial_status() {
    let report = DirectiveReport::analyze(
        "",
        "",
        &independent(),
        &baseline(true, &["ready-for-release"]),
        "ready-for-release",
    )
    .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn unrelated_initial_label_does_not_trigger_reopening() {
    let report = DirectiveReport::analyze(
        "",
        "",
        &independent(),
        &baseline(true, &["ready-for-release"]),
        "development-complete",
    )
    .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .closing()
            .contains("#12")
    );
}

#[test]
fn initial_label_order_is_canonical() {
    let first = baseline(true, &["alpha", "beta"]);
    let second = baseline(true, &["beta", "alpha"]);

    assert_eq!(first, second);
}

#[test]
fn custom_label_survives_ron_round_trip() {
    let initial = baseline(true, &["ready-for-release"]);

    let serialized = ron::to_string(&initial).expect("serialize baseline");

    let restored: BTreeMap<String, IssueConflictBaseline> =
        ron::from_str(&serialized).expect("deserialize baseline");

    let report = DirectiveReport::analyze("", "", &independent(), &restored, "ready-for-release")
        .expect("valid report");

    assert!(
        report
            .actionable()
            .expect("resolved")
            .reopening()
            .contains("#12")
    );
}

#[test]
fn clean_directives_do_not_schedule_a_comment() {
    let report = analyze("", "Closes #12", &[]);
    let mut plan = ActionPlan::new();

    report
        .schedule_comment(42, "Closes #12", &mut plan)
        .unwrap();

    assert!(plan.is_empty());
}

#[test]
fn empty_directives_do_not_schedule_a_comment() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    report.schedule_comment(42, "", &mut plan).unwrap();

    assert!(plan.is_empty());
}

#[test]
fn unresolved_directives_schedule_a_comment() {
    let report = analyze("", "Closes #12\nReopen #12", &[]);
    let mut plan = ActionPlan::new();

    report.schedule_comment(42, "", &mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn removed_conflicts_schedule_existing_comment_reconciliation() {
    let previous = analyze("", "Closes #12\nReopen #12", &[])
        .updated_body("Closes #12\nReopen #12")
        .unwrap();

    let report = analyze("", "Closes #12", &[]);
    let mut plan = ActionPlan::new();

    report.schedule_comment(42, &previous, &mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn removed_directives_reconcile_previous_conflict_comments() {
    let previous = analyze("", "Closes #12\nReopen #12", &[])
        .updated_body("Closes #12\nReopen #12")
        .unwrap();

    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    report.schedule_comment(42, &previous, &mut plan).unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn incomplete_previous_report_is_not_silently_cleared() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    assert!(
        report
            .schedule_comment(42, START_MARKER, &mut plan)
            .is_err()
    );

    assert!(plan.is_empty());
}

#[test]
fn orphaned_previous_report_end_is_rejected() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    assert!(report.schedule_comment(42, END_MARKER, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn repeated_previous_reports_are_rejected() {
    let previous = format!("{START_MARKER}\n{END_MARKER}\n{START_MARKER}\n{END_MARKER}");

    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    assert!(report.schedule_comment(42, &previous, &mut plan).is_err());

    assert!(plan.is_empty());
}

#[test]
fn explicit_directive_recovery_checks_existing_comments() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    report
        .schedule_comment_with_recovery(42, "", &mut plan, true)
        .unwrap();

    assert!(!plan.is_empty());
}

#[test]
fn disabled_directive_recovery_preserves_clean_noop() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    report
        .schedule_comment_with_recovery(42, "", &mut plan, false)
        .unwrap();

    assert!(plan.is_empty());
}

#[test]
fn recovery_does_not_hide_unresolved_directives() {
    let report = analyze("", "Closes #12\nReopen #12", &[]);
    let mut plan = ActionPlan::new();

    report
        .schedule_comment_with_recovery(42, "", &mut plan, true)
        .unwrap();

    assert!(report.has_unresolved());
    assert!(!plan.is_empty());
}

#[test]
fn recovery_still_rejects_malformed_managed_blocks() {
    let report = analyze("", "", &[]);
    let mut plan = ActionPlan::new();

    assert!(
        report
            .schedule_comment_with_recovery(42, START_MARKER, &mut plan, true)
            .is_err()
    );

    assert!(plan.is_empty());
}
