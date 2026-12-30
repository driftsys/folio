# Review of the Repofolio standard and its model

All paths are relative to `/private/tmp/gpt-tasks/repofolio-review-src/`. Everything below was verified by reading the files. Uncertain points are marked.

## Findings (most severe first)

**1. Critical — unverifiable — conformance cannot be shown by any implementation**
- Location: `review/standard/introduction.md`, "Conformance".
- Evidence: "A conforming implementation (e.g., `folio`) MUST report: Failures for any unmet **MUST** rule that applies to the repository."
- Why: most MUST rules cannot be checked from a checkout ("CI pipelines MUST run in ephemeral, hermetic environments", "MUST NOT be hand-edited", "Every build stage MUST be reproducible"). The rules have no identifiers and no verification method. `folio check` has five codes, of which two are generic path-presence codes.
- Fix: give every rule an identifier and a verification class (static, CI-run or manual attestation), and require implementations to report only the static class.

**2. Critical — gap — a repository cannot declare which version of the standard it follows**
- Location: `review/standard/project-manifest.md`, "Schema identification"; `review/standard/introduction.md` ("Status: Draft · v0.1"); `review/folio/planning/folio-roadmap.md`, v0.4.
- Evidence: "The `$schema` URL is the **sole** version discriminator ... Additive changes to a schema version are made in place". The roadmap plans "`migrate`: spec-version migrations".
- Why: the URL versions only the manifest schema, and `v1.json` changes in place while folio bundles a compile-time copy. Layout, CI and security rules have no version at all, so the rule set depends on the folio binary that runs, and `migrate` has no recorded starting version.
- Fix: add a standard version to the repository (manifest or lock), make published schema files immutable, and define how a rule may change between versions.

**3. Critical — gap — nothing pins folio, and folio is the root of every other pin (question 5)**
- Location: `review/folio/specification/folio-commands.md`, "Hooks" (PATH rule); `review/folio/planning/folio-plan.md`, decision 5; `review/folio/design/folio-init.md`, "Lock format and repeat runs".
- Evidence: "folio is the only binary required on `PATH`"; "`bootstrap` shrinks to *git plumbing + install folio*"; the lock holds "`ecosystems`, `files` and `sections`", with no folio version field. The roadmap also plans `self-update`.
- Why: the answer to question 5 is no. `.folio.lock` can pin prim and git-std, but the folio that reads the lock, parses their JSON and carries the built-in rules is the one on PATH.
- Drift entry points:
  - `bootstrap` installs an unspecified folio version, with no checksum requirement.
  - `runw` installs "the underlying task runner if missing", with no version.
  - Hooks fired by git resolve `folio` (and `git-std`, see finding 5) from PATH.
  - Recipe bodies are shell text and resolve `prim` or `cargo` from PATH, because the plan forbids "PATH/env activation".
  - `.folio.lock` uses "TOFU checksum capture on first resolution" per target, so a target that nobody resolved before is trusted on first use in CI. This last point is uncertain, because the lock workflow is not specified.
  - `toolchain-managed` tools pin through `rust-toolchain.toml`, which is only SHOULD.
  - `config.<tool>.versions` is a second, unconnected pin location.
  - No document says which folio versions accept which prim or git-std JSON contract versions.
- Fix: record a required folio version in the repository, make folio refuse to run on a mismatch, and make `bootstrap` install exactly that version with a committed checksum.

**4. Critical — contradiction — "role" and `category` are three different things**
- Location: `review/standard/introduction.md`, "Repository roles"; `review/standard/project-manifest.md`, "Required fields"; `review/schema/project-v1.json`, `category`; `review/folio/specification/folio-commands.md`, "Version and release path".
- Evidence: introduction: "declares exactly one **role** ... The default role is `source`". Manifest chapter: `category` is a required field. Schema: `category` is optional, "Accepts a single value or a list", with examples "manifest, specification, application, service, library, tool, binary, distribution, configuration". Command model: "libraries may publish source packages, tools may publish both".
- Why: `source` and `prebuilts` are absent from the schema vocabulary, yet the Security chapter applies "**only** when `category = "prebuilts"`". The trigger of the strictest rules is undefined.
- Fix: separate `role` (closed enumeration, one value, drives rules) from `category` (descriptive), and put both in the schema.

