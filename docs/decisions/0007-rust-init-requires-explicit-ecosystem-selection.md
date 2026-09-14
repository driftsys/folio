# AD-0007 — Rust initialization requires explicit ecosystem selection

## Context

Core initialization may run in an existing repository that already contains
Cargo files. Cargo markers alone do not express whether the caller wants Folio
to manage Rust or whether those files are unrelated user data. The first init
slice must also support both creating a new Rust workspace and adopting an
existing workspace without introducing a second command.

## Options

The command could infer Rust from Cargo markers, require a separate creation or
adoption mode, or make Rust an explicit ecosystem selection and choose creation
or adoption from the observed root workspace shape.

## Decision

Only `--ecosystem rust` activates Rust initialization. Plain `folio init`
initializes the core layer and preserves Cargo files without registering Rust.
With explicit Rust selection, Folio adopts a parseable root Cargo workspace; if
root `Cargo.toml` is absent, it creates a workspace after requiring an explicit
crate name and crate kind. Other root Cargo layouts conflict instead of being
migrated.

## Consequences

- Existing Cargo repositories are not silently enrolled in Folio's Rust layer.
- One command supports both creation and adoption while keeping the caller's
  ecosystem choice explicit.
- Workspace creation has no default crate shape; callers choose `bin` or `lib`.
- Migrating standalone packages and repairing workspaces remain separate future
  work.

## Satisfies

`docs/specification/folio-init.md` (command surface and Rust creation/adoption);
`docs/design/folio-init.md` (purpose, boundary and Rust planner behavior);
`crates/repofolio-templates/src/planner.rs`; `crates/repofolio/tests/init.rs`.
