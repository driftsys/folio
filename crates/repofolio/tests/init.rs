//! Acceptance tests for the M1 `folio init` CLI boundary.

use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
struct TreeObject {
    kind: &'static str,
    bytes: Option<Vec<u8>>,
    readonly: bool,
    #[cfg(unix)]
    mode: u32,
}

fn folio() -> Command {
    Command::new(env!("CARGO_BIN_EXE_folio"))
}

fn run(args: &[&OsStr]) -> Output {
    folio().args(args).output().expect("folio runs")
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("CLI output is UTF-8")
}

fn json_stdout(output: &Output) -> Value {
    assert!(output.stderr.is_empty(), "stderr: {}", text(&output.stderr));
    let value: Value =
        serde_json::from_slice(&output.stdout).expect("stdout is exactly one JSON document");
    assert_eq!(
        value["exit_code"].as_i64(),
        output.status.code().map(i64::from),
        "JSON exit_code must match the process status"
    );
    assert!(output.stdout.ends_with(b"\n"));
    value
}

#[cfg(unix)]
fn normalized_json_snapshot(output: &Output) -> String {
    let value = json_stdout(output);
    let root = value["plan"]["root"].as_str().expect("plan root");
    let plan_id = value["plan_id"].as_str().expect("plan ID");
    text(&output.stdout)
        .replace(root, "<ROOT>")
        .replace(plan_id, "<PLAN_ID>")
}

fn normalized_human_preview(output: &Output) -> String {
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "stderr: {}", text(&output.stderr));
    let stdout = text(&output.stdout);
    let plan_id = stdout
        .strip_prefix("plan ")
        .and_then(|rest| rest.lines().next())
        .expect("human preview starts with a plan ID");
    stdout.replace(plan_id, "<PLAN_ID>")
}

fn cargo_in(root: &Path, args: &[&str]) -> Output {
    let target = tempfile::tempdir().expect("temporary Cargo target directory");
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target.path())
        .args(args)
        .output()
        .expect("host Cargo runs")
}

fn assert_command_succeeds(output: &Output, command: &str) {
    assert!(
        output.status.success(),
        "{command} failed\nstdout:\n{}\nstderr:\n{}",
        text(&output.stdout),
        text(&output.stderr)
    );
}

fn assert_rejected_without_core_writes(root: &Path, output: &Output, code: &str) {
    assert_eq!(output.status.code(), Some(1));
    let value = json_stdout(output);
    assert_eq!(value["status"], "failed");
    assert_eq!(value["diagnostics"][0]["code"], code);
    for path in [
        ".folio.lock",
        ".editorconfig",
        ".gitattributes",
        ".gitignore",
        "README.md",
    ] {
        assert!(!root.join(path).exists(), "unexpected write: {path}");
    }
}

fn destination_tree(root: &Path) -> BTreeMap<String, TreeObject> {
    fn capture(root: &Path, path: &Path, objects: &mut BTreeMap<String, TreeObject>) {
        let metadata = fs::symlink_metadata(path).expect("tree object metadata");
        let file_type = metadata.file_type();
        let kind = if file_type.is_dir() {
            "directory"
        } else if file_type.is_file() {
            "file"
        } else if file_type.is_symlink() {
            "symlink"
        } else {
            "other"
        };
        let relative = if path == root {
            ".".to_owned()
        } else {
            path.strip_prefix(root)
                .unwrap()
                .components()
                .map(|component| component.as_os_str().to_str().expect("UTF-8 test path"))
                .collect::<Vec<_>>()
                .join("/")
        };
        objects.insert(
            relative,
            TreeObject {
                kind,
                bytes: file_type
                    .is_file()
                    .then(|| fs::read(path).expect("tree file bytes")),
                readonly: metadata.permissions().readonly(),
                #[cfg(unix)]
                mode: {
                    use std::os::unix::fs::PermissionsExt;
                    metadata.permissions().mode() & 0o7777
                },
            },
        );

        if file_type.is_dir() {
            let mut children = fs::read_dir(path)
                .expect("tree directory")
                .map(|entry| entry.expect("tree entry").path())
                .collect::<Vec<_>>();
            children.sort();
            for child in children {
                capture(root, &child, objects);
            }
        }
    }

    let mut objects = BTreeMap::new();
    capture(root, root, &mut objects);
    objects
}

