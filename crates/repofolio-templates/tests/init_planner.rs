use repofolio_templates::{
    apply_init, plan_init, ApplyStatus, CrateKind, EcosystemSelection, EffectResultStatus,
    InitDiagnosticCode, InitRequest,
};

fn request(path: &std::path::Path, rust: bool) -> InitRequest {
    InitRequest {
        path: path.to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: rust.then_some(EcosystemSelection::Rust),
        crate_name: rust.then(|| "demo".into()),
        crate_kind: rust.then_some(CrateKind::Bin),
    }
}

#[test]
fn planner_core_rust_boundary_and_repeat_apply() {
    let temp = tempfile::tempdir().unwrap();
    let core = plan_init(&request(temp.path(), false)).unwrap();
    assert!(!core
        .plan()
        .effects()
        .iter()
        .any(|effect| effect.path().starts_with("Cargo")));
    assert_eq!(
        apply_init(&core, Some(core.plan_id())).status(),
        ApplyStatus::Applied
    );
    assert!(plan_init(&request(temp.path(), false))
        .unwrap()
        .plan()
        .effects()
        .is_empty());

    let rust = plan_init(&request(temp.path(), true)).unwrap();
    let paths: Vec<_> = rust
        .plan()
        .effects()
        .iter()
        .map(|effect| effect.path())
        .collect();
    assert!(paths.contains(&"Cargo.toml"));
    assert_eq!(paths.last(), Some(&".folio.lock"));
    assert_eq!(
        apply_init(&rust, Some(rust.plan_id())).status(),
        ApplyStatus::Applied
    );
    assert!(plan_init(&request(temp.path(), true))
        .unwrap()
        .plan()
        .effects()
        .is_empty());
    assert!(std::fs::read_to_string(temp.path().join("Cargo.toml"))
        .unwrap()
        .contains("members = [\"crates/demo\"]"));
    assert!(std::fs::read_to_string(temp.path().join(".gitignore"))
        .unwrap()
        .contains("# BEGIN folio:rust"));
}

#[test]
fn edited_generated_file_is_preserved_without_changing_lock_baseline() {
    let temp = tempfile::tempdir().unwrap();
    let planned = plan_init(&request(temp.path(), false)).unwrap();
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    let original_lock = std::fs::read(temp.path().join(".folio.lock")).unwrap();
    std::fs::write(temp.path().join("README.md"), "user text\n").unwrap();
    let repeat = plan_init(&request(temp.path(), false)).unwrap();
    assert!(repeat.plan().effects().is_empty());
    assert_eq!(
        std::fs::read(temp.path().join(".folio.lock")).unwrap(),
        original_lock
    );
    assert_eq!(
        std::fs::read_to_string(temp.path().join("README.md")).unwrap(),
        "user text\n"
    );
}

#[test]
fn observed_alternative_drift_blocks_apply_but_unrelated_file_does_not() {
    let temp = tempfile::tempdir().unwrap();
    let planned = plan_init(&request(temp.path(), true)).unwrap();
    std::fs::write(temp.path().join("unrelated.txt"), "okay").unwrap();
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);

    let second = tempfile::tempdir().unwrap();
    let planned = plan_init(&request(second.path(), true)).unwrap();
    std::fs::write(second.path().join(".rustfmt.toml"), "edition='2021'\n").unwrap();
    let failed = apply_init(&planned, None);
    assert_eq!(failed.status(), ApplyStatus::Failed);
    assert_eq!(failed.exit_code(), 1);
    assert!(!second.path().join("Cargo.toml").exists());
}

#[test]
fn rust_adoption_preserves_existing_workspace_and_missing_lock() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\n",
    )
    .unwrap();
    let request = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    let planned = plan_init(&request).unwrap();
    assert!(!planned
        .plan()
        .effects()
        .iter()
        .any(|effect| effect.path() == "Cargo.toml" || effect.path() == "Cargo.lock"));
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert_eq!(
        std::fs::read_to_string(temp.path().join("Cargo.toml")).unwrap(),
        "[workspace]\nresolver = \"2\"\n"
    );
    assert!(!temp.path().join("Cargo.lock").exists());
}

