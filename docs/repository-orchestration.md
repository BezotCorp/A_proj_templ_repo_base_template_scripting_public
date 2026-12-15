# Repository orchestration

## Purpose

The repository automation workflow dispatches forge events to the Rust
automation executable.

The executable owns pull request reconciliation, directive resolution,
issue transitions, branch policy and action planning.

## Pull request reconciliation

```bash
automation reconcile-pr --repo owner/repository --pr 42 --worktree .
```

The command performs the following operations:

1. Collect and publish repository data.
2. Reuse the published scan directly in memory.
3. Identify the pull request and its reconciliation mode.
4. Validate the main branch source policy when applicable.
5. Reject incomplete commit data.
6. Evaluate automatic issue closure eligibility.
7. Compute the shared directive report.
8. Prepare the description and issue action plan.
9. Refresh the pull request before executing planned mutations.
10. Execute the action plan.
11. Refresh collected data after execution or a partial failure.

A planning failure prevents execution of the action plan.

Unresolved directive conflicts allow reporting but prevent issue
mutations. The command then returns a failure.

## Event policy

| Event                              | Processing                                    |
| ---------------------------------- | --------------------------------------------- |
| Open development PR                | Reporting and issue reopening                 |
| Updated development PR             | Reconciliation                                |
| Merged development PR              | Reopening and development status labels       |
| Open main PR                       | Source validation and reporting               |
| Merged main PR                     | Branch synchronization                        |
| Closed unmerged PR                 | Ignored                                       |
| Technical synchronization PR       | Excluded from ordinary reconciliation         |
| Closed issue                       | Development status cleanup                    |
| Issue assigned                     | Re-evaluate eligible automatic closure blocks |
| Issue unassigned                   | Remove obsolete automatic closure blocks      |
| Required information label added   | Neutralize affected closures                  |
| Required information label removed | Re-evaluate affected closures                 |

## GitHub configuration

### Repository variables

| Variable                     | Purpose                                          |
| ---------------------------- | ------------------------------------------------ |
| AUTOMATION_ENABLED           | Enable execution with `true`                     |
| AUTOMATION_GITHUB_BOT_ID     | Numeric installation bot account identifier      |
| AUTOMATION_DATA_REPO         | Central identity repository in owner/name format |
| AUTOMATION_DEVELOPMENT_LABEL | Optional development status label                |

### Repository secrets

| Secret                | Purpose                                          |
| --------------------- | ------------------------------------------------ |
| BOT_APP_ID            | GitHub App identifier                            |
| BOT_APP_PRIVATE_KEY   | GitHub App private key                           |
| AUTOMATION_DATA_TOKEN | Dedicated credential for the identity repository |

The GitHub App installation requires contents, issues and pull request
write permissions on the target repository.

The identity repository credential requires access to the configured
identity repository and permission to publish its registry.

The normal workflow token only receives repository contents read access.

## Trusted execution

The workflow checks out the repository default branch.

Pull request changes are inspected through Git objects without checking
out or building the proposed source revision.

Fork pull requests are excluded from privileged reconciliation.

Bot-generated description edits are excluded using the configured bot
account identifier.

## Concurrency

Repository events use a shared concurrency group with pending execution
queueing enabled.

The workflow does not cancel running mutations.

Repository scan publication independently retains its existing conflict
detection and bounded retry behavior.

## Failure recovery

The action executor applies operations sequentially.

After a failed action plan, the reconciler attempts to refresh the scan
before returning the original failure.

Manual reconciliation re-evaluates the latest scanned repository state.

## Manual operations

The GitHub workflow exposes the following operations:

- Incremental scan
- Full scan
- Pull request reconciliation
- Branch synchronization

Manual execution is restricted to the repository default branch.

## Initial activation

Publish the automation implementation to the trusted default branch
before enabling repository automation.

Configure the repository variables, application installation and identity
repository credential.

Run a full scan before relying on incremental snapshots produced by an
earlier schema.

## Scope

The GitHub workflow is a deployment adapter for this repository.

The Rust reconciliation logic uses the existing forge abstractions.

Additional forge workflow adapters can invoke the same Rust commands.

## Issue event reconciliation

```bash
automation reconcile-issue --issue 42 --issue-event closed
```

Assignment changes update eligible automatic closure blocks.

```bash
automation reconcile-issue --issue 42 --issue-event unassigned
```

Required information label changes re-evaluate affected pull requests.

```bash
automation reconcile-issue \
  --issue 42 \
  --issue-event labeled \
  --changed-label issue-required-missing
```

