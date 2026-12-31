# Reduced Repofolio convention — draft

Status: **draft, working memory**. Written on 2026-12-31 from a discussion with
the maintainer. Each section says whether its content was agreed in that
discussion or is only proposed. Nothing here is implemented.

## Why

The [review of the standard](2026-12-30-repofolio-standard-review/README.md)
found that the standard is too broad to verify, and that most of the planned
folio features repeat what `just`, prim and git-std already do. The direction
discussed is to keep a short convention, a way to start a repository from it,
and a small checker.

## Principles

Agreed in the discussion:

1. **Follow the established usage of each ecosystem.** The convention takes
   the directory names that each ecosystem already uses. It does not invent
   names. A repository that follows the usage of its ecosystem is then close to
   conforming without moving files.
2. **The convention is about layout.** It states where the code of each
   ecosystem lives in a repository that holds several ecosystems.

Proposed:

3. **Only rules that a tool can check.** A rule that cannot be checked from a
   checkout is not part of the convention.

## Ecosystem directories

Agreed in the discussion, except where a row says otherwise.

| Directory | Ecosystem | Root file | Follows |
| --- | --- | --- | --- |
| `crates/` | Rust (Cargo) | `Cargo.toml` with `[workspace]` | The common Cargo workspace usage |
| `modules/` | Gradle (Kotlin, Java, Android) | `settings.gradle.kts` | The Gradle and Android term "module" |
| `packages/` | Node and Deno | `package.json` or `deno.json` with workspaces | The npm, pnpm, yarn and Deno workspace usage |
| `libs/` | C and C++ | Build-system file (for example `CMakeLists.txt`) | The Pitchfork Layout |

- Each ecosystem keeps its own workspace mechanism. The convention fixes only
  the directory name and the root file.
- A C or C++ library lives in `libs/<name>/`, with public headers in
  `libs/<name>/include/<name>/` and sources in `libs/<name>/src/`.
- This changes one rule of the current standard: C and C++ move from
  `modules/` to `libs/`, and `modules/` goes to Gradle.
- The statements about Pitchfork and about the usage of each ecosystem were
  written from memory. Verify them against the Pitchfork document and the
  ecosystem documentation before this draft becomes a record.

Rule that a tool can check, per ecosystem: when the root file exists, every
workspace member that it lists is under the directory of that ecosystem.

## Shared directories

Proposed. The names come from the current standard; none conflicts with a
Pitchfork name.

| Directory | Level | Content |
| --- | --- | --- |
| `docs/` | Required | Specifications, design records, decisions |
| `scripts/` | Required | Scripts shared by local work and CI |
| `spec/` | Optional | Acceptance tests |
| `bench/` | Optional | Benchmarks |
| `tools/` | Optional | In-house tooling |
| `kitchen/` | Optional | Demos and prototypes |

## Core files

Proposed.

- **Keep:** the project manifest, `README.md`, `LICENSE`, `.gitignore`,
  `.gitattributes`, `.editorconfig`, and as recommended files `CHANGELOG.md`,
  `CONTRIBUTING.md` and `CODEOWNERS`.
- **Remove:** `runw` and `Foliofile`.
- **Add as recommended:** a `Justfile`.

## Tasks and tools

Proposed.

- **Tasks:** `just`, with the same recipe names in every repository: `fmt`,
  `check`, `lint`, `test` and `build`.
- **Formatting:** prim, for Markdown, JSON, YAML and TOML.
- **Commits, hooks, versions and changelog:** git-std.
- The `Justfile` and the git hooks call prim and git-std directly.

## Verification

Proposed. `folio check` verifies the convention and runs in CI. folio stops at
`check` and `init`; the later roadmap versions (tool installer, task runner,
MCP server, pages, language server) are dropped or frozen.

## Removed from the current standard

Proposed.

- The Foliofile grammar and the task runner, replaced by `just`.
- The CI stage rules, the security chapter and the repository roles, because
  almost none of their rules can be checked from a checkout.
- The model layer and the "C-Certified", Android and AOSP appendices, until a
  real project needs them.

## Open questions

1. Do Node and Deno share `packages/`, or does each get a directory?
2. Is `folio init` worth keeping, or is a template repository enough? The
   `init` branch is about 9,000 lines and is not merged. It is worth keeping
   only if a changed template must be applied again to existing repositories.
3. Where are tool versions pinned, now that folio does not install tools? For
   example in the `dock` CI images, or with a tool version manager.
4. Does the manifest keep three formats, or only `project.toml`?
5. Where does the convention text live: in this repository (decision 0002), or
   in `driftsys/repofolio`, whose current text is still uncommitted?
6. Is the folio roadmap dropped or frozen?

## Alternatives considered

- **Keep the full standard and the full folio roadmap.** Rejected in the
  discussion as a direction: the review found the standard unverifiable, and
  the roadmap rebuilds existing tools.
- **One release that ships folio, prim and git-std together.** This was the
  recommendation of the review for the full roadmap. It is not needed if folio
  stops at `check` and `init`.
- **A convention with no checker.** Not proposed: without a check in CI,
  repositories drift from the convention.