#[test]
fn seed_collision_and_multiple_manifests_fail_during_planning() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("Cargo.lock"), "occupied").unwrap();
    assert!(plan_init(&request(temp.path(), true)).is_err());
    assert!(!temp.path().join("project.toml").exists());

    let manifests = tempfile::tempdir().unwrap();
    std::fs::write(
        manifests.path().join("project.toml"),
        "name='io.example.demo'\nversion='0.1.0'\n",
    )
    .unwrap();
    std::fs::write(
        manifests.path().join("project.json"),
        r#"{"name":"io.example.demo","version":"0.1.0"}"#,
    )
    .unwrap();
    assert!(plan_init(&request(manifests.path(), false)).is_err());
}

#[test]
fn generated_bin_and_lib_workspaces_build_offline_with_lock() {
    let cargo_target = tempfile::tempdir().unwrap();
    for kind in [CrateKind::Bin, CrateKind::Lib] {
        let temp = tempfile::tempdir().unwrap();
        let request = InitRequest {
            path: temp.path().to_path_buf(),
            name: Some("io.example.demo".into()),
            project_version: Some("1.2.3".into()),
            ecosystem: Some(EcosystemSelection::Rust),
            crate_name: Some("demo".into()),
            crate_kind: Some(kind),
        };
        let planned = plan_init(&request).unwrap();
        assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
        let output = std::process::Command::new("cargo")
            .args(["test", "--workspace", "--offline", "--locked"])
            .env("CARGO_TARGET_DIR", cargo_target.path())
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!std::fs::read_to_string(temp.path().join(".gitignore"))
            .unwrap()
            .contains("Cargo.lock"));
    }
}

#[test]
fn unknown_lock_material_survives_additive_rust_registration() {
    let temp = tempfile::tempdir().unwrap();
    let core = plan_init(&request(temp.path(), false)).unwrap();
    assert_eq!(apply_init(&core, None).status(), ApplyStatus::Applied);
    let lock_path = temp.path().join(".folio.lock");
    let mut lock = std::fs::read_to_string(&lock_path).unwrap();
    lock.push_str(
        "\n# retained comment\n[custom]\nanswer = 42\n\
         [files.'.gitignore'.extension]\n# retained file-record comment\nanswer = 7\n",
    );
    std::fs::write(&lock_path, lock).unwrap();
    let rust = plan_init(&request(temp.path(), true)).unwrap();
    assert_eq!(apply_init(&rust, None).status(), ApplyStatus::Applied);
    let merged = std::fs::read_to_string(lock_path).unwrap();
    assert!(merged.contains("# retained comment"));
    assert!(merged.contains("[custom]"));
    assert!(merged.contains("answer = 42"));
    assert!(
        merged.contains("[files.\".gitignore\".extension]"),
        "merged lock:\n{merged}"
    );
    assert!(merged.contains("# retained file-record comment"));
    assert!(merged.contains("answer = 7"));
}

#[test]
fn plain_init_does_not_adopt_detected_cargo_or_edit_unmanaged_ignore() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::write(temp.path().join(".gitignore"), "!/target/\n").unwrap();
    let planned = plan_init(&request(temp.path(), false)).unwrap();
    assert!(!planned
        .plan()
        .effects()
        .iter()
        .any(|effect| effect.path().starts_with("Cargo")));
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert_eq!(
        std::fs::read_to_string(temp.path().join(".gitignore")).unwrap(),
        "!/target/\n"
    );
    assert!(!std::fs::read_to_string(temp.path().join(".folio.lock"))
        .unwrap()
        .contains("ecosystems.rust"));
}

