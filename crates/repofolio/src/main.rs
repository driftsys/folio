//! folio — reference CLI implementation of the Repofolio standard.
//! M1 scope: `check`, `registry`, and the reviewed core/Rust `init` slice.
//! See docs/planning/folio-plan.md (Phase M1).
//!
//! `check` (M1 check-plan step 9, docs/archive/plans/2026-09-06-m1-check-plan.md)
//! wires `repofolio_core::check` onto the command line and grades the
//! process exit status: 0 when clean or warnings-only (so continuous
//! integration can annotate a build without failing it), 1 when at least
//! one error-severity finding is present, 2 on a usage or internal
//! failure. `init` adds the reviewed M1 plan/apply surface from
//! docs/design/folio-init.md; `add` remains later in the milestone.
//!
//! `registry` (added after the original check-plan, per CLAUDE.md's
//! non-negotiable architecture decision 6) wires `repofolio_core::
//! Registry` onto the command line; see
//! docs/specification/folio-registry.md.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::error::ErrorKind;
use clap::{Parser, Subcommand, ValueEnum};

use repofolio_core::{check, Location, Registry, Report, Severity};
use repofolio_templates::{
    apply_init, plan_init, ApplyEnvelope, CrateKind, EcosystemSelection, EffectOperation,
    EffectResult, EffectResultStatus, InitDiagnostic, InitDiagnosticCode, InitFailure, InitRequest,
    InitSeverity, PlannedInit, PreservationReason, PreviewEnvelope,
};

#[derive(Parser)]
#[command(
    name = "folio",
    version,
    about = "Reference CLI for the Repofolio standard"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a repository's conformance to the Repofolio standard.
    Check {
        /// Repository root to check. Defaults to the current directory.
        path: Option<PathBuf>,

        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },

    /// Initialize a core Repofolio project, optionally with Rust.
    Init {
        /// Destination directory. Defaults to the current directory.
        path: Option<PathBuf>,

        /// Reverse-domain project identity.
        #[arg(long, value_name = "NAME")]
        name: Option<String>,

        /// Project semantic version.
        #[arg(long, value_name = "VERSION")]
        project_version: Option<String>,

        /// Optional built-in ecosystem to initialize.
        #[arg(long, value_enum, value_name = "ECOSYSTEM")]
        ecosystem: Option<InitEcosystem>,

        /// Rust workspace member name.
        #[arg(
            long,
            value_name = "NAME",
            requires = "crate_kind",
            requires = "ecosystem"
        )]
        crate_name: Option<String>,

        /// Rust workspace member type.
        #[arg(
            long,
            value_enum,
            value_name = "KIND",
            requires = "crate_name",
            requires = "ecosystem"
        )]
        crate_kind: Option<InitCrateKind>,

        /// Preview the complete effect plan without writing.
        #[arg(long, conflicts_with = "expect_plan")]
        dry_run: bool,

        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,

        /// Apply only when the recomputed plan has this SHA-256 ID.
        #[arg(long, value_name = "SHA256")]
        expect_plan: Option<String>,
    },

    /// Dump the FOLIO- diagnostic code registry and the ecosystem
    /// registry as one document: the tool-contract clause CLAUDE.md
    /// requires of every orchestrated tool, folio included.
    Registry {
        /// Output format. Only `json` exists — a registry dump is
        /// consumed by agents and MCP, not read as prose.
        #[arg(long, value_enum, default_value = "json")]
        format: RegistryFormat,
    },
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum Format {
    Human,
    Json,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum RegistryFormat {
    Json,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum InitEcosystem {
    Rust,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum InitCrateKind {
    Bin,
    Lib,
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let init_json = requests_init_json(&args);
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) => return render_parse_error(error, init_json),
    };

    match run(cli) {
        Ok(exit_code) => exit_code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Command::Check { path, format } => run_check(path, format),
        Command::Init {
            path,
            name,
            project_version,
            ecosystem,
            crate_name,
            crate_kind,
            dry_run,
            format,
            expect_plan,
        } => run_init(
            InitRequest {
                path: path.unwrap_or_else(|| PathBuf::from(".")),
                name,
                project_version,
                ecosystem: ecosystem.map(|value| match value {
                    InitEcosystem::Rust => EcosystemSelection::Rust,
                }),
                crate_name,
                crate_kind: crate_kind.map(|value| match value {
                    InitCrateKind::Bin => CrateKind::Bin,
                    InitCrateKind::Lib => CrateKind::Lib,
                }),
            },
            dry_run,
            format,
            expect_plan,
        ),
        Command::Registry { format } => run_registry(format),
    }
}

fn requests_init_json(args: &[OsString]) -> bool {
    if args.get(1).map(OsString::as_os_str) != Some(OsStr::new("init")) {
        return false;
    }

    let mut arguments = args.iter().skip(2);
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            break;
        }
        if argument == "--format=json" {
            return true;
        }
        if argument == "--format"
            && arguments
                .next()
                .is_some_and(|value| value == OsStr::new("json"))
        {
            return true;
        }
    }
    false
}

