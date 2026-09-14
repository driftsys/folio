# Core `folio init` with optional Rust

This is the as-built design for the first core/Rust scaffolding slice. The
externally observable requirements are in the
[core/Rust init specification](../specification/folio-init.md). This slice does
not claim completion of M1.

## Purpose and boundary

Plain `folio init` initializes the core project. Explicit Rust selection can
create a Cargo workspace or adopt an existing one. Detecting Cargo files does
not authorize scaffolding an ecosystem. Preview and apply are synchronous,
offline, and invoke no tools, including Cargo or Git.

`repofolio-templates` owns rendering, filesystem observations, planning and
application. The CLI parses arguments and renders results. Use bundled data
directories with `folio.ecosystem.toml`, Handlebars `templates/` and `sections/`,
following the [roadmap](../planning/folio-roadmap.md). Reuse
`repofolio-manifest` for parsing and bundled-schema validation.

This is the first scaffolding slice, not completion of M1. Deno, `add`, external
ecosystem loading, Foliofile generation, bootstrap scripts and licensing remain
subsequent work. Hook and CI generation are also explicitly deferred here:

- Hooks must eventually call `folio run pre-commit` and `folio run pre-push`
  per the [command specification](../specification/folio-commands.md#hooks).
  Until that execution path exists, generate neither active hooks nor
  native-Cargo substitutes. Existing hooks remain untouched.
- Rust selection does not select a forge. This slice creates no CI workflow
  and offers no CI flag. Future generation requires explicit provider selection.

These boundaries do not remove hook/CI/bootstrap work from the M1 roadmap.
Generated projects are not advertised as fully Repofolio-conformant;
`folio check` continues to report missing required files accurately.

## Command and inputs

```sh
# Core only; no Cargo files or Rust configuration.
folio init demo --name io.example.demo

# New Rust workspace: choose the member name and type explicitly.
folio init demo --name io.example.demo --ecosystem rust \
  --crate-name demo --crate-kind bin --dry-run --format json

# Adopt an existing workspace, preserving Cargo files and source.
folio init . --name io.example.demo --ecosystem rust
```

`path` defaults to the current directory. An absent destination is allowed
when its parent exists; preview never creates it. Resolve existing ancestor
symlinks to establish a canonical absolute destination, but reject a symlink
at the destination itself or along any input/output path inside it.

Flags are `--name`, `--project-version`, optional `--ecosystem rust`,
`--crate-name`, `--crate-kind bin|lib`, `--dry-run`, `--format human|json`, and
`--expect-plan <sha256>`. `--expect-plan` conflicts with `--dry-run`. Both crate
flags require explicit Rust selection and must be supplied together. There is
no default application/library choice, inferred crate name or `--force`.
Unsupported ecosystems fail as usage errors.

If exactly one project manifest exists, preserve its bytes and use its identity.
Accept TOML, YAML and JSON through `repofolio-manifest`. Reject multiple
manifests, parse/schema errors, and explicit identity options that disagree
with the existing manifest.

Without a project manifest, require `--name`; do not infer a reverse-domain
identity. Version precedence is explicit `--project-version`, then (only with
Rust selected) `[workspace.package].version`, then root `[package].version`,
then `0.1.0`. Only literal string Cargo versions count as candidates. Overrides
do not rewrite existing Cargo versions; parity policy remains later release
work. New project manifests contain the bundled schema URL, name and version
and must pass validation. Invent no license, author, category or tool config.

## Rust creation and adoption

With Rust selected and root `Cargo.toml` present, require a parseable
`[workspace]` table. Preserve Cargo files and application source. A standalone
package without `[workspace]` receives a conflict explaining that layout
migration is unsupported. Adoption does not repair a broken Cargo workspace
or synthesize its missing Cargo.lock.

With Rust selected and no root `Cargo.toml`, require both crate flags and a
semantic project version. Create a virtual workspace containing exactly
`crates/<crate-name>`, with resolver 2, edition 2021 and inherited package
version/edition. The member has no dependencies. `bin` emits `src/main.rs`
printing `Hello, world!`; `lib` emits a documented, empty `src/lib.rs`.
Generate the corresponding dependency-free Cargo.lock. Acceptance tests build
both variants offline with `--locked`; runtime `init` does not invoke Cargo.

Names use a deliberately conservative subset: `[a-z][a-z0-9_-]*`, excluding
Rust keywords, Cargo-reserved names and Windows device basenames. Pin the
rejection lists in the implementation; never query a package registry.

Before creating a workspace, require root Cargo.toml and Cargo.lock and the
entire `crates/<crate-name>` path to be absent. An existing `crates/` parent
must be a real directory. Occupied seed paths conflict even when bytes match
the template: never combine preserved user files with a partial Cargo seed.
Preflight every other destination too, before any write. Unrelated files and
other crate directories are allowed and are not added to membership.

Record the seed name/kind after successful creation. Later invocations may
repeat matching crate flags without regenerating Cargo/source files, even
after user edits. Different flags, or crate flags on an adopted workspace
without that seed record, conflict. Adding another crate is outside `init`.

## File policies

Core files apply to every invocation. Rust files apply only when explicitly
selected, including when Rust is already registered.

| Path | Layer | Policy |
| --- | --- | --- |
| `project.toml` | Core | Create only when all supported manifest spellings are absent. |
| `README.md` | Core | Create a title; include Cargo instructions only if Rust is selected. Preserve existing text. |
| `.gitignore` | Core/Rust | Create a core comment when absent. Introduce a Rust section only under the ownership rules below. Never introduce a Cargo.lock ignore. |
| `.gitattributes` | Core | Create `* text=auto` when absent; preserve all existing configuration, including previously generated files. |
| `.editorconfig` | Core | Create UTF-8/LF/final-newline defaults when absent; preserve existing files. |
| `rustfmt.toml` | Rust | Create only when neither supported formatter filename exists. |
| Cargo seed files | Rust creation | Create after whole-seed preflight; never regenerate an adopted or previously seeded workspace. |
| `.folio.lock` | Core/Rust | Merge registration/ownership records; write after all other effects verify. |

Ordinary existing files are preserved regardless of template equality. Report
`existing_unmanaged`, `existing_generated` or `existing_alternative` as the
reason. A directory, symlink or special file at a required file destination is
a conflict. Preserved binary files need no UTF-8 decoding; manifests and owned
sections must be decodable for validation.

Preservation is not conformance: existing ignore rules may still ignore either
lockfile. Report preserved ignore configuration; do not promise Git tracking.
Neither Cargo.lock nor `.folio.lock` is staged or committed by this command.

## Managed sections

Only `.gitignore` has an owned section in this slice:

```text
# BEGIN folio:rust
/target/
# END folio:rust
```

These comments are not Foliofile syntax. Ownership requires a lock record;
markers alone never authorize rewriting user content.

Introduce this section only into an absent `.gitignore`, or one whose complete
bytes still match its recorded core-generated version. For the latter, append
a separator newline if needed and the section. Otherwise preserve the unowned
file and report `existing_unmanaged`; do not append rules overriding user
exceptions. `.gitattributes` has no managed-section updates.

For a recorded section, preserve its position, recorded newline convention and
all surrounding bytes. Its hash includes markers, line endings and body.
Missing, malformed, duplicated or edited owned sections conflict before writes.
Matching sections need no rewrite. Unowned markers are left alone. Core-only
`init` never inspects or rewrites Rust-owned sections.

A requested ecosystem with a different locked template revision conflicts and
requires a supported migration. `init` does not silently upgrade templates.

## Lock format and repeat runs

`.folio.lock` is TOML with `schema_version = 1`. Known tables are `ecosystems`,
`files` and `sections`; write no tool pins in this slice. Preserve unknown
keys/tables and formatting through `toml_edit`. Reject malformed known fields
or unsupported schema versions. Paths are normalized relative slash-separated
names without `.` or `..` components.

Example records, with real hashes for `# demo\n` and the LF section above:

```toml
schema_version = 1

[ecosystems.repofolio]
source = "builtin"
revision = 1

[ecosystems.rust]
source = "builtin"
revision = 1
seed = { name = "demo", kind = "bin" }

[files."README.md"]
ecosystem = "repofolio"
generated_sha256 = "bc70e26f40b8816eb177813dda1f5f529a27a4641d45aa19cae2348a8c6a5fe9"

[sections.".gitignore"."folio:rust"]
ecosystem = "rust"
generated_sha256 = "c7e3c39dc8873a805fea7b91d0145ee5af1e3e5a1d37c3c6adda7b57e8a6d62b"
newline = "lf"
```

`revision` identifies immutable bundled template content, independently of the
ecosystem definition format and Folio executable version. Template changes
require a new revision. `seed` is absent for adopted workspaces. Whole-file
records are keyed by path; section records by path then section identifier.

Registration is additive: merge core and the explicitly requested ecosystem.
Plain `init` preserves Rust and all other existing ecosystem records without
repairing their files. Absence of a flag never means removal. Unknown ecosystem
records remain untouched and are not loaded or executed.

`files` hashes describe the last bytes actually generated by Folio, not current
user bytes or the newest template. Preserved user files gain no record; edits
to generated files neither update their baseline nor authorize replacement.
Record a new baseline only for a real write. Section ownership is separate
from whole-file history. Never record a self-hash for `.folio.lock`.

No-op runs preserve lock bytes exactly. Store no timestamps or run IDs. A
successful repeat with the same selections has no effects. Missing ordinary
files may be recreated with a visible plan; Cargo seed files and missing owned
sections are not silently repaired.

## Plan format

Preview JSON has `schema_version: 1`, `status: "planned"`, `exit_code: 0`,
`plan_id`, `plan`, and `diagnostics: []`. The `plan` object contains:

| Field | Required value/meaning |
| --- | --- |
| `schema_version` | Integer `1`. |
| `command` | `"init"`. |
| `root` | Canonical absolute UTF-8 destination; binds the plan to this location. |
| `options` | `ecosystem`, `name`, `project_version`, `crate_name`, `crate_kind`, each string or null. Excludes execution/output flags. |
| `inputs` | Path-sorted observations of root, consulted files/parents and absent alternatives/seed paths. |
| `preserved` | Path-sorted `{path, reason}` objects. |
| `effects` | Ordered directory creations and file writes, including the final lock write. |

An input has `path` (`.` names root), `kind` (`missing`, `directory`, `file`),
`sha256`, `bytes`, `unix_mode`, and `readonly`. Hash/length are null except for
files; permission fields are null for missing paths. `unix_mode` is null on
Windows. Fingerprint preserved files and absent manifest/formatter alternatives
as well as modified files. Only consulted paths are bound; unrelated edits do
not invalidate approval.

Effects contain consecutive `index`, `path`, `operation` (`mkdir`, `create`,
`replace`), `before`, `after`, and `content`. Before/after states use input fields
excluding `path`. Content is exact UTF-8 text for files, null for directories.
Digests are lowercase SHA-256 over UTF-8 bytes; lengths count bytes, not chars.
Example Unix file effect:

```json
{
  "index": 0,
  "path": "README.md",
  "operation": "create",
  "before": {"kind": "missing", "sha256": null, "bytes": null, "unix_mode": null, "readonly": null},
  "after": {"kind": "file", "sha256": "bc70e26f40b8816eb177813dda1f5f529a27a4641d45aa19cae2348a8c6a5fe9", "bytes": 7, "unix_mode": 420, "readonly": false},
  "content": "# demo\n"
}
```

Order directory creations by depth then path, ordinary file writes by path,
and the lock last. New Unix directories/files have explicit 0755/0644 modes
(decimal 493/420). Windows outputs have null Unix modes and writable attributes.
Replacements preserve original permissions, included in before/after states.
This slice emits no executable scripts.

For `plan_id`, recursively sort the plan object's keys lexicographically,
preserve array order, serialize with compact `serde_json` JSON without a
trailing newline, and SHA-256 those bytes. Use integer JSON numbers only.
Reject non-UTF-8 path names instead of serializing lossily. Pin a complete plan
and an independently computed ID in implementation tests.

Human preview renders this same plan and ID. To apply a reviewed preview,
repeat its input options against the same destination and replace `--dry-run`
with `--expect-plan <id>`. Recompute and compare before writes. No arbitrary
saved-plan JSON is accepted. A normal invocation without `--expect-plan`
computes and applies the current plan; the library still revalidates every
observation before mutation.

## Apply and failure results

Preflight the complete plan before mutation; known conflicts never cause
partial writes. Create directories explicitly. Recheck destinations before
each effect, use exclusive creation for new files and same-directory temporary
files plus rename for replacements, then verify bytes/permissions. Stop on the
first failure. Write the lock only after other effects verify; verify it too.
Rechecks account for prior verified effects from this run: a directory the
plan just created is expected to exist, rather than treated as external drift.

No multi-file transaction is promised. I/O failure can leave a directory,
partial new file or completed replacement. Do not delete project files to
simulate rollback. Clean up temporary files where possible and report leftovers.
Concurrent hostile filesystem mutation is outside the contract; observed input
changes stop further work.

Apply envelopes have `schema_version`, `status` (`applied` or `failed`),
`exit_code`, `plan_id`, `plan`, `results`, `temporary_paths`, and `diagnostics`.
Every effect has a result with `index`, `path`, `status` (`verified`, `failed`,
`not_attempted`), and `observed` (state fields, or null if unreadable/unattempted).
An unreadable failed effect is not labelled untouched. `temporary_paths` lists
known leftover temporary files and is empty on success. All effects must verify
for success, including the final lock write.
Result observations may additionally use kind `symlink` or `other`, with null
hash/length, to report a conflicting filesystem object found during execution;
neither kind is allowed as an input to a valid plan.

Before a plan exists, use null plan/ID and empty result/temp lists. Example:

```json
{
  "schema_version": 1,
  "status": "failed",
  "exit_code": 1,
  "plan_id": null,
  "plan": null,
  "results": [],
  "temporary_paths": [],
  "diagnostics": [{
    "code": "FOLIO-202",
    "severity": "error",
    "path": "crates/demo",
    "message": "Cannot create a Rust workspace: the requested member path already exists."
  }]
}
```

Register these error-severity codes in the shared registry:

| Code | Exit | Condition |
| --- | --- | --- |
| `FOLIO-201` | 2 | Invalid options or malformed/invalid input data. |
| `FOLIO-202` | 1 | Ownership, path, layout, revision or identity conflict. |
| `FOLIO-203` | 1 | Expected plan mismatch or changed observed inputs. |
| `FOLIO-204` | 2 | Filesystem or rendering operation failed. |
| `FOLIO-205` | 2 | Written bytes/permissions differ from the planned effect. |

Diagnostics contain `code`, `severity`, nullable relative `path`, and `message`.
Structured stdout is one JSON document on non-help init paths, including CLI
argument errors when `--format json` was requested. The existing check report
contract is unchanged.

A failed apply leaves the old lock or no lock unless the final lock write was
attempted; results distinguish those states. Retry requires a fresh preview.
Do not infer ownership of leftover files or resume an incomplete Cargo seed.
Report files needing inspection. Repair/removal or adoption of a completed
workspace is a separate user action, not automatic rollback.

## Acceptance and review closure

Implementation tests must establish:

1. Plain init creates no Cargo/Rust/CI/hook files, even with Cargo detected.
   Core reinitialization preserves all existing ecosystem registrations.
2. Both explicitly chosen Rust seed types build offline with `--locked` and
   inherit the chosen version. Missing crate flags fail without writes.
3. Seed collisions reject all changes; unrelated paths survive. Adoption
   preserves Cargo/source and each supported project manifest format.
4. Unmanaged configs remain byte-identical; a Git attribute evaluation verifies
   that an existing user override still applies. Edited owned sections conflict.
5. User edits do not update file baselines. Core then Rust then core retains
   both registrations. Unknown lock tables/comments survive; repeats are no-ops.
6. Preview writes nothing; guarded apply produces exactly the planned bytes and
   permissions. Alternate-file creation, changed inputs and stale IDs reject
   before writes. Symlinks and file/directory collisions are covered.
7. Inject I/O failure after an earlier effect: partial state is reported, later
   effects remain unattempted, and the lock is not prematurely committed.
8. JSON success, argument errors, conflicts and partial failures parse as one
   document; new diagnostic codes appear in `folio registry`.

Tests may invoke Cargo/Git on temporary fixtures; runtime init may not. Run
workspace tests, clippy with warnings denied and fmt checks. Dogfood check on
Folio and git-std; report remaining findings without claiming M1 completion.

| Review finding | Resolution |
| --- | --- |
| Occupied new-workspace paths | Whole-seed preflight; conflicts before writes. |
| Lost ecosystem registration | Additive merge; omitted flags never remove registrations. |
| Appended settings override user behavior | Preserve unmanaged configuration; no gitattributes updates. |
| Temporary Cargo hook contract | Defer generation; retain agreed Folio recipe contract. |
| Vague lock/plan/failure format | Defined hashes, ownership, encoding, ordering and per-effect results. |
| Implicit application template | Require explicit crate name and bin/lib choice. |
| Implicit GitHub provider | Defer CI; future provider choice must be explicit. |
