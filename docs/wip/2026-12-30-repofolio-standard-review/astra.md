# Repofolio standard review

**Overall assessment — the model is promising, but the current specification cannot reliably establish conformance or guarantee reproducible tool execution.** Several independent implementations could follow the text faithfully and reach different conclusions about the same repository.

This review covers the supplied standard, schema, ecosystem data and folio documents. It distinguishes specified behaviour from planned behaviour and excludes the known issues in the request. No files were changed.

## Ranked findings

### 1. The repository role cannot reliably activate security requirements

**Critical · Contradiction**

**Location** — `standard/introduction.md`, Repository roles · `standard/project-manifest.md`, Required fields · `schema/project-v1.json`, `category` · `standard/security.md`, Traceability

**Evidence**

> Every conforming repository declares exactly one **role**

> The default role is `source`.

> Project classification. Accepts a single value or a list.

> This section applies **only** when `category = "prebuilts"`.

The schema requires neither a category nor a recognised role. A manifest containing `category = ["prebuilts", "distribution"]` satisfies the schema's category constraints but has no defined traceability obligations under the standard.

**Fix** — Make `role` a required, single-valued enumeration and keep descriptive project classifications in a separate field.

### 2. The executable responsible for enforcing tool pins is itself unpinned

**Critical · Gap**

**Location** — `standard/principles.md`, Hermetic builds · `folio/planning/folio-roadmap.md`, v0.2 · `folio/specification/folio-commands.md`, Hooks

**Evidence**

> Tool versions affecting the output MUST be pinned in the project manifest.

> repo script does git plumbing + installs folio

> folio is the only binary required on `PATH`.

The supplied documents do not establish which exact folio executable bootstrap installs, how that executable authenticates itself or how subsequent invocations enforce the repository's folio version. Two contributors can therefore use different implementations of the same lockfile and command model.

**Fix** — Define a repository-owned launcher that selects and verifies an exact folio release before executing any managed command.

### 3. Bootstrap, wrappers and hooks provide independent execution paths

**Critical · Gap**

**Location** — `standard/directory-layout.md`, Bootstrap script and Task runner wrapper · `folio/specification/folio-commands.md`, Hooks · `folio/planning/folio-plan.md`, architecture decisions 5 and 7

**Evidence**

> Forward all arguments to the underlying task runner if one is detected (typically `just`).

> Install the underlying task runner if missing, OR fall back to a built-in set of commands derived from detected ecosystems.

> `git-std` retains the hook runtime and its prefix semantics

> absolute-path invocation, zero PATH mutation, no shims

Absolute paths protect managed child processes once the intended folio instance is running. They do not establish the identity of the initial runner or the hook runtime.

| Entry point | Remaining drift risk |
|---|---|
| `bootstrap` | No specified exact folio selection or verification procedure. |
| `runw` | An installed runner, a newly installed runner and built-in commands are all permitted. |
| Git hooks | Git starts the hook runtime before folio resolves its managed tools. The selected git-std runtime is unspecified here. |
| `PATH` | A different folio can be selected by a shell, editor, Git client or CI environment. |
| Standalone tools | Direct `prim` and `git std` commands can select different installations. `doctor` detects skew but does not prevent it. |
| `.folio.lock` | No normative requirement to commit and enforce the tool lock on every execution path. |
| `config.<tool>.versions` | No defined reconciliation with lockfile entries or ecosystem-owned pins. |
| CI | No requirement to enter through the same verified launcher as contributors. |

**Fix** — Require bootstrap, `runw`, installed hooks and CI to enter through the same repository-controlled launcher, with explicit rules for unmanaged commands.

### 4. The tool lock does not define a complete trust or consistency model

**Critical · Gap**

**Location** — `folio/planning/folio-plan.md`, architecture decision 5 · `standard/model-layer.md`, Tool version pinning · `folio/specification/folio-commands.md`, Ecosystem representation

**Evidence**

> Pins resolved into `.folio.lock` (`version` + `source` + per-target `sha256`)

> TOFU checksum capture on first resolution

> Generator tool versions MUST be pinned in `config.<tool>.versions` within the project manifest.

> `rustfmt/clippy via rustup; folio drives the owner, pins via rust-toolchain.toml`

The documents identify several sources of version information without defining precedence, lock freshness, missing-target behaviour or when resolution may modify the lock. Trust on first use also leaves the initial resolution dependent on the integrity of the source at that time.

**Fix** — Specify one authority per tool, a versioned and committed lock format, authenticated initial resolution, explicit updates and read-only locked execution that fails on inconsistencies.

### 5. CI specifies two incompatible release orders