fn render_parse_error(error: clap::Error, init_json: bool) -> ExitCode {
    if init_json
        && !matches!(
            error.kind(),
            ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
        )
    {
        let failure = InitFailure {
            exit_code: 2,
            diagnostics: vec![InitDiagnostic {
                code: InitDiagnosticCode::InvalidInput,
                severity: InitSeverity::Error,
                path: None,
                message: single_line(&error.to_string()),
            }],
        };
        let envelope = ApplyEnvelope::before_plan(failure);
        match print_apply_json(&envelope) {
            Ok(()) => ExitCode::from(2),
            Err(serialization_error) => {
                eprintln!("error: {serialization_error:#}");
                ExitCode::from(2)
            }
        }
    } else {
        let exit_code = error.exit_code();
        if let Err(print_error) = error.print() {
            eprintln!("error: failed to print command-line error: {print_error}");
            return ExitCode::from(2);
        }
        ExitCode::from(u8::try_from(exit_code).unwrap_or(2))
    }
}

fn run_init(
    request: InitRequest,
    dry_run: bool,
    format: Format,
    expected_plan: Option<String>,
) -> Result<ExitCode> {
    let planned = match plan_init(&request) {
        Ok(planned) => planned,
        Err(failure) => {
            let exit_code = failure.exit_code;
            let envelope = ApplyEnvelope::before_plan(failure);
            render_apply(&envelope, format)?;
            return Ok(ExitCode::from(exit_code));
        }
    };

    if dry_run {
        render_preview(&planned, format)?;
        return Ok(ExitCode::from(0));
    }

    let envelope = apply_init(&planned, expected_plan.as_deref());
    let exit_code = envelope.exit_code();
    render_apply(&envelope, format)?;
    Ok(ExitCode::from(exit_code))
}

fn render_preview(planned: &PlannedInit, format: Format) -> Result<()> {
    match format {
        Format::Json => {
            let envelope = PreviewEnvelope::from_plan(planned);
            let json = serde_json::to_string_pretty(&envelope)
                .context("failed to serialize the init preview as JSON")?;
            println!("{json}");
        }
        Format::Human => print_init_preview_human(planned),
    }
    Ok(())
}

fn render_apply(envelope: &ApplyEnvelope, format: Format) -> Result<()> {
    match format {
        Format::Json => print_apply_json(envelope)?,
        Format::Human => print_init_apply_human(envelope),
    }
    Ok(())
}

fn print_apply_json(envelope: &ApplyEnvelope) -> Result<()> {
    print!("{}", apply_json_document(envelope)?);
    Ok(())
}

fn apply_json_document(envelope: &ApplyEnvelope) -> Result<String> {
    let mut json = serde_json::to_string_pretty(envelope)
        .context("failed to serialize the init result as JSON")?;
    json.push('\n');
    Ok(json)
}

fn print_init_preview_human(planned: &PlannedInit) {
    println!("plan {}", planned.plan_id());
    for preserved in planned.plan().preserved() {
        println!(
            "preserve {} {}",
            preservation_label(preserved.reason()),
            preserved.path()
        );
    }
    for effect in planned.plan().effects() {
        println!("{} {}", operation_label(effect.operation()), effect.path());
    }
}

fn print_init_apply_human(envelope: &ApplyEnvelope) {
    print!(
        "{}",
        init_apply_human_document(
            envelope.plan_id(),
            envelope.results(),
            envelope.temporary_paths(),
            envelope.diagnostics(),
        )
    );
}

