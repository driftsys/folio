# Review of the Repofolio standard and its model — 2026-12-30

Status: **working memory**. This is the input for a later decision. Nothing in
this folder is decided or implemented.

## Summary

Two reviewers read the standard independently and reached the same two
conclusions:

1. The standard is a draft, not yet a contract. Most of its rules have no
   identifier, no version and no way to be checked, and the standard text, the
   manifest schema and the folio documents describe three different models.
2. The plan of three separately released tools (folio, prim, git-std) costs
   more than it gives while the contracts are unstable. Both reviewers
   recommend one release that ships the three binaries at versions tested
   together, so that a repository locks one version number.

## Scope and method

- **Reviewed text:** the working copy of `docs/repofolio/src/` in
  `driftsys/repofolio`, dated 2026-04-08. About 680 lines of it, and the whole
  Foliofile grammar, are **not committed**: they exist only in the maintainer's
  local checkout. The reviewers also read the bundled manifest schema
  (`crates/repofolio-manifest/schema/project-v1.json`), the ecosystem data of
  the standard, and the folio documents under `docs/specification/`,
  `docs/planning/`, `docs/decisions/` and `docs/design/`.
- **Reviewers:** Claude Fable 5.2 ([fable.md](fable.md)) and GPT 6.3 Astra at
  low effort ([astra.md](astra.md)). Each worked alone from the same brief. The
  two files are their reports, unchanged.
- **Paths in the two reports:** `review/standard/` is `docs/repofolio/src/` of
  `driftsys/repofolio`; `review/schema/` is the bundled schema; `review/folio/`
  is `docs/` of this repository.
- **Limits:** both reviewers read documents and ran nothing. Rows marked
  "checked" below are those whose quoted text the driver of the review found in
  the files afterwards. The other rows rest on the reports alone.
- **Excluded as already known:** the 12 required changes at the end of
  [folio-commands.md](../../specification/folio-commands.md); the schema
  rejecting `versioning` and `config`; the pre-commit hook line that passes no
  list of staged files.

## Consolidated findings

F and A numbers refer to the finding numbers in `fable.md` and `astra.md`.

| # | Severity | Finding | Reports | Checked |
| --- | --- | --- | --- | --- |
| 1 | Critical | Conformance cannot be shown. Most MUST rules cannot be verified from a checkout (hermetic CI, no secrets, reproducible stages), and no rule has an identifier or a verification method. | F1, A6 | — |
| 2 | Critical | Nothing pins folio, and folio enforces every other pin. `bootstrap` and `runw` install software with no version or checksum rule. Git hooks start `git-std` from `PATH`. | F3, F5, F7, A2, A3 | partly |
| 3 | Critical | A repository cannot declare which version of the standard it follows. The schema URL versions only the manifest, and `v1.json` changes in place. | F2, A11 | — |
| 4 | Critical | "Role" and `category` are different things. The security chapter applies "only when `category = "prebuilts"`", a value the schema does not define. `category` is required in the text and optional in the schema. | F4, A1 | yes |
| 5 | Critical | The CI chapter gives two release orders. The stage table puts `publish` before `release`, which creates the signature and provenance. | F20, A5 | table only |
| 6 | Important | Tool pins have at least four sources (`config.<tool>.versions`, `rust-toolchain.toml`, `.folio.lock`, the upskill files) and no precedence. `.folio.lock` appears nowhere in the standard. | F6, A4 | yes (lock absent) |
| 7 | Important | `runw` is a required core file with no function in the folio model. `folio init` does not create it, so `folio check` fails every new project. | F8 | yes |
| 8 | Important | A repository recipe can replace `check`, the hooks and other built-in commands, so the checked repository controls its own conformance gate. A local ecosystem definition can replace a built-in one. | F9, A10 | — |
| 9 | Important | Managed sections have no end marker. The Foliofile examples end a section with a plain comment, which the rule says is not a marker. `.gitignore` uses a different `BEGIN`/`END` syntax. | F10, A20 | yes |
| 10 | Important | The Foliofile grammar is incomplete: `command-char` is used and never defined, dependencies cannot pass arguments, there is no escape for `{{`, and two exit-code rules conflict. | F11, A21, A22, A23 | `command-char` only |
| 11 | Important | Two chapters define different Foliofile subsets. The layout chapter allows continuation lines and features outside the subset; the grammar rejects both. | F12 | yes |
| 12 | Important | The project version has several editable copies (`project.toml`, `Cargo.toml`, a Foliofile variable) and no equality rule. `calver` has no field for its format. | F13, A18, A19 | — |
| 13 | Important | The manifest chapter and the schema disagree on `$schema` (required or not), `name`, `authors` and `deprecated`. The schema has six fields that the standard never mentions. | F14, A12 | partly |
| 14 | Important | The core table requires `project.yaml`, while the manifest chapter allows three formats. The standard defines no behaviour for two manifests, and `check` and `init` behave differently. | F15, A8 | yes |
| 15 | Important | An active ecosystem has three definitions: marker presence, "declared", and explicit selection recorded in the lock. | F16, A9 | — |
| 16 | Important | The core is not small: nine paths, a five-stage pipeline, signatures and an SBOM for every repository. There are no conformance levels, which conflicts with "progressive adoption". | F17, A13 | — |
| 17 | Important | The standard breaks its own rules. Principle 7 forbids naming folio in normative text, which then uses `folio run`, `folio:core` and `config.folio`. "Tools MUST NOT read or write fields outside their own namespace" forbids the planned version workflow. | F18, A7, A25 | yes (principle 7) |
| 18 | Important | Security requirements have no evidence that can be checked, and the model cannot meet its own level: tool checksums are trusted on first use. | F19, A16, A17 | — |
| 19 | Important | The "C-Certified" appendix is over-specified and conflicts with the command model, where sanitizers are optional and no certification is implied. | F21, A25 | — |
| 20 | Important | Generated-code integrity has no interoperable file format, and release traceability records that files exist without defining how to verify them. | A14, A15 | — |
| 21 | Minor | The ecosystem data shipped with the standard holds only names, covers ecosystems that have no complete appendix, and has no data for C/C++. | F22, A24 | — |
| 22 | Minor | The core layer has two names (`folio:core`, `repofolio`), and "layer", "ecosystem" and "plugin" name the same kind of thing. | F23 | — |
| 23 | Minor | The content of `.githooks/` is not defined. The `.hooks` format belongs to git-std and is not in the standard. | F24 | — |
| 24 | Minor | The `*` segment in `rust::*::build` fails unquoted in zsh. Not tested. | F25 | — |

