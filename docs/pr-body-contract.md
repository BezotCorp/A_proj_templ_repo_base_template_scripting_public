# Pull request body contract

The pull request description is generated from collected repository data.

Generation and validation use the same body builder.

## Description structure

The generated description contains the following sections.

- Description
- Validation Gate
- Issue Outcomes
  - Closes
  - Reopen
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

## Targeted validation refresh

The validation gate can be refreshed independently of full description
generation.

```bash
automation refresh-pr-validation --pr 42 --repo owner/project
```

The command uses the commits stored during collection.

Before applying a change, it reads the current pull request and compares
its base and head branches and commit identifiers with the collected
revisions.

A revision mismatch requires a new collection.

The replacement preserves surrounding Markdown sections and ignores
headings inside fenced code blocks.

An absent validation gate is inserted before Issue Outcomes when that
section exists. Otherwise, it is appended to the description.

Duplicate validation gates and unclosed code fences prevent mutation.

An unchanged description produces no write.

The command uses the configured forge executor.

## Workflow run association

The workflow run resolver accepts an event payload path.

```bash
automation resolve-workflow-run-pr --event-path event.json
```

When the argument is omitted, the command reads `GITHUB_EVENT_PATH`.

Supported event payloads include workflow run associations and direct
pull request events.

```json
{
	"workflow_run": {
		"pull_requests": [
			{
				"number": 42
			}
		]
	}
}
```

The resolved number is written to the `pr_number` workflow output.

An event without an associated pull request produces an empty output.

Multiple distinct pull request associations are rejected to prevent
an arbitrary selection.

## Pull request creation

The creation command prepares a complete description before opening a
pull request.

```bash
automation create-pull-request \
  --repo owner/project \
  --base dev \
  --head feat/example \
  --title "Introduce a feature"
```

The command supports branches belonging to the same repository.

It searches for an existing open pull request using the source branch,
target branch and source repository.

A matching pull request is synchronized instead of creating a duplicate.

The title of an existing pull request is preserved.

### Commit collection

The command resolves immutable branch revisions through the configured
forge.

The local Git repository must contain the selected revisions and complete
history. A shallow repository cannot provide the required guarantees.

Git commit metadata is used transiently to prepare the description.
Existing scan records are not modified.

### Description ownership

Empty descriptions and descriptions matching the generated contract can
be synchronized automatically.

Other descriptions are preserved.

Manual edits inside a generated description may be replaced during
synchronization.

### Revision consistency

Branches are checked before creation.

Existing pull requests are read again before publication. Changes to
their title, body, source repository or revisions interrupt the operation.

These checks reduce concurrent modification risks. They do not provide
an atomic compare-and-swap operation.

### Labels

The command ensures that the pull request has the `pull-request` label.

Gitea repositories must already contain this label.

### Recovery

Creation and label assignment are separate mutations.

If creation succeeds but label assignment fails, another invocation can
find the existing pull request and complete the remaining work.

An empty commit range produces no pull request.

### Creation result verification

The creation command obtains the pull request number from the mutation
response.

It then retrieves that specific pull request to verify its repository,
branch names, revisions and open state before applying the required label.

This avoids listing all open pull requests a second time.

A response without a valid pull request number interrupts the operation.

A subsequent invocation searches for an existing matching pull request
before attempting creation again.

## Change footprint details

The generated footprint includes aggregate Git statistics, file categories,
affected directories and identified Cargo and npm components.

See [Change footprint](change-footprint.md) for collection rules,
component discovery and presentation limits.

## Issue resolution

Effective closures and reopening references are rendered separately.

Resolved conflicts include the selected decision and its origin.
Unresolved conflicts include developer decision instructions.

The same resolution implementation is used by description generation,
conflict validation and issue lifecycle actions.

See [Issue directives](issue-directives.md).

## Description size policy

The generated description uses an internal budget of 60,000 UTF-8 bytes.

The renderer tries the following representations in order:

1. Full commit summary and detailed change footprint.
2. Full commit summary and compact change statistics.
3. Commit category counts and compact change statistics.
4. Compact change statistics without individual commit subjects.
5. Mandatory sections with explicit omission notices.

The description, validation gate, issue outcomes and conflict decisions
are retained in every representation.

Generation fails if the mandatory content cannot fit within the budget.

All planned pull request body mutations are checked before the first
forge action is executed.

## Repository orchestration

See [Repository orchestration](repository-orchestration.md) for event
dispatch, reconciliation, configuration and failure recovery.