Unrelated labels are filtered before repository collection.

Issue events do not replay pull request reopening directives.

The issue event handler consumes the freshly published scan directly
and builds a shared action plan.

The repository is refreshed after execution when the plan contains
actions.

## Closure eligibility

An issue carrying `issue-required-missing` cannot receive a development
completion label from a merged pull request.

Automatic closure blocks are removed when no referenced issue qualifies
for automatic closure.

Description generation and closure neutralization are combined before
scheduling a pull request body update.

The command preserves custom descriptions during issue event processing.

## Shared execution

Pull request and issue reconciliation use the same execution component.

An empty action plan requires no additional scan.

A successful non-empty plan triggers a repository refresh.

After an execution failure, the executor attempts to refresh repository
state before returning the original failure.

## Reconciliation convergence

Repeated reconciliation with unchanged repository state produces the
same managed closure content and the same neutralization markers.

Automatic closure blocks are removed when the last eligible assignment
disappears.

### Managed rejections

The automation identifies the closure rejections that it creates with
an issue-specific marker.

```markdown
Closes rejected #42 <!-- automation-rejected:42 -->
```

The managed marker allows the original intention to be recovered when
the required information becomes available.

A rejection without the matching automation marker is preserved.

### Pull request eligibility

Pull requests originating from another repository are skipped during
privileged reconciliation.

The current forge state is checked before preparing the description
and again before scheduling mutations against the pull request.

A changed revision requires a fresh reconciliation.

### Contract validation

Description generation and contract validation evaluate automatic
closure eligibility and closure neutralization using the scan data.

## Closure reconciliation

Repository reconciliation handles local `Closes #N` directives using a shared
recognition and rewriting policy.

| Directive                                               | Reconciliation behavior                       |
| ------------------------------------------------------- | --------------------------------------------- |
| `Closes #12`                                            | Evaluate the current eligibility of issue #12 |
| `Closes rejected #12`                                   | Preserve the manual decision                  |
| `Closes rejected #12` with a matching automation marker | Reevaluate the managed rejection              |
| `Closes other/project#12`                               | Leave the external reference unchanged        |
| `Reopen #12`                                            | Leave the directive to the issue lifecycle    |
| `Cancel-Closes #12`                                     | Ignore the legacy directive                   |

A managed rejection carries a marker matching its issue number.

```markdown
Closes rejected #12 <!-- automation-rejected:12 -->
```

The marker identifies the managed representation. It does not authenticate
the author of the pull request description.

When required information becomes available, reconciliation restores the
original closure keyword and spacing. Manual rejections and mismatched
markers remain unchanged.

Missing issue records leave existing directives unchanged.

Repeated references to the same issue share one eligibility lookup during
a neutralization pass. The closure expression is compiled lazily and reused.

Pull request and issue events share the same neutralization action planning.
A previously managed rejection can therefore produce an updated status
comment when the rejection disappears. Clean descriptions without prior
managed rejections do not request a neutralization comment.

## Managed comment lifecycle

Reconciliation distinguishes active notifications from recovery updates.

| Situation                                        | Comment policy                            |
| ------------------------------------------------ | ----------------------------------------- |
| Active directive conflict                        | Create or update the managed notification |
| Explicitly resolved conflict                     | Publish the current resolution            |
| Previous conflict removed                        | Update an existing notification only      |
| Active managed closure rejection                 | Create or update the managed notification |
| Previous managed rejection removed               | Update an existing notification only      |
| Clean description without previous managed state | Skip comment synchronization              |
| Manual closure rejection                         | Preserve the author's decision            |

Recovery updates never create missing comments. They use the same pagination,
marker validation and authenticated identity checks as active notifications.

Comments belonging to other accounts remain untouched. Identical content
does not require another write.

When recovering a previous managed state, reconciliation schedules the
comment update before removing the corresponding state from the description.
This allows a subsequent reconciliation to retry a failed recovery while the
previous managed state is still present.

Recovery can also be requested independently of the current description.
GitHub pull request edit events expose the previous description when the body
changes. The workflow uses its managed markers to request targeted recovery
without passing the previous description to the shell.

## Missing issues and repository inventory

Incremental collection preserves records that have not changed. A deleted
or transferred issue may therefore remain in the stored inventory until
a complete collection replaces it.

GitHub issue deletion and transfer events request a complete rebuild before
reconciling affected open pull requests.

