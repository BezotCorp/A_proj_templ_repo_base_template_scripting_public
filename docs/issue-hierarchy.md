# Issue hierarchy

Issue relationships are collected alongside the repository issue inventory.
The stored records contain normalized declarations and task references.
The complete issue description is not duplicated in the inventory.

## Parent declarations

Every issue uses the same hierarchy section.

```markdown
## Hierarchy

Parent:

#42
```

The parent field occupies its own line. The value follows on a separate
line inside the hierarchy section.

| Value  | Meaning                   |
| ------ | ------------------------- |
| `none` | Independent issue         |
| `base` | Cascade root              |
| `epic` | Epic root                 |
| `#42`  | Direct child of issue #42 |

The field name and symbolic values use the documented capitalization.

Inline declarations, duplicate declarations, missing values and malformed
references are invalid.

HTML template comments and blank lines can separate the field from its
value. Quoted examples, fenced code and indented code do not supply a parent.

## Functional dependencies

Markdown task references express functional requirements.

```markdown
## Required work

- [ ] #12 Implement account creation
- [ ] #13 Implement account recovery
```

An issue has at most one direct hierarchical parent. It can contribute to
multiple independent functional requirements.

Task references never establish or replace a hierarchical parent.

An explicit independent issue can remain a functional dependency of another
issue.

The collected issue state determines completion. A checked Markdown box
cannot override an open issue.

## Progress

Direct progress counts distinct requirements from structural children and
functional dependencies.

An issue referenced through both relationships is counted once.

Completion requires at least one active requirement, all reachable
requirements to be closed and no structural problem in the affected graph.

Unavailable references block completion. Confirmed deletions are excluded.

## Propagation

Changes propagate through the reverse requirement graph.

Structural parents and functional dependents are evaluated after their
affected requirements. Shared ancestors are evaluated once.

The propagation order is deterministic and independent of collection order.
Cycles involving parent relationships, functional dependencies or both
prevent safe propagation through the affected component.

Traversal is iterative.

## Milestones

Milestones are grouped by their repository-local forge identifier.
Issues without a milestone are excluded.

The report detects inconsistent milestone metadata and closed milestones
containing open issues.

Only milestones represented by collected issues appear in this report.
Milestones without issues require a separate forge inventory.

## Inventory migration

Existing issue records without relationship data are recognized as
uncollected.

The next repository scan performs a complete inventory refresh when such
records are detected. Subsequent scans resume incremental collection.

## Inspection

```bash
automation hierarchy --repo owner/project
```

Strict validation returns an error when the collected hierarchy contains
structural problems or inconsistent states.

```bash
automation hierarchy --repo owner/project --strict-hierarchy
```

The inspection command reads the stored repository snapshot. It does not
modify issue states, native relationships, milestones or comments.

The hierarchy keeps structural relationships and functional dependencies
in separate indexes. Native relationships are validated independently before
automatic state transitions can be authorized.

## Deleted relationships

A missing issue and a confirmed deleted issue have different meanings.

| Availability             | Hierarchy behavior                                  |
| ------------------------ | --------------------------------------------------- |
| Present in inventory     | Resolve the relationship normally                   |
| Confirmed deleted        | Exclude the relationship from active calculations   |
| Unavailable              | Preserve the unresolved relationship                |
| Verification unsupported | Preserve the unresolved relationship                |
| Verification failed      | Abort collection without publishing partial results |

GitHub issue availability is checked through a targeted resource read.
HTTP 410 confirms a deleted resource. HTTP 404 alone remains ambiguous.

Gitea does not infer deletion from a missing issue record.

### Progress

A confirmed deleted child is excluded from active progress calculations.
It is never counted as completed work.

A parent without remaining children cannot become complete solely because
its last child was deleted.

A confirmed deleted parent is detached from the active hierarchy. The
original declaration remains available for review. Functional dependencies
remain independent of the retired parent relationship.

### Persistence

The inventory stores confirmed deleted references alongside normalized
relationship declarations.

Repeated references share one verification per collection. Previously
confirmed deletions require no additional availability request while their
references remain present.

Deletion evidence is discarded when the target reappears in the collected
inventory or when the corresponding references disappear.

Original issue descriptions and historical references remain unchanged.
The hierarchy report lists excluded relationships separately.

An issue accessible through a targeted read but missing from the inventory
remains unresolved until its full record has been collected.

## Native relationship inventory

The hierarchy command can compare stored declarations with native forge
relationships.

```bash
automation hierarchy --repo owner/project --native
```

Strict inspection is also available.

```bash
automation hierarchy --repo owner/project --native --strict-hierarchy
```

GitHub relationships are collected through a paginated GraphQL query.
Each page contains up to 100 issues, their native parent, their current
state and their reported sub-issue counts.

The collector rejects duplicate issue numbers, duplicate node identifiers,
unexpected repository identities, invalid progress counters, repeated
pagination cursors and incomplete inventories.

## Relationship precedence

| Declared relationship   | Native relationship | Interpretation               |
| ----------------------- | ------------------- | ---------------------------- |
| Same local parent       | Same local parent   | Matching relationship        |
| No declaration          | Local parent        | Missing required declaration |
| Local parent            | No native parent    | Pending native link          |
| Different local parents | Local parent        | Conflict                     |
| Explicit independence   | Local parent        | Conflict                     |
| Any declaration         | External parent     | Protected relationship       |

A task list expresses functional dependencies independently of native parentage.
The explicit hierarchy declaration is authoritative for local parent linking.

The hierarchy checks the observed local child count against the native
sub-issue summary. Missing children and inconsistent completion counts
prevent the affected hierarchy from being considered complete.

A native issue whose state differs from the collected inventory requires
a refreshed scan.

## Provider capabilities

GitHub supports native relationship inspection through GraphQL.