#[test]
fn absent_destination_is_only_created_during_apply() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let planned = plan_init(&request(&destination, false)).unwrap();
    assert!(!destination.exists());
    assert_eq!(
        planned.plan().root(),
        std::fs::canonicalize(parent.path())
            .unwrap()
            .join("demo")
            .to_str()
            .unwrap()
    );
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert!(destination.join("project.toml").is_file());
}

fn applied_rust_seed(kind: CrateKind) -> (tempfile::TempDir, InitRequest) {
    let temp = tempfile::tempdir().unwrap();
    let request = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: Some("demo".into()),
        crate_kind: Some(kind),
    };
    let planned = plan_init(&request).unwrap();
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    (temp, request)
}

#[test]
fn recorded_seed_requires_every_owned_directory_and_file_on_repeat() {
    enum Removal {
        File(&'static str),
        Directory(&'static str),
    }
    for removal in [
        Removal::File("Cargo.lock"),
        Removal::File("crates/demo/Cargo.toml"),
        Removal::File("crates/demo/src/main.rs"),
        Removal::Directory("crates/demo/src"),
        Removal::Directory("crates/demo"),
    ] {
        let (temp, request) = applied_rust_seed(CrateKind::Bin);
        match removal {
            Removal::File(path) => std::fs::remove_file(temp.path().join(path)).unwrap(),
            Removal::Directory(path) => std::fs::remove_dir_all(temp.path().join(path)).unwrap(),
        }
        let failure = plan_init(&request).unwrap_err();
        assert_eq!(failure.exit_code, 1);
        assert_eq!(failure.diagnostics[0].code, InitDiagnosticCode::Conflict);
    }
}

#[test]
fn matching_recorded_seed_preserves_edited_owned_source_bytes() {
    let (temp, request) = applied_rust_seed(CrateKind::Lib);
    let source = temp.path().join("crates/demo/src/lib.rs");
    std::fs::write(&source, "//! user-owned edits after generation\n").unwrap();
    let repeat = plan_init(&request).unwrap();
    assert!(repeat.plan().effects().is_empty());
    assert_eq!(
        std::fs::read_to_string(source).unwrap(),
        "//! user-owned edits after generation\n"
    );
}

#[test]
fn root_file_drift_after_preview_is_plan_changed_with_no_effect_attempts() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let planned = plan_init(&request(&destination, false)).unwrap();
    std::fs::write(&destination, "introduced after preview").unwrap();
    let envelope = apply_init(&planned, None);
    assert_eq!(envelope.status(), ApplyStatus::Failed);
    assert_eq!(
        envelope.diagnostics()[0].code,
        InitDiagnosticCode::PlanChanged
    );
    assert!(envelope
        .results()
        .iter()
        .all(|result| result.status() == EffectResultStatus::NotAttempted));
    assert_eq!(
        std::fs::read_to_string(destination).unwrap(),
        "introduced after preview"
    );
}

#[cfg(unix)]
#[test]
fn root_symlink_drift_after_preview_is_plan_changed_with_no_effect_attempts() {
    use std::os::unix::fs::symlink;
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let target = parent.path().join("target");
    std::fs::create_dir(&target).unwrap();
    let planned = plan_init(&request(&destination, false)).unwrap();
    symlink(&target, &destination).unwrap();
    let envelope = apply_init(&planned, None);
    assert_eq!(envelope.status(), ApplyStatus::Failed);
    assert_eq!(
        envelope.diagnostics()[0].code,
        InitDiagnosticCode::PlanChanged
    );
    assert!(envelope
        .results()
        .iter()
        .all(|result| result.status() == EffectResultStatus::NotAttempted));
    assert!(target.read_dir().unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn retargeted_root_ancestor_after_preview_is_plan_changed_without_redirected_writes() {
    use std::os::unix::fs::symlink;

    let parent = tempfile::tempdir().unwrap();
    let ancestor = parent.path().join("ancestor");
    let moved_ancestor = parent.path().join("moved-ancestor");
    let alternate = parent.path().join("alternate");
    let destination = ancestor.join("demo");
    std::fs::create_dir(&ancestor).unwrap();
    std::fs::create_dir(&alternate).unwrap();
    let planned = plan_init(&request(&destination, false)).unwrap();

    std::fs::rename(&ancestor, &moved_ancestor).unwrap();
    symlink(&alternate, &ancestor).unwrap();

    let envelope = apply_init(&planned, Some(planned.plan_id()));
    assert_eq!(envelope.status(), ApplyStatus::Failed);
    assert_eq!(
        envelope.diagnostics()[0].code,
        InitDiagnosticCode::PlanChanged
    );
    assert!(envelope
        .results()
        .iter()
        .all(|result| result.status() == EffectResultStatus::NotAttempted));
    assert!(!alternate.join("demo").exists());
    assert!(!moved_ancestor.join("demo").exists());
}

#[cfg(unix)]
#[test]
fn unreadable_root_ancestor_after_preview_remains_an_operation_failure() {
    use std::os::unix::fs::PermissionsExt;

    let parent = tempfile::tempdir().unwrap();
    let ancestor = parent.path().join("ancestor");
    let destination = ancestor.join("demo");
    std::fs::create_dir(&ancestor).unwrap();
    let planned = plan_init(&request(&destination, false)).unwrap();

    let original_permissions = std::fs::metadata(&ancestor).unwrap().permissions();
    std::fs::set_permissions(&ancestor, std::fs::Permissions::from_mode(0o000)).unwrap();
    let envelope = apply_init(&planned, Some(planned.plan_id()));
    std::fs::set_permissions(&ancestor, original_permissions).unwrap();

    assert_eq!(envelope.status(), ApplyStatus::Failed);
    assert_eq!(envelope.exit_code(), 2);
    assert_eq!(
        envelope.diagnostics()[0].code,
        InitDiagnosticCode::OperationFailed
    );
    assert!(envelope
        .results()
        .iter()
        .all(|result| result.status() == EffectResultStatus::NotAttempted));
    assert!(!destination.exists());
}

#[test]
fn edited_missing_malformed_and_duplicated_owned_sections_conflict_without_lock_write() {
    for mutation in ["edited", "missing", "malformed", "duplicated"] {
        let (temp, request) = applied_rust_seed(CrateKind::Bin);
        let ignore_path = temp.path().join(".gitignore");
        let original = std::fs::read_to_string(&ignore_path).unwrap();
        let changed = match mutation {
            "edited" => original.replace("/target/", "/dist/"),
            "missing" => original.replace("# BEGIN folio:rust\n/target/\n# END folio:rust\n", ""),
            "malformed" => original.replace("# END folio:rust", "# END broken"),
            "duplicated" => format!("{original}# BEGIN folio:rust\n/target/\n# END folio:rust\n"),
            _ => unreachable!(),
        };
        std::fs::write(&ignore_path, &changed).unwrap();
        let old_lock = std::fs::read(temp.path().join(".folio.lock")).unwrap();
        let failure = plan_init(&request).unwrap_err();
        assert_eq!(failure.diagnostics[0].code, InitDiagnosticCode::Conflict);
        assert_eq!(std::fs::read_to_string(ignore_path).unwrap(), changed);
        assert_eq!(
            std::fs::read(temp.path().join(".folio.lock")).unwrap(),
            old_lock
        );
    }
}

#[test]
fn json_and_yaml_manifest_adoption_preserves_exact_bytes() {
    for (path, bytes) in [
        (
            "project.json",
            b"{\n  \"name\": \"io.example.demo\",\n  \"version\": \"2.3.4\"\n}\n".as_slice(),
        ),
        (
            "project.yaml",
            b"name: io.example.demo\nversion: 2.3.4\n".as_slice(),
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join(path), bytes).unwrap();
        std::fs::write(
            temp.path().join("Cargo.toml"),
            "[workspace]\nresolver='2'\n",
        )
        .unwrap();
        let request = InitRequest {
            path: temp.path().to_path_buf(),
            name: None,
            project_version: None,
            ecosystem: Some(EcosystemSelection::Rust),
            crate_name: None,
            crate_kind: None,
        };
        let planned = plan_init(&request).unwrap();
        assert!(!planned
            .plan()
            .effects()
            .iter()
            .any(|effect| effect.path() == path || effect.path() == "project.toml"));
        assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
        assert_eq!(std::fs::read(temp.path().join(path)).unwrap(), bytes);
    }
}

#[test]
fn changed_seed_request_and_missing_root_manifest_conflict() {
    let (temp, request) = applied_rust_seed(CrateKind::Bin);
    let mut changed = request.clone();
    changed.crate_kind = Some(CrateKind::Lib);
    assert_eq!(
        plan_init(&changed).unwrap_err().diagnostics[0].code,
        InitDiagnosticCode::Conflict
    );
    std::fs::remove_file(temp.path().join("Cargo.toml")).unwrap();
    assert_eq!(
        plan_init(&request).unwrap_err().diagnostics[0].code,
        InitDiagnosticCode::Conflict
    );
    let without_creation_flags = InitRequest {
        path: temp.path().to_path_buf(),
        name: None,
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    let failure = plan_init(&without_creation_flags).unwrap_err();
    assert_eq!(failure.exit_code, 1);
    assert_eq!(failure.diagnostics[0].code, InitDiagnosticCode::Conflict);
    assert!(failure.diagnostics[0].message.contains("incomplete"));
}

#[test]
fn core_then_rust_then_core_retains_both_registrations_as_noop() {
    let temp = tempfile::tempdir().unwrap();
    let core_request = request(temp.path(), false);
    let core = plan_init(&core_request).unwrap();
    assert_eq!(apply_init(&core, None).status(), ApplyStatus::Applied);
    let rust_request = request(temp.path(), true);
    let rust = plan_init(&rust_request).unwrap();
    assert_eq!(apply_init(&rust, None).status(), ApplyStatus::Applied);
    let final_core = plan_init(&core_request).unwrap();
    assert!(final_core.plan().effects().is_empty());
    let lock = std::fs::read_to_string(temp.path().join(".folio.lock")).unwrap();
    assert!(lock.contains("[ecosystems.repofolio]"));
    assert!(lock.contains("[ecosystems.rust]"));
}

#[test]
fn formatter_alternatives_and_unrelated_crate_directories_follow_policy() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("crates/other/src")).unwrap();
    std::fs::write(temp.path().join("crates/other/keep.txt"), "keep").unwrap();
    std::fs::write(temp.path().join("rustfmt.toml"), "edition='2021'\n").unwrap();
    std::fs::write(temp.path().join(".rustfmt.toml"), "max_width=100\n").unwrap();
    let planned = plan_init(&request(temp.path(), true)).unwrap();
    assert!(!planned
        .plan()
        .effects()
        .iter()
        .any(|effect| effect.path().contains("rustfmt")));
    assert!(planned
        .plan()
        .preserved()
        .iter()
        .any(|path| path.path() == ".rustfmt.toml"));
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert_eq!(
        std::fs::read_to_string(temp.path().join("crates/other/keep.txt")).unwrap(),
        "keep"
    );
    let cargo = std::fs::read_to_string(temp.path().join("Cargo.toml")).unwrap();
    assert!(cargo.contains("members = [\"crates/demo\"]"));
    assert!(!cargo.contains("other"));

    let bad = tempfile::tempdir().unwrap();
    std::fs::write(bad.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::create_dir(bad.path().join(".rustfmt.toml")).unwrap();
    let adopt = InitRequest {
        path: bad.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    assert_eq!(
        plan_init(&adopt).unwrap_err().diagnostics[0].code,
        InitDiagnosticCode::Conflict
    );
}

#[test]
fn generated_manifest_schema_rejects_invalid_requested_identity() {
    let temp = tempfile::tempdir().unwrap();
    let invalid = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("Invalid Name".into()),
        project_version: None,
        ecosystem: None,
        crate_name: None,
        crate_kind: None,
    };
    assert_eq!(
        plan_init(&invalid).unwrap_err().diagnostics[0].code,
        InitDiagnosticCode::InvalidInput
    );
    assert!(temp.path().read_dir().unwrap().next().is_none());
}

#[test]
fn rust_plan_records_complete_sorted_observation_and_effect_order() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let planned = plan_init(&request(&destination, true)).unwrap();
    let input_paths: Vec<_> = planned
        .plan()
        .inputs()
        .iter()
        .map(|input| input.path())
        .collect();
    let mut sorted_inputs = input_paths.clone();
    sorted_inputs.sort_unstable();
    assert_eq!(input_paths, sorted_inputs);
    for required in [
        ".",
        "project.toml",
        "project.yaml",
        "project.json",
        "Cargo.toml",
        "Cargo.lock",
        "crates/demo",
        "crates/demo/Cargo.toml",
        "crates/demo/src",
        "crates/demo/src/main.rs",
        "rustfmt.toml",
        ".rustfmt.toml",
    ] {
        assert!(input_paths.contains(&required), "missing input {required}");
    }
    let effects = planned.plan().effects();
    assert!(effects
        .iter()
        .enumerate()
        .all(|(index, effect)| effect.index() == index));
    assert_eq!(effects.last().unwrap().path(), ".folio.lock");
    let first_file = effects
        .iter()
        .position(|effect| effect.operation() != repofolio_templates::EffectOperation::Mkdir)
        .unwrap();
    assert!(effects[..first_file]
        .iter()
        .all(|effect| effect.operation() == repofolio_templates::EffectOperation::Mkdir));
    let ordinary: Vec<_> = effects[first_file..effects.len() - 1]
        .iter()
        .map(|effect| effect.path())
        .collect();
    let mut sorted_ordinary = ordinary.clone();
    sorted_ordinary.sort_unstable();
    assert_eq!(ordinary, sorted_ordinary);
    let canonical_destination = std::fs::canonicalize(parent.path()).unwrap().join("demo");
    assert_eq!(
        planned.plan().root(),
        canonical_destination.to_str().unwrap()
    );
}

#[test]
fn crlf_baseline_without_final_newline_keeps_crlf_owned_section_and_repeats_noop() {
    use sha2::{Digest, Sha256};
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    let baseline = b"# core\r\nlast";
    std::fs::write(temp.path().join(".gitignore"), baseline).unwrap();
    let digest = format!("{:x}", Sha256::digest(baseline));
    std::fs::write(temp.path().join(".folio.lock"), format!("schema_version = 1\n\n[ecosystems.repofolio]\nsource = 'builtin'\nrevision = 1\n\n[files.'.gitignore']\necosystem = 'repofolio'\ngenerated_sha256 = '{digest}'\n")).unwrap();
    let request = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    let planned = plan_init(&request).unwrap();
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    let expected = b"# core\r\nlast\r\n# BEGIN folio:rust\r\n/target/\r\n# END folio:rust\r\n";
    assert_eq!(
        std::fs::read(temp.path().join(".gitignore")).unwrap(),
        expected
    );
    assert!(plan_init(&request).unwrap().plan().effects().is_empty());
}

#[test]
fn explicit_version_precedes_cargo_candidates_without_rewriting_cargo() {
    let temp = tempfile::tempdir().unwrap();
    let cargo =
        "[workspace]\n[workspace.package]\nversion = '2.0.0'\n[package]\nversion = '1.0.0'\n";
    std::fs::write(temp.path().join("Cargo.toml"), cargo).unwrap();
    let request = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: Some("3.0.0".into()),
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    let planned = plan_init(&request).unwrap();
    assert_eq!(
        planned.plan().options().project_version.as_deref(),
        Some("3.0.0")
    );
    assert!(!planned
        .plan()
        .effects()
        .iter()
        .any(|effect| effect.path() == "Cargo.toml"));
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert_eq!(
        std::fs::read_to_string(temp.path().join("Cargo.toml")).unwrap(),
        cargo
    );
}

#[test]
fn existing_manifest_identity_disagreement_is_conflict() {
    for (name, version) in [(Some("io.other"), None), (None, Some("9.9.9"))] {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("project.toml"),
            "name='io.example.demo'\nversion='1.0.0'\n",
        )
        .unwrap();
        let request = InitRequest {
            path: temp.path().to_path_buf(),
            name: name.map(str::to_owned),
            project_version: version.map(str::to_owned),
            ecosystem: None,
            crate_name: None,
            crate_kind: None,
        };
        assert_eq!(
            plan_init(&request).unwrap_err().diagnostics[0].code,
            InitDiagnosticCode::Conflict
        );
    }
}

#[cfg(unix)]
#[test]
fn core_required_file_directory_symlink_and_special_collisions_conflict() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    enum Collision {
        Directory,
        Symlink,
        Socket,
    }
    for (path, collision) in [
        (".editorconfig", Collision::Directory),
        ("README.md", Collision::Symlink),
        (".gitattributes", Collision::Socket),
    ] {
        let temp = tempfile::tempdir().unwrap();
        match collision {
            Collision::Directory => std::fs::create_dir(temp.path().join(path)).unwrap(),
            Collision::Symlink => {
                std::fs::write(temp.path().join("target"), "x").unwrap();
                symlink("target", temp.path().join(path)).unwrap();
            }
            Collision::Socket => {
                let listener = UnixListener::bind(temp.path().join(path)).unwrap();
                std::mem::forget(listener);
            }
        }
        assert_eq!(
            plan_init(&request(temp.path(), false))
                .unwrap_err()
                .diagnostics[0]
                .code,
            InitDiagnosticCode::Conflict
        );
        assert!(!temp.path().join("project.toml").exists());
    }
}

