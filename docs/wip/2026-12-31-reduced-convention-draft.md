# Reduced Repofolio convention and a thin folio — draft

Status: **draft, working memory**. Started on 2026-12-31 and updated on
2027-01-01 from a discussion with the maintainer. Each section says whether its
content was agreed in that discussion or is only proposed. Nothing here is
implemented. The review in "Review of what to drop" is **in progress**: see
"How to resume" at the end.

## Why

The [review of the standard](2026-12-30-repofolio-standard-review/README.md)
found that the standard is too broad to verify, and that the folio roadmap had
grown into a test and installation platform. The direction discussed is a short
layout convention and a thin folio that is complete for a small, closed set of
features.

## Direction

Agreed in the discussion:

1. **Follow the established usage of each ecosystem.** The convention takes
   the directory names that each ecosystem already uses and does not invent
   names.
2. **The convention is about layout.** It states where the code of each
   ecosystem lives in a repository that holds several ecosystems.
3. **No task file for a supported language.** In a repository of a supported
   ecosystem, `folio build`, `folio test` and the other standard verbs work
   with no file to write. This is the main value of folio over `just`.
4. **The Foliofile stays.** It replaces a default command, extends one, or
   adds a command that folio does not know.
5. **folio is self-sufficient.** folio runs the Foliofile with its own runner,
   so a repository needs no other task tool. Agreed on 2027-01-01, in place of
   the earlier proposal to run the file with `just`.
6. **Closed and scoped features.** The code stays small because each feature
   has a fixed scope and is finished without known bugs, not because features
   are handed to other tools.

Proposed by the maintainer, not yet detailed:

7. **Skills as a plugin.** The scaffolding and migration procedures are skills,
   published as a plugin (built with `upskill pack`), so that an agent applies
   the convention.

## Ecosystem directories

Agreed in the discussion.

| Directory | Ecosystem | Root file | Follows |
| --- | --- | --- | --- |
| `crates/` | Rust (Cargo) | `Cargo.toml` with `[workspace]` | The common Cargo workspace usage |
| `modules/` | Gradle (Kotlin, Java, Android) | `settings.gradle.kts` | The Gradle and Android term "module" |
| `packages/` | Node and Deno | `package.json` or `deno.json` with workspaces | The npm, pnpm, yarn and Deno workspace usage |
| `libs/` | C and C++ | Build-system file (for example `CMakeLists.txt`) | The Pitchfork Layout |

- Node and Deno share `packages/`.
- Each ecosystem keeps its own workspace mechanism. The convention fixes only
  the directory name and the root file.
- A C or C++ library lives in `libs/<name>/`, with public headers in
  `libs/<name>/include/<name>/` and sources in `libs/<name>/src/`.
- This changes one rule of the current standard: C and C++ move from
  `modules/` to `libs/`, and `modules/` goes to Gradle.
- The statements about Pitchfork and about the usage of each ecosystem were
  written from memory. Verify them before this draft becomes a record.

Rule that a tool can check, per ecosystem: when the root file exists, every
workspace member that it lists is under the directory of that ecosystem.

## The thin folio

Proposed, except where marked agreed above.

- **Detect** the ecosystems of a repository from their root files.
- **Map** each standard verb (`fmt`, `check`, `lint`, `test`, `build`) to the
  native command of each ecosystem, from a data table. The
  `folio.ecosystem.toml` format already has a `[commands]` section for this.
- **Run** a verb on every ecosystem, or on one with `rust::build`.
- **`all`** runs every verification, continues after a failure, and reports
  what passed, failed or was blocked. It verifies formatting without rewriting.
- **JSON output and stable codes**, in a simple form, for agents and CI.
- **`check`** verifies the convention. It exists on `main`.
- **Override file:** its form is not decided. See "Design points".
- **Shell:** folio runs each command with the `sh` of the system, as git-std
  does for hook commands. **Agreed on 2027-01-01.** On Windows this is the `sh`
  that Git installs. No shell is embedded.

If the `just`-like grammar is kept, points of its specification to fix first,
from the review: the
undefined `command-char` symbol, no way to pass arguments to a dependency, two
conflicting exit-code rules, managed sections with no end marker, and two
chapters that define different subsets.

Open design point: whether every Foliofile stays a valid justfile. That was the
goal in April. It was lost when `rust::build` became a recipe name, because
`just` rejects `::` in a recipe name (stated in `folio-commands.md` for just
1.38; not tested again).

## Design points

| Point | Status | Content |
| --- | --- | --- |
| Shell for commands | **Agreed** | The `sh` of the system (option A). Rejected: an embedded shell (`deno_task_shell`), a large dependency that covers part of the shell syntax; and no shell at all, which forbids pipes and `&&`. |
| Form of the override file | Proposed | A table of commands in TOML, in place of the `just`-like grammar. The default commands are already a `[commands]` table in `folio.ecosystem.toml`, and the command specification plans that a repository-local definition replaces a built-in one (planned, not implemented), so a grammar would repeat that mechanism. |
| File format | Proposed | TOML only for the files of folio; JSON for machine output. Before removing YAML from the project manifest, check the effect on MarkSpec, which shares that manifest. |
| prim and git-std | Proposed | Three independent tools with no special contract. prim is a command of the table (`fmt = "prim fmt"`), like `cargo`. folio does not call git-std; the git-std hooks call `folio fmt` and `folio check`. |
| Language | Proposed | Rust stays. |

Sketch of the TOML table (key names not defined yet):