## Architecture assessment

Both reviewers compared four options and recommend the same one.

| Option | Maintainer cost | User cost | Drift risk |
| --- | --- | --- | --- |
| (a) Current plan: folio downloads pinned binaries, CLI and JSON contracts | Highest: three releases, versioned schemas, and an installer before the first delegated command | One visible binary, with a hidden cache, a lock and a compatibility matrix | High until folio itself is pinned |
| (b) One binary that links prim and git-std as crates | Needs library APIs; the compiler then checks the contract | Lowest: one file, one version | None inside the binary |
| (c) One release with three binaries at tested versions | Low: one bundling and integration-test job | One version number to lock | Only the suite version |
| (d) One repository that builds three binaries | One migration, then a contract change is one commit | As (c) when released together | Lowest between the tools; not solved by the repository alone |

**Recommendation of both reviewers: (c) now, produced from (d) if breaking
changes between the tools stay frequent.**

- Keep three binaries and the JSON boundary, so that (a) stays reachable.
- Record one suite version in the repository, and make folio refuse to run on
  a mismatch.
- Postpone `folio tools` for the first-party tools. Build it later for
  external tools (shfmt, shellcheck) only.

What would change the recommendation:

- The JSON contracts reach 1.0 with a compatibility policy and cross-version
  tests: (a) becomes reasonable.
- Other people own prim or git-std, or users need to upgrade one tool alone:
  this also favours (a).
- Measured latency in the planned language server: this favours (b) for the
  prim core only.

## First changes proposed

1. Give every rule an identifier and a verification class (static, CI run or
   manual attestation), and add a version of the standard to the repository.
2. Define one pin file in the standard that includes folio itself, and make
   `bootstrap`, the hooks and CI enter through the same pinned launcher.
3. Make the schema the single definition of the manifest, with `role`
   separated from `category` and one rule for the manifest file name.

## Open decisions

- Whether to adopt option (c), and whether to move to one repository (d).
- Whether `runw` stays in the core, and what it does.
- Whether conformance gets levels.
- Where the standard lives: decision 0002 consolidates it into this repository,
  and its text is still uncommitted in `driftsys/repofolio`.
