use std::{
    fs,
    path::{Path, PathBuf},
};

use repofolio_manifest::{parse_manifest, validate_manifest, ManifestFormat};
use semver::Version;
use serde_json::json;
use toml_edit::{DocumentMut, Item};

use crate::{
    apply::InitPlanBuilder,
    bundle,
    lock::{hash, LockFile, Seed},
    observe::observe,
    path::{canonical_destination, relative_path, CanonicalRoot},
    InitDiagnosticCode, InitFailure, InitOptions, InputObservation, PlannedInit,
    PreservationReason,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcosystemSelection {
    Rust,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrateKind {
    Bin,
    Lib,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitRequest {
    pub path: PathBuf,
    pub name: Option<String>,
    pub project_version: Option<String>,
    pub ecosystem: Option<EcosystemSelection>,
    pub crate_name: Option<String>,
    pub crate_kind: Option<CrateKind>,
}

/// Observes and seals the M1 init effect plan specified by `docs/design/folio-init.md`.
pub fn plan_init(request: &InitRequest) -> Result<PlannedInit, InitFailure> {
    validate_request(request)?;
    let root = canonical_destination(&request.path)?;
    let root_observation = observe_path(&root, ".")?;

    let manifest_specs = [
        ("project.toml", ManifestFormat::Toml),
        ("project.yaml", ManifestFormat::Yaml),
        ("project.json", ManifestFormat::Json),
    ];
    let mut manifest_observations = Vec::new();
    let mut manifest = None;
    for (path, format) in manifest_specs {
        let observation = observe_path(&root, path)?;
        if observation.kind() == "directory" {
            return Err(conflict(
                path,
                "A project manifest path is occupied by a directory.",
            ));
        }
        if observation.kind() == "file" {
            if manifest.is_some() {
                return Err(invalid(path, "Multiple supported project manifests exist."));
            }
            manifest = Some((path, format));
        }
        manifest_observations.push(observation);
    }

    let rust_selected = request.ecosystem == Some(EcosystemSelection::Rust);
    let cargo_observation = if rust_selected {
        Some(observe_path(&root, "Cargo.toml")?)
    } else {
        None
    };
    if cargo_observation
        .as_ref()
        .is_some_and(|o| o.kind() == "directory")
    {
        return Err(conflict("Cargo.toml", "Cargo.toml must be a regular file."));
    }
    let cargo_document = match cargo_observation.as_ref() {
        Some(observation) if observation.kind() == "file" => {
            let text = read_utf8(&root, "Cargo.toml")?;
            let document = text
                .parse::<DocumentMut>()
                .map_err(|error| invalid("Cargo.toml", error.to_string()))?;
            if !document
                .get("workspace")
                .is_some_and(|item| item.is_table())
            {
                return Err(conflict("Cargo.toml", "Adopting a standalone Cargo package is unsupported; a workspace table is required."));
            }
            Some(document)
        }
        _ => None,
    };

    let (manifest_name, manifest_version) = if let Some((path, format)) = manifest {
        let value = parse_manifest(&root.path.join(path), format)
            .map_err(|error| invalid(path, error.to_string()))?;
        validate_manifest(&value).map_err(|error| invalid(path, error.to_string()))?;
        let name = value
            .get("name")
            .and_then(|v| v.as_str())
            .expect("schema requires string name")
            .to_owned();
        let version = value
            .get("version")
            .and_then(|v| v.as_str())
            .expect("schema requires string version")
            .to_owned();
        if request
            .name
            .as_deref()
            .is_some_and(|explicit| explicit != name)
        {
            return Err(conflict(
                path,
                "Explicit project name disagrees with the existing manifest.",
            ));
        }
        if request
            .project_version
            .as_deref()
            .is_some_and(|explicit| explicit != version)
        {
            return Err(conflict(
                path,
                "Explicit project version disagrees with the existing manifest.",
            ));
        }
        (Some(name), Some(version))
    } else {
        (None, None)
    };

    let name = manifest_name
        .or_else(|| request.name.clone())
        .ok_or_else(|| {
            invalid(
                "project.toml",
                "A project name is required when no manifest exists.",
            )
        })?;
    let cargo_version = cargo_document.as_ref().and_then(cargo_version);
    let version = manifest_version
        .or_else(|| request.project_version.clone())
        .or(cargo_version)
        .unwrap_or_else(|| "0.1.0".into());
    if rust_selected && cargo_document.is_none() && Version::parse(&version).is_err() {
        return Err(invalid(
            "Cargo.toml",
            "Rust initialization requires a semantic project version.",
        ));
    }
    if manifest.is_none() {
        validate_manifest(&json!({"$schema": "https://driftsys.github.io/schemas/project/v1.json", "name": name, "version": version})).map_err(|error| invalid("project.toml", error.to_string()))?;
    }

    let project_toml_observation = manifest_observations[0].clone();
    let existing_manifest_observation = manifest.and_then(|(path, _)| {
        manifest_observations
            .iter()
            .find(|observation| observation.path() == path)
            .cloned()
    });
    let options = InitOptions {
        ecosystem: rust_selected.then(|| "rust".into()),
        name: Some(name.clone()),
        project_version: Some(version.clone()),
        crate_name: request.crate_name.clone(),
        crate_kind: request.crate_kind.map(|kind| {
            if kind == CrateKind::Bin {
                "bin".into()
            } else {
                "lib".into()
            }
        }),
    };
    let mut builder = InitPlanBuilder::new(root.clone(), options);
    builder.add_input(root_observation.clone())?;
    for observation in manifest_observations {
        builder.add_input(observation)?;
    }
    if let Some(observation) = cargo_observation.clone() {
        builder.add_input(observation)?;
    }
    if root_observation.kind() == "missing" {
        builder.mkdir(relative_path(Path::new("."))?, root_observation.state())?;
    }

    let lock_observation = builder.capture(".folio.lock")?;
    if lock_observation.kind() == "directory" {
        return Err(conflict(
            ".folio.lock",
            ".folio.lock must be a regular file.",
        ));
    }
    let lock_bytes = if lock_observation.kind() == "file" {
        Some(
            fs::read(root.path.join(".folio.lock"))
                .map_err(|e| operation(".folio.lock", e.to_string()))?,
        )
    } else {
        None
    };
    let mut lock = LockFile::parse(lock_bytes.as_deref())?;
    lock.register("repofolio", None)?;

    if manifest.is_none() {
        let content = bundle::render_core_project(&name, &version)
            .map_err(|e| operation("project.toml", e))?;
        builder.write(
            relative_path(Path::new("project.toml"))?,
            project_toml_observation.state(),
            content.clone(),
        )?;
        lock.record_file("project.toml", "repofolio", content.as_bytes())?;
    } else if let Some((path, _)) = manifest {
        preserve_existing(
            &mut builder,
            &lock,
            path,
            existing_manifest_observation.expect("manifest captured"),
        )?;
    }

    for (path, content) in [
        (
            "README.md",
            bundle::render_readme(&name, rust_selected).map_err(|e| operation("README.md", e))?,
        ),
        (".gitattributes", bundle::gitattributes().into()),
        (".editorconfig", bundle::editorconfig().into()),
    ] {
        plan_ordinary(&root, &mut builder, &mut lock, path, content, "repofolio")?;
    }

    plan_gitignore(&root, &mut builder, &mut lock, rust_selected)?;

    if rust_selected {
        plan_rust(
            request,
            &root,
            &mut builder,
            &mut lock,
            cargo_observation.as_ref().expect("selected"),
            cargo_document.as_ref(),
            &version,
        )?;
    }

    if lock.changed() {
        let content = lock.finish().expect("changed lock renders");
        builder.write(
            relative_path(Path::new(".folio.lock"))?,
            lock_observation.state(),
            content,
        )?;
    }
    builder.seal()
}

fn plan_rust(
    request: &InitRequest,
    root: &CanonicalRoot,
    builder: &mut InitPlanBuilder,
    lock: &mut LockFile,
    cargo: &InputObservation,
    cargo_document: Option<&DocumentMut>,
    version: &str,
) -> Result<(), InitFailure> {
    let existing_record = lock.ecosystem("rust").cloned();
    if cargo.kind() == "file" {
        let _ = cargo_document.expect("parsed existing Cargo file");
        if request.crate_name.is_some() {
            let requested = Seed {
                name: request.crate_name.clone().unwrap(),
                kind: kind_name(request.crate_kind.unwrap()).into(),
            };
            if existing_record
                .as_ref()
                .and_then(|record| record.seed.as_ref())
                != Some(&requested)
            {
                return Err(conflict(
                    "Cargo.toml",
                    "Crate flags do not match the workspace ownership record.",
                ));
            }
        }
        let cargo_lock = builder.capture("Cargo.lock")?;
        preserve_existing(builder, lock, "Cargo.toml", cargo.clone())?;
        if let Some(seed) = existing_record
            .as_ref()
            .and_then(|record| record.seed.as_ref())
        {
            if cargo_lock.kind() != "file" {
                return Err(conflict(
                    "Cargo.lock",
                    "The recorded Rust seed is missing its Cargo.lock.",
                ));
            }
            preserve_existing(builder, lock, "Cargo.lock", cargo_lock)?;
            validate_recorded_seed(builder, lock, seed)?;
        } else {
            if cargo_lock.kind() == "directory" {
                return Err(conflict(
                    "Cargo.lock",
                    "Cargo.lock must be a regular file or absent.",
                ));
            }
            if cargo_lock.kind() == "file" {
                preserve_existing(builder, lock, "Cargo.lock", cargo_lock)?;
            }
        }
        lock.register(
            "rust",
            existing_record.as_ref().and_then(|r| r.seed.as_ref()),
        )?;
    } else {
        if existing_record
            .as_ref()
            .and_then(|record| record.seed.as_ref())
            .is_some()
        {
            return Err(conflict(
                "Cargo.toml",
                "A locked Rust seed is incomplete; init will not repair it.",
            ));
        }
        let name = request.crate_name.as_deref().ok_or_else(|| {
            invalid(
                "Cargo.toml",
                "Creating a Rust workspace requires --crate-name and --crate-kind.",
            )
        })?;
        let kind = request.crate_kind.ok_or_else(|| {
            invalid(
                "Cargo.toml",
                "Creating a Rust workspace requires --crate-name and --crate-kind.",
            )
        })?;
        crate::rust_name::validate_crate_name(name)?;
        let seed = Seed {
            name: name.into(),
            kind: kind_name(kind).into(),
        };
        if existing_record.is_some() {
            return Err(conflict(
                ".folio.lock",
                "An adopted Rust workspace is missing its root Cargo.toml.",
            ));
        }
        let cargo_lock = builder.capture("Cargo.lock")?;
        let crates = builder.capture("crates")?;
        if !matches!(crates.kind(), "missing" | "directory") {
            return Err(conflict("crates", "crates must be a directory or absent."));
        }
        let member_dir_path = format!("crates/{name}");
        let member_dir = builder.capture(&member_dir_path)?;
        if member_dir.kind() != "missing" {
            return Err(conflict(
                member_dir.path(),
                "The requested Rust seed path already exists.",
            ));
        }
        let src_dir_path = format!("crates/{name}/src");
        let src_dir = builder.capture(&src_dir_path)?;
        let member_manifest_path = format!("crates/{name}/Cargo.toml");
        let member_manifest = builder.capture(&member_manifest_path)?;
        let source_path = format!(
            "{src_dir_path}/{}.rs",
            if kind == CrateKind::Bin {
                "main"
            } else {
                "lib"
            }
        );
        let source = builder.capture(&source_path)?;
        for observation in [&cargo_lock, &src_dir, &member_manifest, &source] {
            if observation.kind() != "missing" {
                return Err(conflict(
                    observation.path(),
                    "The requested Rust seed path already exists.",
                ));
            }
        }
        match crates.kind() {
            "missing" => builder.mkdir(relative_path(Path::new("crates"))?, crates.state())?,
            "directory" => {}
            _ => unreachable!("validated crates path kind"),
        }
        builder.mkdir(
            relative_path(Path::new(&member_dir_path))?,
            member_dir.state(),
        )?;
        builder.mkdir(relative_path(Path::new(&src_dir_path))?, src_dir.state())?;
        for (path, content) in bundle::rust_seed(name, version, kind == CrateKind::Bin)
            .map_err(|e| operation("Cargo.toml", e))?
        {
            let before = if path == "Cargo.toml" {
                cargo.clone()
            } else if path == "Cargo.lock" {
                cargo_lock.clone()
            } else if path == member_manifest_path {
                member_manifest.clone()
            } else {
                source.clone()
            };
            builder.write(
                relative_path(Path::new(&path))?,
                before.state(),
                content.clone(),
            )?;
            lock.record_file(&path, "rust", content.as_bytes())?;
        }
        lock.register("rust", Some(&seed))?;
    }
    plan_formatter(root, builder, lock)?;
    Ok(())
}

fn validate_recorded_seed(
    builder: &mut InitPlanBuilder,
    lock: &LockFile,
    seed: &Seed,
) -> Result<(), InitFailure> {
    let kind = match seed.kind.as_str() {
        "bin" => "main.rs",
        "lib" => "lib.rs",
        _ => {
            return Err(invalid(
                ".folio.lock",
                "The recorded Rust seed kind is invalid.",
            ))
        }
    };
    crate::rust_name::validate_crate_name(&seed.name)
        .map_err(|_| invalid(".folio.lock", "The recorded Rust seed name is invalid."))?;
    for path in [
        format!("crates/{}", seed.name),
        format!("crates/{}/src", seed.name),
    ] {
        let observed = builder.capture(&path)?;
        if observed.kind() != "directory" {
            return Err(conflict(
                &path,
                "The recorded Rust seed directory is missing.",
            ));
        }
    }
    for path in [
        format!("crates/{}/Cargo.toml", seed.name),
        format!("crates/{}/src/{kind}", seed.name),
    ] {
        let observed = builder.capture(&path)?;
        if observed.kind() != "file" {
            return Err(conflict(&path, "The recorded Rust seed file is missing."));
        }
        preserve_existing(builder, lock, &path, observed)?;
    }
    Ok(())
}

fn plan_formatter(
    _root: &CanonicalRoot,
    builder: &mut InitPlanBuilder,
    lock: &mut LockFile,
) -> Result<(), InitFailure> {
    let primary = builder.capture("rustfmt.toml")?;
    let alternative = builder.capture(".rustfmt.toml")?;
    for observation in [&primary, &alternative] {
        if observation.kind() == "directory" {
            return Err(conflict(
                observation.path(),
                "Rust formatter configuration must be a regular file.",
            ));
        }
    }
    if primary.kind() == "missing" && alternative.kind() == "missing" {
        let content = bundle::rustfmt().to_owned();
        builder.write(
            relative_path(Path::new("rustfmt.toml"))?,
            primary.state(),
            content.clone(),
        )?;
        lock.record_file("rustfmt.toml", "rust", content.as_bytes())?;
    } else {
        if primary.kind() == "file" {
            preserve_existing(builder, lock, "rustfmt.toml", primary)?;
        }
        if alternative.kind() == "file" {
            builder.preserve(
                relative_path(Path::new(".rustfmt.toml"))?,
                PreservationReason::ExistingAlternative,
            );
        }
    }
    Ok(())
}

fn plan_gitignore(
    root: &CanonicalRoot,
    builder: &mut InitPlanBuilder,
    lock: &mut LockFile,
    rust: bool,
) -> Result<(), InitFailure> {
    let observation = builder.capture(".gitignore")?;
    if observation.kind() == "directory" {
        return Err(conflict(".gitignore", ".gitignore must be a regular file."));
    }
    let core = bundle::gitignore();
    if observation.kind() == "missing" {
        if rust && lock.section(".gitignore", "folio:rust").is_some() {
            return Err(conflict(
                ".gitignore",
                "The locked Rust .gitignore section is missing and init will not repair it.",
            ));
        }
        let mut content = core.to_owned();
        if rust {
            content.push_str(bundle::RUST_GITIGNORE_SECTION);
            lock.record_section(
                ".gitignore",
                "folio:rust",
                "rust",
                bundle::RUST_GITIGNORE_SECTION.as_bytes(),
                "lf",
            )?;
        }
        builder.write(
            relative_path(Path::new(".gitignore"))?,
            observation.state(),
            content.clone(),
        )?;
        lock.record_file(".gitignore", "repofolio", content.as_bytes())?;
        return Ok(());
    }
    if !rust {
        return preserve_existing(builder, lock, ".gitignore", observation);
    }
    let bytes = fs::read(root.path.join(".gitignore"))
        .map_err(|e| operation(".gitignore", e.to_string()))?;
    if let Some(section) = lock.section(".gitignore", "folio:rust") {
        validate_owned_section(&bytes, section)?;
        return preserve_existing(builder, lock, ".gitignore", observation);
    }
    if lock.file(".gitignore").is_some_and(|record| {
        record.ecosystem == "repofolio" && record.generated_sha256 == hash(&bytes)
    }) {
        let newline = if bytes.windows(2).any(|w| w == b"\r\n") {
            "crlf"
        } else {
            "lf"
        };
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| conflict(".gitignore", "Owned .gitignore content must be UTF-8."))?;
        let separator = if text.ends_with('\n') {
            ""
        } else if newline == "crlf" {
            "\r\n"
        } else {
            "\n"
        };
        let section = if newline == "crlf" {
            bundle::RUST_GITIGNORE_SECTION.replace('\n', "\r\n")
        } else {
            bundle::RUST_GITIGNORE_SECTION.into()
        };
        let content = format!("{text}{separator}{section}");
        builder.write(
            relative_path(Path::new(".gitignore"))?,
            observation.state(),
            content.clone(),
        )?;
        lock.record_file(".gitignore", "repofolio", content.as_bytes())?;
        lock.record_section(
            ".gitignore",
            "folio:rust",
            "rust",
            section.as_bytes(),
            newline,
        )?;
    } else {
        builder.preserve(
            relative_path(Path::new(".gitignore"))?,
            PreservationReason::ExistingUnmanaged,
        );
    }
    Ok(())
}

fn validate_owned_section(
    bytes: &[u8],
    record: &crate::lock::SectionRecord,
) -> Result<(), InitFailure> {
    if record.ecosystem != "rust" {
        return Err(conflict(
            ".gitignore",
            "The folio:rust section has an invalid ownership record.",
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| conflict(".gitignore", "Owned .gitignore section must be UTF-8."))?;
    let newline = if record.newline == "crlf" {
        "\r\n"
    } else {
        "\n"
    };
    let begins = complete_line_ranges(text, "# BEGIN folio:rust");
    let ends = complete_line_ranges(text, "# END folio:rust");
    let valid = begins.len() == 1
        && ends.len() == 1
        && begins[0].1 <= ends[0].0
        && begins[0].2 == newline.len()
        && ends[0].2 == newline.len();
    let section_matches = valid && hash(&bytes[begins[0].0..ends[0].1]) == record.generated_sha256;
    if !section_matches {
        return Err(conflict(
            ".gitignore",
            "The owned Rust .gitignore section is missing, malformed, duplicated, or edited.",
        ));
    }
    Ok(())
}

fn complete_line_ranges(text: &str, marker: &str) -> Vec<(usize, usize, usize)> {
    text.match_indices(marker)
        .filter_map(|(start, _)| {
            let begins_line = start == 0 || text.as_bytes()[start - 1] == b'\n';
            let after_marker = start + marker.len();
            let newline_len = if text[after_marker..].starts_with("\r\n") {
                2
            } else if text[after_marker..].starts_with('\n') {
                1
            } else {
                0
            };
            (begins_line && newline_len != 0).then_some((
                start,
                after_marker + newline_len,
                newline_len,
            ))
        })
        .collect()
}

fn plan_ordinary(
    _root: &CanonicalRoot,
    builder: &mut InitPlanBuilder,
    lock: &mut LockFile,
    path: &str,
    content: String,
    ecosystem: &str,
) -> Result<(), InitFailure> {
    let observation = builder.capture(path)?;
    match observation.kind() {
        "missing" => {
            builder.write(
                relative_path(Path::new(path))?,
                observation.state(),
                content.clone(),
            )?;
            lock.record_file(path, ecosystem, content.as_bytes())?;
        }
        "file" => preserve_existing(builder, lock, path, observation)?,
        _ => {
            return Err(conflict(
                path,
                "Required file destination is occupied by a non-file object.",
            ))
        }
    }
    Ok(())
}

fn preserve_existing(
    builder: &mut InitPlanBuilder,
    lock: &LockFile,
    path: &str,
    observation: InputObservation,
) -> Result<(), InitFailure> {
    let reason = if lock.file(path).is_some() {
        PreservationReason::ExistingGenerated
    } else {
        PreservationReason::ExistingUnmanaged
    };
    builder.preserve(relative_path(Path::new(path))?, reason);
    let _ = observation;
    Ok(())
}

fn observe_path(root: &CanonicalRoot, path: &str) -> Result<InputObservation, InitFailure> {
    observe(root, &relative_path(Path::new(path))?)
}
fn read_utf8(root: &CanonicalRoot, path: &str) -> Result<String, InitFailure> {
    fs::read_to_string(root.path.join(path)).map_err(|e| operation(path, e.to_string()))
}
fn cargo_version(document: &DocumentMut) -> Option<String> {
    document
        .get("workspace")
        .and_then(|item| item.get("package"))
        .and_then(|item| item.get("version"))
        .and_then(Item::as_str)
        .map(str::to_owned)
        .or_else(|| {
            document
                .get("package")
                .and_then(|item| item.get("version"))
                .and_then(Item::as_str)
                .map(str::to_owned)
        })
}
fn kind_name(kind: CrateKind) -> &'static str {
    if kind == CrateKind::Bin {
        "bin"
    } else {
        "lib"
    }
}
fn validate_request(request: &InitRequest) -> Result<(), InitFailure> {
    if request.crate_name.is_some() != request.crate_kind.is_some() {
        return Err(invalid(
            "Cargo.toml",
            "--crate-name and --crate-kind must be supplied together.",
        ));
    }
    if request.crate_name.is_some() && request.ecosystem != Some(EcosystemSelection::Rust) {
        return Err(invalid(
            "Cargo.toml",
            "Crate flags require explicit Rust selection.",
        ));
    }
    Ok(())
}
fn invalid(path: &str, message: impl Into<String>) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::InvalidInput, Some(path.into()), message)
}
fn conflict(path: &str, message: impl Into<String>) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::Conflict, Some(path.into()), message)
}
fn operation(path: &str, message: impl Into<String>) -> InitFailure {
    InitFailure::new(
        InitDiagnosticCode::OperationFailed,
        Some(path.into()),
        message,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crate_flags_require_explicit_rust() {
        let temp = tempfile::tempdir().unwrap();
        let request = InitRequest {
            path: temp.path().to_path_buf(),
            name: Some("io.example.demo".into()),
            project_version: None,
            ecosystem: None,
            crate_name: Some("demo".into()),
            crate_kind: Some(CrateKind::Bin),
        };
        assert!(plan_init(&request).is_err());
    }
    #[test]
    fn cargo_version_precedence_uses_workspace_then_package() {
        let doc: DocumentMut =
            "[workspace]\n[workspace.package]\nversion='2.0.0'\n[package]\nversion='1.0.0'\n"
                .parse()
                .unwrap();
        assert_eq!(cargo_version(&doc).as_deref(), Some("2.0.0"));
    }

    #[test]
    fn owned_section_requires_complete_marker_lines_and_ignores_outside_mentions() {
        for (newline, section, other_newline_section, digest) in [
            (
                "lf",
                "# BEGIN folio:rust\n/target/\n# END folio:rust\n",
                "# BEGIN folio:rust\r\n/target/\r\n# END folio:rust\r\n",
                "c7e3c39dc8873a805fea7b91d0145ee5af1e3e5a1d37c3c6adda7b57e8a6d62b",
            ),
            (
                "crlf",
                "# BEGIN folio:rust\r\n/target/\r\n# END folio:rust\r\n",
                "# BEGIN folio:rust\n/target/\n# END folio:rust\n",
                "e8545622512fe1264038bc4ec7ac598f2b5cf612282f2f13629297cb08652414",
            ),
        ] {
            let record = crate::lock::SectionRecord {
                ecosystem: "rust".into(),
                generated_sha256: digest.into(),
                newline: newline.into(),
            };
            let outside_mentions = format!(
                "# This documents # BEGIN folio:rust and # END folio:rust\n{section}\
                 # Another # BEGIN folio:rust mention after the section\n"
            );
            assert!(validate_owned_section(outside_mentions.as_bytes(), &record).is_ok());

            let prefixed_begin = format!("not-a-marker {section}");
            assert!(validate_owned_section(prefixed_begin.as_bytes(), &record).is_err());

            let mixed_newline_duplicate = format!("{section}{other_newline_section}");
            assert!(
                validate_owned_section(mixed_newline_duplicate.as_bytes(), &record).is_err(),
                "accepted a duplicate section using the other newline convention for {newline} ownership"
            );

            let mismatched_newline_record = crate::lock::SectionRecord {
                ecosystem: "rust".into(),
                generated_sha256: hash(other_newline_section.as_bytes()),
                newline: newline.into(),
            };
            assert!(
                validate_owned_section(
                    other_newline_section.as_bytes(),
                    &mismatched_newline_record,
                )
                .is_err(),
                "accepted a sole marker pair that disagrees with the recorded {newline} newline"
            );
        }
    }
}
