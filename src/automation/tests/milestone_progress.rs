use serde_json::json;

use crate::automation::MilestoneProgress;
use crate::records::{IssueMilestone, IssueRecord};
use crate::test_support::issue_with;

fn issue(number: u64, milestone: u64, title: &str, open: bool) -> IssueRecord {
    let mut value = serde_json::to_value(issue_with(number, &[], &[], open)).unwrap();

    value["milestone"] = json!({
        "id": milestone,
        "title": title,
        "closed": false,
    });

    serde_json::from_value(value).unwrap()
}

#[test]
fn missing_milestone_is_supported() {
    assert_eq!(IssueMilestone::from_json(&json!({})).unwrap(), None);
}

#[test]
fn null_milestone_is_supported() {
    assert_eq!(
        IssueMilestone::from_json(&json!({ "milestone": null })).unwrap(),
        None,
    );
}

#[test]
fn valid_milestone_is_collected() {
    let data = IssueMilestone::from_json(&json!({
        "milestone": {
            "id": 42,
            "title": "Release 1",
            "state": "open"
        }
    }))
    .unwrap()
    .unwrap();

    assert_eq!(data.id(), 42);
    assert_eq!(data.title(), "Release 1");
    assert!(!data.is_closed());
}

#[test]
fn closed_milestone_is_recognized() {
    let data = IssueMilestone::from_json(&json!({
        "milestone": {
            "id": 42,
            "title": "Release 1",
            "state": "closed"
        }
    }))
    .unwrap()
    .unwrap();

    assert!(data.is_closed());
}

#[test]
fn malformed_milestone_is_rejected() {
    assert!(
        IssueMilestone::from_json(&json!({
            "milestone": { "id": 0, "title": "Release", "state": "open" }
        }))
        .is_err()
    );
}

#[test]
fn unknown_milestone_state_is_rejected() {
    assert!(
        IssueMilestone::from_json(&json!({
            "milestone": { "id": 1, "title": "Release", "state": "unknown" }
        }))
        .is_err()
    );
}

#[test]
fn milestones_group_issues_by_identifier() {
    let issues = [
        issue(1, 42, "Release", true),
        issue(2, 42, "Release", false),
    ];

    let milestones = MilestoneProgress::collect(&issues);
    let milestone = milestones.get(&42).unwrap();

    assert_eq!(milestone.progress().total(), 2);
    assert_eq!(milestone.progress().percentage(), Some(50));
    assert!(!milestone.inconsistent());
}

#[test]
fn milestones_with_identical_titles_remain_distinct() {
    let issues = [
        issue(1, 42, "Release", true),
        issue(2, 43, "Release", false),
    ];

    assert_eq!(MilestoneProgress::collect(&issues).len(), 2);
}

#[test]
fn inconsistent_milestone_metadata_is_reported() {
    let issues = [issue(1, 42, "First", true), issue(2, 42, "Second", false)];

    let milestones = MilestoneProgress::collect(&issues);

    assert!(milestones.get(&42).unwrap().inconsistent());
}

#[test]
fn issues_without_milestones_are_excluded() {
    let issues = [issue_with(1, &[], &[], true)];

    assert!(MilestoneProgress::collect(&issues).is_empty());
}
