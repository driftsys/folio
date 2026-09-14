# Core `folio init` with optional Rust — specification

This specification covers the implemented core/Rust initialization slice. It
does not specify `folio add`, Deno, external ecosystem loading, hooks, CI,
Foliofile generation, bootstrap scripts, licensing, tool installation or tool
invocation.

## Command surface

`folio init [PATH]` initializes core project files. `PATH` defaults to the
current directory. The command accepts `--name`, `--project-version`,
`--ecosystem rust`, `--crate-name`, `--crate-kind bin|lib`, `--dry-run`,
`--expect-plan <sha256>` and `--format human|json`.

The command shall remain synchronous and offline and shall invoke no external
program. Core initialization shall neither create nor adopt Cargo content merely
because Cargo files are present. Rust behavior shall run only when the caller
selects `--ecosystem rust`.

`--crate-name` and `--crate-kind` shall require one another and explicit Rust
selection. `--dry-run` shall conflict with `--expect-plan`. Unsupported
ecosystems, unsupported crate kinds and invalid flag relationships shall be
usage errors. When JSON output was requested, non-help init failures shall be
one structured JSON document; help and version output shall retain Clap's normal
behavior.

## Project identity and destination

The destination may be an existing directory or an absent directory whose
parent exists. Preview shall not create it. Folio shall bind plans to a
canonical absolute UTF-8 destination and reject destination, intermediate and
effect-path symlinks, non-UTF-8 paths, traversal and incompatible filesystem
objects.

When exactly one supported project manifest exists, Folio shall preserve its
bytes and use its validated identity. TOML, YAML and JSON project manifests are
supported. Multiple manifests, invalid manifests and explicit identity values
that disagree with an existing manifest shall fail before writes.

Without a project manifest, `--name` is required. The default version is
`0.1.0`; explicit `--project-version` takes precedence, followed during Rust
selection by a literal `[workspace.package].version`, then a literal root
`[package].version`. Existing Cargo versions shall not be rewritten.

## Core files

Every invocation shall initialize the core layer. When absent, it may create
`project.toml`, `README.md`, `.gitignore`, `.gitattributes`, `.editorconfig` and
`.folio.lock`. Existing ordinary files are user data and shall be preserved.
Existing ecosystem registrations and unknown lock content shall survive an
additive lock update. A repeated invocation with unchanged selections shall be
a no-op and shall preserve lock bytes exactly.

The command shall not claim that its generated repository is fully compliant;
`folio check` may continue to report files outside this slice.

## Rust creation and adoption

When Rust is selected and root `Cargo.toml` contains a parseable `[workspace]`
table, Folio shall adopt the workspace. Adoption shall preserve Cargo files and
source and shall not create a missing `Cargo.lock`. A standalone root package or
malformed workspace shall conflict because layout migration and repair are
outside this slice.

When Rust is selected and root `Cargo.toml` is absent, both crate flags are
required. Folio shall create a virtual resolver-2 Cargo workspace with exactly
one member at `crates/<crate-name>`, edition 2021, the selected project version,
an empty dependency list and a dependency-free lockfile. A binary member shall
contain `src/main.rs`; a library member shall contain `src/lib.rs`. Both forms
shall build and test offline with `--locked`.

New crate names shall match `[a-z][a-z0-9_-]*` and shall exclude the pinned Rust
keyword, Cargo-reserved and Windows device basenames. Before creating a Rust
seed, every required Cargo and member path shall be absent. Any occupied seed
path shall reject the whole operation before core or Rust writes. Unrelated
files and unrelated crate directories may remain.

The lock shall record a successfully created seed's name and kind. A repeat may
supply matching crate flags without regenerating user-edited Cargo or source
files. Different flags, or crate flags for an adopted workspace without a seed
record, shall conflict.

Rust selection shall create `rustfmt.toml` only if neither supported formatter
filename exists. It shall never create CI or hooks. Rust's managed `.gitignore`
section is:

```text
# BEGIN folio:rust
/target/
# END folio:rust
```

Folio may introduce that section only in an absent `.gitignore` or in bytes it
still owns as a core-generated file. Rewriting an existing section requires an
exact lock ownership record and unchanged markers, newline convention and body.
Markers without ownership never grant permission. Missing, edited, malformed or
duplicated owned sections shall conflict before writes.

## Preview and apply contract

Every invocation shall first build a complete deterministic plan. Dry-run shall
emit the plan without changing the filesystem. The plan shall contain schema
version 1, command `init`, canonical root, normalized semantic options,
path-sorted input observations, path-sorted preservation records and ordered
effects. Effect order is directories by depth and path, ordinary files by path,
then `.folio.lock` last.

Input and effect states shall report kind, lowercase SHA-256, byte count and
platform permission data where applicable. New Unix directories and files use
`0755` and `0644`; replacement writes preserve permissions. Windows states use
null Unix modes and writable attributes.

`plan_id` shall be SHA-256 over compact JSON for the plan after recursively
sorting object keys while preserving array order. Applying with `--expect-plan`
shall recompute the plan from the same command inputs and reject a different ID
before mutation. Applying without an expected ID shall still validate the plan
and all observations.

Folio shall preflight known conflicts before the first effect, recheck before
each effect, write replacements through same-directory temporary files and
verify each effect. The lock write shall be last. A failure may leave verified
earlier effects; the result shall label every effect `verified`, `failed` or
`not_attempted`, report observable partial state and list temporary paths that
could not be cleaned up. Folio shall not remove project files as rollback.

## Diagnostics

Init shall use the shared registry entries below. Every diagnostic contains its
code, error severity, nullable repository-relative path and message.

| Code | Exit | Meaning |
| --- | ---: | --- |
| `FOLIO-201` | 2 | Invalid options or malformed input data. |
| `FOLIO-202` | 1 | Ownership, path, layout, revision or identity conflict. |
| `FOLIO-203` | 1 | Expected plan mismatch or changed observed inputs. |
| `FOLIO-204` | 2 | Filesystem or rendering operation failed. |
| `FOLIO-205` | 2 | Written bytes or permissions differ from the plan. |

The complete wire shapes and component responsibilities are described in the
[as-built design](../design/folio-init.md). The shared catalogue is documented
in the [registry specification](folio-registry.md).