fn assert_effects_match_files(root: &Path, preview: &Value) {
    for effect in preview["plan"]["effects"].as_array().expect("effects") {
        let relative = effect["path"].as_str().expect("effect path");
        let path = if relative == "." {
            root.to_path_buf()
        } else {
            root.join(relative)
        };
        match effect["after"]["kind"].as_str().expect("effect kind") {
            "directory" => assert!(path.is_dir(), "missing directory {relative}"),
            "file" => assert_eq!(
                fs::read(&path).expect("generated file is readable"),
                effect["content"].as_str().expect("file content").as_bytes(),
                "generated bytes differ for {relative}"
            ),
            kind => panic!("unexpected planned kind {kind}"),
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let actual = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(
                effect["after"]["unix_mode"].as_u64(),
                Some(u64::from(actual)),
                "generated mode differs for {relative}"
            );
        }
        #[cfg(windows)]
        assert_eq!(
            effect["after"]["readonly"].as_bool(),
            Some(fs::metadata(&path).unwrap().permissions().readonly()),
            "generated writable attribute differs for {relative}"
        );
    }
}

#[test]
fn init_help_exposes_the_reviewed_surface_and_values() {
    let output = run(&[OsStr::new("init"), OsStr::new("--help")]);

    assert!(output.status.success());
    let stdout = text(&output.stdout);
    for expected in [
        "folio init [OPTIONS] [PATH]",
        "--name <NAME>",
        "--project-version <VERSION>",
        "--ecosystem <ECOSYSTEM>",
        "--crate-name <NAME>",
        "--crate-kind <KIND>",
        "--dry-run",
        "--format <FORMAT>",
        "--expect-plan <SHA256>",
        "possible values: rust",
        "possible values: bin, lib",
        "possible values: human, json",
    ] {
        assert!(
            stdout.contains(expected),
            "missing {expected:?} in:\n{stdout}"
        );
    }
}

#[test]
fn init_rejects_invalid_flag_relationships_as_usage_errors() {
    let cases: &[(&[&str], &[&str])] = &[
        (
            &["init", "--name", "io.example.demo", "--crate-name", "demo"],
            &["--ecosystem <ECOSYSTEM>", "--crate-kind <KIND>"],
        ),
        (
            &["init", "--name", "io.example.demo", "--crate-kind", "bin"],
            &["--crate-name <NAME>", "--ecosystem <ECOSYSTEM>"],
        ),
        (
            &[
                "init",
                "--name",
                "io.example.demo",
                "--crate-name",
                "demo",
                "--crate-kind",
                "bin",
            ],
            &["--ecosystem <ECOSYSTEM>"],
        ),
        (
            &[
                "init",
                "--name",
                "io.example.demo",
                "--ecosystem",
                "rust",
                "--crate-name",
                "demo",
            ],
            &["--crate-kind <KIND>"],
        ),
        (
            &[
                "init",
                "--name",
                "io.example.demo",
                "--dry-run",
                "--expect-plan",
                "0000000000000000000000000000000000000000000000000000000000000000",
            ],
            &["cannot be used with", "--expect-plan <SHA256>"],
        ),
    ];

    for (args, expected_messages) in cases {
        let output = folio().args(*args).output().expect("folio runs");
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        let stderr = text(&output.stderr);
        for expected in *expected_messages {
            assert!(
                stderr.contains(expected),
                "missing {expected:?} for args {args:?} in:\n{stderr}"
            );
        }
    }
}

#[test]
fn raw_argument_scan_stops_at_double_dash() {
    let output = folio()
        .args(["init", "--", "--format", "json"])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).starts_with("error:"));
}

#[test]
fn help_and_version_are_not_wrapped_as_init_json_failures() {
    let help = folio()
        .args(["init", "--format", "json", "--help"])
        .output()
        .expect("folio runs");
    assert!(help.status.success());
    assert!(text(&help.stdout).starts_with("Initialize a core Repofolio project"));
    assert!(!text(&help.stdout).starts_with('{'));

    let version = folio()
        .args(["--version", "init", "--format", "json"])
        .output()
        .expect("folio runs");
    assert!(version.status.success());
    assert!(text(&version.stdout).starts_with("folio "));
    assert!(!text(&version.stdout).starts_with('{'));
}