**Critical · Contradiction**

**Location** — `standard/ci-cd.md`, stage table and Pipeline triggers · `standard/security.md`, Supply chain · `folio/specification/folio-commands.md`, Version and release path

**Evidence**

> The pipeline MUST include the following stages in order:

The stage table places `publish` before `release`, while the version-tag trigger specifies:

> `build`, `test`, `release`, `publish`, `deploy`

The command specification also says:

> binary publication consumes the relevant packaged artifacts and signatures.

Following the mandatory stage order can publish an artifact before the release stage creates its signature and provenance.

**Fix** — Define release ordering through explicit prerequisites that require completed integrity and signing checks before binary publication.

### 6. The conformance guarantee exceeds what a repository checker can establish

**Critical · Unverifiable**

**Location** — `standard/introduction.md`, Conformance · `standard/security.md`, Supply chain and Secrets · `standard/principles.md`, Hermetic builds and Polyglot parity

**Evidence**

> Failures for any unmet **MUST** rule that applies to the repository.

> CI pipelines MUST run in ephemeral, hermetic environments.

> Secrets MUST NOT be stored in the repository.

> A contract defined once MUST produce semantically equivalent types, serialization, and validation across all target ecosystems.

A checkout cannot establish the isolation of past CI runs, the absence of all secrets or semantic equivalence across all generated implementations. A clean `folio check` report therefore cannot establish the conformance promised by the introduction.

**Fix** — Classify requirements by verification method and distinguish verified, failed, unverified and inapplicable obligations in conformance reports.

### 7. The manifest ownership rule prohibits the reference tool's intended behaviour

**Important · Contradiction**

**Location** — `standard/project-manifest.md`, Tool-namespaced configuration and Metadata vs. configuration · `folio/planning/folio-roadmap.md`, release milestone

**Evidence**

> Tools MUST NOT read or write fields outside their own namespace.

> The standard MUST NOT define prescriptive fields outside the `config` namespace.

> folio owns the manifest's `version`/`versioning` fields, git-std computes.

A literal implementation cannot even read the repository's name or role. The role and versioning scheme also prescribe behaviour despite being top-level metadata.

**Fix** — Define shared standard-owned fields with explicit read and mutation permissions, and apply namespace isolation to private configuration only.

### 8. Manifest discovery can silently select a different project definition

**Important · Contradiction**

**Location** — `standard/directory-layout.md`, Core files · `standard/project-manifest.md`, Schema identification · `folio/specification/folio-check.md`, manifest discovery · `folio/specification/folio-init.md`, core files

**Evidence**

> `project.yaml` | **MUST**

> Implementations MUST accept all three.

> `project.toml` over `project.yaml`, and `project.yaml` over `project.json`, silently

The initializer specifies `project.toml`, while the mandatory layout requires YAML. Adding the YAML file to satisfy the layout can create a second manifest that folio silently ignores.

**Fix** — Require exactly one recognised manifest, reject duplicates and designate one preferred format for new repositories.

### 9. Ecosystem activation has incompatible definitions and can suppress validation

**Important · Contradiction**

**Location** — `standard/directory-layout.md`, Ecosystem layer · `standard/appendices.md`, Appendix A, Activation · `folio/specification/folio-check.md`, Rust layer

**Evidence**

> The presence of any marker file at the repository root activates the ecosystem's rules.

> `Cargo.toml` file exists at the repository root **and** declares a `[workspace]` table.

> a missing or unparseable `Cargo.toml` is treated as "not detected"

A standalone Cargo package produces different activation results under the generic and Rust-specific rules. A malformed workspace manifest can cause an entire layer of checks to disappear.

**Fix** — Define separate activation predicates and conformance markers, with explicit states for absent, active, invalid and unsupported ecosystems.

### 10. Repository-local executable definitions can replace trusted defaults

**Important · Gap**

**Location** — `folio/specification/folio-commands.md`, Ecosystem representation and Command resolution

**Evidence**

> Local shadows built-in.

> **An ecosystem definition is executable content.**

> Remote ecosystems therefore require the same pinning and checksum discipline `folio tools` applies to binaries

The supplied model protects downloaded definitions but does not specify a trust boundary for repository-local replacements, including when inspecting an unfamiliar checkout. It also leaves remote versus local precedence incomplete.

**Fix** — Specify deterministic source precedence, surface every replacement and separate passive inspection from execution requiring repository trust.

### 11. The standard has no reproducible version or migration contract of its own

**Important · Gap**

**Location** — `standard/introduction.md`, Status · `standard/project-manifest.md`, Schema identification · `folio/specification/folio-check.md`, Schema validation

