# Issue directives

## Supported syntax

```text
Closes #12
Reopen #13
```

The directives can appear in the pull request title, its input body
or a commit message, including Conventional Commit footers.

```text
feat: support customer authentication

Closes #12
Reopen #13
```

Keywords are case-insensitive.

`Fixes`, `Reopens`, `Close` and `Cancel-Closes` are not issue directives.

The Conventional Commit type `fix:` remains supported independently.

## Resolution

Each issue is evaluated separately.

Repeated identical intentions are deduplicated.
Rejected intentions have no effect.

### Explicit decisions

A developer may arbitrate a conflict using a standalone decision line.

```text
Directive Decision: #12 => close
```

Or:

```text
Directive Decision: #12 => reopen
```

Explicit decisions take precedence over automatic resolution.

Contradictory explicit decisions are rejected.

An explicit decision does not introduce an issue reference by itself.

### Commit ancestry

An intention supersedes an earlier intention when the earlier commit
belongs to its ancestry.

The resolver uses collected commit identifiers and parent identifiers.

Forge ordering and commit timestamps do not determine precedence.

An unrelated intermediate commit does not interrupt the ancestry.

A common descendant expressing a new intention can resolve intentions
introduced by independent branches.

### Issue conflict baselines

When independent commits express conflicting intentions, the scanner
captures the initial state of the corresponding issue.

| Initial issue state      | Decision |
| ------------------------ | -------- |
| Closed                   | Reopen   |
| Open with done-in-dev    | Reopen   |
| Open without done-in-dev | Close    |

The baseline records the source commit identifiers, the initial open
state and the initial set of issue labels.

Existing baselines remain valid while the source commit identifiers
and target branch remain unchanged.

Unrelated commits do not invalidate a baseline.

A full rebuild retains matching baselines when the previous scan is
readable.

The baseline stores the initial labels in canonical order.

The configured development status label is evaluated when resolving
the conflict. Commands participating in the same automation must use
the same development label configuration.

### Insufficient evidence

Conflicts remain unresolved when the available evidence cannot establish
a decision.

Examples include:

- Contradictory intentions in a single commit without a later resolution.
- Conflicting pull request inputs without explicit arbitration.
- Independent branches without a matching issue baseline.

An unresolved conflict prevents lifecycle mutations.

## Generated description

The generated description separates effective issue references from
the managed decision report.

The report displays each resolved conflict and the evidence used.

Previously generated results are excluded from subsequent source
analysis.

A pull request that has not been scanned yet may temporarily contain
unresolved conflicts until the first scan captures its baselines.

## Storage

Conflict baselines are stored with pull request records in the existing
RON scan.

The repository scan remains the source of issue metadata.

The resolver does not collect the complete forge event timeline.

Current issue state is evaluated separately when planning mutations.

## Schema changes

Existing snapshots using an older schema must be rebuilt using a full
repository scan before incremental collection resumes.
