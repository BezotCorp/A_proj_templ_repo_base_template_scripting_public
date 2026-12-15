use std::collections::{BTreeMap, BTreeSet};

use crate::automation::ChangeFootprint;
use crate::commands::GitFileChange;
use crate::defaults::CHANGE_FOOTPRINT_LIMIT;

#[test]
fn empty_changes_have_no_rendered_footprint() {
    let footprint = ChangeFootprint::build(&[], &BTreeMap::new());

    assert!(footprint.render().is_empty());
}

#[test]
fn statistics_include_every_changed_file() {
    let changes = GitFileChange::parse_all(
        b"10\t2\tsrc/main.rs\0\
          4\t1\tdocs/index.md\0\
          -\t-\tassets/logo.png\0",
    )
    .expect("valid changes");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(rendered.contains("3 files changed"));
    assert!(rendered.contains("+14 / -3"));
    assert!(rendered.contains("1 binary file(s)"));
}

#[test]
fn resolved_components_are_grouped() {
    let changes = GitFileChange::parse_all(
        b"3\t1\tcrates/core/src/a.rs\0\
          2\t1\tcrates/core/src/b.rs\0",
    )
    .expect("valid changes");

    let components = BTreeMap::from([("crates/core/src".to_string(), "core".to_string())]);

    let rendered = ChangeFootprint::build(&changes, &components).render();

    assert!(rendered.contains("Affected components"));
    assert!(rendered.contains("| <code>core</code> | 2 | +5 | -2 | 0 |"));
}

#[test]
fn unresolved_components_do_not_create_empty_sections() {
    let changes = GitFileChange::parse_all(b"1\t0\tREADME.md\0").expect("valid changes");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(!rendered.contains("Affected components"));
}

#[test]
fn directories_are_collected_once() {
    let changes = GitFileChange::parse_all(
        b"1\t0\tsrc/a.rs\0\
          1\t0\tsrc/b.rs\0\
          1\t0\tdocs/index.md\0",
    )
    .expect("valid changes");

    let directories = ChangeFootprint::directories(&changes);

    assert_eq!(directories.len(), 2);
    assert!(directories.contains("src"));
    assert!(directories.contains("docs"));
}

#[test]
fn renamed_files_are_counted_once() {
    let changes =
        GitFileChange::parse_all(b"0\t0\t\0src/old.rs\0src/new.rs\0").expect("valid rename");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(rendered.contains("1 files changed"));
    assert!(rendered.contains("1 renamed file(s)"));
    assert!(rendered.contains("src/old.rs"));
    assert!(rendered.contains("src/new.rs"));
}

#[test]
fn rendered_paths_cannot_break_the_markdown_table() {
    let changes = GitFileChange::parse_all(b"1\t0\tsrc/a|b.rs\0").expect("valid path");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(rendered.contains("a&#124;b.rs"));
}

#[test]
fn rendered_paths_cannot_inject_html() {
    let changes = GitFileChange::parse_all(b"1\t0\tsrc/<details>.rs\0").expect("valid path");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(rendered.contains("&lt;details&gt;.rs"));
}

#[test]
fn presentation_limits_do_not_truncate_statistics() {
    let count = CHANGE_FOOTPRINT_LIMIT + 5;
    let mut input = Vec::new();

    for index in 0..count {
        input.extend_from_slice(format!("1\t0\tsrc/file_{index}.rs\0").as_bytes());
    }

    let changes = GitFileChange::parse_all(&input).expect("valid changes");
    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render();

    assert!(rendered.contains(&format!("{count} files changed")));
    assert!(rendered.contains(&format!("+{count} / -0")));
    assert!(rendered.contains("5 additional file(s)."));
}

#[test]
fn footprint_is_stable_across_input_order() {
    let first =
        GitFileChange::parse_all(b"1\t0\tsrc/a.rs\0\x32\t0\tdocs/b.md\0").expect("valid changes");

    let second =
        GitFileChange::parse_all(b"2\t0\tdocs/b.md\0\x31\t0\tsrc/a.rs\0").expect("valid changes");

    let components = BTreeMap::new();

    assert_eq!(
        ChangeFootprint::build(&first, &components).render(),
        ChangeFootprint::build(&second, &components).render(),
    );
}

#[test]
fn ordinary_sources_skip_historical_manifest_lookup() {
    let changes = GitFileChange::parse_all(b"4\t2\tsrc/main.rs\0").expect("valid source change");

    assert!(!ChangeFootprint::needs_previous_revision(&changes));
}

