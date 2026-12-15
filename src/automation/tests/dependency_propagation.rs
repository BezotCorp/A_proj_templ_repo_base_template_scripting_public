use std::collections::BTreeSet;

use crate::automation::IssueHierarchy;
use crate::records::{IssueRecord, IssueRelationships};
use crate::test_support::issue_with;

fn issue(number: u64, parent: &str, tasks: &[u64], open: bool) -> IssueRecord {
    let mut body = format!("## Hierarchy\n\nParent:\n\n{parent}\n");

    for task in tasks {
        body.push_str(&format!("\n- [ ] #{task}"));
    }

    let mut value = serde_json::to_value(issue_with(number, &[], &[], open)).unwrap();

    value["relationships"] = serde_json::to_value(IssueRelationships::parse(&body)).unwrap();

    serde_json::from_value(value).unwrap()
}

#[test]
fn shared_dependency_has_multiple_dependents() {
    let issues = [
        issue(1, "base", &[3], true),
        issue(2, "base", &[3], true),
        issue(3, "none", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.dependents(3), Some(&BTreeSet::from([1, 2])));
    assert_eq!(graph.parent(3), None);
}

#[test]
fn dependency_does_not_create_a_structural_child() {
    let issues = [issue(1, "base", &[2], true), issue(2, "none", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.children(1).is_none());
    assert!(graph.descendants(1).is_empty());
    assert_eq!(graph.required_issues(1), BTreeSet::from([2]));
}

#[test]
fn parent_and_dependency_are_counted_once() {
    let issues = [issue(1, "base", &[2], true), issue(2, "#1", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.progress(1).total(), 1);
    assert_eq!(graph.propagation_order(2).unwrap(), vec![1]);
}

#[test]
fn shared_dependency_propagates_through_multiple_branches() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[], true),
        issue(3, "#1", &[4], true),
        issue(4, "#2", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.affected_issues(4), BTreeSet::from([1, 2, 3]));
    assert_eq!(graph.propagation_order(4).unwrap(), vec![2, 3, 1]);
}

#[test]
fn shared_dependency_is_not_counted_twice_transitively() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[4], false),
        issue(3, "#1", &[4], false),
        issue(4, "none", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.required_issues(1), BTreeSet::from([2, 3, 4]));
    assert!(graph.complete(1));
}

#[test]
fn open_shared_dependency_blocks_every_affected_branch() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[4], false),
        issue(3, "#1", &[4], false),
        issue(4, "none", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(!graph.complete(1));
    assert!(!graph.complete(2));
    assert!(!graph.complete(3));
}

#[test]
fn direct_dependency_cycle_is_detected() {
    let issues = [issue(1, "none", &[2], true), issue(2, "none", &[1], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.problems().contains_key(&1));
    assert!(graph.problems().contains_key(&2));
    assert!(graph.propagation_order(1).is_err());
}

#[test]
fn mixed_parent_dependency_cycle_is_detected() {
    let issues = [issue(1, "base", &[], true), issue(2, "#1", &[1], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.problems().contains_key(&1));
    assert!(graph.problems().contains_key(&2));
    assert!(graph.propagation_order(2).is_err());
}

#[test]
fn longer_mixed_cycle_is_detected() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[3], true),
        issue(3, "none", &[1], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.problems().len(), 3);
    assert!(graph.propagation_order(3).is_err());
}

#[test]
fn self_dependency_is_rejected() {
    let issues = [issue(1, "none", &[1], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.problems().contains_key(&1));
    assert!(!graph.complete(1));
}

#[test]
fn independent_graph_is_not_blocked_by_an_unrelated_cycle() {
    let issues = [
        issue(1, "none", &[2], true),
        issue(2, "none", &[1], true),
        issue(3, "base", &[], true),
        issue(4, "#3", &[], false),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.complete(3));
    assert_eq!(graph.propagation_order(4).unwrap(), vec![3]);
}

#[test]
fn missing_dependency_blocks_completion() {
    let issues = [issue(1, "base", &[99], true), issue(2, "#1", &[], false)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(!graph.complete(1));
    assert!(graph.progress(1).unavailable().contains(&99));
}

#[test]
fn deleted_dependency_is_excluded_from_propagation() {
    let mut issues = [issue(1, "base", &[99], true), issue(2, "#1", &[], false)];

    issues[0].refresh_deleted_references(&BTreeSet::from([99]));

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.complete(1));
    assert_eq!(graph.required_issues(1), BTreeSet::from([2]));
}

#[test]
fn propagation_is_deterministic() {
    let issues = [
        issue(4, "none", &[], true),
        issue(3, "#1", &[4], true),
        issue(2, "#1", &[4], true),
        issue(1, "epic", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.propagation_order(4).unwrap(), vec![2, 3, 1]);
    assert_eq!(graph.propagation_order(4).unwrap(), vec![2, 3, 1]);
}

#[test]
fn isolated_issue_has_no_propagation_targets() {
    let issues = [issue(1, "none", &[], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.propagation_order(1).unwrap().is_empty());
}

#[test]
fn unavailable_source_cannot_start_propagation() {
    let issues = [issue(1, "none", &[], true)];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.propagation_order(99).is_err());
}

#[test]
fn dependency_chain_is_processed_from_leaf_to_root() {
    let issues = [
        issue(1, "none", &[2], true),
        issue(2, "none", &[3], true),
        issue(3, "none", &[4], true),
        issue(4, "none", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert_eq!(graph.propagation_order(4).unwrap(), vec![3, 2, 1]);
}

#[test]
fn hierarchy_ancestors_exclude_functional_dependents() {
    let issues = [
        issue(1, "epic", &[], true),
        issue(2, "#1", &[3], true),
        issue(3, "none", &[], true),
    ];

    let graph = IssueHierarchy::build(&issues).unwrap();

    assert!(graph.ancestors(3).is_empty());
    assert_eq!(graph.affected_issues(3), BTreeSet::from([1, 2]));
}

#[test]
fn deep_dependency_chain_uses_iterative_traversal() {
    let issues = (1..=1000)
        .map(|number| {
            if number < 1000 {
                issue(number, "none", &[number + 1], true)
            } else {
                issue(number, "none", &[], false)
            }
        })
        .collect::<Vec<_>>();

    let graph = IssueHierarchy::build(&issues).unwrap();

    let order = graph.propagation_order(1000).unwrap();

    assert_eq!(order.len(), 999);
    assert_eq!(order.first(), Some(&999));
    assert_eq!(order.last(), Some(&1));
}
