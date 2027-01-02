# Reduced Repofolio convention and a thin folio — draft

Status: **draft, working memory**. Started on 2026-12-31 and updated on
2027-01-01 from a discussion with the maintainer. Each section says whether its
content was agreed in that discussion or is only proposed. Nothing here is
implemented. The review in "Review of what to drop" is **complete**: all 16
elements have a decision. See "How to resume" at the end for what remains.

## Why

The [review of the standard](2026-12-30-repofolio-standard-review/README.md)
found that the standard is too broad to verify, and that the folio roadmap had
grown into a test and installation platform. The direction discussed is a short
layout convention and a thin folio that is complete for a small, closed set of
features.

## Direction

Agreed in the discussion:

1. **Follow the established usage of each ecosystem.** The convention takes
   the most established directory name of each ecosystem and, when no
   directory name is established, the term that the ecosystem uses. Reworded
   on 2027-01-01 after the verification of the sources: the earlier text said
   that the convention does not invent names, which `modules/` did not meet.
2. **The convention is about layout.** It states where the code of each
   ecosystem lives in a repository that holds several ecosystems.
3. **No task file for a supported language.** In a repository of a supported
   ecosystem, `folio build`, `folio test` and the other standard verbs work
   with no file to write. This is the main value of folio over `just`.
4. **The override file stays.** Its form is a TOML table in `folio.toml`
   (agreed on 2027-01-01; the earlier name was Foliofile). It replaces a default command, extends one, or
   adds a command that folio does not know.
5. **folio is self-sufficient.** folio runs the Foliofile with its own runner,
   so a repository needs no other task tool. Agreed on 2027-01-01, in place of
   the earlier proposal to run the file with `just`.
6. **Ecosystems are data, with an embedded default.** The code of folio names
   no ecosystem. The definitions come from the convention; folio prefers a
   definition in the repository and otherwise uses the one compiled into the
   binary. Agreed on 2027-01-01 (open question 7).
7. **Closed and scoped features.** The code stays small because each feature
   has a fixed scope and is finished without known bugs, not because features
   are handed to other tools.

Proposed by the maintainer, not yet detailed:

8. **Skills as a plugin.** The scaffolding and migration procedures are skills,
   published as a plugin (built with `upskill pack`), so that an agent applies
   the convention.
9. **The convention repository hosts the templates and the configuration.**
   Proposed on 2027-01-01. CI rules and `init` are matters of the convention.
   Templates and skills handle them: the convention repository holds the
   templates and the configuration that `folio init` and `folio add` apply,
   and that the skills use. `driftsys/repofolio` already has this form for
   three ecosystems: `ecosystems/rust/`, `ecosystems/android/` and
   `ecosystems/aosp/` each hold a `folio.ecosystem.toml`, a `templates/`
   directory and a `sections/` directory. These are empty scaffolds (checked
   on 2027-01-01): the two directories hold no file, and the
   `folio.ecosystem.toml` of Rust holds only a name and a version. The default
   commands of `folio build` and the other verbs are not templates: they are
   the `[commands]` table of the same `folio.ecosystem.toml`, which folio reads
   at each run and which writes no file in the repository (direction 3). How
   folio obtains the definitions is agreed (direction 6); the templates
   follow the same rule (open question 2).

## Ecosystem directories

Agreed in the discussion.

| Directory | Ecosystem | Root file | Follows |
| --- | --- | --- | --- |
| `crates/` | Rust (Cargo) | `Cargo.toml` with `[workspace]` | The common Cargo workspace usage |
| `modules/` | Gradle (Kotlin, Java, Android) | `settings.gradle.kts` | The Gradle and Android term "module"; no directory name is established |
| `packages/` | Node and Deno | `package.json` or `deno.json` with workspaces | The npm, pnpm, yarn and Deno workspace usage |
| `libs/` | C and C++ | Build-system file (for example `CMakeLists.txt`) | The Pitchfork Layout |

- Node and Deno share `packages/`.
- Each ecosystem keeps its own workspace mechanism. The convention fixes only
  the directory name and the root file.
- A C or C++ library lives in `libs/<name>/`. As in Pitchfork, its sources
  are in `libs/<name>/src/`; when public headers are separated from the
  sources they are in `libs/<name>/include/`, under a path that follows the
  namespace of the component. `libs/<name>/include/<name>/` is one such form.
- The four names do not have the same support: `crates/` is recommended by
  the Cargo book, `packages/` is the name in the official examples of npm,
  pnpm, Yarn and Deno, `libs/` comes from a third-party specification, and
  `modules/` takes the term of Gradle and Android because no directory name
  is established there.
