# <Surface name> verification note

- **Status**: `draft` | `verified` | `needs-revisit`
- **Last verified**: YYYY-MM-DD
- **Owner**: <name or handle>
- **Related tasks**: task IDs in `tasks.md` that depend on this note
- **Related decisions**: Decision IDs in `design.md` this note supports or constrains

## Scope

One paragraph describing exactly what is being verified and what is **not**.
Be explicit about the boundary so a future reader does not assume coverage
this note never claimed.

## Source documentation

Official sources only. Include section anchors and the doc version/date if
available.

- [Title](url) — accessed YYYY-MM-DD
- [Title](url) — accessed YYYY-MM-DD

### Additional references (non-authoritative)

- [Blog/issue/thread title](url) — what this adds beyond the official doc

## API surface

The exact endpoints, function names, headers, request/response shapes,
parameter names, and types used by the implementation. Copy verbatim from the
official source, not from memory.

```text
<endpoint or signature>
<required headers>
<required parameters>
```

## Constraints and limits

- Maximum payload size / request rate / quota
- Sample rate / encoding / container constraints
- Versioning / deprecation timeline
- Anything that affects MVP defaults in `design.md`

## Error codes and failure modes

| Code / category | When it happens | Implementation mapping |
|---|---|---|
| `<code>` | <trigger> | <stable error code in our system> |

## Permission / entitlement requirements

What the user, the build, or the bundle must provide:

- OS permission prompts (TCC, microphone, Accessibility, Input Monitoring)
- Entitlements / capabilities
- API keys / OAuth scopes
- Signing / notarization constraints

## Smoke test recipe

The smallest reproducible test that confirms this note's assumptions still
hold. Must be copy-pasteable.

```bash
# example
curl -X POST ...
```

Expected result and how to interpret it.

## Open questions

- <question>
- <question>

If any open question blocks an implementation task, copy it into `design.md`
"Open Questions" so it surfaces at change-status time.
