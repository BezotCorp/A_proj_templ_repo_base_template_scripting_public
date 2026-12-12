# Data collection

The `scan` subcommand collects the issues, pull requests and commits of a repository and publishes them as RON files on the `automation-branch` of that same repository. Every other automation subcommand reads these files instead of calling the forge.

```bash
cargo run -- automation scan --repo <owner/repo>
```

## Published files

| File               | Content                                                                                         |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| `scan/issues.ron`  | Consolidated issues (pull requests excluded), sorted by number                                  |
| `scan/prs.ron`     | Consolidated pull requests with their commits, sorted by number                                 |
| `scan/commits.ron` | The commit history of the default branch, newest first                                          |
| `scan/latest.ron`  | Newest issue and pull request, the collected branch and its tip, schema version and `synced_at` |

The files hold the **consolidated** state, not only the result of the last run. `latest.ron` is computed from that consolidated data, never from the order in which a forge returned its items: the latest issue/PR is the one with the greatest creation time (ties broken by number), the latest commit is the **recorded tip** of the collected branch (`head`: branch name and the commit the forge reported it points to when the collection started), never a guess from commit dates.

Contributors (issue/PR authors and assignees, commit authors) are stored as **internal identifiers** only, see [identity_registry.md](identity_registry.md). Commit authors are `Option<InternalUserId>`: `None` when the forge cannot associate an account with the commit author. Identities are never invented from Git metadata (name, e-mail), and the committer is never confused with the author.

## Initial and incremental collection

- **Initial collection** (no data on `automation-branch` yet, or `--full`): every issue, every pull request with its commits, and the whole commit history are fetched.
- **Incremental collection**: the forge is asked only for what changed.
  - _Issues and pull requests_: items updated since `synced_at` minus a safety margin of 10 minutes (clock skew, delayed visibility). Fetched records replace the stored ones, so status, assignees, labels and every other collected field are refreshed. Re-fetching a record is idempotent, so the margin never creates duplicates.
  - _Pull requests_: all open pull requests are refreshed on every run (a push does not always move a timestamp). Other pull requests are fetched only if they changed or if they were open and no longer are.
  - _Pull request commits_: the list is what is reachable from the head and not from the base, so it is reused only if it is complete, the head commit and base branch are unchanged, the merged state is unchanged and, while the pull request is not merged (its base can still move), the base commit is unchanged too. Otherwise it is fetched again.
  - _Commits_: the branch tip is read first, then the history is walked from that fixed commit (stable pagination even if the branch moves meanwhile), newest first, until every parent of every new commit is a commit already stored or already collected. A stored commit implies its ancestors are stored (commits are immutable), so the walk provably found every missing commit whatever the order the forge lists them in. Afterwards the history is **reconciled**: only the commits reachable from the current tip are kept, so a history rewrite (force-push, rebase) removes the commits that no longer exist.
- `synced_at` is the start time of the run that last _changed_ the data. A run that finds nothing new leaves every file untouched, so no commit is created.

An incomplete collection is never published: any failure (API error, exhausted rate limit, malformed payload, unresolved identity, incomplete history) aborts the run before anything is written. There is no cap on the number of pages.

`scan --full` rebuilds everything from the forge. `scan --strict-identities` implies it (see [identity_registry.md](identity_registry.md)). Use it to recover from data written in an older format, from an inconsistent state, or to drop issues deleted on the forge (an incremental run cannot notice deletions).

### Known limits

- GitHub exposes at most 250 commits per pull request through `GET /pulls/{n}/commits` and does not say when it cuts the list. A list of 250 or more is therefore recorded as incomplete (`commits_complete: false`, with the commits obtained) and requested again at every run; it is never presented as complete.
- Gitea's issue listing has no sort order: a record modified _while_ the listing is being paginated can be missed by that run. The next run asks again from `synced_at`, which covers it unless the record was missed repeatedly; `--full` always repairs.
- On Gitea, a pull request whose `refs/pull/N/head` no longer exists has no retrievable commit list (the API answers `404`). It is recorded with `commits_complete: false` and an empty list, which does not mean "no commit", and its commits are requested again at the next run.
- Repositories whose pull request (or issue) feature is disabled answer `404` on the corresponding endpoints; the scan fails instead of assuming there is nothing to collect.

## Forges

GitHub and Gitea are supported at the same level behind the `Forge` trait ([src/forges/forge.rs](../src/forges/forge.rs)). The collection logic never depends on a forge; the API differences are confined to [github_forge.rs](../src/forges/github/github_forge.rs) and [gitea_forge.rs](../src/forges/gitea/gitea_forge.rs):