**5. Important — contradiction — the hook path needs git-std on PATH, against the PATH rule**
- Location: `review/folio/specification/folio-commands.md`, "Hooks"; `review/folio/planning/folio-plan.md`, decision 5 and M4.
- Evidence: "folio is the only binary required on `PATH`"; "no shims"; but "Git-fired hooks run `git std hook run` (git is the caller)" and "`hooks`: generate/validate files + shims".
- Why: git can run `git std` only if `git-std` is on PATH or if a shim embeds a cache path, which the PATH rule itself rejects ("embed cache paths that break on every version bump"). The hook runtime is therefore unpinned or the rule is broken.
- Fix: make the git hook a fixed script that calls `folio hook <name>`, and let folio run the pinned git-std by absolute path.

**6. Important — smell — tool pins have at least four sources of truth, and the standard does not know the lock**
- Location: `review/standard/principles.md` (3); `review/standard/model-layer.md`, "Tool version pinning"; `review/standard/appendices.md`, Appendix A; `review/folio/planning/folio-plan.md`, decision 5.
- Evidence: "Tool versions affecting the output MUST be pinned in the project manifest"; "pinned in `config.<tool>.versions`"; "`rust-toolchain.toml` | **SHOULD**"; "Pins resolved into `.folio.lock`"; skill versions are in "upskill's own config file".
- Why: no precedence is defined. `.folio.lock` does not appear anywhere in `review/standard/`, so no rule requires it to be committed, and `folio init` does not stage it. The lock also stores file-ownership hashes, which is a different concern from pins.
- Fix: define one normative pin file with its format in the standard, require it to be committed, and separate the generation ledger from it.

**7. Important — gap — `bootstrap` and `runw` download and run executables with no integrity rule**
- Location: `review/standard/directory-layout.md`, "Bootstrap script" and "Task runner wrapper (`runw`)"; `review/standard/security.md`, "Supply chain".
- Evidence: `runw` MUST "Install the underlying task runner if missing"; bootstrap "MAY install ecosystem toolchains automatically". The Security chapter covers only outputs ("Release artifacts MUST be signed").
- Why: the standard requires two scripts that install software and sets no version or checksum rule for them. The standard therefore weakens the supply chain that the Security chapter protects.
- Fix: require that every download made by a required script is pinned by version and verified against a committed checksum.

**8. Important — smell — `runw` is a required file with no function in the folio model**
- Location: `review/standard/directory-layout.md`, "Core files"; `review/folio/specification/folio-check.md`, "Core layer".
- Evidence: "`runw` | **MUST** | Task runner wrapper". In `review/folio/`, the only occurrence of `runw` is the required-path list of `folio check`. The command model, the plan and `folio init` never use or create it.
- Why: `folio check` fails every repository that `folio init` creates, for a file the model replaced with "`folio <name>`". It also duplicates `bootstrap` as an installer.
- Fix: remove `runw` from the core, or define it as the single pinned entry point that installs and runs the required folio version.

**9. Important — smell — repository recipes can replace `check`, the hooks and other built-ins**
- Location: `review/folio/specification/folio-commands.md`, "Command resolution"; `review/standard/foliofile-grammar.md`, §10.
- Evidence: "`folio <name>` selects a repository recipe first ... including native commands". The worked example has `fmt:` with the body `@folio fmt`.
- Why: a `check:` recipe with an empty body makes `folio check` pass in CI, so the conformance gate is under the control of the repository it checks. The standard's own example is an infinite recursion under the new rule, and the model does not say how a cycle is detected across spawned processes.
- Fix: make conformance and management commands unshadowable (or make CI call `folio::check` by rule), and define cross-process recursion detection.

