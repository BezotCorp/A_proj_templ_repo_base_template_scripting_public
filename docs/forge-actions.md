# Repository actions

Repository automations produce ordered action plans.

The configured forge executes these plans through a shared execution
interface.

## Supported actions

| Action                        | GitHub | Gitea |
| ----------------------------- | ------ | ----- |
| Create a pull request         | Yes    | Yes   |
| Update a pull request body    | Yes    | Yes   |
| Add an issue label            | Yes    | Yes   |
| Synchronize a managed comment | Yes    | Yes   |
| Reopen an issue               | Yes    | Yes   |
| Remove an issue label         | Yes    | Yes   |

## Forge selection

The forge is selected through the existing command-line configuration
or environment variables.

```text
--forge github
--forge gitea
--forge-url https://git.example.com
```

The corresponding environment variables are listed below.

| Variable                   | Purpose                                  |
| -------------------------- | ---------------------------------------- |
| `AUTOMATION_FORGE`         | Forge selection                          |
| `AUTOMATION_FORGE_URL`     | Forge instance URL                       |
| `AUTOMATION_FORGE_TOKEN`   | Generic authentication token             |
| `APP_GH_TOKEN`             | GitHub application token                 |
| `GH_TOKEN`                 | GitHub token fallback                    |
| `GITEA_TOKEN`              | Gitea authentication token               |
| `AUTOMATION_GITHUB_BOT_ID` | Trusted GitHub automation bot account ID |

GitHub is the default forge. Gitea requires an instance URL.

## Planning

Business rules prepare actions from collected repository data.

An empty plan completes without initializing a mutation client.

Actions execute in their original order. Execution stops at the first
failure. The error reports the position of the failed action and the
number of previously completed actions.

Completed mutations are not automatically rolled back.

## Managed comments

A managed comment contains a dedicated marker line.

```markdown
<!-- managed-comment-marker -->
```

The synchronization process checks the comment marker and author.

A matching comment owned by another account is preserved. The search
continues until an owned comment is found or the listing is exhausted.

An identical owned comment requires no update.

The authenticated account identity is resolved lazily and cached for
the lifetime of the executor.

### GitHub application tokens

User authentication uses the authenticated GitHub account.

When the authenticated user endpoint returns HTTP 403, an installation
may supply a trusted numeric bot account identifier through
`AUTOMATION_GITHUB_BOT_ID`.

The configured identifier must identify the account that publishes
managed comments. Only comments whose author has the matching numeric
identifier and the GitHub account type `Bot` qualify for modification.

This value is trusted deployment configuration. It must not be derived
from pull request content or untrusted repository contributions.

It is distinct from the GitHub application ID and installation ID.

If the account cannot be established, synchronization of an existing
matching comment fails.

### Gitea

Gitea identifies the authenticated account through its user endpoint.

Non-positive account identifiers are excluded from managed comment
ownership.

## Labels

GitHub removes labels through their URL-encoded names.

Gitea resolves a label name to its numeric identifier using the labels
attached to the issue.

An absent label requires no mutation.

## Testing

The HTTP tests use temporary loopback servers and synthetic credentials.

They exercise production action executors through the shared action
interface, including authentication headers, request methods, paths,
payloads, pagination and error propagation.

No production forge account is required by these tests.

## Execution outcomes

Each successfully executed action returns an outcome.

Ordinary mutations report completion. Pull request creation returns the
positive pull request number supplied by the forge.

The execution report preserves created pull request numbers in execution
order and counts successfully processed actions.

An outcome incompatible with its corresponding action interrupts
execution.

### Pull request identifiers

The creation response must contain the repository-local pull request
number.

```json
{
	"id": 987654,
	"number": 42
}
```

The example above identifies pull request `#42`.

The internal database identifier is not used as a fallback.

### Partial execution

A successful remote mutation may precede an invalid or unreadable
response.

An execution error therefore does not guarantee that the repository
remained unchanged.

Creation commands reconcile existing open pull requests before attempting
another creation.

## Issue lifecycle

Development status labels and issue reopening use the shared action plan.

See [Issue lifecycle](issue-lifecycle.md) for command usage, directive
resolution and state transitions.

## Repository orchestration

See [Repository orchestration](repository-orchestration.md) for event
dispatch, reconciliation, configuration and failure recovery.

## Existing managed comment updates