#[test]
fn unowned_marker_text_is_untouched_and_core_only_ignores_owned_section_damage() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    let marker = "notes: # BEGIN folio:rust is documented here\n";
    std::fs::write(temp.path().join(".gitignore"), marker).unwrap();
    let adopt = InitRequest {
        path: temp.path().to_path_buf(),
        name: Some("io.example.demo".into()),
        project_version: None,
        ecosystem: Some(EcosystemSelection::Rust),
        crate_name: None,
        crate_kind: None,
    };
    let planned = plan_init(&adopt).unwrap();
    assert_eq!(apply_init(&planned, None).status(), ApplyStatus::Applied);
    assert_eq!(
        std::fs::read_to_string(temp.path().join(".gitignore")).unwrap(),
        marker
    );

    let (seeded, _) = applied_rust_seed(CrateKind::Bin);
    let ignore = seeded.path().join(".gitignore");
    let damaged = std::fs::read_to_string(&ignore)
        .unwrap()
        .replace("/target/", "/dist/");
    std::fs::write(&ignore, &damaged).unwrap();
    let plain = request(seeded.path(), false);
    assert!(plan_init(&plain).is_ok());
    assert_eq!(std::fs::read_to_string(ignore).unwrap(), damaged);
}

#[test]
fn requested_rust_rejects_locked_non_builtin_or_revision_two() {
    for replacement in [
        ("source = \"builtin\"", "source = \"remote\""),
        ("revision = 1", "revision = 2"),
    ] {
        let (temp, request) = applied_rust_seed(CrateKind::Bin);
        let lock_path = temp.path().join(".folio.lock");
        let lock = std::fs::read_to_string(&lock_path).unwrap();
        let rust_start = lock.find("[ecosystems.rust]").unwrap();
        let (prefix, rust_record) = lock.split_at(rust_start);
        let lock = format!(
            "{prefix}{}",
            rust_record.replacen(replacement.0, replacement.1, 1)
        );
        std::fs::write(lock_path, lock).unwrap();
        assert_eq!(
            plan_init(&request).unwrap_err().diagnostics[0].code,
            InitDiagnosticCode::Conflict
        );
    }
}