**10. Important — contradiction — managed sections have no end, and the examples break the ownership rule**
- Location: `review/standard/foliofile-grammar.md`, §7.1, §7.2, §8, §10; `review/folio/specification/folio-init.md`, "Rust creation and adoption".
- Evidence: "Content between two `folio:<name>` markers is owned by that tool"; "A marker without `folio:` prefix is an ordinary comment and does not establish a managed section". The example ends the Android section with `# ── user additions below ──`.
- Why: by the rule, the last section has no end, or the user recipes after the plain comment belong to `folio:android` and may be deleted. The code `foliofile-section-nest` cannot occur without end markers. `.gitignore` uses a different syntax, `# BEGIN folio:rust` / `# END folio:rust`.
- Fix: use one begin/end marker pair for all managed files and define it once.

**11. Important — gap — the grammar is incomplete and its exit rules conflict**
- Location: `review/standard/foliofile-grammar.md`, §4.7, §5.3, §5.4, §5.5, §6.1, §6.5, §9; `review/folio/planning/folio-roadmap.md`, v0.3.
- Evidence:
  - `command-char` and `blank-line-in-body` are used but never defined.
  - §4.7 says "A blank line ... ends the recipe body", yet the body rule allows blank lines.
  - Recipes have parameters, but `dep = identifier [":" identifier]` cannot pass arguments.
  - There is no escape for a literal `{{`.
  - §6.1 says a failure "terminates the recipe with that status"; §9 says "1 | Recipe ran but a command failed", and codes 2 and 3 are also reserved.
  - The grammar names the shell `dax`; the roadmap says `deno_task_shell`.
- Why: two implementations will parse and run the same file differently. Whether each line runs in its own shell is not stated.
- Fix: complete the ABNF, define argument passing, define per-line or per-body execution, and choose one exit-code rule.

**12. Important — contradiction — two chapters define different Foliofile subsets**
- Location: `review/standard/directory-layout.md`, "Supported syntax subset"; `review/standard/foliofile-grammar.md`, §2, §4.5, §11.
- Evidence: layout chapter: "Multi-line commands via indented continuation" and "Features outside this subset ... MAY be used". Grammar: "Continuation lines ... are **not** part of the subset", a parser MUST "Reject any file that uses a feature outside the subset", and such files "MUST NOT be named `Foliofile`".
- Why: a file can be conforming under one chapter and rejected under the other.
- Fix: delete the subset description from the layout chapter and link to the grammar.

**13. Important — smell — the project version has several sources and no reconciliation rule**
- Location: `review/standard/project-manifest.md`, "Versioning scheme"; `review/standard/versioning.md`; `review/standard/appendices.md`, Appendix A; `review/standard/foliofile-grammar.md`, §10; `review/folio/specification/folio-init.md`.
- Evidence: "Workspace members inherit the canonical version from the manifest"; Appendix A requires "`[workspace.package]` block with `version`"; the worked example has `version := "0.1.0"`; init says "Existing Cargo versions shall not be rewritten".
- Why: Cargo cannot inherit from `project.toml`, so two files hold the version and no rule requires them to be equal. `calver` is "with a format string", but no field holds that string. `versioning.md` repeats the manifest section word for word.
- Fix: state which file is authoritative, add an equality rule that a tool can check, define the calver format field, and keep the text in one chapter.

**14. Important — contradiction — the manifest chapter and the schema disagree on more fields than the known two**
- Location: `review/standard/project-manifest.md`, "Required fields" and "Recommended fields"; `review/schema/project-v1.json`.
- Evidence:
  - `$schema`: "MUST declare its schema" in the standard; not in `required` in the schema.
  - `name`: "Short identifier (kebab-case recommended)" against "Reverse-domain project identifier. Globally unique".
  - `authors`: "List of `{name, email?}` entries" against strings "in 'Name <email>' format".
  - `deprecated` is recommended, but `additionalProperties: false` rejects it.
  - The schema has `process`, `dependencies`, `references`, `classification`, `labels` and `upstream`, which the standard never mentions, although "The top-level fields defined above are reserved for the standard".