- A Gradle repository may keep the module types of the Android modularization
  guide inside the directory: `modules/app/`, `modules/core/<name>/`,
  `modules/feature/<name>/`.
- This changes one rule of the current standard: C and C++ move from
  `modules/` to `libs/`, and `modules/` goes to Gradle.

### Verification of the sources

Checked on 2027-01-01 against the documentation sources in the official
repositories (rendered pages were not read; the Android quote came through a
search, not a direct read). Result for each row of the table:

- **`crates/`: confirmed.** The Cargo book recommends it in a tip: "Keep all
  member packages in a flat directory (commonly `crates/`) and use a glob
  pattern for the `members` field". rust-analyzer, ripgrep and bevy use it.
  Source: `doc/book/src/reference/workspaces.md` in `rust-lang/cargo`.
- **`packages/`: confirmed as the name used in examples; no tool prescribes
  it.** The npm, pnpm and Yarn workspace documentation all use `packages/` in
  examples. The Deno documentation uses `packages/` in some examples and
  accepts a root `package.json` with `workspaces`.
- **`libs/`: confirmed, with two corrections.** Pitchfork defines `libs/` as
  the "Directory for main project submodules", and states that its presence
  excludes the top-level `src/` and `include/`. Correction 1: in a submodule,
  `src/` and `include/` are optional; `include/` exists only when headers are
  separated from sources, and in the merged placement the headers are in
  `src/`. Correction 2: the path under `include/` follows the namespace of the
  component (a "should"), not the library name. The bullet above on
  `libs/<name>/include/<name>/` is therefore one permitted form, not the rule
  of Pitchfork. Source: `data/spec.bs` in `vector-of-bool/pitchfork`.
- **`modules/`: the term is confirmed, the directory name is not.** Android
  and Gradle both use the word "module" for a subproject. No source read shows
  a top-level `modules/` directory as a usage: the Gradle examples and Now in
  Android use top-level `app/`, `core/` and `feature/`. The search did not
  cover every page. A `modules/` directory for Gradle is therefore a name that
  this convention introduces. **Decided on 2027-01-01: keep `modules/`**, and
  reword direction 1 so that the term of the ecosystem is used when no
  directory name is established. Rejected: no directory for Gradle, which
  mixes Gradle members with the directories of other ecosystems at the root;
  and the Android names `app/`, `core/`, `feature/` at the root, which come
  from a guide for applications and do not fit a library or a Kotlin project
  with no application.

Rule that a tool can check, per ecosystem: when the root file exists, every
workspace member that it lists is under the directory of that ecosystem.

## The thin folio

Proposed, except where marked agreed above.

- **Detect** the ecosystems of a repository from their root files.
- **Map** each standard verb (`fmt`, `check`, `lint`, `test`, `bench`,
  `build`) to the native command of each ecosystem, from a data table. The
  `folio.ecosystem.toml` format already has a `[commands]` section for this.
- **`test` and `bench` have no suites, targets, timeouts or retries** (agreed
  on 2027-01-01, element 3 of the review). Each runs one native command per
  ecosystem. A repository adds the rest in the override file.
- **A verb that an ecosystem does not define** (agreed on 2027-01-01). A verb
  absent from the `[commands]` table of an ecosystem is not defined for that
  ecosystem. `folio <verb>` runs the verb in each ecosystem that defines it
  and reports the others as not defined, without a failure. If no ecosystem
  of the repository defines the verb, folio fails with a message that says how
  to add it in `folio.toml`. A repository defines a missing verb in its
  `folio.toml`. `bench` therefore needs no special rule: the Rust definition
  holds `bench = "cargo bench"`, and a definition with no benchmark command
  has no such line.
- **`bench` is not part of `all`** (agreed on 2027-01-01). `all` runs the
  verifications; a benchmark measures and is slow.
- **Run** a verb on every ecosystem, or on one with `rust::build`.
- **`all`** runs every verification, continues after a failure, and reports
  what passed, failed or was blocked. It verifies formatting without rewriting.
- **JSON output and stable codes**, in a simple form, for agents and CI.
- **`check`** verifies the convention. It exists on `main`.
- **Override file:** a TOML table of commands in `folio.toml`. Agreed on
  2027-01-01. See "Design points".
- **Shell:** folio runs each command with the `sh` of the system, as git-std
  does for hook commands. **Agreed on 2027-01-01.** On Windows this is the `sh`
  that Git installs. No shell is embedded.