#[test]
fn init_rejects_unsupported_ecosystem_and_crate_kind_as_usage_errors() {
    for args in [
        vec!["init", "--ecosystem", "deno"],
        vec!["init", "--crate-kind", "cdylib"],
    ] {
        let output = folio().args(&args).output().expect("folio runs");
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
}

#[test]
fn rust_workspace_creation_requires_both_crate_flags_without_writing() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(2));
    let value = json_stdout(&output);
    assert_eq!(value["status"], "failed");
    assert_eq!(value["diagnostics"][0]["code"], "FOLIO-201");
    assert!(value["diagnostics"][0]["message"]
        .as_str()
        .unwrap()
        .contains("requires --crate-name and --crate-kind"));
    assert!(!destination.exists());
}

#[test]
fn json_usage_errors_are_one_failure_envelope_for_both_format_spellings() {
    for format in [
        ["--format", "json"].as_slice(),
        ["--format=json"].as_slice(),
    ] {
        let mut args = vec!["init"];
        args.extend_from_slice(format);
        args.extend_from_slice(&["--crate-kind", "bin"]);
        let output = folio().args(&args).output().expect("folio runs");

        assert_eq!(output.status.code(), Some(2));
        let value = json_stdout(&output);
        assert_eq!(value["status"], "failed");
        assert_eq!(value["exit_code"], 2);
        assert!(value["plan_id"].is_null());
        assert!(value["plan"].is_null());
        assert_eq!(value["diagnostics"][0]["code"], "FOLIO-201");
        assert_eq!(text(&output.stdout).matches("\n{").count(), 0);
        assert!(output.stdout.ends_with(b"\n"));
    }
}

#[test]
fn a_check_path_named_init_does_not_select_the_init_json_error_envelope() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("init")).unwrap();
    let output = folio()
        .current_dir(temp.path())
        .args(["check", "init", "--format", "json", "--unknown"])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).starts_with("error:"));
}

#[test]
fn human_usage_errors_remain_clap_errors_on_stderr() {
    let output = folio()
        .args(["init", "--ecosystem", "deno"])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).starts_with("error:"));
}

#[test]
fn planning_conflict_json_matches_the_failure_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("project.toml")).unwrap();
    fs::write(temp.path().join("project.toml/keep.txt"), "keep\n").unwrap();
    let before = destination_tree(temp.path());
    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format"),
            OsStr::new("json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stdout),
        include_str!("../snapshots/init/conflict_json.stdout.expected")
    );
    let _ = json_stdout(&output);
    assert_rejected_without_core_writes(temp.path(), &output, "FOLIO-202");
    assert_eq!(destination_tree(temp.path()), before);
    assert!(temp.path().join("project.toml").is_dir());
}

#[cfg(unix)]
#[test]
fn planning_io_failures_use_operation_failed_and_exit_2() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir().unwrap();
    let manifest = temp.path().join("project.toml");
    fs::write(
        &manifest,
        "name = \"io.example.demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::set_permissions(&manifest, fs::Permissions::from_mode(0o000)).unwrap();
    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    fs::set_permissions(&manifest, fs::Permissions::from_mode(0o644)).unwrap();

    assert_eq!(output.status.code(), Some(2));
    let value = json_stdout(&output);
    assert_eq!(value["diagnostics"][0]["code"], "FOLIO-204");
}

#[test]
fn dry_run_json_previews_without_writing() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--dry-run"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    let value = json_stdout(&output);
    assert_eq!(value["status"], "planned");
    assert_eq!(value["exit_code"], 0);
    assert_eq!(value["plan"]["command"], "init");
    assert!(value["plan_id"].as_str().is_some_and(|id| id.len() == 64));
    assert_eq!(value["diagnostics"], serde_json::json!([]));
    let inputs = value["plan"]["inputs"].as_array().unwrap();
    let input_paths = inputs
        .iter()
        .map(|input| input["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    let mut sorted_input_paths = input_paths.clone();
    sorted_input_paths.sort_unstable();
    assert_eq!(input_paths, sorted_input_paths);
    let effect_paths = value["plan"]["effects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|effect| effect["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(effect_paths.last(), Some(&".folio.lock"));
    assert!(!destination.exists());

    #[cfg(unix)]
    assert_eq!(
        normalized_json_snapshot(&output),
        include_str!("../snapshots/init/core_preview_json.stdout.expected")
    );
}

#[test]
fn dry_run_human_matches_the_core_preview_snapshot() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--dry-run"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(
        normalized_human_preview(&output),
        include_str!("../snapshots/init/core_preview_human.stdout.expected")
    );
    assert!(!destination.exists());
}