- Why: a manifest written from the standard fails `folio check`, and the schema carries a traceability model that the standard does not describe.
- Fix: generate the field tables of the chapter from the schema, and decide whether the traceability fields belong to this standard.

**15. Important — contradiction — manifest file name and precedence**
- Location: `review/standard/directory-layout.md`, "Core files"; `review/standard/project-manifest.md`; `review/folio/specification/folio-check.md`, "Manifest discovery"; `review/folio/specification/folio-init.md`.
- Evidence: core table: "`project.yaml` | **MUST**". Manifest chapter: "MAY use `.toml`, `.yaml`, or `.json`". Check: selects "`project.toml` over `project.yaml` ... silently". Init: "Multiple manifests ... shall fail before writes".
- Why: the standard defines no behaviour for two manifests, and the two folio commands behave differently. Each tool that reads the manifest must support three parsers.
- Fix: choose one canonical format, or state in the standard that more than one manifest is an error.

**16. Important — contradiction — three definitions of an active ecosystem**
- Location: `review/standard/directory-layout.md`, "Ecosystem layer"; `review/standard/introduction.md`, "Conformance"; `review/folio/decisions/0007-rust-init-requires-explicit-ecosystem-selection.md`; `review/folio/specification/folio-check.md`.
- Evidence: "The presence of any marker file at the repository root activates the ecosystem's rules"; conformance applies to "declared ecosystems"; AD-0007: "Only `--ecosystem rust` activates Rust initialization", with registration in the lock; check: "Activation is a dedicated content check ... not a marker-presence test".
- Why: the standard has no declaration mechanism. The rule "For each declared ecosystem ... the marker files ... are present" is circular. The data-only `[markers]` format cannot express the activation of the first built-in ecosystem.
- Fix: make activation an explicit declaration in the repository and use markers only to warn about undeclared ecosystems.

**17. Important — smell — the core is not small, which conflicts with "progressive adoption"**
- Location: `review/standard/principles.md` (1); `review/standard/directory-layout.md`, "Core layer"; `review/standard/ci-cd.md`; `review/standard/security.md`; `review/standard/appendices.md`.
- Evidence: "starts from a small mandatory **core**"; but every repository MUST have nine core paths, a five-stage pipeline, "Release artifacts MUST be signed" and "Every release MUST include an SPDX 2.3+ SBOM". Also "All Rust crates MUST live under `crates/`" and "bare Make ... **not conforming**".
- Why: there are no conformance levels, so an existing repository is non-conforming until it adopts everything, including a restructure.
- Fix: define levels (for example layout, automation, release) and allow a repository to claim one level.

**18. Important — contradiction — the standard breaks its own tool-agnostic and namespace rules**
- Location: `review/standard/principles.md` (7); `review/standard/project-manifest.md`, "Tool-namespaced configuration" and "Metadata vs. configuration"; `review/standard/foliofile-grammar.md`, §6.2 and §7.3; `review/standard/appendices.md`, Appendix B.
- Evidence: "It MUST NOT reference `folio` or any other specific implementation in normative sections", against "If `folio run` is invoked", "`folio:core` | Core recipes injected by `folio init`", `[config.folio]` and `[config.git-std]`. Also "Tools MUST NOT read or write fields outside their own namespace", while the roadmap says "folio owns the manifest's `version`/`versioning` fields, git-std computes". Also "The standard MUST NOT define prescriptive fields outside the `config` namespace", while `versioning` and `category` change which rules apply. `[config.repofolio]` names the standard, not a tool.
- Why: these three rules cannot be satisfied by the text or by the planned tools, and no tool can verify them.
- Fix: delete principle 7 or rename the markers and examples neutrally; allow all tools to read root fields; name the one tool that may write `version`.