The `just`-like grammar is not kept. Its specification had defects that the
review listed (an undefined `command-char` symbol, no way to pass arguments to
a dependency, two conflicting exit-code rules, managed sections with no end
marker, and two chapters that define different subsets); they no longer need a
fix. The goal of April, that every Foliofile stays a valid justfile, is
dropped; it was already lost when `rust::build` became a recipe name, because
`just` rejects `::` in a recipe name (stated in `folio-commands.md` for just
1.38; not tested again).

## Design points

| Point | Status | Content |
| --- | --- | --- |
| Shell for commands | **Agreed** | The `sh` of the system (option A). Rejected: an embedded shell (`deno_task_shell`), a large dependency that covers part of the shell syntax; and no shell at all, which forbids pipes and `&&`. |
| Form of the override file | **Agreed** | A table of commands in TOML, in the file `folio.toml`, in place of the `just`-like grammar. It has the same form as the `[commands]` table of an ecosystem definition, so folio has one mechanism. Three rules: a value is one command, or a list of commands that run in order and stop at the first failure; `folio::<verb>` in a list calls the default command; arguments after `--` go to the last command. Rejected: the `just`-like grammar, which needs its own parser, a corrected specification and the language server that element 6 set aside. Measured on 2027-01-01 in the 11 driftsys justfiles (approximate count by text patterns): 9 use dependencies between recipes, 6 use conditions or interpolation, 3 use recipe parameters; most of these recipes are the standard verbs, which become defaults. |
| File format | **Agreed for the manifest**; proposed for the rest | YAML for the organization manifest (`project.yaml` only, agreed on 2027-01-01); TOML for the files of folio (ecosystem definitions, override file); JSON for machine output. |
| prim and git-std | **Agreed** | Three independent tools with no special contract (agreed on 2027-01-01). prim is a command of the table (`fmt = "prim fmt"`), like `cargo`. folio does not call git-std; the git-std hooks call `folio fmt` and `folio check`, and version bumps are made with git-std directly, so `folio version` is dropped. The convention, not the code of folio, chooses prim and git-std: through the command table and through the files that `folio init` writes. Rejected: linking `prim-fmt` or the `standard-*` crates, which would be the only tool named in the code and would need the parts of prim that are not in `prim-fmt`; and the orchestration of pinned binaries, which needs the installer dropped in element 1. The crates `repofolio-fmt`, `repofolio-release` and `repofolio-tools` hold 2 lines each and are to remove. Lost: one coherent release of the three tools, diagnostics unified under `FOLIO-` codes, and the use by folio of the effect plans and conformance tests built in prim and git-std. |
| Language | Proposed | Rust stays. |