| Event                             | Collection       |
| --------------------------------- | ---------------- |
| Assignment change                 | Incremental      |
| Required information label change | Incremental      |
| Issue closure                     | Incremental      |
| Issue deletion                    | Complete rebuild |
| Issue transfer                    | Complete rebuild |

An absent issue does not establish why it is unavailable. Automation does
not infer deletion, transfer or permission changes from absence alone.

Lifecycle planning skips unavailable issues and continues processing
independent references. Missing closure references produce a managed warning.
Previously managed rejections remain rejected until their eligibility can
be established.

Automatic assignment-based closures are recalculated from the current
repository inventory. Explicit developer directives remain available for
review.

Transport failures, authentication failures and invalid repository data
remain errors. Reconciliation does not convert them into missing issues.

A full scan can also repair the inventory after missed events. A separate
pull request reconciliation refreshes the corresponding descriptions.

## Targeted comment recovery

The pull request reconciliation command accepts two independent flags.

| Flag                   | Purpose                                                 |
| ---------------------- | ------------------------------------------------------- |
| `--recover-directives` | Refresh an existing directive conflict notification     |
| `--recover-closures`   | Refresh an existing closure neutralization notification |

The GitHub workflow derives these flags from markers in the previous pull
request description when processing edit events.

Manual pull request reconciliation requests both recovery checks.

```bash
automation reconcile-pr --pr 42 --recover-directives --recover-closures
```

Recovery of an inactive condition updates existing owned comments only.
Active conditions retain their normal notification policy.

A forge integration without previous-description event data can request
the same recovery flags explicitly.

## Hierarchy orchestration

The repository workflow exposes the following independent controls.

| Variable                        | Purpose                                   | Default  |
| ------------------------------- | ----------------------------------------- | -------- |
| `AUTOMATION_ENABLED`            | Enable repository automation              | Disabled |
| `AUTOMATION_HIERARCHY_ENABLED`  | Enable automatic hierarchy reconciliation | Disabled |
| `AUTOMATION_MILESTONES_ENABLED` | Enable automatic GitHub milestone closure | Disabled |

The workflow uses the existing GitHub App installation token.

Manual hierarchy reconciliation requires an issue number. The preview
operation does not mutate issues.

## Durable hierarchy reconciliation

Pending hierarchy work is recorded in `pending-hierarchy.ron` on the
existing repository automation branch.

Each entry contains a source issue, previously affected owners, a
generation identifier and the event semantics required for recovery.

Event collection publishes previously affected owners alongside the
repository inventory. Pull request reopening actions are registered
before their execution.

Successful reconciliation acknowledges only matching generations.
A newer event for the same issue survives an older acknowledgement.

Publication uses the existing Git storage conflict detection mechanism.

### Recovery commands

```bash
automation resume-hierarchy --preview
automation resume-hierarchy
```

Preview lists pending sources without applying hierarchy mutations.
Repository collection and inventory publication can still occur.

Recovery recomputes decisions from the current inventory. A pending
record never authorizes an unconditional repository mutation.

A failed reconciliation retains pending work for a later execution.

## Relationship authorization

Hierarchy mutations require `AUTOMATION_HIERARCHY_POLICY`.

A repository whose issue declarations are restricted to trusted authors
may explicitly configure repository-wide trust.

```text
trusted:owner/project
```

Repository-wide trust must not be enabled where untrusted users can
supply issue declarations.

Alternatively, repository administrators can approve exact normalized
relationships through a RON mapping.

```ron
{
    "owner/project": {
        10: (None, []),
        20: (Some(10), []),
        30: (Some(20), [40]),
        40: (None, []),
    },
}
```

The first tuple member is the approved structural parent.
The second member contains approved task dependencies.

The affected relationship component is validated before automatic
hierarchy mutations. Missing or changed approvals suspend execution.

Preview operations remain available without mutation authorization.

## Cross-forge milestone reconciliation

Milestone eligibility and mutation verification are implemented by the
Rust automation command.

```bash
automation reconcile-milestones --preview
automation reconcile-milestones
```

The command supports GitHub and Gitea through the existing forge
configuration and action execution architecture.

An eligible milestone must have all of the following properties.

- A valid provider-specific identity.
- An open state.
- Zero open items.
- At least one closed item.

Empty milestones remain open.

Before each mutation, the executor retrieves the milestone again and
verifies its identity and current eligibility.

The executor validates the returned milestone state after mutation.
An existing manual closure is preserved.

The GitHub workflow invokes the same Rust command for automatic and
manual milestone reconciliation.

Milestone reopening remains a separate maintainer decision.