#[cfg(unix)]
#[test]
fn rust_dry_run_json_matches_the_complete_preview_snapshot() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--project-version"),
            OsStr::new("1.2.3"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--dry-run"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        normalized_json_snapshot(&output),
        include_str!("../snapshots/init/rust_preview_json.stdout.expected")
    );
    assert!(!destination.exists());
}

#[test]
fn guarded_apply_recomputes_and_applies_the_previewed_plan() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let preview = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--dry-run"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    let preview_value = json_stdout(&preview);
    let plan_id = preview_value["plan_id"].as_str().unwrap();

    let apply = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--expect-plan"),
            OsStr::new(plan_id),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(apply.status.code(), Some(0));
    let value = json_stdout(&apply);
    assert_eq!(value["status"], "applied");
    assert_eq!(value["plan_id"], plan_id);
    assert!(value["results"]
        .as_array()
        .is_some_and(|results| !results.is_empty()));
    assert!(value["results"]
        .as_array()
        .unwrap()
        .iter()
        .all(|result| result["status"] == "verified"));
    assert!(destination.join(".folio.lock").is_file());
    assert_effects_match_files(&destination, &preview_value);

    #[cfg(unix)]
    assert_eq!(
        normalized_json_snapshot(&apply),
        include_str!("../snapshots/init/core_applied_json.stdout.expected")
    );

    let lock_bytes = fs::read(destination.join(".folio.lock")).unwrap();
    let repeat = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(repeat.status.code(), Some(0));
    let repeat_value = json_stdout(&repeat);
    assert_eq!(repeat_value["plan"]["effects"], serde_json::json!([]));
    assert_eq!(repeat_value["results"], serde_json::json!([]));
    assert_eq!(
        fs::read(destination.join(".folio.lock")).unwrap(),
        lock_bytes
    );
}

#[test]
fn stale_expected_plan_fails_before_writing() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--expect-plan"),
            OsStr::new("0000000000000000000000000000000000000000000000000000000000000000"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(1));
    let value = json_stdout(&output);
    assert_eq!(value["diagnostics"][0]["code"], "FOLIO-203");
    assert!(!destination.exists());
}

#[test]
fn human_preview_and_apply_render_the_plan_and_each_record() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("README.md"), "user text\n").unwrap();
    let preview = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--dry-run"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(preview.status.code(), Some(0));
    let preview_text = text(&preview.stdout);
    assert!(preview_text.starts_with("plan "));
    assert!(preview_text.contains("preserve existing_unmanaged README.md\n"));
    assert!(preview_text.contains("create project.toml\n"));
    assert!(preview_text.contains("create .folio.lock\n"));

    let apply = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(apply.status.code(), Some(0));
    let apply_text = text(&apply.stdout);
    assert!(apply_text.starts_with("plan "));
    assert!(apply_text.contains("verified project.toml\n"));
    assert!(apply_text.contains("verified .folio.lock\n"));
    assert_eq!(
        fs::read_to_string(temp.path().join("README.md")).unwrap(),
        "user text\n"
    );
}