Sketch of `folio.toml` (key names not defined yet):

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
- If the proposal "prim and git-std" of the table above is agreed, the contracts built in prim and git-std for the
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
| 1 | Tool installer and version lock (`folio tools`, pins in `.folio.lock`, `doctor`) | **Decided: drop, with a debt** | It mainly corrects a drift that separate binaries create, and it is expensive. The debt: tool versions are not locked (see "Debts"). Dropped with it on 2027-01-01, because they depend on the installer: `folio bundle`, the tools mirror (`FOLIO_TOOLS_MIRROR`) and cosign verification in `folio tools`. |
| 2 | Override file run by folio itself | **Decided: keep** | folio must be self-sufficient. folio runs the commands with the `sh` of the system. The form is a TOML table in `folio.toml`: see "Design points". |
| 3 | Test suites and targets (`--unit`, `--spec`, `--target`, emulator lifecycle, timeouts, retries) | **Decided: drop, keep plain `test` and `bench`** | Very expensive; it turns folio into a test platform. folio still runs tests and benchmarks: `test` and `bench` are standard verbs that run the native command of each ecosystem, and the override file adds what a repository needs beyond that (a suite, a device, a timeout). |
| 4 | JUnit and TAP reports | **Decided: drop from folio** | After element 3, folio knows one result per verb and ecosystem, not one per test. folio generates no JUnit file and no TAP output; JSON is the only machine format of folio. The native test runners write JUnit files, and the override file configures the runner when needed. A CI rule on publishing these files was first agreed, then set aside with every CI rule (element 13). |
| 5 | MCP server and `explain` | **Decided: set aside, both** | A skill in a plugin is better suited to enforce the workflow and the usage (direction 8). An agent with a shell gets the facts from `folio check --format json`. Reconsider when a client without a shell must apply the convention. |
| 6 | Language server (LSP) | **Decided: set aside** | Its purpose was the Foliofile grammar. If the override file becomes a TOML table, a published JSON schema gives completion and validation in editors with no code in folio; publish that schema when the form of the files is decided. Reconsider only if the `just`-like grammar is kept. |
| 7 | Documentation portal (`pages`) | **Decided: drop from folio** | It assembles four external generators and has no link with the layout convention. The maintainer's view, not detailed yet: a documentation portal is a rule of the convention (where each ecosystem writes its generated documentation) plus a separate indexer tool that builds the entry page. |
| 8 | Forge check (`forge check`) | **Decided: drop** | It verifies a remote state, not a checkout, and needs network access and tokens. Reconsider as a separate tool or a skill that calls `gh`. |
| 9 | `migrate` and `self-update` | **Decided: set aside, both** | `migrate` has nothing to migrate until the reduced convention has two published versions, and a layout migration is a procedure that a skill carries (direction 8). `self-update` repeats the work of `cargo install` or a package manager. Reconsider `migrate` at the first incompatible version of the convention that affects several repositories. |
| 10 | folio driving upskill | **Decided: drop** | upskill moved to plugins and a `upskill.toml` manifest, and the integration depended on the installer dropped in element 1. The relation is reversed: upskill packs the skills of the convention, and folio knows nothing about upskill. |
| 11 | `folio init` (branch `feat/core-rust-init`, 13 commits, about 10,000 lines added, last commit 2026-09-14, not merged) | **Decided: change direction; the current `init` is too large** | The current implementation is too large and is not merged as it is. The reduced scope is agreed: `init` and `add` write only missing files and never change an existing file, with no managed sections and no lock file (open question 2). Existing repositories are adapted with a skill. The branch is kept as a source. Changed on 2027-01-02: the scaffolding has dependencies between definitions and three kinds of steps (`file`, `lines`, `run`); see "Scaffolding with dependencies and commands". |
| 12 | Security chapter of the standard | **Decided: drop** | Almost nothing in it can be checked from a checkout, and its trigger (`category = "prebuilts"`) is not defined in the schema. Reconsider as a separate document, with defined evidence for each rule, when a project must prove its supply chain to a third party. |
| 13 | CI stage rules and repository roles | **Decided: drop the stages and the roles; set aside every CI rule** | The stage order contradicts itself, and the roles served only to trigger the security chapter. The maintainer set aside every CI rule on 2027-01-01, for the moment: the convention has no CI chapter. Proposed by the assistant and not retained for now: three recommendations (CI runs `folio all`; CI publishes the native JUnit reports; CI runs no other verification than `folio all`), delivered as one pipeline template per forge. |
| 14 | `model/` layer and code generation | **Decided: set aside** | The maintainer first kept `model/` as a matter of the convention, then set the chapter aside on 2027-01-01, for the moment: the convention has no `model/` chapter and folio has no code-generation feature. Proposed by the assistant and not retained for now: keep only the directory name and the rule that generated code is not edited by hand, without `scripts/codegen/` and `.codegen-checksum`. Reconsider at the first project that shares an interface between two ecosystems. |
| 15 | Appendices: C-Certified, Android, AOSP | **Decided: drop the three appendices from the text** | The C-Certified appendix is over-specified and conflicts with the command model. Android is a case of the Gradle row of "Ecosystem directories". The existing `ecosystems/android/` and `ecosystems/aosp/` directories of `driftsys/repofolio` stay in place until direction 9 is detailed; with direction 9 an ecosystem returns as a directory of templates. |
| 16 | `runw`, and three manifest formats | **Decided: drop `runw`; `project.yaml` is the only manifest format** | `runw` has no function when folio is the runner. The manifest is `project.yaml` only, because MarkSpec reads only that file and validates it strictly (see open question 3). This replaces the earlier recommendation of `project.toml`. |

## Debts

**Decided on 2027-01-02 for the tool versions:** keep the minimum version for
now, and use mise when a repository needs it. folio knows neither git-std nor
any other tool; the choice of tools stays in the templates of the convention
and in each repository. The debt stays open: tool versions are not locked.

- The minimum version is the current model: the `bootstrap` script names a
  minimum version and installs the latest release when the installed version
  is lower. `git std init` writes this script and records its own version in
  it (`crates/git-std/src/cli/init/bootstrap.rs`), so the convention has no
  competing template for `bootstrap`.
- Neither git-std nor prim can select a version per repository or keep
  several versions side by side (searched in both checkouts on 2027-01-02).
  git-std has a self-update command; none was found in prim.
