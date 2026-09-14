# folio

Reference CLI implementation of the **Repofolio standard** — a tool-agnostic
spec for laying out, governing, and releasing polyglot repositories.

Part of the [driftsys](https://github.com/driftsys) org, alongside `git-std`,
`prim`, `upskill`, `dock`, and `schemas`.

Status: pre-alpha, v0.1 in progress ("check" + "init").

See `docs/planning/folio-roadmap.md` for the full milestone plan and
`docs/planning/folio-plan.md` for the upstream gap analysis and integration
architecture. See `CLAUDE.md` if you're an agent working in this repo.

## Building

```sh
cargo check --workspace
cargo clippy --workspace -- -D warnings
```

## Initializing a project

Initialize the core project files in a new `demo` directory:

```sh
folio init demo --name io.example.demo
```

Preview a new Rust workspace without writing anything:

```sh
folio init demo --name io.example.demo --ecosystem rust \
  --crate-name demo --crate-kind bin --dry-run --format json
```

To apply a reviewed preview, repeat the same inputs, replace `--dry-run` with
`--expect-plan`, and pass the `plan_id` from the preview:

```sh
folio init demo --name io.example.demo --ecosystem rust \
  --crate-name demo --crate-kind bin \
  --expect-plan <sha256> --format json
```

Adopt an existing Cargo workspace while preserving its Cargo files and source:

```sh
folio init . --name io.example.demo --ecosystem rust
```

`folio init` is synchronous and offline; it does not invoke Cargo, Git, or any
other tool. This slice initializes core files and optional Rust support. Hooks,
CI generation, `folio add`, and Deno support remain future work, so generated
projects are not yet claimed to be fully Repofolio-conformant.

## License

Apache-2.0