**Evidence**

> **Status:** Draft · v0.1

> The `$schema` URL is the **sole** version discriminator

> Additive changes to a schema version are made in place

> bundled into the `repofolio-manifest` crate

The schema URL identifies a manifest format, but it does not identify a revision of the layout, security rules, grammar or ecosystem requirements. Different folio releases can therefore evaluate the same checkout against different bundled rules without the repository changing.

**Fix** — Publish immutable standard releases and define how repositories select, validate, migrate and retain compatibility with each release.

### 12. The schema does not enforce its own claimed discriminator or several manifest contracts

**Important · Contradiction**

**Location** — `standard/project-manifest.md`, Schema identification, Required fields and Recommended fields · `schema/project-v1.json`, root and properties

**Evidence**

> The manifest MUST declare its schema via the `$schema` field.

> `"required": ["name", "version"]`

> `"additionalProperties": false`

> List of `{name, email?}` entries

> Project authors in 'Name <email>' format.

The schema accepts a missing or arbitrary string-valued `$schema`, accepts unrestricted version strings, rejects the documented author objects and has no property for the recommended `deprecated` field. These discrepancies remain independently of the already known missing fields.

**Fix** — Derive the manifest reference and validation fixtures from one versioned data model, including positive and negative examples for every documented field.

### 13. Progressive adoption ends at the CI boundary

**Important · Smell**

**Location** — `standard/principles.md`, Core first · `standard/directory-layout.md`, Core directories · `standard/ci-cd.md`, mandatory stages

**Evidence**

> small mandatory **core** and adds ecosystem and capability layers as needed

> A conforming repository MUST declare a CI pipeline.

> `publish` | Snapshot or release artifact publication

> `deploy` | Tag pipeline only: deployment, release notes, archives

Even a repository that has nothing to publish or deploy must declare those stages. Mandatory `docs/` and `scripts/` also impose structure before a repository needs their contents.

**Fix** — Define a genuinely small core and activate additional obligations through explicit capabilities such as code generation, publication, deployment and artifact distribution.

### 14. Generated-code integrity lacks an interoperable file format and complete drift detection

**Important · Gap**

**Location** — `standard/directory-layout.md`, Generated code · `standard/model-layer.md`, Generation pipeline

**Evidence**

> MUST contain a checksum file recording the SHA-256 of the input model files.

> MUST update the `.codegen-checksum` file in each output directory.

> `git diff --exit-code` on `**/generated/**`

The checksum format, input ordering, path representation, generator identity and treatment of shared outputs are unspecified. The prescribed Git comparison also misses newly generated untracked files.

**Fix** — Define a canonical checksum manifest and require regeneration checks that detect modified, deleted, newly created and stale outputs.

### 15. Release traceability records existence without defining verification

**Important · Gap**

**Location** — `standard/security.md`, Supply chain, Release manifest and Retention

**Evidence**

> Release artifacts MUST be signed

> `artifacts[]` | List of artifacts with name, type, SHA-256

> Tags alone are mutable; both tag **and** commit SHA are required.

> Rollback is performed by pointing consumers at a prior release tag.

There is no normative signature discovery, trusted signer identity, verification procedure or binding between the artifact, SBOM, provenance and source commit. Rollback relies on the mutable reference that the chapter itself identifies as insufficient.

**Fix** — Specify a machine-readable release manifest and verification procedure that binds every artifact and attestation to an immutable release identity and trusted signer.

### 16. Security obligations lack defined evidence and assessment boundaries

**Important · Unverifiable**

**Location** — `standard/security.md`, Supply chain, SBOM and vulnerability tracking, Retention

**Evidence**

> SLSA Level 3 is the target conformance level for `prebuilts` repositories.

> Known-vulnerable dependencies without a fix MUST be documented in `VULNERABILITIES.md` with risk assessment and mitigation.

> Prebuilts repositories MUST NOT delete prior releases except via an explicit documented retention policy.

The target has no stated assessment procedure. Vulnerability knowledge depends on a database and assessment time, while retention compliance requires historical evidence unavailable from a single checkout.

**Fix** — Specify the applicable assessment framework, evidence sources, database snapshot or assessment date, exception process and retention audit records.

### 17. Bootstrap's mandatory operations conflict with its environmental restrictions

**Important · Contradiction**

**Location** — `standard/directory-layout.md`, Bootstrap script · `standard/model-layer.md`, Tool version pinning · `folio/planning/folio-plan.md`, architecture decision 5

**Evidence**

> Be executable on a fresh clone with no prior setup.

> Initialize submodules if `.gitmodules` exists.

> MUST NOT require credentials, network access beyond public package mirrors, or sudo.