| Concern                 | GitHub                                                                            | Gitea                                                          |
| ----------------------- | --------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Authentication          | `Authorization: Bearer <token>`                                                   | `Authorization: token <token>`                                 |
| Page size               | `per_page`                                                                        | `limit` (the server may cap it, the `Link` header is followed) |
| Changed issues/PRs      | `GET /issues?since=&sort=updated&direction=asc`                                   | `GET /issues?since=` (no sort order)                           |
| Pull request details    | `GET /pulls/{n}`                                                                  | `GET /pulls/{n}`                                               |
| Rate limits             | `429`, `403` with exhausted quota or `Retry-After`; waits for `X-RateLimit-Reset` | `429`                                                          |
| Deleted/system accounts | `ghost` (id 10137) is treated as "no account"                                     | ids `<= 0` (deleted user, Actions) are "no account"            |
| API root                | `https://api.github.com`, or `<url>/api/v3` for another GitHub instance           | `<url>/api/v1`                                                 |

Common behaviour: HTTP redirects are never followed (a moved repository is reported, and credentials cannot be forwarded to another host); authorization headers are marked sensitive; pagination follows `Link: rel="next"` and refuses links leaving the API origin (the token is never sent elsewhere); `502/503/504` and rate limits are retried with back-off; payloads missing a required field are rejected rather than defaulted.

### Configuration

| Setting      | Flag                    | Environment                                                                                  | Default                                      |
| ------------ | ----------------------- | -------------------------------------------------------------------------------------------- | -------------------------------------------- |
| Forge        | `--forge github\|gitea` | `AUTOMATION_FORGE`                                                                           | `github`                                     |
| Instance URL | `--forge-url`           | `AUTOMATION_FORGE_URL`                                                                       | `https://github.com`; **required** for Gitea |
| Token        |                         | `AUTOMATION_FORGE_TOKEN`, else `APP_GH_TOKEN` / `GH_TOKEN` (GitHub) or `GITEA_TOKEN` (Gitea) | required                                     |
| Repository   | `--repo`                | `GH_REPO`, `GITHUB_REPOSITORY`                                                               | required                                     |

URLs are validated and normalized (lowercase scheme and host, default port and trailing slash removed). Credentials, queries and fragments in a URL are refused, and clear-text `http` is only accepted for `localhost`/loopback addresses, so a token never travels unencrypted. GitHub and Gitea account identifiers are scoped to their normalized forge instance, so identical numeric account ids on different instances never collide.

The token must be able to read the repository's issues and pull requests through the API and to push to its `automation-branch` over HTTPS. GitHub Git access uses the token through GitHub's HTTPS Basic-auth convention. Gitea uses the authenticated account login with the access token as the Git HTTPS password; the login is obtained from the forge API rather than configured separately. The central data repository has its own settings, see [identity_registry.md](identity_registry.md).

The mutating helpers used by other subcommands (`GithubApi`: comments, PR bodies, reopening) remain explicitly GitHub-only. They use the same `ForgeConfig` as collection, including a configured GitHub Enterprise API root, and reject a Gitea configuration rather than falling back to github.com. Extending those business operations to Gitea is separate from the forge-neutral collection path.

## Consistency and concurrency guarantees

**Consistent reads.** A read fetches `automation-branch` once into a private, temporary bare repository, resolves the revision, and reads every file from that single revision. Local checkouts are never read. A missing branch or no data file at all is a _first collection_; a missing file next to present ones, a Git failure, an unparsable file or a `latest.ron` that does not match the other files is an error.

**Isolated publication.** Publication also happens in that temporary repository (private to the current user, with the Git environment variables that locate a repository, index or object store removed, only http(s) transport allowed, and the credentials sent as a header scoped to the remote URL with redirects disabled): the user's working tree, index, current branch and refs are untouched. The new tree is built from the base revision with only the collected files replaced, so any other file present on `automation-branch` is preserved. If the resulting tree equals the base tree, nothing is committed. The commit is pushed as a plain fast-forward, never forced. The data repository is the one derived from the collected repository (`<forge-url>/<owner>/<repo>.git`), and the run fails if the forge answers for a different repository name than requested.

**Protection against concurrent writes.** The commit's parent is the revision the collection started from. If `automation-branch` moved in between, the push is not a fast-forward and is rejected; the run then recomputes from the new data (up to 5 times) instead of overwriting it. An older collection therefore can never replace the results of a newer one.

**Order of publication.** Identities are published to the central registry _before_ the project data that references them. If the project data cannot be published, the registry still holds the (harmless) identities.

## Reading the data

Subcommands that consume the data (`directive-conflict-guard`, `reopen-on-dev`, `closure-neutralizer*`, `auto-add-closes`, `generate-pr-description`, …) load it through `ScanLoader`, i.e. from one revision of the repository's `automation-branch`, selected with `--repo` and the same forge settings. The former `--worktree` option no longer selects where scan data comes from.

## Migrating data from the previous format

The format changed (internal identifiers instead of names/e-mail addresses, nested `metadata`, new fields such as `base_sha`, `commits_complete` and the recorded `head`). `latest.ron` carries `schema_version`; a reader that meets another version stops with an explicit message. Run `scan --full` once per repository: it ignores the old content and writes the new files on top of the existing branch.