fn init_apply_human_document(
    plan_id: Option<&str>,
    results: &[EffectResult],
    temporary_paths: &[String],
    diagnostics: &[InitDiagnostic],
) -> String {
    use std::fmt::Write as _;

    let mut output = String::new();
    if let Some(plan_id) = plan_id {
        writeln!(output, "plan {plan_id}").expect("writing to a String cannot fail");
    }
    for result in results {
        writeln!(
            output,
            "{} {}",
            result_status_label(result.status()),
            result.path()
        )
        .expect("writing to a String cannot fail");
    }
    for path in temporary_paths {
        writeln!(output, "inspect temporary {path}").expect("writing to a String cannot fail");
    }
    for diagnostic in diagnostics {
        let path = diagnostic
            .path
            .as_deref()
            .map(|path| format!(" {path}"))
            .unwrap_or_default();
        writeln!(
            output,
            "error {}{}: {}",
            diagnostic.code.as_str(),
            path,
            single_line(&diagnostic.message)
        )
        .expect("writing to a String cannot fail");
    }
    output
}

fn preservation_label(reason: PreservationReason) -> &'static str {
    match reason {
        PreservationReason::ExistingUnmanaged => "existing_unmanaged",
        PreservationReason::ExistingGenerated => "existing_generated",
        PreservationReason::ExistingAlternative => "existing_alternative",
    }
}

fn operation_label(operation: EffectOperation) -> &'static str {
    match operation {
        EffectOperation::Mkdir => "mkdir",
        EffectOperation::Create => "create",
        EffectOperation::Replace => "replace",
    }
}

fn result_status_label(status: EffectResultStatus) -> &'static str {
    match status {
        EffectResultStatus::Verified => "verified",
        EffectResultStatus::Failed => "failed",
        EffectResultStatus::NotAttempted => "not_attempted",
    }
}

/// Runs the check pipeline against `path` (the current directory when
/// absent) and reports it in `format`. The exit-status contract lives
/// here: 0 clean/warnings-only, 1 any error-severity finding, 2 a usage
/// failure such as a path that is not a directory.
fn run_check(path: Option<PathBuf>, format: Format) -> Result<ExitCode> {
    let repo_root = match path {
        Some(path) => path,
        None => std::env::current_dir().context("failed to determine the current directory")?,
    };

    if !repo_root.is_dir() {
        bail!("not a directory: {}", repo_root.display());
    }

    let report = check(&repo_root);

    match format {
        Format::Json => {
            let json = serde_json::to_string_pretty(&report)
                .context("failed to serialize the report as JSON")?;
            println!("{json}");
        }
        Format::Human => print_human(&report),
    }

    if report.by_severity.error > 0 {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::from(0))
    }
}

/// Dumps the `FOLIO-` code registry and the ecosystem registry as one
/// JSON document. Always exits 0 — a registry dump describes what
/// exists, so unlike `check` there is no finding to grade an exit
/// status from; a serialization failure would be an internal error
/// (the `Result`-based `Err` path in `main`), not a usage failure.
fn run_registry(format: RegistryFormat) -> Result<ExitCode> {
    let registry = Registry::new();

    match format {
        RegistryFormat::Json => {
            let json = serde_json::to_string_pretty(&registry)
                .context("failed to serialize the registry as JSON")?;
            println!("{json}");
        }
    }

    Ok(ExitCode::from(0))
}

/// The default, human-readable report: one line per finding, then a
/// summary line with the total and the per-severity counts.
fn print_human(report: &Report) {
    for diagnostic in &report.diagnostics {
        println!(
            "{} {} {}: {}",
            severity_label(diagnostic.severity),
            diagnostic.code,
            location_label(&diagnostic.location),
            single_line(&diagnostic.message)
        );
    }

    println!(
        "{} {} ({} {}, {} {}, {} info)",
        report.count,
        plural(report.count, "finding"),
        report.by_severity.error,
        plural(report.by_severity.error, "error"),
        report.by_severity.warning,
        plural(report.by_severity.warning, "warning"),
        report.by_severity.info,
    );
}