- A minimum version is an honest requirement for git-std. It is fragile for
  prim: a formatter release that changes a rule makes the CI of every
  repository fail with no change in the repository.
- Condition to adopt mise in a repository: a prim format change that breaks
  repositories that cannot be updated together, or a project outside driftsys
  that needs a stable CI. The trial below shows that mise works with the
  releases of both tools.
- With mise, the version that a command gets depends on how the command is
  started: a shell with mise activated gets the version of the repository; a
  git hook, an editor or a CI job gets it only through `mise exec` or the
  shims (read in the mise documentation on 2027-01-02).
- Rejected: Nix. It locks the whole dependency closure and always applies its
  lock, but each tool needs a Nix package, the installation is heavy, and it
  has no native Windows support (from the assistant's knowledge, not
  verified).

The notes below are the material for this decision.


- **Tool versions are not locked.** Today the CI of git-std, prim and upskill
  installs `just`, prim and git-std with no version. Options noted: lock
  nothing; lock in a CI image or a shared action; lock per repository with a
  tool manager.
- **Proposed by the maintainer on 2027-01-01, not detailed:** the templates
  may carry the installation of tools. `folio init` and `folio add` write
  files that install or declare the tools of the convention, so the
  convention, not the code of folio, chooses prim and git-std. This can hold
  the version lock: the written file names a version for each tool. Points
  raised by the assistant, not agreed: the file must name a version and a
  checksum, because the review found that `bootstrap` and `runw` installed
  software with neither (finding 2); a configuration file of an existing tool
  manager meets this with less text than an installation script; folio writes
  the file and does not run the installation; and a file already created is
  never updated by folio (rule 1 of `init`), so a later version change is made
  by hand, by a skill or by a dependency-update tool.
- **Form of the tools file, asked by the maintainer on 2027-01-01, not
  decided:** a `bootstrap` script at the root of the repository, written from
  a template. Facts checked on that date: 9 of 12 driftsys repositories
  already have a `bootstrap` script of 34 to 138 lines (ci, dock, git-std,
  markspec, metapowers, prim, repofolio, schemas, upskill); dashscene, folio
  and refhub have none. The git-std copy names a minimum version
  (`MIN_VERSION`), installs the latest release when the installed version is
  lower, and verifies the download against the checksum file of that release.
  Two weaknesses: a minimum is not a lock, because two machines can install
  different versions; and the checksum comes from the same release as the
  binary, so it detects a corrupted download, not a replaced release. The
  git-std and prim copies differ by 15 diff lines, so about 100 lines are
  repeated in each repository.
- **Alternative to the `bootstrap` script: the file of a tool manager.**
  Compared on 2027-01-01 from the official documentation; nothing was run.
  Five criteria: an exact version per tool; a checksum per platform in a lock
  file that a tool generates; the same file locally and in CI; automatic
  update proposals; installation from the GitHub releases of any repository.
  - mise (`mise.toml`, `mise.lock`): meets the five. A tool is declared as
    `"github:OWNER/tool" = "1.2.3"`; `mise lock` writes the URL and the
    checksum per platform; CI runs `mise install --locked`. Renovate updates
    both files; Dependabot does not support mise. CI on GitHub uses
    `jdx/mise-action`; on GitLab mise is installed by the job. Windows is
    supported.
  - aqua (`aqua.yaml`, `aqua-checksums.json`): meets the five, with more
    files: a repository outside the standard registry needs a local
    `registry.yaml` and a policy file, and the checksum update on a Renovate
    pull request needs a separate workflow.
  - cargo-binstall: an exact version, but no lock per platform and no
    declarative file found; it resolves crates, not arbitrary release assets.
  - Nix or devbox: a reproducible environment with a lock, at the cost of
    installing Nix and packaging each binary.
  - No driftsys repository has a `mise.toml` or a `.tool-versions` file today.
  - Recommended by the assistant, not decided: `folio init` writes a
    `mise.toml` with exact versions, the repository commits `mise.lock`, and
    `bootstrap` becomes a short script that checks that mise is present and
    runs `mise install --locked`. Cost: mise is a third-party dependency for
    every contributor and every CI job, and it must itself be installed.
