# Identity registry

Contributors are never stored by name, e-mail address or handle in collected data. They are stored as **internal identifiers**, resolved through a central registry kept in a private repository, independent from every project repository.

> Internal identifiers are a **pseudonymisation**, not a guaranteed anonymisation: whoever can read the registry can map an identifier back to a forge account, and public information (a forge account id) can be matched with it. Commit messages are stored as written and may themselves contain personal data (for example `Co-authored-by` trailers).

## Central repository

- Repository: `BezotCorp/automation-data` (private), branch `main`.
- Files, committed together in a single commit:

| File                    | Content                                                                 |
| ----------------------- | ----------------------------------------------------------------------- |
| `identities/users.ron`  | Every internal identifier ever allocated and the counter `next_id`      |
| `identities/github.ron` | GitHub instance -> (account id on that instance -> internal identifier) |
| `identities/gitea.ron`  | Gitea instance -> (account id on that instance -> internal identifier)  |

Example (`gitea.ron`):

```ron
(
    schema_version: 1,
    instances: {
        "https://gitea.example.com": { 12: 3, 40: 7 },
    },
)
```

### Rules

- An internal identifier is unique and **never reused**: it comes from the monotonic `next_id` counter, and nothing in this system deletes identities. No retention period or removal policy exists yet; none is implemented.
- One internal identity may be linked to several external accounts, possibly on several forges.
- GitHub and Gitea account ids are only meaningful **per instance**. Both provider files therefore separate mappings by normalized instance URL (lowercase scheme and host, no default port, no trailing slash, https or loopback http only); a non-normalized key makes the registry invalid.
- Handles are not durable identifiers and are never stored. No name, first name, e-mail address or handle is written in the registry.
- There is one registry, not one per project.

### Integrity

On every read and write the registry is validated: all three files exist (or none, for a never-initialised registry), the schema version matches, every mapped identifier exists in `users.ron`, `next_id` is above every identifier, instance keys are normalized. An inconsistent registry stops the run.

## Automatic discovery

During a collection, each account met (author, assignee, commit author) is identified by its **numeric forge id**, looked up in the registry, and:

1. if mapped, the existing internal identifier is reused;
2. otherwise a new identity is created and the mapping recorded.

New identities are committed to the central repository (all files in one commit) **before** the project data referencing them is published.

Placeholder and system accounts (GitHub `ghost`, Gitea deleted user and system users such as Actions) get no identity: the field is left empty.

### Concurrent repositories

Several repositories can discover contributors at once. The registry commit is a fast-forward push on top of the revision that was read; if another run pushed first, the push is rejected, the registry is read again, and the decision is recomputed: an account mapped meanwhile by someone else reuses that identifier, others get new ones from the new `next_id`. Hence: unique identifiers, no contradictory mapping, no lost update, and `users.ron` and the mapping files always change together. Nothing inconsistent is ever published.

## Access

The central repository is read **and written** by every collection, so the token used needs:

- read and write access to `BezotCorp/automation-data` (contents), through `AUTOMATION_DATA_TOKEN`, or `APP_GH_TOKEN` if the former is unset. A GitHub App installation token must be installed on `automation-data`; a repository-scoped token for the project repository is not enough.
- the project token (see [data_collection.md](data_collection.md)) is separate: it only needs access to the project repository.

Restrict who can read this repository: it contains the full mapping from forge accounts to internal identities. Settings:

| Variable                 | Default                      |
| ------------------------ | ---------------------------- |
| `AUTOMATION_DATA_REPO`   | `BezotCorp/automation-data`  |
| `AUTOMATION_DATA_BRANCH` | `main`                       |
| `AUTOMATION_DATA_URL`    | `https://github.com`         |
| `AUTOMATION_DATA_TOKEN`  | falls back to `APP_GH_TOKEN` |

The central registry repository is currently GitHub-hosted. `AUTOMATION_DATA_URL` may select another GitHub instance, but its Git authentication follows the GitHub HTTPS convention. The repository does not need to be initialised: the first collection creates the branch and the three files.

## Migrating a project between forges

Two accounts are **never** assumed to be the same person from their name, handle or e-mail address. After a migration, the accounts of the destination forge must be declared by an administrator.

1. For every contributor of the project, declare the destination account as an existing identity:

   ```bash
   cargo run -- automation identity-link \
     --forge gitea --forge-url https://gitea.example.com \
     --login alice --internal-id 12
   # or, when the numeric id is known:
   #   --external-id 40
   ```

   A `--login` is only used to look up the numeric id through the destination forge API. The command refuses to link an account already linked to a different identity, and to link to an identifier that does not exist. Running it again is harmless.

2. Collect the destination repository in strict mode:

   ```bash
   cargo run -- automation scan --repo owner/repo \
     --forge gitea --forge-url https://gitea.example.com --strict-identities
   ```

   Strict mode **always rebuilds everything from the forge**, even if data was already collected, because an incremental run would only meet the contributors of recent changes and could miss historical ones. No identity is ever created: if any account met is not yet in the registry, the run **fails and lists the unmapped accounts**, so historical contributors can't silently receive new identities. Fix with step 1 and run again.

3. Once the strict collection succeeds, the migration is consistent; later collections may run in normal mode (new contributors then get new identities as usual).