#[test]
fn human_planning_failures_print_code_path_and_one_line_message() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("project.toml")).unwrap();
    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stdout),
        "error FOLIO-202 project.toml: A project manifest path is occupied by a directory.\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn plain_init_preserves_an_existing_cargo_workspace_and_creates_no_rust_ci_or_hooks() {
    let temp = tempfile::tempdir().unwrap();
    let cargo_toml = b"[workspace]\nmembers = []\n";
    let cargo_lock = b"version = 3\n";
    fs::write(temp.path().join("Cargo.toml"), cargo_toml).unwrap();
    fs::write(temp.path().join("Cargo.lock"), cargo_lock).unwrap();

    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    let value = json_stdout(&output);
    assert_eq!(value["status"], "applied");
    assert_eq!(
        fs::read(temp.path().join("Cargo.toml")).unwrap(),
        cargo_toml
    );
    assert_eq!(
        fs::read(temp.path().join("Cargo.lock")).unwrap(),
        cargo_lock
    );
    for path in [
        "crates",
        "rustfmt.toml",
        ".rustfmt.toml",
        ".github",
        ".gitlab-ci.yml",
        ".githooks",
        "Foliofile",
    ] {
        assert!(
            !temp.path().join(path).exists(),
            "unexpected Rust/CI/hook path: {path}"
        );
    }
    let lock = fs::read_to_string(temp.path().join(".folio.lock")).unwrap();
    assert!(lock.contains("[ecosystems.repofolio]"));
    assert!(!lock.contains("[ecosystems.rust]"));
    assert!(!fs::read_to_string(temp.path().join(".gitignore"))
        .unwrap()
        .contains("folio:rust"));
}

#[test]
fn init_applies_without_any_command_available_on_path() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("demo");
    let output = folio()
        .env("PATH", "")
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json_stdout(&output)["status"], "applied");
    assert!(destination.join("Cargo.toml").is_file());
}

#[test]
fn changed_preview_input_rejects_before_any_planned_write() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("README.md"), "before\n").unwrap();
    let preview = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--dry-run"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    let preview_value = json_stdout(&preview);
    let plan_id = preview_value["plan_id"].as_str().unwrap();

    fs::write(temp.path().join("README.md"), "changed after preview\n").unwrap();
    let apply = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--expect-plan"),
            OsStr::new(plan_id),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(apply.status.code(), Some(1));
    let value = json_stdout(&apply);
    assert_eq!(value["diagnostics"][0]["code"], "FOLIO-203");
    assert_eq!(
        fs::read(temp.path().join("README.md")).unwrap(),
        b"changed after preview\n"
    );
    for path in [
        ".folio.lock",
        ".editorconfig",
        ".gitattributes",
        ".gitignore",
        "project.toml",
    ] {
        assert!(!temp.path().join(path).exists(), "unexpected write: {path}");
    }
}

#[test]
fn alternate_formatter_created_after_preview_rejects_before_writes() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = b"name = \"io.example.demo\"\nversion = \"1.2.3\"\n";
    let cargo = b"[workspace]\nmembers = []\n[workspace.package]\nversion = \"1.2.3\"\n";
    fs::write(temp.path().join("project.toml"), manifest).unwrap();
    fs::write(temp.path().join("Cargo.toml"), cargo).unwrap();
    let preview = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--dry-run"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    let preview_value = json_stdout(&preview);
    let plan_id = preview_value["plan_id"].as_str().unwrap();

    let alternative = b"edition = \"2024\"\n";
    fs::write(temp.path().join(".rustfmt.toml"), alternative).unwrap();
    let apply = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--expect-plan"),
            OsStr::new(plan_id),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(apply.status.code(), Some(1));
    assert_eq!(json_stdout(&apply)["diagnostics"][0]["code"], "FOLIO-203");
    assert_eq!(
        fs::read(temp.path().join(".rustfmt.toml")).unwrap(),
        alternative
    );
    assert_eq!(
        fs::read(temp.path().join("project.toml")).unwrap(),
        manifest
    );
    assert_eq!(fs::read(temp.path().join("Cargo.toml")).unwrap(), cargo);
    for path in [
        ".folio.lock",
        ".editorconfig",
        ".gitattributes",
        ".gitignore",
        "README.md",
        "rustfmt.toml",
    ] {
        assert!(!temp.path().join(path).exists(), "unexpected write: {path}");
    }
}

