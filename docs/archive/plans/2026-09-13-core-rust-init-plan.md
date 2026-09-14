# Core and Rust `folio init` Implementation Plan

> **For SOL implementers:** Execute only the task brief assigned by the controller and do not spawn nested subagents. The controller owns sequencing and review between tasks. Use checkbox (`- [ ]`) syntax to report progress and return the verification evidence requested at the end of the task.

**Goal:** Add a synchronous, offline `folio init` that creates the core project files, optionally creates or adopts a Rust workspace, and exposes deterministic preview/apply JSON with guarded application.

**Architecture:** `repofolio-templates` owns immutable bundled assets, filesystem observations, lock ownership, deterministic planning, and verified application. Its public API exposes read-only plans and result envelopes so callers cannot construct executable effects. The `repofolio` binary remains a thin argument parser and renderer; `repofolio-manifest` remains the parser/schema authority, and `repofolio-core` remains the shared diagnostic registry.

**Tech Stack:** Rust 2021, `serde`/`serde_json`, `toml_edit`, `handlebars`, `sha2`, `semver`, `thiserror`, `clap`, `tempfile`, `assert_cmd`, and `snapbox`.

**Spec:** [`docs/design/folio-init.md`](../../design/folio-init.md). This design is the behavior authority for this plan. [`docs/planning/folio-plan.md`](../../planning/folio-plan.md), [`docs/planning/folio-roadmap.md`](../../planning/folio-roadmap.md), and the built-in mutation contract in [`docs/specification/folio-commands.md`](../../specification/folio-commands.md#execution-previews-and-effect-plans) constrain the implementation but do not broaden this slice.

## Global Constraints

- M1/v0.1 has zero upstream tool dependencies. Runtime `init` invokes neither Cargo, Git, nor any other external command.
- All code in this slice is synchronous. Do not add Tokio or another async runtime.
- Every mutation is derived from a complete dry-run effect plan. A guarded apply recomputes the plan from the same CLI inputs and rejects a different `plan_id` before writing.
- `repofolio-templates` owns rendering, filesystem observation, planning, lock merging, and application. `repofolio` parses arguments and renders envelopes; it contains no filesystem policy.
- Existing files are user data unless a valid `.folio.lock` record grants the exact ownership described by the design. Markers alone never grant ownership.
- Paths are canonical, UTF-8, repository-relative slash-separated names. Reject symlinks at the destination or on every consulted/effect path, plus `.` or `..` traversal in relative paths.
- Plan values are executable capabilities only when constructed inside `repofolio-templates`. Public plan fields are read-only and have `Serialize`, not `Deserialize`; apply also revalidates structure and the sealed hash before touching disk.
- Templates render with strict variables and no HTML escaping. TOML values are emitted through a TOML-string helper, never by inserting an unquoted Handlebars value.
- New Unix directories and files use `0755`/`0644`; replacements retain their original permissions. Windows uses null Unix modes and writable attributes.
- The lock write is the final effect and is verified like every other effect. Known conflicts are found before the first mutation. I/O failures may leave partial state and must be reported accurately without deleting project files as rollback.
- Preserve the existing `folio check` report, diagnostics, output, and exit behavior. The new `FOLIO-201` through `FOLIO-205` entries extend only the shared registry and `init` envelopes.
- Do not implement Deno, `add`, hooks, CI, Foliofile generation, bootstrap scripts, licensing prompts, external ecosystem loading, migrations, tool installation, or tool invocation in this plan.
- Every new non-obvious public function in a library crate gets a doc comment naming M1 and `docs/design/folio-init.md`.
- Every task must finish with `cargo fmt --check` and `cargo clippy --workspace -- -D warnings` clean. The final task also runs the complete workspace tests and dogfood checks.

## File and responsibility map

| Path | Responsibility |
| --- | --- |
| `Cargo.toml` | Shared dependency and internal-crate entries needed by the templates engine and CLI. |
| `crates/repofolio-templates/src/model.rs` | Stable JSON plan/envelope types, private constructors, diagnostics, and read-only accessors. |
| `crates/repofolio-templates/src/path.rs` | UTF-8 relative-path validation and canonical destination resolution. |
| `crates/repofolio-templates/src/observe.rs` | Exact filesystem state capture, hashing, modes, read-only bits, and symlink rejection. |
| `crates/repofolio-templates/src/canonical_json.rs` | Recursive key sorting and compact canonical JSON used for `plan_id`. |
| `crates/repofolio-templates/src/apply.rs` | Structural plan validation, whole-plan preflight, per-effect recheck/write/verification, temporary-file handling, and result accounting. |
| `crates/repofolio-templates/src/bundle.rs` | Compile-time loading of the two revision-1 bundled ecosystem directories and strict Handlebars/TOML rendering. |
| `crates/repofolio-templates/src/lock.rs` | `.folio.lock` parsing, validation, additive merge, ownership queries, and formatting-preserving edits through `toml_edit`. |
| `crates/repofolio-templates/src/rust_name.rs` | Conservative crate-name validation with pinned Rust, Cargo, and Windows rejection lists. |
| `crates/repofolio-templates/src/planner.rs` | Manifest identity, Cargo creation/adoption analysis, file policy, owned-section policy, observations, preservation reasons, and ordered effects. |
| `crates/repofolio-templates/src/lib.rs` | Small public init API and re-exports; no policy implementation. |
| `crates/repofolio-templates/data/repofolio/**` | Immutable revision-1 core ecosystem metadata and templates. |
| `crates/repofolio-templates/data/rust/**` | Immutable revision-1 Rust ecosystem metadata, templates, and `.gitignore` section. |
| `crates/repofolio-templates/tests/init_planner.rs` | Core/Rust creation, adoption, collision, ownership, lock, and repeat-run tests. |
| `crates/repofolio/src/main.rs` | Clap inputs, library dispatch, human and JSON rendering, and exit status only. |
| `crates/repofolio/tests/init.rs` | End-to-end CLI acceptance, offline Cargo build, plan/apply fidelity, failures, and single-document JSON tests. |
| `crates/repofolio/snapshots/init/**` | Pinned human and JSON init output at the CLI boundary. |
| `crates/repofolio-core/src/registry.rs` | Registry facts for `FOLIO-201` through `FOLIO-205`, without changing check rules. |
| `crates/repofolio/snapshots/registry/registry_json.stdout.expected` | Updated ten-code registry wire snapshot. |
| `docs/specification/folio-registry.md` | Registry documentation including the five init codes. |
| `README.md` | User-facing init examples and the current first-slice boundary. |

---

### Task 1: Complete init library: effect engine, core/Rust bundles, lock, and planner

**Files:**

- Modify: `Cargo.toml`
- Modify: `crates/repofolio-templates/Cargo.toml`
- Replace: `crates/repofolio-templates/src/lib.rs`
- Create: `crates/repofolio-templates/src/model.rs`
- Create: `crates/repofolio-templates/src/path.rs`
- Create: `crates/repofolio-templates/src/observe.rs`
- Create: `crates/repofolio-templates/src/canonical_json.rs`
- Create: `crates/repofolio-templates/src/apply.rs`
- Create: `crates/repofolio-templates/src/bundle.rs`
- Create: `crates/repofolio-templates/src/lock.rs`
- Create: `crates/repofolio-templates/src/rust_name.rs`
- Create: `crates/repofolio-templates/src/planner.rs`
- Create: `crates/repofolio-templates/data/repofolio/folio.ecosystem.toml`
- Create: `crates/repofolio-templates/data/repofolio/templates/project.toml.hbs`
- Create: `crates/repofolio-templates/data/repofolio/templates/README.md.hbs`
- Create: `crates/repofolio-templates/data/repofolio/templates/gitignore.hbs`
- Create: `crates/repofolio-templates/data/repofolio/templates/gitattributes.hbs`
- Create: `crates/repofolio-templates/data/repofolio/templates/editorconfig.hbs`
- Create: `crates/repofolio-templates/data/rust/folio.ecosystem.toml`
- Create: `crates/repofolio-templates/data/rust/templates/Cargo.toml.hbs`
- Create: `crates/repofolio-templates/data/rust/templates/member-Cargo.toml.hbs`
- Create: `crates/repofolio-templates/data/rust/templates/Cargo.lock.hbs`
- Create: `crates/repofolio-templates/data/rust/templates/main.rs.hbs`
- Create: `crates/repofolio-templates/data/rust/templates/lib.rs.hbs`
- Create: `crates/repofolio-templates/data/rust/templates/rustfmt.toml.hbs`
- Create: `crates/repofolio-templates/data/rust/sections/gitignore-rust.hbs`
- Create: `crates/repofolio-templates/tests/init_planner.rs`

**Interfaces:**

- Consumes: no init-specific interface. Use only standard filesystem APIs and the workspace dependency versions.
- Produces this public API from `repofolio_templates`:

```rust
pub enum InitDiagnosticCode {
    InvalidInput,       // FOLIO-201, exit 2
    Conflict,           // FOLIO-202, exit 1
    PlanChanged,        // FOLIO-203, exit 1
    OperationFailed,    // FOLIO-204, exit 2
    VerificationFailed, // FOLIO-205, exit 2
}

impl InitDiagnosticCode {
    pub fn as_str(self) -> &'static str;
}

pub struct InitDiagnostic {
    pub code: InitDiagnosticCode,
    pub severity: InitSeverity, // only Error in this slice
    pub path: Option<String>,
    pub message: String,
}

pub struct InitFailure {
    pub exit_code: u8,
    pub diagnostics: Vec<InitDiagnostic>,
}

pub struct InitOptions {
    pub ecosystem: Option<String>,
    pub name: Option<String>,
    pub project_version: Option<String>,
    pub crate_name: Option<String>,
    pub crate_kind: Option<String>,
}

pub struct InputObservation { /* private fields; read-only state accessors */ }
pub struct PreservedPath { /* private path and reason */ }
pub struct Effect { /* private index/path/operation/before/after/content */ }
pub struct EffectResult { /* private index/path/status/observed */ }
pub enum PreservationReason { ExistingUnmanaged, ExistingGenerated, ExistingAlternative }
pub enum EffectOperation { Mkdir, Create, Replace }
pub enum EffectResultStatus { Verified, Failed, NotAttempted }
pub enum ApplyStatus { Applied, Failed }
pub enum InitSeverity { Error }
pub struct InitPlan { /* private fields; Serialize only */ }
pub struct PlannedInit { /* private plan and plan_id; no Deserialize */ }
pub struct PreviewEnvelope { /* exact preview fields from the design */ }
pub struct ApplyEnvelope { /* exact apply/failure fields from the design */ }

impl PlannedInit {
    pub fn plan_id(&self) -> &str;
    pub fn plan(&self) -> &InitPlan;
}

impl InitPlan {
    pub fn root(&self) -> &str;
    pub fn options(&self) -> &InitOptions;
    pub fn inputs(&self) -> &[InputObservation];
    pub fn preserved(&self) -> &[PreservedPath];
    pub fn effects(&self) -> &[Effect];
}

impl InputObservation {
    pub fn path(&self) -> &str;
    pub fn kind(&self) -> &str;
    pub fn sha256(&self) -> Option<&str>;
    pub fn bytes(&self) -> Option<u64>;
    pub fn unix_mode(&self) -> Option<u32>;
    pub fn readonly(&self) -> Option<bool>;
}

impl PreservedPath {
    pub fn path(&self) -> &str;
    pub fn reason(&self) -> PreservationReason;
}

impl Effect {
    pub fn index(&self) -> usize;
    pub fn path(&self) -> &str;
    pub fn operation(&self) -> EffectOperation;
}

impl EffectResult {
    pub fn index(&self) -> usize;
    pub fn path(&self) -> &str;
    pub fn status(&self) -> EffectResultStatus;
}

impl PreviewEnvelope {
    pub fn from_plan(planned: &PlannedInit) -> Self;
}

impl ApplyEnvelope {
    pub fn before_plan(failure: InitFailure) -> Self;
    pub fn status(&self) -> ApplyStatus;
    pub fn exit_code(&self) -> u8;
    pub fn plan_id(&self) -> Option<&str>;
    pub fn plan(&self) -> Option<&InitPlan>;
    pub fn results(&self) -> &[EffectResult];
    pub fn temporary_paths(&self) -> &[String];
    pub fn diagnostics(&self) -> &[InitDiagnostic];
}

pub fn apply_init(planned: &PlannedInit, expected_plan: Option<&str>) -> ApplyEnvelope;
```

- Uses these crate-private interfaces between the engine and planner portions of Task 1:

```rust
pub(crate) struct InitPlanBuilder;

impl InitPlanBuilder {
    pub(crate) fn new(root: CanonicalRoot, options: InitOptions) -> Self;
    pub(crate) fn add_input(&mut self, observation: InputObservation) -> Result<(), InitFailure>;
    pub(crate) fn preserve(&mut self, path: RelativePath, reason: PreservationReason);
    pub(crate) fn mkdir(&mut self, path: RelativePath, before: FileState) -> Result<(), InitFailure>;
    pub(crate) fn write(&mut self, path: RelativePath, before: FileState, content: String) -> Result<(), InitFailure>;
    pub(crate) fn seal(self) -> Result<PlannedInit, InitFailure>;
}

pub(crate) fn canonical_destination(path: &Path) -> Result<CanonicalRoot, InitFailure>;
pub(crate) fn relative_path(value: &Path) -> Result<RelativePath, InitFailure>;
pub(crate) fn observe(root: &CanonicalRoot, path: &RelativePath) -> Result<InputObservation, InitFailure>;
```

`CanonicalRoot`, `RelativePath`, effect/result state types, and their fields stay crate-private. They serialize through the public plan/envelope types but cannot be forged by downstream callers.

- [ ] **Step 1: Add only the foundational dependencies and write wire-shape tests.**

Add `sha2 = "0.10"` to `[workspace.dependencies]`. Give `repofolio-templates` workspace dependencies on `serde` with derive, `serde_json`, `sha2`, `thiserror`, and dev-dependency `tempfile`. Add Handlebars, TOML editing, semantic versions, and manifest integration later in this task when the bundle and planner first use them.

Write internal `#[cfg(test)]` modules beside `model.rs`, `canonical_json.rs`, and `apply.rs`; these modules may construct and tamper with private plan values without exposing a test API. Pin the preview and failure shapes by serializing to `serde_json::Value`. Assert snake-case plan keys, exact uppercase `FOLIO-201` through `FOLIO-205` code strings, null path support, consecutive numeric indices, and no unrequested fields. Include this independent canonical-ID vector:

```rust
assert_eq!(
    planned.plan_id(),
    "fe610b8a9a994b78ae05b61272156e2ad384a4e301c90a611f62e43317b6d307"
);
```

The fixture plan is exactly the compact canonical JSON below before hashing:

```json
{"command":"init","effects":[],"inputs":[{"bytes":null,"kind":"missing","path":".","readonly":null,"sha256":null,"unix_mode":null}],"options":{"crate_kind":null,"crate_name":null,"ecosystem":null,"name":"io.example.demo","project_version":"0.1.0"},"preserved":[],"root":"/tmp/demo","schema_version":1}
```

Run: `cargo test -p repofolio-templates canonical_json`

Expected: FAIL because the model and canonical plan hashing do not exist.

- [ ] **Step 2: Implement the read-only wire model and canonical JSON hash.**

Derive `Serialize` for plan and envelope output types, using `snake_case` field names exactly as the design shows. Do not derive `Deserialize` for `InitPlan`, `PlannedInit`, `Effect`, or filesystem state types. Keep all executable-plan fields private and expose only immutable accessors.

`canonical_json.rs` must recursively sort every JSON object key lexicographically, preserve array order, serialize compactly without a newline, and hash the UTF-8 bytes with SHA-256. `InitPlanBuilder::seal` sorts inputs and preservation records by path, assigns effect indices, orders directories by depth then path, orders ordinary file effects by path, places `.folio.lock` last, validates the structure, and only then computes the ID.

Run: `cargo test -p repofolio-templates canonical_json`

Expected: PASS, including the independent hash vector.

- [ ] **Step 3: Test path validation and exact observation states.**

Add Unix-gated assertions for file SHA-256, byte length, numeric mode, and read-only state; cross-platform assertions for missing paths and directories; and rejection tests for non-UTF-8 paths where the platform permits constructing one. Cover all of these path failures: absolute effect path, empty component, `.` or `..` component, backslash separator, destination symlink, intermediate symlink, final-path symlink, and a special file at a required regular-file destination.

The positive observation assertion should establish the actual byte digest rather than restating implementation fields:

```rust
std::fs::write(root.join("README.md"), b"# demo\n").unwrap();
let observed = observe_for_test(root, "README.md").unwrap();
assert_eq!(observed.sha256(), Some("bc70e26f40b8816eb177813dda1f5f529a27a4641d45aa19cae2348a8c6a5fe9"));
assert_eq!(observed.bytes(), Some(7));
```

Run: `cargo test -p repofolio-templates observe`

Expected: FAIL until `path.rs` and `observe.rs` implement the constraints.

- [ ] **Step 4: Implement canonical destination resolution and observations.**

Require the destination's immediate parent to exist and be a directory. Canonicalize that parent, which intentionally resolves symlinks in existing ancestors, and append at most the one absent destination leaf. If the destination exists, canonicalize its parent but inspect the destination itself with `symlink_metadata` so a destination symlink is rejected rather than followed. Every existing component consulted inside the root is likewise inspected without following symlinks. Represent `.` only as the root observation/effect path. Every other relative path uses forward slashes and has no empty, `.` or `..` component.

Observe files by streaming SHA-256 and byte count. Capture Unix permission bits with `PermissionsExt`; on Windows set `unix_mode` to null. Missing states carry null hash/length/permission fields; directories carry permission fields and null hash/length. A symlink or special object becomes an `InitFailure`, not a valid plan input.

Run: `cargo test -p repofolio-templates observe`

Expected: PASS.

- [ ] **Step 5: Write apply tests for structural validation, drift, verified effects, and partial failure.**

The internal `#[cfg(test)]` module in `apply.rs` must prove that a hash alone cannot authorize arbitrary writes. It may mutate private plan fields directly; do not expose a crate-private or public tampering constructor. Assert all of these malformed plans fail before mutation: wrong schema/command/root, stale sealed hash, duplicate input/effect path, non-consecutive index, path traversal, missing before-observation, operation/before mismatch, mkdir with content, create/replace with null content, after hash or byte length inconsistent with content, unexpected mode, file effects out of path order, and an effect after `.folio.lock`.

Then cover runtime behavior:

```rust
let envelope = apply_init(&planned, Some("different-id"));
assert_eq!(envelope.status(), ApplyStatus::Failed);
assert_eq!(envelope.diagnostics()[0].code, InitDiagnosticCode::PlanChanged);
assert!(root.read_dir().unwrap().next().is_none());
```

- a changed observed input yields `FOLIO-203`, every result is `not_attempted`, and no planned write occurs;
- successful mkdir/create/replace effects produce `verified` observations matching the planned states and leave no temporary path;
- exclusive creation detects an object introduced after preflight;
- replacement uses a same-directory temporary file and preserves the original mode;
- an injected failure after effect 0 reports effect 0 `verified`, effect 1 `failed`, later effects `not_attempted`, leaves the old/no lock because lock was later, and lists a leftover temp only when cleanup also fails;
- injected post-write byte or permission divergence reports `FOLIO-205` rather than `verified`.

Run: `cargo test -p repofolio-templates apply`

Expected: FAIL because application is not implemented.

- [ ] **Step 6: Implement structural validation, complete preflight, and verified application.**

Before any filesystem mutation, `apply_init` must:

1. compare `expected_plan`, when present, with the sealed ID;
2. recompute the canonical ID and reject a mismatch;
3. validate every structural invariant tested in Step 5;
4. re-observe every input and compare exact state, including permissions and absent alternatives;
5. validate all effect destinations against their `before` states.

Apply directories explicitly. Create new files with exclusive creation. Replace files by exclusive creation of a same-directory temporary file, writing and syncing its bytes, setting planned permissions, and renaming it over the destination. Before each effect, recheck the destination while accounting for earlier verified effects from the same run. Re-observe and compare the complete `after` state after each write. Attempt best-effort temp cleanup, record only leftovers, never remove a completed project effect, stop after the first failure, and synthesize `not_attempted` results for all later effects.

Use a private filesystem-operation trait or callback seam so unit tests can fail a precise operation without changing the public API. Production uses the real implementation; the injectable implementation is compiled only for tests.

Run: `cargo test -p repofolio-templates apply`

Expected: PASS.

#### Complete the library with bundles, ownership, and planning

Template filenames that contain Cargo manifests deliberately end in `.hbs`; literal nested files named `Cargo.toml` can be omitted by Cargo's package source discovery as nested packages. The rendered destination remains `Cargo.toml`.

- The planner consumes `InitOptions`, `PlannedInit`, `InitFailure`, `InitPlanBuilder`, `canonical_destination`, `relative_path`, and `observe` defined earlier in this same task.
- Consumes from `repofolio-manifest` without changing its public API: `parse_manifest(path, format)` and `validate_manifest(&value)`. The planner itself enumerates all three supported filenames so `folio check` can retain its existing discovery precedence while `init` rejects multiple manifests.
- The completed task additionally produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcosystemSelection { Rust }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrateKind { Bin, Lib }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitRequest {
    pub path: PathBuf,
    pub name: Option<String>,
    pub project_version: Option<String>,
    pub ecosystem: Option<EcosystemSelection>,
    pub crate_name: Option<String>,
    pub crate_kind: Option<CrateKind>,
}

pub fn plan_init(request: &InitRequest) -> Result<PlannedInit, InitFailure>;
```

No lower-level lock, bundle, or renderer type is public. Task 2 calls only `plan_init`, `PreviewEnvelope::from_plan`, `apply_init`, and `ApplyEnvelope::before_plan`.

- [ ] **Step 7: Add planner dependencies and create immutable bundled assets.**

Add workspace dependencies `handlebars = "6"` and `semver = "1"`. Give `repofolio-templates` workspace dependencies on `handlebars`, `semver`, `toml_edit`, and `repofolio-manifest`. Retain `publish = false` during this task; Task 3 performs the packaging audit after all assets and public behavior exist.

Both `folio.ecosystem.toml` files carry the existing v1 envelope and identity:

```toml
"$schema" = "https://driftsys.github.io/schemas/folio-ecosystem/v1.json"

[ecosystem]
name = "rust" # "repofolio" in the core directory
version = 1
```

Keep the immutable template revision as a Rust constant beside each compiled bundle (`revision = 1`); the ecosystem-format version and content revision are distinct concepts.

Use exact, minimal template output:

- project manifest: `$schema`, `name`, and `version` only;
- README: `# {{project name}}\n` and, only in the Rust-selected render, a Cargo section that names `cargo build --workspace` and `cargo test --workspace`;
- core `.gitignore`: one generated-core comment and no lockfile rule;
- `.gitattributes`: `* text=auto\n`;
- `.editorconfig`: root declaration plus UTF-8, LF, and final-newline defaults;
- virtual root Cargo manifest: resolver 2, one member `crates/<crate>`, workspace package version, and edition 2021;
- member Cargo manifest: name plus inherited version and edition, with an empty dependencies table;
- lockfile: Cargo lock format v3 containing only the chosen member package and semantic version;
- bin source: `fn main() { println!("Hello, world!"); }` with standard rustfmt layout;
- lib source: a crate-level doc comment naming the crate and no public items;
- rustfmt config: `edition = "2021"\n`;
- Rust section: the exact LF body in the design, with the newline converted consistently when an owned file records CRLF.

Configure one `Handlebars` registry with strict mode and `handlebars::no_escape`. Register a `toml` helper that renders `toml_edit::Value::from(input).to_string()`; every interpolated TOML string uses `{{toml value}}`. Add a renderer test with quotes and ampersands to prove output is valid TOML and is not HTML escaped.

Run: `cargo test -p repofolio-templates bundle`

Expected: FAIL before `bundle.rs` loads and renders the assets, then PASS after the minimal implementation.

- [ ] **Step 8: Test and implement `.folio.lock` parsing and additive merge.**

Unit tests in `lock.rs` must pin:

- `schema_version = 1`, builtin ecosystem source/revision, optional Rust seed, whole-file hashes, and nested section records;
- rejection of an unsupported schema version, malformed known field, invalid normalized record path, invalid hash, invalid newline enum, or duplicate semantic record;
- preservation of unknown keys/tables, comments, ordering, and formatting through `toml_edit`;
- additive registration: core plus selected Rust are merged while omitted and unknown ecosystems remain untouched;
- a requested built-in whose locked revision is not 1 yields `FOLIO-202`;
- whole-file ownership compares current bytes to the recorded generated baseline but never updates that baseline for a preserved edit;
- owned-section lookup requires the lock record and validates exactly one marker pair plus the recorded hash/newline;
- `.folio.lock` never receives a whole-file self-hash;
- a merge with no semantic change returns the original lock bytes exactly.

Implement lock parsing as private typed views over a retained `toml_edit::DocumentMut`. Validate known records before exposing ownership. Perform the merge on the retained document so unknown material survives. Return `None` for a no-op merge and exact new UTF-8 bytes for a semantic change.

Run: `cargo test -p repofolio-templates lock`

Expected: PASS.

- [ ] **Step 9: Pin crate-name validation and request/identity rules.**

In `rust_name.rs`, define constants rather than querying Cargo or a registry. Accept only `[a-z][a-z0-9_-]*`. Reject the Rust 2021 strict/reserved/weak keyword set, Cargo output/reserved names `build`, `deps`, `examples`, `incremental`, and `test`, and case-insensitive Windows basenames `con`, `prn`, `aux`, `nul`, `clock$`, `com1` through `com9`, and `lpt1` through `lpt9`. Tests name at least one value from every class and the boundaries `a`, `a0`, `a-b`, `a_b`, uppercase, leading digit, dot, slash, and empty input.

Planner request tests must establish:

- both crate flags require explicit Rust and must appear together;
- only `rust` is representable in the library enum; the CLI tests unsupported strings as usage failures in Task 2;
- exactly one existing manifest is parsed and schema-validated, its bytes are preserved, and explicit name/version disagreements are `FOLIO-202`;
- two or three supported manifests are `FOLIO-201` rather than following `check`'s precedence;
- without a manifest, name is required and the generated manifest passes `validate_manifest`;
- version precedence is explicit request, Rust workspace-package literal, Rust root-package literal, then `0.1.0`;
- non-string Cargo versions are ignored as candidates; an explicit version never rewrites existing Cargo files;
- Rust creation requires the final project version to parse with `semver::Version`.

Run: `cargo test -p repofolio-templates planner`

Expected: FAIL until the validator and identity/Cargo readers exist.

- [ ] **Step 10: Implement request validation, manifest identity, and Cargo analysis.**

Create `InitRequest` and convert its non-execution fields into the wire `InitOptions`. Enumerate `project.toml`, `project.yaml`, and `project.json` as consulted alternatives, observe every candidate even when missing, and reject more than one regular file. Pass the sole manifest through the existing parser and bundled-schema validator before reading `name` and `version` as strings.

When Rust is selected, parse root `Cargo.toml` with `toml_edit`. A present root must contain a `[workspace]` table or return the standalone-layout `FOLIO-202` diagnostic. Do not test Cargo metadata, member existence, or lock freshness by spawning Cargo. An absent root means seed creation and requires the crate flags plus semantic version.

Run: `cargo test -p repofolio-templates planner`

Expected: PASS.

- [ ] **Step 11: Write planner tests for core policy, Rust creation/adoption, observations, and ordering.**

Build every case in a fresh `tempfile::TempDir` and inspect `PlannedInit` without applying it. The tests must cover:

1. plain init against a directory containing Cargo files plans core files only and registers no Rust ecosystem;
2. absent destination is planned without being created, but missing/non-directory parent and symlink components fail;
3. ordinary existing core files are preserved byte-for-byte with `existing_unmanaged` or `existing_generated`; formatter alternatives use `existing_alternative`;
4. every required-file collision with directory, symlink, or special object fails before any effect is returned;
5. Rust creation preflights root `Cargo.toml`, `Cargo.lock`, the member directory, member manifest, and source path as absent; one occupied seed path causes a no-effect `FOLIO-202` while unrelated files/crate directories are allowed;
6. bin and lib select their respective source file and exact workspace/member/lock content;
7. adoption plans no Cargo/source/lock creation and preserves existing Cargo bytes, including a workspace with no Cargo.lock;
8. absent `.gitignore` gets core content plus the Rust owned section in one create effect; a still-baseline core-generated file gets an append replacement; unmanaged text is preserved without a Rust section;
9. matching owned section is a no-op; missing, malformed, duplicated, or hash-edited owned section conflicts; unowned marker text remains untouched; core-only init does not inspect an existing Rust section;
10. directories sort by depth then path, ordinary writes sort by path, input/preserved arrays sort by path, indices are consecutive, and `.folio.lock` is final;
11. every preserved file and absent manifest/formatter/seed alternative appears in `inputs`; an unrelated path does not;
12. the plan's root is canonical absolute UTF-8 and options exclude `dry_run`, output format, and expected ID.

One test should make the core/Rust boundary explicit:

```rust
let planned = plan_init(&request(root, Some(EcosystemSelection::Rust))).unwrap();
let paths: Vec<_> = planned.plan().effects().iter().map(|effect| effect.path()).collect();
assert!(paths.contains(&"Cargo.toml"));
assert_eq!(paths.last(), Some(&".folio.lock"));

let plain = plan_init(&request(root_with_unregistered_cargo, None)).unwrap();
assert!(!plain.plan().effects().iter().any(|effect| effect.path().starts_with("Cargo")));
```

Run: `cargo test -p repofolio-templates --test init_planner planner`

Expected: FAIL before `planner.rs` implements the policy.

- [ ] **Step 12: Implement deterministic core and Rust planning.**

Implement `plan_init` as a pure observation/render/plan operation. It may read files and render bytes but never creates the destination, temporary files, or lock. Preflight the entire seed as one unit before adding any effect.

Apply the design's path table exactly. Existing ordinary files remain preserved even when they match a current template. Record a whole-file baseline only for an actual create/replace. The `.gitignore` section is the only section ownership in this slice. Preserve its recorded position, newline convention, and surrounding bytes. Never update `.gitattributes` or add a Cargo.lock ignore.

For a new Rust seed, write the lock seed record only in the planned final lock bytes. For adoption, register Rust without a seed. A later matching seed request skips all seed generation even when source bytes changed; a different request or crate flags against an adopted workspace conflicts. Missing seed files and missing owned sections conflict rather than being repaired. Missing ordinary generated files may be recreated with visible effects.

If no file or registration change is needed, return a plan with zero effects and preserve the existing lock bytes exactly. Never add timestamps, run IDs, or a lock self-hash.

Run: `cargo test -p repofolio-templates --test init_planner`

Expected: PASS.

- [ ] **Step 13: Exercise plan/apply together for ownership and repeat runs.**

Add integration tests that call `plan_init`, then `apply_init`, then plan again:

- core apply creates only the planned files/modes and the second plan has no effects;
- core then Rust then core retains both registrations and the last invocation is a no-op;
- user edits to generated README are preserved and do not change its baseline hash;
- unknown lock tables/comments survive a Rust merge;
- edited owned section rejects all changes;
- an absent alternative (`.rustfmt.toml`) created after preview triggers `FOLIO-203` before writes;
- an unrelated file created after preview does not invalidate apply;
- matching `expected_plan` succeeds and a stale ID performs no write.

Run: `cargo test -p repofolio-templates`

Expected: PASS.

- [ ] **Step 14: Run the Task 1 review gate and return evidence to the controller.**

Run:

```sh
cargo test -p repofolio-templates
cargo fmt --check
cargo clippy --workspace -- -D warnings
```

Expected: all pass. Return command results, the exact bundled asset list, and the public API diff. Do not commit; the controller owns review and integration.

---

### Task 2: CLI dispatch, JSON/human rendering, and shared registry

**Files:**

- Modify: `Cargo.toml`
- Modify: `crates/repofolio/Cargo.toml`
- Modify: `crates/repofolio/src/main.rs`
- Modify: `crates/repofolio-core/src/registry.rs`
- Modify: `crates/repofolio/tests/registry.rs`
- Modify: `crates/repofolio/snapshots/registry/registry_json.stdout.expected`
- Create: `crates/repofolio/tests/init.rs`
- Create: `crates/repofolio/snapshots/init/conflict_json.stdout.expected`
- Modify: `docs/specification/folio-registry.md`

**Interfaces:**

- Consumes from Task 1:

```rust
pub fn plan_init(request: &InitRequest) -> Result<PlannedInit, InitFailure>;
pub fn apply_init(planned: &PlannedInit, expected_plan: Option<&str>) -> ApplyEnvelope;
PreviewEnvelope::from_plan(&PlannedInit) -> PreviewEnvelope;
ApplyEnvelope::before_plan(InitFailure) -> ApplyEnvelope;
```

- Produces the CLI surface:

```text
folio init [PATH]
  --name <NAME>
  --project-version <VERSION>
  --ecosystem <rust>
  --crate-name <NAME>
  --crate-kind <bin|lib>
  --dry-run
  --format <human|json>
  --expect-plan <SHA256>
```

`PATH` defaults to the current directory. `--expect-plan` conflicts with `--dry-run`. The two crate flags require one another and explicit Rust selection. Unsupported ecosystem values are usage errors.

- [ ] **Step 1: Add CLI dependency and write argument/JSON-envelope acceptance tests.**

Add `repofolio-templates` as a versioned path workspace dependency and as a dependency of `repofolio`. Extend `Format` for shared human/JSON init rendering without changing `check` defaults or output.

In `tests/init.rs`, first pin:

- help exposes the exact flags and Rust/bin/lib values;
- the crate-flag relationships and dry-run/expect conflict exit 2;
- unsupported ecosystem and crate kind exit 2;
- `--format json` usage errors emit exactly one parseable JSON document on stdout, no prose on stdout, with null plan/ID and `FOLIO-201`;
- planning conflicts emit one JSON document with the design's failure envelope and exit 1;
- planning I/O/render failures use `FOLIO-204` and exit 2;
- human usage remains Clap-style stderr when JSON was not requested.

Use `Cli::try_parse_from` rather than `Cli::parse`. Before parsing, inspect only the exact `--format json` and `--format=json` spellings so a Clap argument error can be wrapped as `ApplyEnvelope::before_plan`. Do not accept saved plan JSON.

Run: `cargo test -p repofolio --test init`

Expected: FAIL before CLI wiring.

- [ ] **Step 2: Implement thin init dispatch and renderers.**

Map Clap values into `InitRequest`, call `plan_init` once, and branch:

- planning error: render `ApplyEnvelope::before_plan`, exit from `InitFailure`;
- `--dry-run`: render `PreviewEnvelope`, exit 0;
- normal or guarded apply: call `apply_init(&planned, expected_plan.as_deref())`, render its envelope, and return its embedded exit code.

Pretty JSON output is exactly one document followed by one newline. Structured stdout never includes progress text. Human preview prints the plan ID, then every preserved record and ordered effect with its operation/path; human apply prints the same plan ID and every effect result. Human failures print each diagnostic code, relative path when present, and one-line message. Both renderers consume the same envelope data.

Run: `cargo test -p repofolio --test init`

Expected: PASS.

- [ ] **Step 3: Extend the shared registry without changing check behavior.**

Append numeric entries `FOLIO-201` through `FOLIO-205` after `FOLIO-102`, with error severity and the exact condition descriptions from the design. Rename hardcoded five-code tests to ten-code tests, update the CLI snapshot, and revise `docs/specification/folio-registry.md` to explain that five codes belong to check and five to init. Do not add these codes to `manifest_rules`, `path_rules`, `Report`, or check snapshots.

Add one assertion that the init enum serializes to the same registry code string for all five mappings, preventing drift between `repofolio-templates` envelopes and `repofolio-core` facts.

Run:

```sh
cargo test -p repofolio-core registry
cargo test -p repofolio --test registry
cargo test -p repofolio --test check
```

Expected: all pass; check snapshots are byte-identical to their pre-task state.

- [ ] **Step 4: Run the Task 2 review gate and return evidence to the controller.**

Run:

```sh
cargo test -p repofolio --test init
cargo test -p repofolio --test registry
cargo test -p repofolio --test check
cargo fmt --check
cargo clippy --workspace -- -D warnings
```

Expected: all pass. Return command results, the CLI surface, and confirmation that existing check snapshots did not change. Do not commit; the controller owns review and integration.

---

### Task 3: End-to-end acceptance, packaged assets, documentation, and dogfood

**Files:**

- Modify: `crates/repofolio-templates/Cargo.toml`
- Modify: `crates/repofolio/tests/init.rs`
- Create: `crates/repofolio/snapshots/init/core_preview_human.stdout.expected`
- Create: `crates/repofolio/snapshots/init/core_preview_json.stdout.expected`
- Create: `crates/repofolio/snapshots/init/rust_preview_json.stdout.expected`
- Create: `crates/repofolio/snapshots/init/core_applied_json.stdout.expected`
- Modify: `README.md`

**Interfaces:**

- Consumes the opaque init-library API from Task 1 and the `folio init` command surface from Task 2 unchanged.
- Produces no new Rust API. It freezes the CLI behavior at the process boundary, ensures immutable template assets ship in the crate package, documents the supported slice, and records final verification evidence.

- [ ] **Step 1: Add end-to-end preview/apply, adoption, and offline-build tests.**

Use the built `folio` binary against temporary destinations. Acceptance tests must establish all review-closure cases from the design:

- plain init writes no Cargo, Rust, CI, or hook files even when a Cargo workspace is already present;
- preview leaves an absent destination absent and its JSON snapshot includes sorted inputs, preservation, effects, exact content, ID, and `"diagnostics": []`;
- guarded apply with the captured ID creates exactly the previewed bytes and Unix modes; a second invocation has no effects and preserves lock bytes;
- changed input, alternate formatter creation, stale ID, symlink, and file/directory collision reject before writes;
- seed collision changes nothing while an unrelated file and unrelated crate directory survive;
- existing TOML, YAML, and JSON project manifests are preserved and supply identity;
- adopted workspace Cargo/source bytes are unchanged and missing Cargo.lock remains missing;
- unmanaged config remains byte-identical, and `git check-attr` against a preserved `.gitattributes` proves the user's existing override still applies;
- core then Rust then core keeps both registrations; unknown lock content survives; edited section conflicts; edited whole generated file does not acquire a new baseline;
- partial apply accounting remains pinned by Task 1's internal filesystem-failure injection; at the CLI boundary, a renderer unit test serializes a failed `ApplyEnvelope` as one JSON document without adding a production failure hook;
- successful and failed JSON output always parse as one document with an exit code matching the process status.

For both crate kinds, run the generated project with the host Cargo only from the acceptance test:

```sh
cargo build --workspace --offline --locked
cargo test --workspace --offline --locked
```

Set `current_dir` to the generated root. Assert the selected version appears in both the member manifest inheritance chain and Cargo.lock. The runtime binary itself must remain command-free; keep the existing no-async-runtime test green.

Run: `cargo test -p repofolio --test init`

Expected: PASS.

- [ ] **Step 2: Audit packaged assets and update user documentation.**

The templates crate is no longer an empty scaffold. Remove its stale scaffold-only comment and `publish = false`, and add an explicit package `include` list covering `Cargo.toml`, `src/**`, and `data/**`. This makes package contents reviewable; do not publish the crate.

Run:

```sh
cargo package --list -p repofolio-templates --allow-dirty
```

Expected: every `data/repofolio/**` and `data/rust/**` asset appears, including `Cargo.toml.hbs` and `member-Cargo.toml.hbs`; no rendered fixture or temporary file appears.

Update `README.md` with the three approved examples: core init, Rust dry-run, and Rust adoption. State that init is offline, preview uses `--dry-run`, reviewed application repeats the same inputs with `--expect-plan`, and hooks/CI/add/Deno remain outside this slice. Do not claim full M1 completion or Repofolio conformance for generated projects.

- [ ] **Step 3: Run full verification and dogfood checks.**

Run with the shared target directory when available:

```sh
CARGO_TARGET_DIR=/Users/sebastientasson/Workspace/driftsys/folio/target cargo test --workspace
cargo fmt --check
CARGO_TARGET_DIR=/Users/sebastientasson/Workspace/driftsys/folio/target cargo clippy --workspace -- -D warnings
cargo package --list -p repofolio-templates --allow-dirty
```

Then build the binary and dogfood the unchanged check path:

```sh
CARGO_TARGET_DIR=/Users/sebastientasson/Workspace/driftsys/folio/target cargo build -p repofolio
/Users/sebastientasson/Workspace/driftsys/folio/target/debug/folio check . --format json
/Users/sebastientasson/Workspace/driftsys/folio/target/debug/folio check ../git-std --format json
```

Expected: workspace tests, fmt, clippy, and package listing pass. Both dogfood invocations emit valid check reports; record their findings and exit codes without changing unrelated repositories or claiming the M1 dogfood gate complete.

- [ ] **Step 4: Return the final implementation evidence to the controller.**

Return:

- all command results from Step 3;
- the preview/apply sample IDs used in acceptance tests;
- package-list evidence for every bundled asset;
- any platform-specific skipped tests;
- the two dogfood reports and remaining findings;
- confirmation that `git diff` shows no changes to existing check snapshots.

Do not commit, publish, or modify the sibling `git-std` repository; the controller owns review and integration.

## Plan self-review

- **Spec coverage:** Task 1 covers plan identity, observations, safe application, verification, partial failure, result envelopes, path safety, manifest/Cargo decisions, bundled templates, Rust names, ownership, additive lock behavior, managed sections, repeat runs, and all file policies. Task 2 covers CLI arguments/rendering/exit semantics and the shared registry. Task 3 covers packaging, documentation, end-to-end builds, and dogfood evidence.
- **Boundary check:** The plan creates neither hooks nor CI, does not implement `add`/Deno/bootstrap/licensing, and invokes external commands only from acceptance tests and final verification.
- **Type consistency:** Task 1 returns an opaque `PlannedInit`. Task 2 passes that same value to `PreviewEnvelope::from_plan` or `apply_init`; no downstream crate can deserialize or construct effects. Task 3 changes no Rust interface.
- **Authority check:** Exact behavior comes from `docs/design/folio-init.md`. Template whitespace and human rendering are pinned here as implementation choices; changes to ownership, creation/adoption, plan structure, or failure semantics require changing the design first.