**19. Important — unverifiable — Security chapter**
- Location: `review/standard/security.md`; `review/standard/directory-layout.md`, "Bootstrap script"; `review/folio/planning/folio-plan.md`, decision 5 and §1.3.
- Evidence:
  - "CI pipelines MUST run in ephemeral, hermetic environments", while bootstrap may use "public package mirrors" and `folio all` "may need network access".
  - "Secrets MUST NOT be stored in the repository".
  - "Known-vulnerable dependencies without a fix MUST be documented in `VULNERABILITIES.md`", while scanning is only SHOULD.
  - "SLSA Level 3 is the target" has no requirement keyword.
  - "MUST NOT delete prior releases except via an explicit documented retention policy".
- Why: none of these can be checked from the repository. The model also cannot meet its own level: tool integrity is trust-on-first-use, and the plan says upskill ships "no signature, provenance or SBOM".
- Fix: restrict the chapter to requirements that have a checkable artifact (a file, a signature or a provenance document), and say which role each one applies to.

**20. Important — contradiction — CI stage order and scope**
- Location: `review/standard/ci-cd.md`; `review/folio/specification/folio-commands.md`, "Version and release path".
- Evidence: "MUST include the following stages in order": build, test, publish, release, deploy. The tag trigger lists "`build`, `test`, `release`, `publish`, `deploy`". The command model says "There is no standard `deploy` command" and puts SBOM and provenance in `pack`, not in `release`.
- Why: the chapter contradicts itself on the order. A library must declare a `deploy` stage. Stage names are specific to one CI provider's model, and "merge-blocking" is a forge setting that a tool cannot read from the files.
- Fix: specify required checks and their triggers, not stage names, and align them with the operation list.

**21. Important — smell — Appendix B "C-Certified" is over-specified and conflicts with the command model**
- Location: `review/standard/appendices.md`, Appendix B; `review/folio/specification/folio-commands.md`, "C/C++ baseline"; `review/folio/planning/folio-roadmap.md`, v0.4.
- Evidence: "Every tool affecting the build output MUST be qualified"; "MC/DC coverage (DO-178C) | error"; "Sanitizers | ASan, UBSan, TSan | required in test pipelines". Command model: "Sanitizer test profiles are optional" and "not a certification implied by this stack". Roadmap: "rather than naming the language ecosystem certified". Also "`compile_commands.json` | **SHOULD** | ... (generated, gitignored)".
- Why: the tool-qualification rule would apply to folio and prim themselves. The variant has no activation rule. A SHOULD on a file that is ignored by git produces a warning on every clean checkout.
- Fix: move safety policy to a separate optional profile document and remove generated files from the marker tables.

**22. Minor — gap — the shipped ecosystem data does not match the appendices or the rollout**
- Location: `review/standard-ecosystems/*/folio.ecosystem.toml` and `README.md`; `review/standard/appendices.md`, Appendices C and D; `review/folio/specification/folio-commands.md`, "Built-in rollout".
- Evidence: the android README says "Implements Repofolio Standard Appendix C"; Appendix C says only "See the full specification for Android (AGP / Gradle) ecosystem rules". The three data files contain only a name and `version = 1`. There is no data for C/C++, which has the longest appendix. The command model says Android and AOSP "remain specialized plugins".
- Why: the standard ships data for ecosystems that it does not specify and that the tool treats as plugins. `version` in the data and `revision` in the lock are two unexplained version numbers.
- Fix: ship data only for ecosystems that have a complete appendix, and define `version` against `revision`.

**23. Minor — smell — the core layer has two names, and so do other concepts**
- Location: `review/standard/foliofile-grammar.md`, §7.3; `review/folio/specification/folio-commands.md`, principle 5; `review/folio/design/folio-init.md`, lock example.
- Evidence: "`folio:core` | Core recipes"; "`repofolio` is always active"; `[ecosystems.repofolio]`.
- Why: the section of the core ecosystem should be `folio:repofolio` by the naming rule. "Layer", "ecosystem" and "plugin" are also used for the same kind of thing, and `config.repofolio` exists beside `config.folio`.
- Fix: choose one name for the core and one term for the extension unit, and add both to the glossary.