#[cfg(unix)]
#[test]
fn destination_symlink_is_rejected_without_touching_its_target() {
    use std::os::unix::fs::symlink;

    let parent = tempfile::tempdir().unwrap();
    let target = parent.path().join("real");
    let destination = parent.path().join("alias");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), "keep\n").unwrap();
    symlink(&target, &destination).unwrap();

    let output = folio()
        .args([
            OsStr::new("init"),
            destination.as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json_stdout(&output)["diagnostics"][0]["code"], "FOLIO-202");
    assert_eq!(fs::read(target.join("keep.txt")).unwrap(), b"keep\n");
    assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn trailing_separator_destination_symlinks_are_rejected_without_target_writes() {
    use std::os::unix::fs::symlink;

    for relative in [false, true] {
        let parent = tempfile::tempdir().unwrap();
        let target = parent.path().join("real");
        let destination = parent.path().join("alias");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), "keep\n").unwrap();
        symlink(&target, &destination).unwrap();

        let argument = if relative {
            OsStr::new("alias/").to_owned()
        } else {
            format!("{}/", destination.display()).into()
        };
        let output = folio()
            .current_dir(parent.path())
            .args([
                OsStr::new("init"),
                argument.as_os_str(),
                OsStr::new("--name"),
                OsStr::new("io.example.demo"),
                OsStr::new("--format=json"),
            ])
            .output()
            .expect("folio runs");

        assert_eq!(output.status.code(), Some(1));
        assert_eq!(json_stdout(&output)["diagnostics"][0]["code"], "FOLIO-202");
        assert_eq!(fs::read(target.join("keep.txt")).unwrap(), b"keep\n");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    }
}

#[test]
fn occupied_seed_rejects_all_changes_and_preserves_unrelated_paths() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("unrelated.txt"), "keep\n").unwrap();
    fs::create_dir_all(temp.path().join("crates/other/src")).unwrap();
    fs::write(temp.path().join("crates/other/src/lib.rs"), "// keep\n").unwrap();
    fs::create_dir(temp.path().join("crates/demo")).unwrap();
    fs::write(temp.path().join("crates/demo/occupied.txt"), "occupied\n").unwrap();
    let before = destination_tree(temp.path());

    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_rejected_without_core_writes(temp.path(), &output, "FOLIO-202");
    assert_eq!(destination_tree(temp.path()), before);
    assert!(!temp.path().join("project.toml").exists());
    assert_eq!(
        fs::read(temp.path().join("unrelated.txt")).unwrap(),
        b"keep\n"
    );
    assert_eq!(
        fs::read(temp.path().join("crates/other/src/lib.rs")).unwrap(),
        b"// keep\n"
    );
    assert!(temp.path().join("crates/demo").is_dir());
}

#[test]
fn every_supported_project_manifest_is_preserved_and_supplies_identity() {
    let cases: &[(&str, &[u8], &str)] = &[
        (
            "project.toml",
            b"# user toml\nname = \"io.example.toml\"\nversion = \"1.0.0\"\n",
            "# io.example.toml\n",
        ),
        (
            "project.yaml",
            b"# user yaml\nname: io.example.yaml\nversion: 1.1.0\n",
            "# io.example.yaml\n",
        ),
        (
            "project.json",
            b"{\n  \"name\": \"io.example.json\",\n  \"version\": \"1.2.0\"\n}\n",
            "# io.example.json\n",
        ),
    ];

    for (filename, bytes, expected_readme) in cases {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(filename), bytes).unwrap();
        let output = folio()
            .args([
                OsStr::new("init"),
                temp.path().as_os_str(),
                OsStr::new("--format=json"),
            ])
            .output()
            .expect("folio runs");

        assert_eq!(output.status.code(), Some(0), "manifest: {filename}");
        assert_eq!(json_stdout(&output)["status"], "applied");
        assert_eq!(fs::read(temp.path().join(filename)).unwrap(), *bytes);
        assert_eq!(
            fs::read_to_string(temp.path().join("README.md")).unwrap(),
            *expected_readme
        );
        if *filename != "project.toml" {
            assert!(!temp.path().join("project.toml").exists());
        }
    }
}

