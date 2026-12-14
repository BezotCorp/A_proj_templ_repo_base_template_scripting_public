# Pull request body contract

The pull request description is generated from collected repository data.

Generation and validation use the same body builder.

## Description structure

The generated description contains the following sections.

- Description
- Validation Gate
- Issue Outcomes
  - Closes/Fixes
  - Reopened
- Key Changes
  - Change Footprint

## Breaking change detection

The analysis uses the commits collected for the pull request.

Supported declarations include the following forms.

```text
feat!: replace the public API
fix(core)!: remove legacy behavior
feat(api,storage)!: change the persistence format
BREAKING CHANGE: remove the previous endpoint
BREAKING-CHANGE: replace the public schema
- [x] Breaking change
[breaking]
```

Negative declarations, disabled declarations and unchecked checkboxes do
not independently declare a breaking change.

The following declarations are ignored.

```text
BREAKING CHANGE: no breaking changes
BREAKING CHANGE: none
BREAKING CHANGE: false
BREAKING CHANGE: not applicable
- [ ] Breaking change
```

Declarations are evaluated independently. A negative declaration does
not cancel an explicit breaking declaration on another line.

An explicit conventional breaking marker takes precedence over unrelated
negative prose.

## Scope resolution

An explicit conventional commit scope takes priority.

When a breaking commit has no explicit scope, the analyzer inspects the
files changed by that commit and searches their parent directories for
Cargo and npm manifests.

Manifest contents are read from the analyzed revision.

The Cargo reader recognizes ordinary package name declarations within
the package section. Unsupported declarations may remain unresolved.

Manifest results are cached for the duration of the analysis.

The resolver uses a single Git object reader for each breaking commit
that requires manifest inspection. Existing and missing manifests are
cached by revision and path.

Merge commits without an explicit scope remain unresolved.

## Validation Gate

A pull request without a breaking change produces the following section.

```markdown
### Validation Gate

- No breaking change
```

A breaking change produces its identified components and source commits.

```markdown
### Validation Gate

- Breaking change
- Breaking scope:
  - component(s): `api`, `storage`
  - source commit(s): `abcdef0`, `1234567`
```

Unresolved scopes are reported alongside their source commits.

## Collection completeness

Incomplete commit lists cannot be used to generate or validate a pull
request description.

Open pull requests with incomplete forge listings use the Git collection
fallback.

Closed and merged pull requests preserve their original collection
completeness when reconstruction is unavailable. Their current base
revision cannot reliably identify the historical pull request range.

## Change footprint

The footprint compares the collected pull request head with its merge
base using the immutable base and head commit identifiers.

The comparison uses the following Git revision range.

```text
<base-sha>...<head-sha>
```

Branch names are used for presentation. The comparison uses the revisions
recorded during collection.

The local repository must contain both revisions and sufficient history
to determine their merge base.

The footprint lists changed files up to the configured display limit.

Additional files are counted explicitly.

A failed Git comparison prevents description generation.

## Resource usage

Complete forge listings require no Git reconstruction.

Explicit breaking scopes require no additional scope inspection.

Previously resolved manifests are reused within the same analysis.
