use crate::defaults::{AUTO_CLOSES_END, AUTO_CLOSES_START};
use crate::directives::ManagedClosesBlock;
use crate::records::IssueRecord;
use crate::test_support::{issue_assigned_to, pull_request_by};

const AUTHOR: u64 = 5;

fn block_for(part_of: &[&str], issues: &[IssueRecord]) -> ManagedClosesBlock {
    let pull_request = pull_request_by(1, Some(AUTHOR), part_of, "");
    ManagedClosesBlock::for_pull_request(&pull_request, |number| {
        issues
            .iter()
            .find(|issue| issue.metadata().number() == number)
    })
}

fn block_closing_ten() -> ManagedClosesBlock {
    block_for(&["#10"], &[issue_assigned_to(10, &[AUTHOR])])
}

fn managed(lines: &str) -> String {
    format!("{AUTO_CLOSES_START}\n### Auto-managed Issue Closures\n{lines}{AUTO_CLOSES_END}")
}

#[test]
fn only_issues_assigned_solely_to_the_author_qualify() {
    let issues = [
        issue_assigned_to(10, &[AUTHOR]),
        issue_assigned_to(11, &[AUTHOR, 6]),
        issue_assigned_to(12, &[6]),
        issue_assigned_to(13, &[]),
    ];

    let block = block_for(&["#10", "#11", "#12", "#13", "#14"], &issues);

    assert_eq!(
        block.apply_to("").expect("empty body"),
        managed("Closes #10\n")
    );
}

#[test]
fn nothing_qualifies_without_a_pull_request_author() {
    let pull_request = pull_request_by(1, None, &["#10"], "");
    let issues = [issue_assigned_to(10, &[AUTHOR])];

    let block = ManagedClosesBlock::for_pull_request(&pull_request, |number| {
        issues
            .iter()
            .find(|issue| issue.metadata().number() == number)
    });

    assert!(block.is_empty());
}

#[test]
fn nothing_qualifies_for_references_that_are_not_issue_numbers() {
    let issues = [issue_assigned_to(10, &[AUTHOR])];

    assert!(block_for(&["10", "#abc"], &issues).is_empty());
}

#[test]
fn an_empty_body_becomes_the_block() {
    assert_eq!(
        block_closing_ten().apply_to("  \n").expect("blank body"),
        managed("Closes #10\n")
    );
}

#[test]
fn the_block_is_appended_after_the_existing_text() {
    let updated = block_closing_ten()
        .apply_to("Some description.\n")
        .expect("plain body");

    assert_eq!(
        updated,
        format!("Some description.\n\n{}", managed("Closes #10\n"))
    );
}

#[test]
fn an_existing_block_is_replaced_and_the_text_around_it_kept() {
    let body = format!("Before.\n{}\nAfter.", managed("Closes #99\n"));

    let updated = block_closing_ten()
        .apply_to(&body)
        .expect("body with block");

    assert_eq!(
        updated,
        format!("Before.\n{}\nAfter.", managed("Closes #10\n"))
    );
}

#[test]
fn applying_twice_changes_nothing() {
    let block = block_closing_ten();
    let once = block.apply_to("Description.").expect("first application");

    assert_eq!(block.apply_to(&once).expect("second application"), once);
}

#[test]
fn a_half_written_block_is_refused() {
    let block = block_closing_ten();

    assert!(
        block
            .apply_to(&format!("{AUTO_CLOSES_START}\nCloses #1"))
            .is_err()
    );
    assert!(
        block
            .apply_to(&format!("Closes #1\n{AUTO_CLOSES_END}"))
            .is_err()
    );
}

#[test]
fn synchronization_removes_obsolete_automatic_closures() {
    let block = block_for(&["#10"], &[]);
    let body = format!("Description\n\n{}", managed("Closes #10\n"));

    assert_eq!(
        block.synchronize(&body).expect("remove obsolete closure"),
        "Description",
    );
}

#[test]
fn synchronization_preserves_text_on_both_sides() {
    let block = block_for(&["#10"], &[]);

    let body = format!("Introduction\n\n{}\n\nConclusion", managed("Closes #10\n"),);

    assert_eq!(
        block.synchronize(&body).expect("remove obsolete closure"),
        "Introduction\n\nConclusion",
    );
}

#[test]
fn synchronization_keeps_a_body_without_managed_closures() {
    let block = block_for(&[], &[]);
    let body = "Manual description\n\nCloses #42";

    assert_eq!(block.synchronize(body).expect("unchanged body"), body,);
}

#[test]
fn synchronization_is_stable_after_removing_the_last_closure() {
    let block = block_for(&[], &[]);
    let body = managed("Closes #10\n");

    let first = block.synchronize(&body).expect("first synchronization");
    let second = block.synchronize(&first).expect("second synchronization");

    assert_eq!(first, second);
    assert!(second.is_empty());
}

#[test]
fn synchronization_rejects_duplicate_managed_blocks() {
    let block = block_closing_ten();
    let body = format!("{}\n\n{}", managed("Closes #10\n"), managed("Closes #10\n"),);

    assert!(block.synchronize(&body).is_err());
}

#[test]
fn synchronization_rejects_reversed_markers() {
    let block = block_for(&[], &[]);

    let body = format!("{AUTO_CLOSES_END}\nCloses #10\n{AUTO_CLOSES_START}");

    assert!(block.synchronize(&body).is_err());
}

#[test]
fn synchronization_rejects_an_incomplete_empty_block() {
    let block = block_for(&[], &[]);

    assert!(block.synchronize(AUTO_CLOSES_START).is_err());
}

#[test]
fn synchronization_is_stable_when_eligibility_is_unchanged() {
    let block = block_closing_ten();

    let first = block
        .synchronize("Description")
        .expect("first synchronization");
    let second = block.synchronize(&first).expect("second synchronization");

    assert_eq!(first, second);
}

#[test]
fn changing_the_assignee_removes_the_previous_closure() {
    let original = block_closing_ten();
    let updated = block_for(&["#10"], &[issue_assigned_to(10, &[AUTHOR + 1])]);

    let body = original
        .synchronize("Description")
        .expect("initial closure");

    assert_eq!(
        updated.synchronize(&body).expect("updated closure"),
        "Description",
    );
}