- **Trial of mise on 2027-01-02, in a temporary directory, with git-std
  0.14.0 and prim 0.11.1.** Result: it works. mise 2027.1.0 on macOS arm64,
  with no GitHub token.
  - The `github:driftsys/git-std` and `github:driftsys/prim` entries needed no
    adaptation; mise recognized the release archives of both tools.
  - `mise install` installed both tools and wrote `mise.lock` with a checksum
    and a URL for seven platforms (Linux arm64 and x64, each also as musl;
    macOS arm64 and x64; Windows x64). The checksums match the `.sha256` files
    of the releases.
  - `mise install --locked` reinstalled the same versions (5.7 s with empty
    caches). With a version in `mise.toml` that the lock does not hold, it
    exits 1. With one corrupted checksum in the lock, it exits 1 with a
    checksum mismatch.
  - Without `--locked` the lock is not enforced: `mise exec` installed the
    other version, rewrote `mise.lock` and exited 0. CI must therefore use
    `--locked` (or `MISE_LOCKED=1`; not tested with `exec`).
  - Not tested: Linux and Windows machines, GitLab CI, Renovate, and whether a
    locked install verifies the attestations again or only the checksum.
  - mise contacted `mise-versions.jdx.dev`, a service of the mise project, for
    release metadata.
- **Several definitions that each add tools.** Asked by the maintainer on
  2027-01-02. `folio init` and each `folio add` may need tools, and rule 1 of
  `init` forbids changing a file that exists. Proposed by the assistant, not
  decided: each definition writes its own fragment file, and no definition
  edits a shared file. mise supports this (read in its documentation on
  2027-01-02, not tested): it loads `.config/mise/conf.d/*.toml` in
  alphabetical order, and the files of a `conf.d/` directory share one
  lockfile in the parent directory. The core templates would write
  `.config/mise/conf.d/core.toml` and the Rust definition
  `.config/mise/conf.d/rust.toml`. Rejected by the assistant: an
  initialization script in the definition that folio runs, because folio would
  then run third-party code during `init`, which is no longer offline and no
  longer limited to writing missing files. Where a target tool has no fragment
  directory (for example `.gitignore`), folio prints the lines to add.

## Scaffolding with dependencies and commands

**Required by the maintainer on 2027-01-02.** The scaffolding must apply
commands and have dependencies. Example: the Rust definition depends on a
common base that sets up git-std, `.gitignore` and prim, and adds only its own
difference.

This changes two rules agreed on 2027-01-01 (open question 2): `init` and
`add` run commands, and they add content to a file that exists.