#[test]
fn manifest_changes_require_historical_lookup() {
    let changes = GitFileChange::parse_all(b"0\t10\tcrates/core/Cargo.toml\0")
        .expect("valid manifest change");

    assert!(ChangeFootprint::needs_previous_revision(&changes));
}

#[test]
fn renamed_files_require_historical_lookup() {
    let changes =
        GitFileChange::parse_all(b"0\t0\t\0crates/old/src/lib.rs\0crates/new/src/lib.rs\0")
            .expect("valid rename");

    assert!(ChangeFootprint::needs_previous_revision(&changes));
}

#[test]
fn deleted_crate_is_attributed_to_its_previous_manifest() {
    let changes = GitFileChange::parse_all(
        b"0\t3\tcrates/old/Cargo.toml\0\
          0\t42\tcrates/old/src/lib.rs\0",
    )
    .expect("valid deleted files");

    let current = BTreeMap::from([
        ("crates/old".to_string(), "root".to_string()),
        ("crates/old/src".to_string(), "root".to_string()),
    ]);

    let previous = BTreeMap::from([
        ("crates/old".to_string(), "old".to_string()),
        ("crates/old/src".to_string(), "old".to_string()),
    ]);

    let deleted = BTreeSet::from([
        "crates/old/Cargo.toml".to_string(),
        "crates/old/src/lib.rs".to_string(),
    ]);

    let rendered =
        ChangeFootprint::build_with_history(&changes, &current, &previous, &deleted).render();

    assert!(rendered.contains("| <code>old</code> | 2 | +0 | -45 | 0 |"));
    assert!(!rendered.contains("| <code>root</code>"));
}

#[test]
fn moving_between_crates_preserves_both_component_names() {
    let changes =
        GitFileChange::parse_all(b"0\t0\t\0crates/old/src/lib.rs\0crates/new/src/lib.rs\0")
            .expect("valid rename");

    let current = BTreeMap::from([("crates/new/src".to_string(), "new".to_string())]);

    let previous = BTreeMap::from([("crates/old/src".to_string(), "old".to_string())]);

    let rendered =
        ChangeFootprint::build_with_history(&changes, &current, &previous, &BTreeSet::new())
            .render();

    assert!(rendered.contains("<code>old</code>"));
    assert!(rendered.contains("<code>new</code>"));
    assert!(rendered.contains("Previous components affected by moves"));
    assert!(rendered.contains("1 files changed"));
}

#[test]
fn moves_inside_one_component_have_no_previous_component_section() {
    let changes =
        GitFileChange::parse_all(b"0\t0\t\0src/old.rs\0src/new.rs\0").expect("valid rename");

    let components = BTreeMap::from([("src".to_string(), "core".to_string())]);

    let rendered =
        ChangeFootprint::build_with_history(&changes, &components, &components, &BTreeSet::new())
            .render();

    assert!(!rendered.contains("Previous components affected by moves"));
}

#[test]
fn compact_render_preserves_full_statistics() {
    let changes = GitFileChange::parse_all(
        b"10\t2\tsrc/main.rs\0\
          4\t1\tdocs/index.md\0\
          -\t-\tassets/logo.png\0",
    )
    .expect("valid changes");

    let rendered = ChangeFootprint::build(&changes, &BTreeMap::new()).render_compact();

    assert!(rendered.contains("3 files changed"));
    assert!(rendered.contains("+14 / -3"));
    assert!(rendered.contains("Binary files: 1"));
    assert!(!rendered.contains("<details>"));
}

#[test]
fn previous_directories_include_only_removed_or_moved_sources() {
    let changes = GitFileChange::parse_all(
        b"0\t5\tcrates/obsolete/src/lib.rs\0\
          1\t1\tsrc/main.rs\0\
          0\t0\t\0crates/old/src/mod.rs\0crates/new/src/mod.rs\0",
    )
    .expect("valid changes");

    let deleted = BTreeSet::from(["crates/obsolete/src/lib.rs".to_string()]);

    let directories = ChangeFootprint::previous_directories(&changes, &deleted);

    assert_eq!(directories.len(), 2);
    assert!(directories.contains("crates/obsolete/src"));
    assert!(directories.contains("crates/old/src"));
    assert!(!directories.contains("src"));
}
