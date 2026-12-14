# Repository actions

Repository automations produce ordered action plans.

The configured forge executes these plans through a shared execution
interface.

## Supported actions

| Action                        | GitHub | Gitea |
| ----------------------------- | ------ | ----- |
| Update a pull request body    | Yes    | Yes   |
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