**Agreed on 2027-01-02:** folio has a small scaffolding engine with
dependencies between definitions and three kinds of steps. Rejected: reusing
an existing tool, because none meets the requirements together (see "Existing
tools"). The key names of the example are not defined.

- A definition names the definitions that it requires. `folio add rust`
  applies `core` first when `core` is not applied.
- A definition lists ordered steps of three kinds, and no other kind:
  - `file`: write a file from a template when the file is absent.
  - `lines`: add to a text file the lines that it does not hold yet (for
    example `target/` in `.gitignore`). Existing lines are never changed or
    removed.
  - `run`: run a command with `sh`, with a guard that names a file that the
    command creates; the step is skipped when that file exists.
- Each step is safe to repeat because of its own guard, so there is no lock
  file and no managed section.
- `--dry-run` lists the files, the lines and the commands.
- folio still names no tool: `git std init` is data of the `core` definition.
- For a definition brought by `folio add <link>`, folio copies the definition
  and runs its commands only after an explicit confirmation.
- Out of scope: conditions, variables other than the fields of the manifest,
  merging structured files (TOML, YAML, JSON), undoing a step, and propagating
  an update of a template to a file already created.
- A step reports one of three results: already done, done, or failed. The
  guard of `run` follows `creates` of Ansible.
- The list of step kinds is closed at three.

### Existing tools, compared on 2027-01-02

Compared from the documentation and, for ffizer, partly from the source;
nothing was run, and the search was not exhaustive. Six requirements:
dependencies between templates with ordered application; adding missing lines
to an existing file, safely repeated; commands as steps with a guard; safe
re-application; no Python or Node runtime on the machine of the user;
templates from a local path or a git URL.

No tool meets the six.

- **Ansible** meets the first four and the last: role `dependencies`,
  `lineinfile`, and `command` with `creates`. It needs Python and has no
  native Windows control node. It confirms that the model of three step kinds
  is proven.
- **ffizer** (Rust, a binary and a library) is the closest with no runtime. A
  template can import others. Gaps: no step that adds missing lines; scripts
  have no guard, and a failing script only logs a warning; the scripts of the
  root template run before those of an imported template, which breaks "apply
  the base first"; an existing file that differs prompts the user.
- **copier** (Python) has commands with a condition and a three-way merge on
  update, but no dependency between templates and no step that adds lines.
- **cargo-generate** and **kickstart** (Rust) have hooks but no composition,
  and they fail on, or overwrite, existing files.
- **moon** code generation has template `extends` but no command step.
- **chezmoi** (Go) has a modify step and a run-once step but no composition.
- **Yeoman** and **projen** need Node; projen owns and regenerates the files.

## Found on 2027-01-02, not decided

- **`folio registry --format json` exists on `main`.** It was added for the
  tool contract of the earlier plan. It was not one of the 16 elements.
- **Form of a command entry.** The existing `Commands` type of
  `repofolio-core` nests a verb, then a build type, then a command
  (`commands.build.debug = "cargo build"`). The examples of this draft are
  flat (`bench = "cargo bench"`). One form is to choose when the code of the
  verbs starts.
- **Four code comments cite numbered "architecture decisions" of the earlier
  `CLAUDE.md`**, in `repofolio-core/src/registry.rs`, `repofolio/src/main.rs`
  and `repofolio/tests/no_async_runtime.rs`.

## Follow-up work

- **Convert every driftsys repository to `project.yaml`.** Decided by the
  maintainer on 2027-01-01. Not started. State of the five repositories on
  that date:
  - dashscene: on `main`, clean, no other reference to `project.toml`.
  - schemas: on `main`, clean; `AGENTS.md`, `README.md` and
    `project/README.md` name `project.toml`, and the last one lists the three
    formats.
  - prim: on a feature branch, clean; no other reference to `project.toml`
    (the matches are `pyproject.toml`).
  - git-std: on `main`, clean; its code keeps the three version engines, so
    only its own manifest and its configuration change.
  - folio: on a feature branch with 2 uncommitted changes; the code and the
    tests of `repofolio-manifest` and `repofolio-core`, and `CLAUDE.md`, must
    change so that folio reads only `project.yaml`.

## Open questions

1. **Link prim or git-std as libraries?** **Decided on 2027-01-01: no**; see
   "prim and git-std" in "Design points". Facts: `prim-fmt` 0.11.1 and the
   four `standard-*` crates 0.13.0 are published on crates.io. `prim-fmt`
   holds only the formatting engine; file discovery, `.editorconfig`,
   `.primignore` and lint policy are in the `prim` program.
2. What is the reduced scope of `folio init` and `folio add`? **Agreed on
   2027-01-01.**
   - `folio init` writes the missing core files: `project.yaml`, `README.md`,
     `.gitignore`, `.gitattributes`, `.editorconfig`.
   - `folio add <ecosystem>` writes the missing files of the templates of that
     ecosystem, embedded in folio.
   - `folio add <link>` copies the external definition into the repository,
     then writes its missing files.
   - `--dry-run` on the three commands lists the files that would be created
     and the files that exist, as text or JSON.
   - Rule 1, changed on 2027-01-02: folio never changes or removes an existing
     line of a file. A `lines` step may add missing lines, and a `run` step
     may run a command (see "Scaffolding with dependencies and commands").
   - Rule 2: no managed sections and no `.folio.lock`. A second run only
     creates what is still missing.
   - Rule 3: the templates follow the rule of the definitions: embedded by
     default, with preference to the repository (direction 6).
   - Rule 4: a link is a local path or the git URL of one ecosystem directory,
     with no registry of names.
   - Lost: completing an existing file (for example adding `target/` to an
     existing `.gitignore`; folio prints the missing lines), propagating an
     update of the templates to files already created, and the guided adoption
     of an existing Cargo workspace. A skill covers these, and `folio check`
     verifies the result.
   - The branch `feat/core-rust-init` is a source, not a base to merge. Its
     planner, its apply step with partial-failure results, its managed
     sections and its lock are removed. The share of its code that can be
     reused was not measured. The reduced scope is to write as a new, short
     design.
3. Which format does the manifest keep? (Element 16.) **Decided on
   2027-01-01: `project.yaml` only.** `project.toml` and `project.json` are no
   longer manifest formats. folio reads only `project.yaml` and reports a
   `project.toml` or `project.json` at the root as an error. git-std may keep
   its three version engines: it is a generic version tool and does not check
   the convention. Five repositories are to convert (listed below). The extension is
   `.yaml`, not `.yml`: MarkSpec reads exactly `project.yaml`, and the six
   repositories that use YAML already have that name.
   Facts checked on 2027-01-01 in the local checkouts:
   - Three driftsys tools read the manifest. MarkSpec reads only
     `project.yaml` (`CONFIG_FILE_NAME` in
     `packages/markspec/core/config/mod.ts`); it parses `name`, `version`,
     `dependencies` and `references`, and rejects a key outside the
     organization schema. folio reads the three formats and prefers
     `project.toml` (`crates/repofolio-manifest/src/discover.rs`). git-std
     reads and writes the `version` field in the three formats
     (`crates/standard-version/src/project.rs`).
   - No code that reads the manifest was found in prim, upskill, dock,
     refhub, ci, metapowers or dashscene. The search covered Rust, TypeScript,
     Kotlin, Python, Go, shell and `justfile` sources only.
   - The schema is `project/v1.json` in `driftsys/schemas`.
   - Repositories with `project.yaml`: ci, dock, markspec, metapowers, refhub,
     repofolio. With `project.toml`: dashscene, folio, git-std, prim, schemas.
     None uses `project.json`.
4. Where does the convention text live? **Decided on 2027-01-01: decision
   0002 is confirmed.** `driftsys/repofolio` is merged into `driftsys/folio`,
   before any code of the reduced folio, because folio compiles the ecosystem
   definitions and the templates into its binary (directions 6 and 9). The
   `repofolio` checkout holds 11 uncommitted files with the current text of
   the standard; they were not read. Commit them or set them aside knowingly
   before the merge.
5. What happens to the existing documents? **Decided on 2027-01-01:** see
   "How to resume". `folio-plan.md` and `folio-roadmap.md` are archived, not
   corrected line by line, because they describe another tool.
6. How do `folio init` and `folio add` obtain the templates of the convention
   repository (direction 9): compiled into the folio binary, or fetched at run
   time? Linked to question 4: if the two repositories are consolidated
   (decision 0002), the templates are in the repository that builds folio.
   **Agreed on 2027-01-01: compiled into the binary, with preference to a
   copy in the repository** (questions 2 and 7).
7. Where does the knowledge of an ecosystem live at run time? **Agreed on
   2027-01-01: an embedded default, with preference to the repository.** The
   code of folio names no ecosystem. folio looks for the definition of an
   ecosystem in the repository first, then in the definitions of the
   convention that are compiled into the binary. `folio build` therefore works
   in a repository with no preparation, and a repository that wants fixed
   commands writes the definition locally. The maintainer's reason: this is
   more progressive. Rejected: folio reads only the repository, which puts a
   generated file in each repository (this weakens direction 3) and requires
   each change of the convention to be applied again to each repository. This
   also answers question 6 for the ecosystem definitions. The templates follow the same rule (agreed, question 2).
8. What does `folio add` accept? **Agreed on 2027-01-01** (see question 2):
   `folio add rust` refers to the definition embedded in folio, and
   `folio add <link>` refers to an external definition. `add <link>` copies
   the definition into the repository, and folio then reads it there
   (direction 6). folio never fetches a definition when it runs a verb, so no
   lock file is needed: the copy in the repository is the lock. A definition
   holds commands that folio runs with `sh`, so a fetched definition is
   third-party code, reviewable in the repository before any command runs. A
   link is a local path or the git URL of one ecosystem directory. Not
   decided: the directory of the repository that receives the copy.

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

The review of the 16 elements and of the open points is complete. Work agreed
on 2027-01-01, in this order; none of it is started:

1. Rewrite the repository `CLAUDE.md`, in its own pull request. It tells every
   agent to follow `folio-plan.md` and `folio-roadmap.md`, which describe the
   dropped direction, and it names `project.toml` as the manifest.
2. Deal with the 11 uncommitted files of the `driftsys/repofolio` checkout,
   then merge `driftsys/repofolio` into `driftsys/folio` (decision 0002).
3. One documentation pull request in folio: move `folio-plan.md` and
   `folio-roadmap.md` to `docs/archive/`, write a roadmap of one page (what
   the reduced folio does, in which order, and what is set aside with the
   condition to reconsider), and garden this draft into decision records with
   the `sdd-gardening` skill.
4. Convert every driftsys repository to `project.yaml` ("Follow-up work").
5. Rewrite `docs/specification/folio-commands.md` from the decisions, when the
   code of the verbs starts, not before.

Still not decided:

- The design points "prim and git-std" and "Language", and open question 1
  (link prim or git-std as libraries).
- The debt on tool versions ("Debts").
- Directions 8 and 9 are recorded as proposed by the maintainer; the decisions
  of 2027-01-01 build on them, but their details are not written.
- The directory of a repository that receives the copy of an external
  definition (open question 8).
