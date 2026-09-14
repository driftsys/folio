//! Acceptance tests for the M1 `folio init` CLI boundary.

use std::{
    ffi::OsStr,
    fs,
    process::{Command, Output},
};

use serde_json::Value;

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
    serde_json::from_slice(&output.stdout).expect("stdout is exactly one JSON document")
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
    let cases: &[&[&str]] = &[
        &["init", "--crate-name", "demo"],
        &["init", "--crate-kind", "bin"],
        &["init", "--crate-name", "demo", "--crate-kind", "bin"],
        &["init", "--ecosystem", "rust", "--crate-name", "demo"],
        &[
            "init",
            "--dry-run",
            "--expect-plan",
            "0000000000000000000000000000000000000000000000000000000000000000",
        ],
    ];

    for args in cases {
        let output = folio().args(*args).output().expect("folio runs");
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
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
