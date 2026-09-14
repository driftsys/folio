# `folio registry` — specification

`folio registry [--format json]` dumps the `FOLIO-` diagnostic code
registry and the ecosystem registry as one JSON document. It satisfies
CLAUDE.md's non-negotiable architecture decision 6 (the tool contract):
every orchestrated tool, folio included, must expose a `<tool> registry
--format json` dump from v0.1 onward, alongside stable diagnostic codes
and `--format json` on check verbs — both of which `folio check` already
provides (see `docs/specification/folio-check.md`).

Unlike `check`, a registry dump describes what exists rather than what
was found in a specific repository, so it always exits `0` — there is no
finding to grade an exit status from. `--format` accepts only `json`: a
registry is consumed by agents and MCP (per the drift rule this decision
states — registries hold facts, MCP serves facts, skills hold procedure),
not read as prose, so no human-readable rendering exists.

## Report shape

```json
{
  "codes": [
    { "code": "FOLIO-xxx", "severity": "error" | "warning" | "info", "description": "<human-readable condition>" }
  ],
  "ecosystems": [
    { "ecosystem": { "name": "<name>", "version": <n> }, "markers": { "must": [...], "should": [...] }, "commands": {} }
  ]
}
```

`codes` has ten entries in numeric order. Five belong to `check` and are
documented in `docs/specification/folio-check.md`'s "The `FOLIO-` diagnostic
registry" section. Five belong to `init` and are shared by its preview/apply
envelopes:

| Code | Severity | Condition |
| --- | --- | --- |
| `FOLIO-201` | error | Invalid options or malformed/invalid input data. |
| `FOLIO-202` | error | Ownership, path, layout, revision or identity conflict. |
| `FOLIO-203` | error | Expected plan mismatch or changed observed inputs. |
| `FOLIO-204` | error | Filesystem or rendering operation failed. |
| `FOLIO-205` | error | Written bytes/permissions differ from the planned effect. |

Each entry's `severity` is the code's *nominal* severity — the severity it
reports at when it actually fires — not a variable field: `FOLIO-002`'s
info-severity "skipped" case is a message-level nuance of one particular
finding (see
`docs/decisions/0004-schema-validation-skip-reported-as-info-severity.md`),
not a fact about the code itself, so it is listed here as `error`. The init
codes always have error severity; their exit grades live in the init envelope
and are specified by `docs/design/folio-init.md`.

`ecosystems` is exactly the two `Ecosystem` values `pipeline::check` uses
(`repofolio_ecosystem()`, `rust_ecosystem()`), serialized in the same
shape a `folio.ecosystem.toml` file would round-trip through (see
`docs/design/folio-check.md`'s "Ecosystem registry" section and
`docs/decisions/0006-ecosystem-envelope-mirrors-on-disk-format.md`). The
registry dump and the check pipeline share one source of data — there is
no second list of ecosystems that could drift from the first.

## Exit status

`0` always, unless JSON serialization itself fails — an internal error,
surfaced through the same `Result`-based `Err` path as `check`'s own
internal failures, exiting `2`. An unrecognized `--format` value is a
separate usage failure: `Cli::try_parse_from()`, before command dispatch,
rejects it before `run_registry` (its own error message and exit `2`, not the
path above).
