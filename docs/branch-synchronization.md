# Branch synchronization

The default synchronization direction is `main` into `dev`.

A dedicated technical branch is used to prepare a pull request.

## Branches

| Role            | Default branch       |
| --------------- | -------------------- |
| Source          | `main`               |
| Target          | `dev`                |
| Synchronization | `sync/main-into-dev` |

The source, target and synchronization branches must be distinct.

Technical synchronization branches use the `sync/` namespace.

The automation storage branch is excluded from synchronization.

## Prepare a branch

```bash
automation sync-branch --repo owner/project
```

The command creates a temporary bare Git repository using the configured
forge credentials.

It compares the source and target histories before publishing the
technical branch.

The following outcomes are supported.

- The target already contains the source.
- The synchronization branch is up-to-date.
- The synchronization branch has been created.
- The synchronization branch has advanced.

Divergent synchronization history interrupts the operation.

An ordinary Git push publishes the technical branch. The operation never
requests a forced update.

The user checkout and index remain untouched.

## Prepare a pull request

```bash
automation sync-pull-request --repo owner/project
```

The command verifies that the technical branch matches the source
revision before preparing the pull request.

It reuses the standard pull request creation command and its description
contract.

The following repository labels are required.

- `automation`
- `pull-request`

Existing labels are preserved and missing labels are scheduled once.

The generated pull request number is exported through `pr_number` and,
when available, the `PR_NUMBER` workflow environment variable.

The local repository must contain the relevant revisions and complete
history for description generation.

## Custom branches

```bash
automation sync-branch \
  --source-branch release/1 \
  --target-branch integration \
  --sync-branch sync/release-1
```

Custom technical branches must remain inside the synchronization
namespace.

## Main branch policy

```bash
automation validate-main-pr-source --head-ref dev
```

The policy accepts the development branch and valid branches under
`hotfix/`.

Repository identity and branch protection remain the responsibility of
the calling workflow and forge configuration.

## Complete synchronization

```bash
automation sync --repo owner/project
```

The orchestrator performs the following operations in order.

1. Resolve and validate synchronization branches.
2. Compare source and target histories.
3. Create or advance the technical branch when necessary.
4. Create or synchronize the corresponding pull request.
5. Apply missing automation labels.
6. Verify the pull request repository, branches and revisions.
7. Request an immediate or deferred merge.

When the target already contains the source, execution stops before pull
request creation.

A deferred merge is reported separately from a completed merge.

## Merge an existing synchronization pull request

```bash
automation merge-sync-pull-request --pr-number 42
```

The pull request number can also be supplied through `PR_NUMBER`.

The source repository must match the configured repository. The head
branch must be the configured synchronization branch, and the base branch
must be the configured target.

The operation checks the current source and target revisions before
submitting the merge request.

The expected head revision is passed to the forge.

## GitHub

A clean and mergeable pull request uses the REST merge endpoint.

Other eligible pull requests request native auto-merge through GraphQL.

Draft and conflicting pull requests are rejected.

Auto-merge must be supported and enabled by the repository configuration.
The automation does not override repository protections.

## Gitea

The merge request provides the expected head revision and requests
native merge scheduling when checks are pending.

The automation verifies the resulting pull request state.

Instances that do not expose a recognized scheduled merge state may
require an additional reconciliation step.

## Concurrency

The synchronization branch is published through an ordinary Git push.

The operation refuses known divergent history. The expected head
revision protects the merge request against an unexpected head change.

Independent branch operations and pull request mutations do not form
a single atomic transaction.

## Recovery

Re-running synchronization reconciles the existing technical branch
and pull request.

Previously completed actions are not rolled back.

The technical branch is retained for subsequent synchronization runs.