`UpdateExistingIssueComment` requests an update to a managed comment owned
by the authenticated automation account.

The executor validates the target, marker and replacement body before
searching the available comment pages.

- An owned comment with different content receives a PATCH request.
- An owned comment with identical content requires no mutation.
- Missing comments require no mutation.
- Comments owned by other accounts remain unchanged.
- Comments without an identifiable author are skipped.

The operation never creates a comment. A completed action indicates that
the synchronization policy was satisfied, including successful no-op cases.

`UpsertIssueComment` remains available for notifications that must exist
while an active condition requires developer attention.

## Concurrent issue deletion

Issue lifecycle actions can encounter a resource that disappeared after
repository collection.

GitHub issue mutations returning HTTP 404 or 410 trigger a targeted read
of the affected issue. A confirmed HTTP 410 response from that read
produces an `IssueDeleted` outcome.

A failed verification, ambiguous HTTP 404, permission failure or
unexpected response remains an execution error.

Once deletion is confirmed, the action plan skips subsequent lifecycle
mutations for the same issue and continues processing independent targets.

The deletion decision is local to the current execution plan. The
reconciliation executor requests a complete inventory rebuild after a
successful plan that encountered deleted issues.

## Concurrent label removal

A failed label removal returning HTTP 404 requires verification.

GitHub checks the current labels of the identified issue. Gitea repeats
the paginated label lookup. A confirmed absence produces an
`IssueLabelAlreadyAbsent` outcome.

If the label remains present or verification fails, the action remains
unsuccessful.

Gitea does not infer issue deletion from an ambiguous HTTP 404 response.

## Action accounting

The execution report separates completed mutations from handled lifecycle
conditions.

| Outcome                   | Accounting                                             |
| ------------------------- | ------------------------------------------------------ |
| `Completed`               | Completed action of the requested kind                 |
| `IssueDeleted`            | Skipped lifecycle action for a confirmed deleted issue |
| `IssueLabelAlreadyAbsent` | Label removal requiring no additional mutation         |

Processed actions include handled outcomes. Reopened issue and removed
label counters exclude skipped lifecycle actions and already absent labels.

Successful issue mutations require no additional verification request.

## Native issue parent actions

`LinkIssueParent` requests creation of one local parent relationship.

The action carries the expected child number, parent number and both native
node identifiers.

The planner rejects invalid identifiers, self-links and conflicting requests
for the same child. Identical requests are deduplicated.

| Outcome                    | Meaning                                          |
| -------------------------- | ------------------------------------------------ |
| `IssueParentLinked`        | Creation was followed by successful verification |
| `IssueParentAlreadyLinked` | The requested relationship already existed       |

Both outcomes are counted separately in the action report.

GitHub uses targeted GraphQL reads around the mutation. Parent replacement
is disabled.

An unsupported provider rejects a directly submitted native parent action.

## Hierarchy state transitions

`TransitionHierarchyIssue` carries the expected hierarchy declaration,
target state and direct requirement states.

The executor validates current issue information before applying an ordered
state transition.

| Outcome                             | Meaning                                    |
| ----------------------------------- | ------------------------------------------ |
| `HierarchyIssueClosed`              | The forge confirmed closure                |
| `HierarchyIssueReopened`            | The forge confirmed reopening              |
| `HierarchyIssueAlreadySynchronized` | The target already had the requested state |

A transition cannot close an issue with open expected requirements.

Hierarchy transitions preserve the original issue description and labels.
Development label cleanup is scheduled separately through the existing
label action.

A stale or unavailable requirement prevents execution of dependent actions.
The next reconciliation must derive a new plan from refreshed data.

## Milestone actions

`CloseMilestone` contains both the provider-specific resource number
and the expected milestone identity.

The action plan rejects conflicting identifiers and deduplicates
identical closure requests.

| Outcome              | Meaning                                       |
| -------------------- | --------------------------------------------- |
| `MilestoneClosed`    | The provider confirmed the closed state       |
| `MilestonePreserved` | Current eligibility no longer permits closure |

GitHub resolves milestones by repository milestone number.
Gitea resolves milestones by milestone identifier.

## Inventory refresh

Plans containing only managed issue comments do not require a repository
inventory refresh.

Issue state transitions and repository mutations continue to trigger
inventory collection through the reconciliation executor.