```toml
[commands.rust]
test = "cargo nextest run"        # replace the default of one ecosystem

[commands]
build = ["./scripts/generate.sh", "folio::build", "./scripts/package.sh"]  # extend
deploy = "./scripts/deploy.sh"    # add
release = "just release"          # hand over to another tool
```

- `folio::build` always names the default command, so an override can call it.
- The table has no recipe parameters, no dependencies between recipes and no
  conditions. A repository that needs them calls `just` or a script.
- If this proposal is agreed, the contracts built in prim and git-std for the
  earlier orchestration plan (effect plans, conformance tests) no longer serve
  folio. An inventory of that work was offered and is not done.

## Shared directories and core files

Proposed. The names come from the current standard.

| Directory | Level | Content |
| --- | --- | --- |
| `docs/` | Required | Specifications, design records, decisions |
| `scripts/` | Required | Scripts shared by local work and CI |
| `spec/`, `bench/`, `tools/`, `kitchen/` | Optional | Acceptance tests, benchmarks, in-house tooling, demos |

- **Keep:** the project manifest, `README.md`, `LICENSE`, `.gitignore`,
  `.gitattributes`, `.editorconfig`, and as recommended files `CHANGELOG.md`,
  `CONTRIBUTING.md` and `CODEOWNERS`.
- **Remove:** `runw`.

## Review of what to drop

The maintainer reviews each element in turn, with its rationale. Status on
2027-01-01:

| # | Element | Status | Rationale or recommendation |
| --- | --- | --- | --- |
| 1 | Tool installer and version lock (`folio tools`, pins in `.folio.lock`, `doctor`) | **Decided: drop, with a debt** | It mainly corrects a drift that separate binaries create, and it is expensive. The debt: tool versions are not locked (see "Debts"). |
| 2 | Override file run by folio itself | **Decided: keep** | folio must be self-sufficient. folio runs the commands with the `sh` of the system. The form of the file is open: see "Design points". |
| 3 | Test suites and targets (`--unit`, `--spec`, `--target`, emulator lifecycle, timeouts, retries) | Pending | Recommended: drop. Very expensive; it turns folio into a test platform. |
| 4 | JUnit and TAP reports | Pending | Recommended: drop. Depends on element 3. |
| 5 | MCP server and `explain` | Pending | Recommended: later. Skills in a plugin cover the guidance. |
| 6 | Language server (LSP) | Pending | Recommended: later. |
| 7 | Documentation portal (`pages`) | Pending | Recommended: drop. |
| 8 | Forge check (`forge check`) | Pending | Recommended: drop. |
| 9 | `migrate` and `self-update` | Pending | Recommended: later. |
| 10 | folio driving upskill | Pending | Recommended: drop. upskill moved to plugins and a `upskill.toml` manifest. |
| 11 | `folio init` (branch `feat/core-rust-init`, about 9,000 lines, not merged) | Pending | Recommended: set aside. Templates and an agent cover a new repository; `init` matters for safe re-application to existing ones. |
| 12 | Security chapter of the standard | Pending | Recommended: drop. Almost nothing in it can be checked from a checkout. |
| 13 | CI stage rules and repository roles | Pending | Recommended: drop. Same reason; the stage order contradicts itself. |
| 14 | `model/` layer and code generation | Pending | Recommended: later, when a project needs it. |
| 15 | Appendices: C-Certified, Android, AOSP | Pending | Recommended: drop until a project needs them. |
| 16 | `runw`, and three manifest formats | Pending | Recommended: drop `runw`; keep `project.toml` only. |

## Debts

- **Tool versions are not locked.** Today the CI of git-std, prim and upskill
  installs `just`, prim and git-std with no version. Options noted: lock
  nothing; lock in a CI image or a shared action; lock per repository with a
  tool manager.

## Open questions

1. **Link prim or git-std as libraries?** Left open on 2027-01-01. Facts:
   `prim-fmt` 0.11.1 and the four `standard-*` crates 0.13.0 are published on
   crates.io. `prim-fmt` holds only the formatting engine; file discovery,
   `.editorconfig`, `.primignore` and lint policy are in the `prim` program.
   Linking would reverse architecture decision 1 of `folio-plan.md`.
2. Is `folio init` worth keeping, or are templates enough? (Element 11.)
3. Does the manifest keep three formats, or only `project.toml`? (Element 16.)
4. Where does the convention text live: in this repository (decision 0002), or
   in `driftsys/repofolio`, whose current text is still uncommitted?
5. What happens to `folio-plan.md` and `folio-roadmap.md` once this direction
   is decided?

## Alternatives considered

- **Keep the full standard and the full folio roadmap.** Rejected in the
  discussion as a direction: the review found the standard unverifiable, and
  the roadmap had become a platform.
- **Stop folio at `check` and `init`, and use `just` for every task.**
  Proposed on 2026-12-31 and rejected on 2027-01-01: `just` always needs a task
  file, and folio would not be self-sufficient.
- **Run the Foliofile with `just`.** Rejected on 2027-01-01 for the same
  reason. It needed almost no code, and gave folio only the exit code of
  `just`.
- **One release that ships folio, prim and git-std together.** The
  recommendation of the review for the full roadmap. Still possible; depends on
  open question 1.

## How to resume

Continue the review in "Review of what to drop" at element 3. For each element:
state what it was, why to drop it, what is lost, when to reconsider, and a
recommendation; then record the maintainer's decision in the table.
