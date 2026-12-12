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
