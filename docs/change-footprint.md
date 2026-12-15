# Pull request change footprint

The pull request body contains a summary of the changes introduced by
the pull request.

## Source

The collector reads Git numstat data using the immutable base and head
commit identifiers of the pull request.

```text
git diff --numstat -z --find-renames --no-ext-diff --no-textconv <base>...<head> --
```

The comparison starts at the merge base. The collector does not depend
on the currently checked-out branch.

## Statistics

The footprint reports:

- Changed files
- Added lines
- Deleted lines
- Binary files
- Renamed files
- File categories
- Affected directories
- Identified Cargo and npm packages

Binary files contribute to file counts without contributing invented
line statistics.

A detected rename contributes one changed file. Both its previous path
and destination path are displayed.

## Categories

Each destination path contributes to exactly one category.

| Category                | Examples                                               |
| ----------------------- | ------------------------------------------------------ |
| Rust                    | Rust source files                                      |
| JavaScript / TypeScript | JavaScript and TypeScript sources                      |
| Documentation           | Markdown and documentation directories                 |
| Workflows               | GitHub, Gitea and Forgejo workflow definitions         |
| Shell                   | Shell scripts and Git hooks                            |
| Workspace               | Cargo and npm manifests, lockfiles and toolchain files |
| Configuration           | Configuration files                                    |
| Assets                  | Images and fonts                                       |
| Other                   | Unclassified files                                     |

## Component discovery

The collector searches the head revision for the nearest supported
package manifest above each changed directory.

Cargo packages and npm packages use the same manifest discovery
implementation as breaking change scope resolution.

Manifest lookups are cached during footprint collection.

When a package manifest changes or files are renamed, the collector
resolves the common Git ancestor and inspects historical ownership.

Deleted files are attributed using the previous revision when available.
Moved files are attributed to their destination component.

When a move crosses component boundaries, the previous component is
reported separately without duplicating repository statistics.

Historical manifest resolution is skipped for ordinary source changes.

## Presentation

The complete change set contributes to statistics before any display
limit is applied.

Directory and file details are rendered as collapsible sections.
A bounded number of entries is displayed per category.

Additional entries are reported through an omitted-entry count.

Empty categories are omitted. Component tables are omitted when no
package can be identified.

The ordering of categories, components, directories and file details
is deterministic.