> `github-release` (driftsys tools, shfmt, shellcheck, actionlint, gitleaks — raw release assets

Private submodules can require credentials, missing LFS support requires prior installation, and release assets are not necessarily public package mirrors. The specification provides no applicable exception or degraded completion state.

**Fix** — Define minimum prerequisites, supported network policies, authenticated-resource handling and separate exit outcomes for completed setup and missing prerequisites.

### 18. The canonical project version still has multiple independently editable copies

**Important · Smell**

**Location** — `standard/versioning.md` · `standard/project-manifest.md`, Versioning scheme · `standard/appendices.md`, Appendix A, Workspace configuration · `standard/foliofile-grammar.md`, §10

**Evidence**

> Workspace members inherit the canonical version from the manifest.

> Declare a `[workspace.package]` block with `version`, `edition`, and `license` shared across crates.

> `version := "0.1.0"`

The Rust workspace introduces another version value, and the worked Foliofile introduces a third. The planned bump workflow provides an owner for mutation but the standard does not define derivation, mismatch detection or recovery after a partial update.

**Fix** — Designate every ecosystem version copy as a derived value, require equality checks and remove independently maintained version literals from examples.

### 19. Calendar versioning has no operational definition

**Important · Gap**

**Location** — `standard/versioning.md` · `standard/project-manifest.md`, Versioning scheme · `standard/security.md`, Traceability layout

**Evidence**

> `calver` — Calendar Versioning with a format string

> Stability guarantees apply only at version `1.0.0` and above.

> `vX.Y.Z/`

No field or syntax is defined for the format string, and the specification supplies no ordering, timezone, collision or increment rules. The draft-status convention and release-directory example assume a version structure that calendar schemes need not share.

**Fix** — Define a complete calendar-version configuration and scheme-specific comparison, stability, tagging and release-path rules.

### 20. Managed Foliofile sections have no reliable end boundary

**Important · Contradiction**

**Location** — `standard/foliofile-grammar.md`, §§4.8, 7.1–7.2 and 10 · `standard/directory-layout.md`, Composable sections

**Evidence**

> Content between two `folio:<name>` markers is owned by that tool.

> A marker without `folio:` prefix is an ordinary comment and does not establish a managed section.

> `# ── user additions below ──────────────────`

The example's user boundary has no defined closing semantics. The last managed section either lacks an ending marker or extends into user recipes, creating a risk of unintended modification.

**Fix** — Adopt explicit paired opening and closing markers, with conflict handling and ownership checks equivalent to those specified for `.gitignore` in `folio-init.md`.

### 21. The Foliofile grammar is incomplete and admits ambiguous parses

**Important · Gap**

**Location** — `standard/foliofile-grammar.md`, §§4.7, 5.1–5.4 · `standard/directory-layout.md`, Supported syntax subset

**Evidence**

> `recipe-body   = *(command-line / blank-line-in-body)`

> `command-text  = *(command-char / interp)`

> `recipe-header = recipe-name *WSP [params] *WSP ":" *WSP [deps] NEWLINE`

> A blank line or a non-indented line ends the recipe body.

Neither `command-char` nor `blank-line-in-body` is defined. The header permits zero whitespace before parameters, so `buildx:` can be parsed as a name or as `build` with parameter `x`. The layout also promises multiline continuation without a corresponding production.

**Fix** — Complete the productions, require a parameter separator, remove conflicting blank-line rules and publish parser fixtures with expected syntax trees.

### 22. Foliofile argument and substitution semantics are insufficient for portable execution

**Important · Gap**

**Location** — `standard/foliofile-grammar.md`, §§5.4–5.5, 6.4–6.5 and 10 · `folio/specification/folio-commands.md`, Tool argument forwarding

**Evidence**

> Parameters are positional; defaults MUST be string literals.

> `dep = identifier [":" identifier]`

> `./scripts/deploy.sh {{target}}`

> Arguments after `--` go to the underlying tool only when an ecosystem is explicitly selected

The grammar does not describe passing arguments to dependencies, missing or surplus arguments, repeated parameter names, or whether substitution produces shell text or a single argument. The interaction between recipe parameters and forwarded tool arguments is also unspecified.

**Fix** — Define argument binding, forwarding boundaries, substitution and quoting semantics, including test cases for whitespace, empty values and shell metacharacters.

### 23. Recipe failure statuses have two incompatible meanings

**Important · Contradiction**

**Location** — `standard/foliofile-grammar.md`, §§6.1 and 9

**Evidence**

> A non-zero exit from any command terminates the recipe with that status.

> `1` | Recipe ran but a command failed

> `2` | Usage error (unknown recipe, unresolved variable)

> `3` | Parse error

A command returning status 2 or 3 can be indistinguishable from a runner error. A command returning another status has no clear representation under the exit-code table.

**Fix** — Choose either normalised runner statuses with structured child-process details or transparent status propagation with a separate diagnostic channel.

### 24. Ecosystem authority is split between incomplete normative text and incomplete data

**Important · Smell**

**Location** — `standard/appendices.md`, Appendices C and D · `standard-ecosystems/{android,aosp,rust}/README.md` and `folio.ecosystem.toml` · `folio/specification/folio-commands.md`, Ecosystem representation

**Evidence**

> See the full specification for Android (AGP / Gradle) ecosystem rules.

> Implements Repofolio Standard Appendix C.

> Inputs, templates, patches, sections, and commands are intentionally omitted from the v0.1 scaffold.

> Markers give both detection and the FOLIO-101/102 conformance rules.

The supplied Android and AOSP appendices refer to rules they do not contain, while the corresponding data declares implementation without providing those rules. Rust has substantive prose requirements, but the supplied ecosystem definition does not encode them.

**Fix** — Establish a versioned ecosystem specification with executable definitions, published conformance fixtures and an explicit implementation status for each ecosystem.

### 25. Core principles prescribe implementation and layout choices that their own appendices violate

**Important · Contradiction**

**Location** — `standard/principles.md`, Separation of concerns and Tool-agnostic · `standard/appendices.md`, Appendix A, Directory layout · `standard/foliofile-grammar.md`, §6.5

**Evidence**

> benchmarks, demos, in-house tooling, and orchestration scripts MUST occupy distinct top-level directories with independent CI policies.

> `└── benches/` — criterion benchmarks (optional)

> It MUST NOT reference `folio` or any other specific implementation in normative sections.

> For the reference implementation this is `dax`'s cross-platform shell.

The Rust appendix explicitly places benchmarks inside crates, conflicting with the universal top-level requirement. The normative grammar also embeds implementation choices that the principles prohibit, without establishing why conformance depends on them.

**Fix** — Keep universal requirements limited to observable outcomes, delegate native layout conventions to ecosystem specifications and move implementation notes into informative material.

## Architecture assessment

| Option | Maintainer cost | User cost | Version drift risk |
|---|---|---|---|
| **A. Independent pinned binaries** | High. Separate releases, installers, compatibility testing, JSON contracts and diagnostics. | Moderate. One normal entry point, several installations and possible compatibility failures. | Medium with enforced locks, higher through independent entry points. |
| **B. One binary linking crates** | Moderate initially if APIs exist, otherwise high. Requires library boundaries, dependency coordination and a hook integration strategy. | Lowest. One executable, installation and version. | Low for embedded functionality. External ecosystem tools still require pins. |
| **C. One release shipping three tested binaries** | Moderate. Coordinated builds, packaging and integration testing while retaining process boundaries. | Low. One installation and supported version combination. | Low when the launcher enforces the bundled versions. |
| **D. Monorepo building three binaries** | Lower coordination cost for cross-tool changes, with shared development infrastructure. | Depends on packaging and release policy. | Unchanged by repository consolidation alone. |

**Recommendation now — C, with D if the same maintainer owns all three tools and frequently changes their contracts together.**

The current plan has a legitimate advantage. Its CLI contracts serve folio, automation and independent users alike, and the same orchestration mechanism can manage external tools.

However, unstable contracts make independent release schedules expensive. Exact pins preserve a selected combination, but they do not establish that the combination works.

Ship one tested tool suite with one version, one launcher and one installation procedure. Keep the three executables and their internal responsibilities separate.

Allow independent tool releases later when compatibility tests, JSON schemas, exit semantics, migration rules and support windows are established.

Choose B if independent prim and git-std usage becomes marginal, or measurements demonstrate that process boundaries impose substantial operational costs.

Repository topology and release topology are separate decisions. A monorepo alone solves neither installation complexity nor version drift.

## Overall judgement

Repofolio has a useful organising model, but its mandatory core is too broad and its conformance claims exceed the available evidence. The largest structural weakness is the absence of a consistent authority for rules, versions and execution.

The first three changes I would make are:

1. **Define the conformance model.** Separate the mandatory core, ecosystem rules, optional capabilities and externally evidenced obligations.
2. **Establish one execution authority.** Ship a tested tool suite governed by a verified repository launcher and a committed, enforceable lock.
3. **Unify the specification and its data.** Publish immutable standard versions, reconcile the manifest schema, complete the grammar and test all three against shared conformance fixtures.