**24. Minor — gap — the content of `.githooks/` is not defined**
- Location: `review/standard/directory-layout.md`, "Core directories"; `review/folio/specification/folio-commands.md`, "Hooks".
- Evidence: "`.githooks/` | **SHOULD** | Shared Git hooks (activated via `core.hooksPath`)", against "The `.hooks` files reduce to one line each: `~ folio run pre-commit`".
- Why: git runs executables named `pre-commit`, not `pre-commit.hooks`. The `.hooks` format and its `~`, `!`, `?` prefixes belong to git-std and are not in the standard, so a second implementation cannot produce a working directory.
- Fix: define the hook file format in the standard, or state that the directory holds plain git hook executables.

**25. Minor — gap — the `*` segment fails in zsh**
- Location: `review/folio/specification/folio-commands.md`, "Addressing".
- Evidence: "`rust::*::build` glob at segment level".
- Why: zsh, the default macOS shell, stops with "no matches found" on an unquoted, unmatched `*`, so the documented form fails unless quoted. This is from general zsh behaviour, not from a test.
- Fix: document quoting, or use a separator that shells do not expand.

## Overall judgement

The standard is a draft of good intentions, not yet a contract. Its rules have no identifiers, no version and mostly no check, and its three layers (standard text, schema, folio documents) each describe a different model. The folio documents are more precise than the standard, but they add a second problem: every guarantee depends on a folio binary that nothing pins. The model's claim of one source of truth fails for the version, the tool pins, the manifest file and the role.

The three changes to make first:
1. Number every rule with a verification class and add a standard version to the repository (findings 1, 2).
2. Define one pin file in the standard that includes folio itself, and make folio, `bootstrap` and the hooks enforce it (findings 3, 5, 6, 7).
3. Make the schema the single definition of the manifest, with `role` separated from `category` and one manifest file name (findings 4, 14, 15).

## Architecture assessment (question 8)

The maintainer's doubt is justified. The stated reason for plan (a), "One contract instead of two", holds only when the contract is stable. All three tools are pre-1.0, and folio has no integration code yet.

- **(a) Pinned binaries through CLI and JSON (current plan).** Maintainer: highest cost. Three release pipelines, versioned JSON schemas, and an installer (fetch, verify, cache, mirror, bundle) that must exist before the first delegated command. Each breaking change needs a tool release, a folio release, and a lock update in every repository. User: one visible binary, but a hidden cache, a lock and a compatibility matrix to understand. Drift: high until folio itself is pinned (finding 3).
- **(b) One binary that links prim and git-std as crates.** Maintainer: needs library APIs (the plan deleted the prim library split), but the compiler checks the contract at no extra cost, which suits one person working with agents. User: lowest cost — one file, one version, no network, and hooks work. Drift: none inside the binary; standalone `prim` or `git-std` on PATH can still differ. External tools (shfmt, shellcheck) still need an installer.
- **(c) One release with three binaries at tested versions.** Maintainer: low cost — one bundling and integration-test job; contracts must hold only between the bundled versions, so they do not need to be stable. User: one version number to pin; folio finds its siblings next to its own executable. Drift: only the suite version.
- **(d) Monorepo that builds three binaries.** Maintainer: one-time migration cost, then contract changes are one commit and one CI run. User: same as (c) if released together. Drift: lowest between the tools. It removes the independent release history of each tool.

**Recommendation now: (c), produced from (d) if the rate of breaking changes stays high.** Keep the JSON boundary between the binaries so that (a) stays reachable. Postpone `folio tools` for first-party tools; build it later for external tools only. Add one suite version to the repository and make folio refuse to run on a mismatch. This answers both of the maintainer's conditions: stable contracts become unnecessary, and locking becomes one number.

**What would change the answer:**
- The JSON contracts reach 1.0 with a written compatibility policy and cross-version tests: then (a) becomes reasonable.
- Other people own prim or git-std, or users need to upgrade one tool alone: this also favours (a).
- Measured latency in the planned language server: this favours (b) for the prim core only.
- Uncertain: I did not measure the size or startup cost of any option.
