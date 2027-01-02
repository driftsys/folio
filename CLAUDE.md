# CLAUDE.md — folio

## What this repository is

`folio` is the command-line tool of the Repofolio convention. It is part of
the `driftsys` organization, with `git-std`, `prim`, `upskill`, `dock` and
`schemas`. The text of the convention is still in the separate
`driftsys/repofolio` repository. Decision
`docs/decisions/0002-consolidate-repofolio-and-folio-repositories.md` merges
that repository into this one; the merge is not done.

## The direction changed on 2027-01-01

The maintainer reduced the scope of folio to a short layout convention and a
thin tool. The decisions are in
`docs/wip/2026-12-31-reduced-convention-draft.md`.

- Read `docs/wip/2026-12-31-reduced-convention-draft.md` in full before you
  write code or documentation.
- Treat `docs/planning/folio-plan.md`, `docs/planning/folio-roadmap.md` and
  `docs/specification/folio-commands.md` as history. They describe the
  earlier, larger scope, and the draft takes precedence over them.
- The draft labels each item as agreed, decided or proposed. Implement only
  what it labels agreed or decided, and ask the maintainer about a proposal.
- When a task asks for a feature that the draft marks as dropped, rejected or
  set aside, stop and ask the maintainer before you write code. The sections
  "Review of what to drop" and "Design points" of the draft name these
  features.
- When the draft does not answer a design question, stop and ask the
  maintainer.

## What exists today

```text
crates/
  repofolio           — bin `folio`, clap front-end, no business logic
  repofolio-core      — check engine, rule registry with `FOLIO-` codes, report
  repofolio-manifest  — manifest discovery, parsing, bundled-schema validation
  repofolio-templates — empty; planned home of `init` and `add`
  repofolio-fmt       — empty; to remove
  repofolio-release   — empty; to remove
  repofolio-tools     — empty; to remove
```

- Two commands are implemented: `folio check [--format json]` and
  `folio registry --format json`.
- Code comments, the help text of `folio registry`, and the documents
  `docs/specification/folio-registry.md` and `docs/specification/folio-commands.md`
  cite numbered "architecture decisions" of an earlier version of this file.
  Those numbers no longer exist, and these texts are not updated yet. List
  them with `git grep -n "architecture decision"`.
- The code reads `project.toml`, `project.yaml` and `project.json`, in that
  order. The draft decides that `project.yaml` becomes the only manifest; this
  change is not made, and this repository still has a `project.toml`.
- The branch `feat/core-rust-init` holds an unmerged `folio init`. Use it as a
  source to read, and base new `init` work on `main`.

## Rules for code

- Add the knowledge of an ecosystem or of a tool as data: an ecosystem
  definition, a template or a `folio.toml` entry. New code has no branch on
  an ecosystem name or a tool name.
- Keep every crate synchronous.
- Use `prim` and `git-std` only through data: a command table, a scaffolding
  step or a file that the scaffolding writes. The Cargo dependencies of this
  workspace stay free of `prim-*` and `standard-*` crates.
- Run `cargo clippy --workspace -- -D warnings` and `cargo fmt --check` before
  each commit, and fix what they report.
- Write commit messages as Conventional Commits.
