use crate::records::{IssueParent, IssueRelationships};

#[test]
fn independent_issue_is_recognized() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\nnone").parent(),
        IssueParent::Independent,
    );
}

#[test]
fn base_issue_is_recognized() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\nbase").parent(),
        IssueParent::Base,
    );
}

#[test]
fn epic_issue_is_recognized() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\nepic").parent(),
        IssueParent::Epic,
    );
}

#[test]
fn numeric_parent_is_recognized() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#42").parent(),
        IssueParent::Issue(42),
    );
}

#[test]
fn parent_keyword_requires_canonical_spelling() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nPARENT:\n\nepic").parent(),
        IssueParent::Invalid,
    );
}

#[test]
fn missing_declaration_is_distinct_from_uncollected_data() {
    assert_eq!(
        IssueRelationships::parse("").parent(),
        IssueParent::Unspecified,
    );

    assert_eq!(
        IssueRelationships::default().parent(),
        IssueParent::Uncollected,
    );
}

#[test]
fn duplicate_parent_declarations_are_ambiguous() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\nParent: #13").parent(),
        IssueParent::Ambiguous,
    );
}

#[test]
fn repeated_identical_parent_declarations_are_ambiguous() {
    assert_eq!(
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\nParent: #12").parent(),
        IssueParent::Ambiguous,
    );
}

#[test]
fn malformed_parent_references_are_rejected() {
    for value in [
        "",
        "#0",
        "#01",
        "42",
        "#-12",
        "#12x",
        "#18446744073709551616",
        "other/repo#42",
        "#12 #13",
    ] {
        assert_eq!(IssueParent::parse(value), IssueParent::Invalid);
    }
}

#[test]
fn quoted_declarations_are_ignored() {
    assert_eq!(
        IssueRelationships::parse("> Parent: #12").parent(),
        IssueParent::Unspecified,
    );
}

#[test]
fn fenced_examples_are_ignored() {
    let source = "```markdown\nParent: #12\n- [ ] #13\n```\n## Hierarchy\n\nParent:\n\n#42";

    let data = IssueRelationships::parse(source);

    assert_eq!(data.parent(), IssueParent::Issue(42));
    assert!(data.tasks().is_empty());
}

#[test]
fn tilde_fenced_examples_are_ignored() {
    let source = "~~~\nParent: #12\n~~~\n## Hierarchy\n\nParent:\n\nnone";

    assert_eq!(
        IssueRelationships::parse(source).parent(),
        IssueParent::Independent,
    );
}

#[test]
fn indented_code_is_ignored() {
    let data = IssueRelationships::parse("    Parent: #12\n    - [ ] #42");

    assert_eq!(data.parent(), IssueParent::Unspecified);
    assert!(data.tasks().is_empty());
}

#[test]
fn commented_examples_are_ignored() {
    let source = "<!--\nParent: #12\n- [ ] #13\n-->\n## Hierarchy\n\nParent:\n\nepic";

    let data = IssueRelationships::parse(source);

    assert_eq!(data.parent(), IssueParent::Epic);
    assert!(data.tasks().is_empty());
}

#[test]
fn task_references_are_deduplicated() {
    let data = IssueRelationships::parse("- [ ] #12\n- [x] #12\n- [X] #13");

    assert_eq!(
        data.tasks().iter().copied().collect::<Vec<_>>(),
        vec![12, 13],
    );
}

#[test]
fn external_tasks_are_ignored() {
    let data =
        IssueRelationships::parse("- [ ] other/project#12\n- [ ] https://example.org/issues/12");

    assert!(data.tasks().is_empty());
}

#[test]
fn task_text_can_follow_the_reference() {
    let data = IssueRelationships::parse("- [ ] #12 Implement account creation");

    assert!(data.tasks().contains(&12));
}

#[test]
fn malformed_task_references_are_ignored() {
    let data = IssueRelationships::parse("- [ ] #0\n- [ ] #12abc\n- [ ] #001");

    assert!(data.tasks().is_empty());
}

#[test]
fn ordinary_mentions_are_not_tasks() {
    let data = IssueRelationships::parse("See #12\nCloses #13\nReopen #14");

    assert!(data.tasks().is_empty());
}

#[test]
fn windows_line_endings_are_supported() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\r\n- [ ] #13\r\n");

    assert_eq!(data.parent(), IssueParent::Issue(12));
    assert!(data.tasks().contains(&13));
}

#[test]
fn canonical_multiline_parent_is_supported() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#42");

    assert_eq!(data.parent(), IssueParent::Issue(42));
}

#[test]
fn inline_parent_is_rejected() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent: #42");

    assert_eq!(data.parent(), IssueParent::Invalid);
}

#[test]
fn parent_outside_hierarchy_is_rejected() {
    let data = IssueRelationships::parse("## Context\n\nParent:\n\n#42");

    assert_eq!(data.parent(), IssueParent::Invalid);
}

#[test]
fn missing_parent_value_is_rejected() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n");

    assert_eq!(data.parent(), IssueParent::Invalid);
}

#[test]
fn next_section_cannot_supply_a_parent_value() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n## References\n\n#42");

    assert_eq!(data.parent(), IssueParent::Invalid);
}

#[test]
fn template_comments_do_not_replace_the_parent_value() {
    let data =
        IssueRelationships::parse("## Hierarchy\n\nParent:\n\n<!-- Required field -->\n\n#42");

    assert_eq!(data.parent(), IssueParent::Issue(42));
}

#[test]
fn template_placeholder_alone_is_not_a_valid_parent() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n<!-- #42 -->");

    assert_eq!(data.parent(), IssueParent::Invalid);
}

#[test]
fn canonical_values_are_case_sensitive() {
    for value in ["NONE", "Base", "Epic", "EPIC"] {
        assert_eq!(IssueParent::parse(value), IssueParent::Invalid);
    }
}

#[test]
fn duplicate_hierarchy_parent_fields_are_ambiguous() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#12\n\nParent:\n\n#13");

    assert_eq!(data.parent(), IssueParent::Ambiguous);
}

#[test]
fn task_cannot_supply_a_missing_parent_value() {
    let data = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n- [ ] #42");

    assert_eq!(data.parent(), IssueParent::Invalid);
    assert!(data.tasks().contains(&42));
}

#[test]
fn legacy_relationship_inventory_requires_refresh() {
    let relationships = IssueRelationships::default();

    assert!(relationships.requires_refresh());
}

#[test]
fn current_relationship_inventory_requires_no_refresh() {
    let relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\nnone");

    assert!(!relationships.requires_refresh());
}

#[test]
fn current_relationship_schema_survives_ron_roundtrip() {
    let relationships = IssueRelationships::parse("## Hierarchy\n\nParent:\n\n#42");

    let serialized = ron::ser::to_string(&relationships).unwrap();
    let restored: IssueRelationships = ron::de::from_str(&serialized).unwrap();

    assert!(!restored.requires_refresh());
    assert_eq!(relationships, restored);
}
