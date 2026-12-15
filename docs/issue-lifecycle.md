# Issue lifecycle

Issue lifecycle commands synchronize development status labels and issue
state through the shared forge action executor.

## Development merge

```bash
automation done-in-dev-status --mode on-dev-merge --pr 42
```

The pull request must target the development branch and be merged.

Open issues referenced by effective `Closes` directives receive
the development status label. Closed issues and issues already carrying
the label require no action.

## Issue closure

```bash
automation done-in-dev-status --mode on-issue-closed --issue 12
```

The development status label is removed when the scanned issue is closed.

An open issue retains its current label.

## Reopening

```bash
automation reopen-on-dev --pr 42
```

A development pull request may reopen referenced issues before it is merged.

| Current issue state | Development label | Scheduled actions    |
| ------------------- | ----------------- | -------------------- |
| Open                | Absent            | None                 |
| Open                | Present           | Remove label         |
| Closed              | Absent            | Reopen               |
| Closed              | Present           | Reopen, remove label |

## Directive processing

Two issue directives are supported.

```text
Closes #12
Reopen #13
```

Both directives are case-insensitive.

The shared directive report evaluates pull request input and commit
messages. Rejected references do not contribute to lifecycle operations.

The resolver uses explicit developer decisions, commit ancestry and
persisted issue conflict baselines.

An unresolved conflict prevents application of the entire action plan.

The current issue state determines which operations remain necessary.

See [Issue directives](issue-directives.md) for the complete rules.

## Configuration

Both commands accept `--repo <owner/repo>` and `--label <label>`.

The default development status label is defined by the shared label
configuration.

## Data consistency

Commands read the repository automation scan. Refresh the scan after a
pull request merge, issue closure or previous mutation before evaluating
the resulting state.

Incomplete pull request commit data prevents lifecycle mutations.

A missing referenced issue prevents application of the action plan.

The planner avoids scheduling operations already satisfied by the scanned
state. Forge writes are executed sequentially and are not transactional.
After a partial failure, refresh the scan before retrying.

## Repository orchestration

See [Repository orchestration](repository-orchestration.md) for event
dispatch, reconciliation, configuration and failure recovery.

## Issue event reconciliation

Issue closure, assignment changes and required information label changes
are handled by `reconcile-issue`.

The `issue-required-missing` label prevents the addition of the
development completion label.

See [Repository orchestration](repository-orchestration.md).

## Unavailable issue references

A pull request may contain references to issues that are no longer available
in the current repository inventory.

Lifecycle planning skips unavailable references individually. Remaining
eligible issues continue through their normal transition rules.

An unavailable issue is never interpreted as an open issue, a closed issue
or an issue with complete required information.

Deletion and transfer events trigger a complete inventory rebuild in the
GitHub orchestration workflow. The resulting inventory determines which
assignment-based closures remain eligible.

A missing record is insufficient evidence to identify a deletion or a
transfer. Automation does not redirect an issue reference to another
repository or modify its number automatically.

## Deletion during execution

An issue can disappear between collection and execution.

When the forge can confirm deletion, the current plan skips the remaining
lifecycle actions for that issue while preserving independent actions.

Deletion must be established through the provider's documented resource
semantics. A missing resource alone does not establish deletion.

The reconciliation executor rebuilds the stored inventory after a
successful plan containing confirmed deletion outcomes.