#[test]
fn rust_adoption_preserves_workspace_and_source_and_does_not_create_cargo_lock() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = b"name: io.example.adopted\nversion: 4.5.6\n";
    let root_cargo =
        b"[workspace]\nmembers = [\"member\"]\n[workspace.package]\nversion = \"4.5.6\"\n";
    let member_cargo = b"[package]\nname = \"member\"\nversion = \"9.9.9\"\nedition = \"2021\"\n";
    let source = b"pub fn user_code() -> u8 { 7 }\n";
    fs::write(temp.path().join("project.yaml"), manifest).unwrap();
    fs::write(temp.path().join("Cargo.toml"), root_cargo).unwrap();
    fs::create_dir_all(temp.path().join("member/src")).unwrap();
    fs::write(temp.path().join("member/Cargo.toml"), member_cargo).unwrap();
    fs::write(temp.path().join("member/src/lib.rs"), source).unwrap();

    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json_stdout(&output)["status"], "applied");
    assert_eq!(
        fs::read(temp.path().join("project.yaml")).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read(temp.path().join("Cargo.toml")).unwrap(),
        root_cargo
    );
    assert_eq!(
        fs::read(temp.path().join("member/Cargo.toml")).unwrap(),
        member_cargo
    );
    assert_eq!(
        fs::read(temp.path().join("member/src/lib.rs")).unwrap(),
        source
    );
    assert!(!temp.path().join("Cargo.lock").exists());
    let lock = fs::read_to_string(temp.path().join(".folio.lock")).unwrap();
    assert!(lock.contains("[ecosystems.rust]"));
    assert!(!lock.contains("seed ="));
}