Providers that do not expose this capability retain declaration-based
hierarchy inspection. Issue dependencies are not interpreted as parent
relationships.

Native inspection does not create, remove or replace forge relationships.
It does not modify issue states or milestone states.

## Native parent synchronization

The parent synchronization command creates a missing native relationship
from an explicit local parent declaration.

```bash
automation sync-issue-parent --repo owner/project --issue 42
```

The command collects the repository inventory, inspects native relationships
and validates the proposed hierarchy.

A task list alone cannot authorize a native mutation.

### Preconditions

- The child and parent must exist in the same repository.
- The child must declare exactly one valid local parent.
- The relationship must not introduce a cycle.
- The affected hierarchy must pass structural validation.
- Existing native parents must be preserved.
- External parent relationships must remain unchanged.

### Execution

The action plan carries both repository issue numbers and native node
identifiers.

Immediately before mutation, the GitHub executor rereads the child,
its declaration, its current parent and the requested parent identity.

An existing matching relationship completes without another mutation.

The GitHub mutation explicitly disables parent replacement. A subsequent
read confirms the requested relationship and checks the current declaration.

A failed confirmation remains an execution error. The next synchronization
can inspect the resulting native state without blindly repeating the write.

### Provider behavior

Providers without native parent linking retain the declarative hierarchy.

The synchronization command does not close issues, reopen issues, remove
existing parent relationships or change milestone assignments.

## Cascade reconciliation

A repository event can affect multiple structural parents and functional
dependents.

```bash
automation reconcile-hierarchy --repo owner/project --issue 42
```

The reconciliation command collects the repository inventory once before
planning. Native relationships are inspected when supported.

The planner computes the affected graph and evaluates requirements before
their dependents. Each planned transition projects its resulting state into
the remaining calculation.

This allows several hierarchy levels to be reconciled in one ordered action
plan.

### Transition policy

| Current state | Requirements                      | Decision |
| ------------- | --------------------------------- | -------- |
| Open          | All complete                      | Close    |
| Open          | Incomplete                        | Preserve |
| Closed        | All complete                      | Preserve |
| Closed        | Incomplete                        | Reopen   |
| Any           | No active requirements            | Preserve |
| Any           | Invalid or unverifiable hierarchy | Block    |

An open source issue is preserved during its own reconciliation. This
prevents an explicit reopening from being immediately reversed.

Required information labels, unresolved references and inconsistent native
relationships prevent automatic transitions in affected branches.

### Execution

Before changing issue state, the executor verifies the target identity,
its declared relationships and the projected state of its direct
requirements.

The mutation response must confirm the expected issue identity and state.

Already synchronized targets require no additional mutation. Failure stops
the remaining ordered actions. A subsequent collection refreshes the
repository inventory.

A deleted or inaccessible requirement encountered during execution prevents
the pending transition. A refreshed inventory is required before replanning.

### Preview

```bash
automation reconcile-hierarchy --repo owner/project --issue 42 --preview
```

Preview computes decisions without applying issue mutations. Repository
collection and inventory publication can still occur.

### Relationship schema

The normalized relationship representation carries a schema version.
Inventory records produced by older parsers trigger a complete refresh
during the next repository scan.

## Event-driven reconciliation

Hierarchy reconciliation can run as part of issue event processing.

```bash
automation reconcile-issue --issue 42 --issue-event edited --enable-hierarchy
```

The repository scanner retains the previous direct relationship owners
before publishing the refreshed inventory.

The reconciliation engine combines surviving previous owners with the
current issue and computes a single dependency order. Shared ancestors
are evaluated once per cascade.

| Event                        | Behavior                                                       |
| ---------------------------- | -------------------------------------------------------------- |
| Opened                       | Validate declared parent and preserve the initial open state   |
| Edited                       | Reconcile current and previous relationship owners             |
| Reopened                     | Preserve the explicit reopening and propagate its consequences |
| Closed                       | Evaluate affected parents and dependencies                     |
| Deleted                      | Rebuild inventory and reconcile surviving owners               |
| Transferred                  | Rebuild inventory and reconcile surviving owners               |
| Required information changed | Reevaluate blocked transitions                                 |
| Assignment changed           | Preserve the independent assignment policy                     |

Native parent synchronization uses the existing parent link planner.
An existing native parent is never silently replaced.

### Progress comments

The automation maintains one managed progress comment per issue with
active requirements.

The comment includes direct completion statistics, remaining requirements,
unavailable references and blocked transitions.

The managed marker is stable across repeated reconciliation.

When the last requirement disappears, an existing managed comment is
updated without creating a new comment on a standalone issue.

### Manual operations

The repository workflow supports `hierarchy-preview` and
`reconcile-hierarchy`. Both operations require an issue number.

```bash
automation reconcile-hierarchy --issue 42 --preview
```

Preview can refresh repository inventory. It does not apply issue
transitions or publish progress comments.

### Activation

Set `AUTOMATION_ENABLED=true` and `AUTOMATION_HIERARCHY_ENABLED=true`
to enable automatic hierarchy reconciliation.

Only enable automatic relationship mutations in repositories where
issue declarations are trusted. Public issue bodies may be supplied by
external contributors.

Changes made by the configured automation account do not recursively
trigger another automatic hierarchy cascade.

## Reconciliation recovery

Explicit reopening directives can propagate to affected hierarchy
ancestors during pull request reconciliation.

The implementation preserves explicitly reopened sources when
evaluating simultaneous parent and dependency transitions.

Previous relationship owners remain available through the pending
hierarchy inventory until successful acknowledgement.

Multiple pending sources share one dependency order and one projected
issue state calculation.

An authorization policy must be configured before applying hierarchy
mutations. See [repository orchestration](repository-orchestration.md)
for configuration and recovery commands.
