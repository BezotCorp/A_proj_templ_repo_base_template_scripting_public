# Architecture

## Purpose

This template repository centralizes automation logic reused by generated repositories.

It has two distinct layers:

1. **Template layer**
   - stored under [`repository_elements`](../repository_elements)
   - contains workflows and repository content copied into downstream repositories

2. **Automation implementation layer**
   - stored under [`src`](../src)
   - contains the Rust binary executed by those workflows

## Execution Model

Downstream repositories do not embed the Rust implementation directly.

Their workflows generally:

1. obtain the credentials required by the target forge
2. check out the target repository when a working tree operation is required
3. check out this central automation repository into `.automation`
4. run `cargo run -- automation ...` from `.automation`

This keeps workflow definitions distributed while keeping automation implementation centralized.

## Main Areas

### CLI

[`src/cli`](../src/cli) owns argument parsing and subcommand routing.

`AutomationCli` maps the public `automation` subcommands to focused implementations without containing their business logic.

### Automation

[`src/automation`](../src/automation) contains the command-level business orchestration:

- scan collection
- identity linking
- PR body generation and validation
- directive conflict handling
- closure neutralization
- issue reopening
- automatic closure references

These modules compose lower-level services instead of implementing forge transport or data persistence themselves.

### Forges

[`src/forges`](../src/forges) owns forge-dependent behavior.

The shared `Forge` trait exposes the operations required by forge-neutral collection code. GitHub and Gitea implementations live under:

- [`src/forges/github`](../src/forges/github)
- [`src/forges/gitea`](../src/forges/gitea)

Each forge owns its API authentication, API layout, account namespace and Git HTTPS credentials.

Shared HTTP mechanics such as retries, pagination and origin checks stay in the forge transport layer.

GitHub-specific mutation helpers and GitHub Actions output handling also live under the GitHub forge module rather than in generic infrastructure.

### Identity

[`src/identity`](../src/identity) owns:

- internal identities
- external forge accounts
- provider and instance scoping
- registry validation and migrations
- automatic resolution
- administrative links
- persistence of the central identity registry

External numeric account identifiers are scoped by forge provider and normalized instance URL.

### Scan

[`src/scan`](../src/scan) is forge-neutral.

It owns:

- incremental collection
- full rebuilds
- pull-request commit reuse decisions
- commit-history reconciliation
- consolidated scan data
- loading persisted scan data

It only accesses forge behavior through the `Forge` interface.

### Records

[`src/records`](../src/records) contains the persisted domain models used by collected data.

Persisted contributor references use internal identifiers, not forge handles, names or e-mail addresses.

### Storage

[`src/storage`](../src/storage) owns generic Git-backed persistence.

`GitStore` reads and publishes through a private temporary bare repository, without modifying the user's working tree.

`GitRemote` transports an already selected remote URL and authorization header. It does not choose GitHub or Gitea authentication conventions; those belong to the forge implementation or to the explicitly GitHub-hosted central identity store.

### Working-tree Git

[`src/commands/git_cli.rs`](../src/commands/git_cli.rs) contains Git process operations that intentionally act on a user working tree.

Those operations are separate from `storage/`, whose data reads and publication must never depend on the user's checkout.

### Formatting and shared models

- [`src/format`](../src/format) contains validated and normalized value types such as forge base URLs and timestamps.
- [`src/directives`](../src/directives) contains directive parsing and resolution models.
- [`src/constants`](../src/constants) contains shared constants grouped by responsibility.

## Dependency Direction

The intended dependency direction is:

```text
automation
    |
    +--> scan ------> Forge trait
    |
    +--> identity --> storage
    |
    +--> forge-specific mutation APIs when a command is explicitly forge-specific

GithubForge ----+
                +--> Forge
GiteaForge -----+

storage
    |
    +--> generic Git transport only
```

Forge-neutral layers must not recreate GitHub or Gitea authentication rules.

## Boundary Rules

- Workflow YAML should remain thin and prefer `cargo run -- automation ...`.
- CLI code parses and routes; it does not contain business rules.
- Command-level business logic lives under `automation/`.
- Forge-specific API and Git authentication belongs under `forges/`.
- Collection code accesses forge APIs through `Forge`.
- Generic storage does not decide forge credentials.
- Working-tree Git operations stay separate from data-branch persistence.
- Contributors are persisted by internal identifier only.
- External identities exist only in the central identity registry.
- Template workflow documentation belongs under `repository_elements/.github/workflows/documentation`.
- Root architecture documentation belongs under `documentation/`.

See also [data_collection.md](data_collection.md) and [identity_registry.md](identity_registry.md).
