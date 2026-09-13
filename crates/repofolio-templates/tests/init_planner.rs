use repofolio_templates::{
    apply_init, plan_init, ApplyStatus, CrateKind, EcosystemSelection, InitRequest,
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
    lock.push_str("\n# retained comment\n[custom]\nanswer = 42\n");
    std::fs::write(&lock_path, lock).unwrap();
    let rust = plan_init(&request(temp.path(), true)).unwrap();
    assert_eq!(apply_init(&rust, None).status(), ApplyStatus::Applied);
    let merged = std::fs::read_to_string(lock_path).unwrap();
    assert!(merged.contains("# retained comment"));
    assert!(merged.contains("[custom]"));
    assert!(merged.contains("answer = 42"));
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
