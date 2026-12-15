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