/// Collapses `message` onto one line, joining any internal whitespace
/// runs (including newlines) with a single space. A `Diagnostic.message`
/// is not guaranteed single-line at the data-model level — `FOLIO-001`/
/// `FOLIO-003` can carry `toml_edit::de::Error`'s multi-line,
/// pretty-printed parse diagnostic (a source snippet plus a caret line)
/// verbatim, kept that way deliberately so `--format json` and a future
/// SARIF serializer still see the full detail. This is the one place
/// that needs exactly one line per finding, so it collapses at render
/// time instead of the data model discarding the detail for everyone.
fn single_line(message: &str) -> String {
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `singular` unchanged for a count of exactly 1, `singular` + "s"
/// otherwise. `info` is not pluralized this way — "0 info"/"1 info"
/// reads fine as-is, matching the JSON field name.
fn plural(count: usize, singular: &str) -> String {
    if count == 1 {
        singular.to_string()
    } else {
        format!("{singular}s")
    }
}

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

/// `location.file`, with `:line` and `:line:column` appended when the
/// finding has them. No M1 rule populates `line`/`column` today, but
/// `Location` carries them for a future content-match rule, so this
/// prints them rather than silently dropping them.
fn location_label(location: &Location) -> String {
    match (location.line, location.column) {
        (Some(line), Some(column)) => format!("{}:{line}:{column}", location.file),
        (Some(line), None) => format!("{}:{line}", location.file),
        _ => location.file.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_post_plan_apply_renders_as_one_complete_json_document() {
        let temp = tempfile::tempdir().unwrap();
        let planned = plan_init(&InitRequest {
            path: temp.path().to_path_buf(),
            name: Some("io.example.demo".into()),
            project_version: None,
            ecosystem: None,
            crate_name: None,
            crate_kind: None,
        })
        .unwrap();
        let envelope = apply_init(
            &planned,
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
        );

        let document = apply_json_document(&envelope).unwrap();
        let mut values =
            serde_json::Deserializer::from_str(&document).into_iter::<serde_json::Value>();
        let value = values.next().expect("one JSON document").unwrap();

        assert!(
            values.next().is_none(),
            "renderer emitted a second document"
        );
        assert!(document.ends_with('\n'));
        assert_eq!(value["status"], "failed");
        assert_eq!(value["exit_code"], 1);
        assert_eq!(value["plan_id"], planned.plan_id());
        assert_eq!(
            value["plan"],
            serde_json::to_value(planned.plan()).expect("serialized planned effects")
        );
        let results = value["results"].as_array().expect("result records");
        let effects = value["plan"]["effects"]
            .as_array()
            .expect("planned effects");
        assert_eq!(results.len(), effects.len());
        assert!(results.iter().zip(effects).all(|(result, effect)| {
            result["index"] == effect["index"]
                && result["path"] == effect["path"]
                && result["status"] == "not_attempted"
                && result["observed"].is_null()
        }));
        assert_eq!(value["temporary_paths"], serde_json::json!([]));
        assert_eq!(value["diagnostics"][0]["code"], "FOLIO-203");
        assert_eq!(value["diagnostics"][0]["severity"], "error");
    }

    #[test]
    fn human_apply_rendering_names_leftover_temporary_paths_for_cleanup() {
        let rendered =
            init_apply_human_document(Some("plan-id"), &[], &[".folio.tmp-123-4".into()], &[]);

        assert_eq!(
            rendered,
            "plan plan-id\ninspect temporary .folio.tmp-123-4\n"
        );
    }

    /// The `warnings_human`/`clean_human` acceptance snapshots only cover
    /// counts of 0 and 5 for "warning", both of which read correctly as
    /// plural regardless of whether `plural()`'s `count == 1` branch
    /// exists at all — a fixture that also pinned a count of exactly 1
    /// would need a new snapshot per counter. This unit test pins the
    /// boundary directly instead, for every counter `plural()` is
    /// actually called with.
    #[test]
    fn plural_uses_singular_only_for_exactly_one() {
        for singular in ["finding", "error", "warning"] {
            assert_eq!(plural(0, singular), format!("{singular}s"));
            assert_eq!(plural(1, singular), singular);
            assert_eq!(plural(2, singular), format!("{singular}s"));
            assert_eq!(plural(5, singular), format!("{singular}s"));
        }
    }

    /// `ParseError::Toml`'s `Display` (surfaced verbatim in
    /// `Diagnostic.message` for `FOLIO-003`) is multi-line by design —
    /// `single_line` is what keeps `print_human`'s one-line-per-finding
    /// promise, not anything upstream in `repofolio-core`.
    #[test]
    fn single_line_collapses_embedded_newlines_and_repeated_whitespace() {
        let multi_line = "TOML parse error at line 1, column 8\n  |\n1 | name = \n  |        ^\ninvalid string\nexpected `\"`, `'`";

        let collapsed = single_line(multi_line);

        assert!(!collapsed.contains('\n'));
        assert_eq!(
            collapsed,
            "TOML parse error at line 1, column 8 | 1 | name = | ^ invalid string expected `\"`, `'`"
        );
    }
}
