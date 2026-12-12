# `automation` Commands

## Purpose

The `automation` command groups the reusable Rust subcommands used by template workflows.

Typical execution:

```bash
cargo run -- automation <subcommand> [options]
```

In downstream repositories, workflows normally invoke it from the checked-out central automation repository under `.automation`.

## Data collection and identities

### `scan`

Collects issues, pull requests and commits and publishes consolidated RON data on `automation-branch`.

Relevant options include:

- `--full`
- `--strict-identities`
- `--forge`
- `--forge-url`

Implementation: [`src/automation/repo_scanner.rs`](../../src/automation/repo_scanner.rs).

See [data_collection.md](../data_collection.md).

### `identity-link`

Administratively links an account from a forge instance to an existing internal identity.

Implementation: [`src/automation/identity_link.rs`](../../src/automation/identity_link.rs).

See [identity_registry.md](../identity_registry.md).

## PR body and directive automation

### `generate-pr-description`

Generates the managed PR body and can write it back when requested.

### `guard-pr-body-contract`

Validates that the current PR body matches the generated contract.

### `resolve-pr-body-context`

Resolves PR context and writes values consumed by GitHub Actions.

These commands are implemented by [`src/automation/body_contract.rs`](../../src/automation/body_contract.rs).

### `directive-conflict-guard`

Detects conflicting closure/reopen directives, updates the PR body when needed and maintains the corresponding GitHub comment.

Implementation: [`src/automation/directive_conflict_guard.rs`](../../src/automation/directive_conflict_guard.rs).

### `closure-neutralizer`

Neutralizes invalid closure directives for a pull request.

### `closure-neutralizer-reevaluate`

Re-evaluates open pull requests after an issue changes.

### `closure-neutralizer-skip-check`

Determines whether a body change can skip re-evaluation.

These commands are implemented by [`src/automation/closure_neutralizer.rs`](../../src/automation/closure_neutralizer.rs).

### `auto-add-closes`

Maintains the auto-managed issue-closure block in a pull request body.

Implementation: [`src/automation/auto_add_closes.rs`](../../src/automation/auto_add_closes.rs).

## Issue automation

### `reopen-on-dev`

Reopens referenced issues when required for a pull request targeting the development branch and removes the configured completed-in-development label.

Implementation: [`src/automation/issue_reopen_on_dev.rs`](../../src/automation/issue_reopen_on_dev.rs).

## Shared infrastructure

### CLI routing

[`src/cli/automation_cli.rs`](../../src/cli/automation_cli.rs) maps subcommand names to their command implementations.

### Forge access

[`src/forges`](../../src/forges) contains forge selection, API transport and forge-specific behavior.

The collection path supports GitHub and Gitea behind the common `Forge` interface.

GitHub-mutating commands use `GithubApi`, configured from the same `ForgeConfig` and shared HTTP transport as collection. A configured GitHub Enterprise API root is therefore not silently replaced with `api.github.com`, and comment lookup follows every pagination page before deciding to create a new comment.

Those mutation commands remain explicitly GitHub-specific; they reject a Gitea configuration rather than accidentally sending requests to GitHub.

### Scan data

Commands consuming collected repository state use `ScanLoader`.

The loader reads one revision of `automation-branch` through the configured forge's Git remote and never reads scan data from the local working tree.

### Git

[`src/commands/git_cli.rs`](../../src/commands/git_cli.rs) is reserved for intentional working-tree Git operations.

Data-branch reads and publication use [`src/storage`](../../src/storage) instead.