#[test]
fn unmanaged_configs_remain_byte_identical_and_git_attributes_keep_user_semantics() {
    let temp = tempfile::tempdir().unwrap();
    let git_init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(temp.path())
        .output()
        .expect("git runs");
    assert_command_succeeds(&git_init, "git init --quiet");
    let attributes = b"*.rs -text\n";
    let ignore = b"/target/\n!/target/keep\n";
    let editor = b"root = false\n";
    fs::write(temp.path().join(".gitattributes"), attributes).unwrap();
    fs::write(temp.path().join(".gitignore"), ignore).unwrap();
    fs::write(temp.path().join(".editorconfig"), editor).unwrap();

    let output = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("lib"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(output.status.code(), Some(0));
    let value = json_stdout(&output);
    assert_eq!(value["status"], "applied");
    assert_eq!(
        fs::read(temp.path().join(".gitattributes")).unwrap(),
        attributes
    );
    assert_eq!(fs::read(temp.path().join(".gitignore")).unwrap(), ignore);
    assert_eq!(fs::read(temp.path().join(".editorconfig")).unwrap(), editor);

    let check_attr = Command::new("git")
        .args(["check-attr", "text", "--", "crates/demo/src/lib.rs"])
        .current_dir(temp.path())
        .output()
        .expect("git runs");
    assert_command_succeeds(&check_attr, "git check-attr");
    assert_eq!(
        text(&check_attr.stdout),
        "crates/demo/src/lib.rs: text: unset\n"
    );
}

#[test]
fn core_then_rust_then_core_keeps_registrations_and_unknown_lock_content() {
    let temp = tempfile::tempdir().unwrap();
    let core = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(core.status.code(), Some(0));
    let _ = json_stdout(&core);

    let lock_path = temp.path().join(".folio.lock");
    let mut lock = fs::read_to_string(&lock_path).unwrap();
    lock.push_str("\n# user-owned extension\n[custom]\nvalue = \"keep\"\n");
    fs::write(&lock_path, lock).unwrap();

    let rust = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(rust.status.code(), Some(0));
    let _ = json_stdout(&rust);

    let after_rust = fs::read(&lock_path).unwrap();
    let plain_again = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(plain_again.status.code(), Some(0));
    let value = json_stdout(&plain_again);
    assert_eq!(value["plan"]["effects"], serde_json::json!([]));
    assert_eq!(fs::read(&lock_path).unwrap(), after_rust);

    let lock = fs::read_to_string(lock_path).unwrap();
    assert!(lock.contains("[ecosystems.repofolio]"));
    assert!(lock.contains("[ecosystems.rust]"));
    assert!(lock.contains("# user-owned extension"));
    assert!(lock.contains("[custom]\nvalue = \"keep\""));
}

#[test]
fn edited_owned_section_conflicts_before_writes() {
    let temp = tempfile::tempdir().unwrap();
    let initial = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(initial.status.code(), Some(0));
    let _ = json_stdout(&initial);

    let ignore_path = temp.path().join(".gitignore");
    let edited = fs::read_to_string(&ignore_path)
        .unwrap()
        .replace("/target/", "/build/");
    fs::write(&ignore_path, edited.as_bytes()).unwrap();
    let lock_before = fs::read(temp.path().join(".folio.lock")).unwrap();
    let cargo_before = fs::read(temp.path().join("Cargo.toml")).unwrap();

    let repeat = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--ecosystem"),
            OsStr::new("rust"),
            OsStr::new("--crate-name"),
            OsStr::new("demo"),
            OsStr::new("--crate-kind"),
            OsStr::new("bin"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(repeat.status.code(), Some(1));
    assert_eq!(json_stdout(&repeat)["diagnostics"][0]["code"], "FOLIO-202");
    assert_eq!(fs::read(ignore_path).unwrap(), edited.as_bytes());
    assert_eq!(
        fs::read(temp.path().join(".folio.lock")).unwrap(),
        lock_before
    );
    assert_eq!(
        fs::read(temp.path().join("Cargo.toml")).unwrap(),
        cargo_before
    );
}

#[test]
fn edited_generated_file_does_not_acquire_a_new_lock_baseline() {
    let temp = tempfile::tempdir().unwrap();
    let initial = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--name"),
            OsStr::new("io.example.demo"),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");
    assert_eq!(initial.status.code(), Some(0));
    let _ = json_stdout(&initial);
    let lock_before = fs::read(temp.path().join(".folio.lock")).unwrap();

    let edited = b"# User title\n\nKeep this text.\n";
    fs::write(temp.path().join("README.md"), edited).unwrap();
    let repeat = folio()
        .args([
            OsStr::new("init"),
            temp.path().as_os_str(),
            OsStr::new("--format=json"),
        ])
        .output()
        .expect("folio runs");

    assert_eq!(repeat.status.code(), Some(0));
    let value = json_stdout(&repeat);
    assert_eq!(value["plan"]["effects"], serde_json::json!([]));
    assert_eq!(fs::read(temp.path().join("README.md")).unwrap(), edited);
    assert_eq!(
        fs::read(temp.path().join(".folio.lock")).unwrap(),
        lock_before
    );
}

#[test]
fn generated_bin_and_lib_workspaces_build_and_test_offline_with_locked_versions() {
    for (kind, crate_name, version, source) in [
        ("bin", "demo_bin", "1.2.3", "crates/demo_bin/src/main.rs"),
        ("lib", "demo_lib", "2.3.4", "crates/demo_lib/src/lib.rs"),
    ] {
        let parent = tempfile::tempdir().unwrap();
        let destination = parent.path().join(crate_name);
        let output = folio()
            .args([
                OsStr::new("init"),
                destination.as_os_str(),
                OsStr::new("--name"),
                OsStr::new("io.example.demo"),
                OsStr::new("--project-version"),
                OsStr::new(version),
                OsStr::new("--ecosystem"),
                OsStr::new("rust"),
                OsStr::new("--crate-name"),
                OsStr::new(crate_name),
                OsStr::new("--crate-kind"),
                OsStr::new(kind),
                OsStr::new("--format=json"),
            ])
            .output()
            .expect("folio runs");
        assert_eq!(output.status.code(), Some(0), "crate kind: {kind}");
        assert_eq!(json_stdout(&output)["status"], "applied");

        let root_manifest = fs::read_to_string(destination.join("Cargo.toml")).unwrap();
        let member_manifest =
            fs::read_to_string(destination.join(format!("crates/{crate_name}/Cargo.toml")))
                .unwrap();
        let cargo_lock = fs::read_to_string(destination.join("Cargo.lock")).unwrap();
        assert!(root_manifest.contains(&format!("version = \"{version}\"")));
        assert!(member_manifest.contains("version.workspace = true"));
        assert!(cargo_lock.contains(&format!("version = \"{version}\"")));
        assert!(destination.join(source).is_file());

        let build = cargo_in(
            &destination,
            &["build", "--workspace", "--offline", "--locked"],
        );
        assert_command_succeeds(&build, &format!("cargo build ({kind})"));
        let test = cargo_in(
            &destination,
            &["test", "--workspace", "--offline", "--locked"],
        );
        assert_command_succeeds(&test, &format!("cargo test ({kind})"));
    }
}
