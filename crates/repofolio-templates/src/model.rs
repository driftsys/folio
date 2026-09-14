use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum InitDiagnosticCode {
    #[serde(rename = "FOLIO-201")]
    InvalidInput,
    #[serde(rename = "FOLIO-202")]
    Conflict,
    #[serde(rename = "FOLIO-203")]
    PlanChanged,
    #[serde(rename = "FOLIO-204")]
    OperationFailed,
    #[serde(rename = "FOLIO-205")]
    VerificationFailed,
}

impl InitDiagnosticCode {
    /// Returns the stable M1 init diagnostic code used by JSON, human output, and the registry.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "FOLIO-201",
            Self::Conflict => "FOLIO-202",
            Self::PlanChanged => "FOLIO-203",
            Self::OperationFailed => "FOLIO-204",
            Self::VerificationFailed => "FOLIO-205",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InitSeverity {
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitDiagnostic {
    pub code: InitDiagnosticCode,
    pub severity: InitSeverity,
    pub path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitFailure {
    pub exit_code: u8,
    pub diagnostics: Vec<InitDiagnostic>,
}

impl InitFailure {
    pub(crate) fn new(
        code: InitDiagnosticCode,
        path: Option<String>,
        message: impl Into<String>,
    ) -> Self {
        let exit_code = if matches!(
            code,
            InitDiagnosticCode::Conflict | InitDiagnosticCode::PlanChanged
        ) {
            1
        } else {
            2
        };
        Self {
            exit_code,
            diagnostics: vec![InitDiagnostic {
                code,
                severity: InitSeverity::Error,
                path,
                message: message.into(),
            }],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitOptions {
    pub ecosystem: Option<String>,
    pub name: Option<String>,
    pub project_version: Option<String>,
    pub crate_name: Option<String>,
    pub crate_kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputObservation {
    pub(crate) path: String,
    pub(crate) kind: String,
    pub(crate) sha256: Option<String>,
    pub(crate) bytes: Option<u64>,
    pub(crate) unix_mode: Option<u32>,
    pub(crate) readonly: Option<bool>,
}
impl InputObservation {
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn kind(&self) -> &str {
        &self.kind
    }
    pub fn sha256(&self) -> Option<&str> {
        self.sha256.as_deref()
    }
    pub fn bytes(&self) -> Option<u64> {
        self.bytes
    }
    pub fn unix_mode(&self) -> Option<u32> {
        self.unix_mode
    }
    pub fn readonly(&self) -> Option<bool> {
        self.readonly
    }
    pub(crate) fn state(&self) -> FileState {
        FileState {
            kind: self.kind.clone(),
            sha256: self.sha256.clone(),
            bytes: self.bytes,
            unix_mode: self.unix_mode,
            readonly: self.readonly,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FileState {
    pub(crate) kind: String,
    pub(crate) sha256: Option<String>,
    pub(crate) bytes: Option<u64>,
    pub(crate) unix_mode: Option<u32>,
    pub(crate) readonly: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreservationReason {
    ExistingUnmanaged,
    ExistingGenerated,
    ExistingAlternative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreservedPath {
    pub(crate) path: String,
    pub(crate) reason: PreservationReason,
}
impl PreservedPath {
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn reason(&self) -> PreservationReason {
        self.reason
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectOperation {
    Mkdir,
    Create,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Effect {
    pub(crate) index: usize,
    pub(crate) path: String,
    pub(crate) operation: EffectOperation,
    pub(crate) before: FileState,
    pub(crate) after: FileState,
    pub(crate) content: Option<String>,
}
impl Effect {
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn operation(&self) -> EffectOperation {
        self.operation
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectResultStatus {
    Verified,
    Failed,
    NotAttempted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EffectResult {
    pub(crate) index: usize,
    pub(crate) path: String,
    pub(crate) status: EffectResultStatus,
    pub(crate) observed: Option<FileState>,
}
impl EffectResult {
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn status(&self) -> EffectResultStatus {
        self.status
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitPlan {
    pub(crate) schema_version: u32,
    pub(crate) command: String,
    pub(crate) root: String,
    pub(crate) options: InitOptions,
    pub(crate) inputs: Vec<InputObservation>,
    pub(crate) preserved: Vec<PreservedPath>,
    pub(crate) effects: Vec<Effect>,
}
impl InitPlan {
    pub fn root(&self) -> &str {
        &self.root
    }
    pub fn options(&self) -> &InitOptions {
        &self.options
    }
    pub fn inputs(&self) -> &[InputObservation] {
        &self.inputs
    }
    pub fn preserved(&self) -> &[PreservedPath] {
        &self.preserved
    }
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedInit {
    pub(crate) plan: InitPlan,
    pub(crate) plan_id: String,
}
impl PlannedInit {
    pub fn plan_id(&self) -> &str {
        &self.plan_id
    }
    pub fn plan(&self) -> &InitPlan {
        &self.plan
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewEnvelope {
    schema_version: u32,
    status: &'static str,
    exit_code: u8,
    plan_id: String,
    plan: InitPlan,
    diagnostics: Vec<InitDiagnostic>,
}
impl PreviewEnvelope {
    /// Creates the M1 preview wire envelope specified by `docs/design/folio-init.md`.
    pub fn from_plan(planned: &PlannedInit) -> Self {
        Self {
            schema_version: 1,
            status: "planned",
            exit_code: 0,
            plan_id: planned.plan_id.clone(),
            plan: planned.plan.clone(),
            diagnostics: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyStatus {
    Applied,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApplyEnvelope {
    pub(crate) schema_version: u32,
    pub(crate) status: ApplyStatus,
    pub(crate) exit_code: u8,
    pub(crate) plan_id: Option<String>,
    pub(crate) plan: Option<InitPlan>,
    pub(crate) results: Vec<EffectResult>,
    pub(crate) temporary_paths: Vec<String>,
    pub(crate) diagnostics: Vec<InitDiagnostic>,
}
impl ApplyEnvelope {
    /// Creates an M1 failure envelope when planning fails, per `docs/design/folio-init.md`.
    pub fn before_plan(failure: InitFailure) -> Self {
        Self {
            schema_version: 1,
            status: ApplyStatus::Failed,
            exit_code: failure.exit_code,
            plan_id: None,
            plan: None,
            results: vec![],
            temporary_paths: vec![],
            diagnostics: failure.diagnostics,
        }
    }
    pub fn status(&self) -> ApplyStatus {
        self.status
    }
    pub fn exit_code(&self) -> u8 {
        self.exit_code
    }
    pub fn plan_id(&self) -> Option<&str> {
        self.plan_id.as_deref()
    }
    pub fn plan(&self) -> Option<&InitPlan> {
        self.plan.as_ref()
    }
    pub fn results(&self) -> &[EffectResult] {
        &self.results
    }
    pub fn temporary_paths(&self) -> &[String] {
        &self.temporary_paths
    }
    pub fn diagnostics(&self) -> &[InitDiagnostic] {
        &self.diagnostics
    }
}

#[cfg(test)]
pub(crate) fn canonical_fixture() -> PlannedInit {
    let plan = InitPlan {
        schema_version: 1,
        command: "init".into(),
        root: "/tmp/demo".into(),
        options: InitOptions {
            ecosystem: None,
            name: Some("io.example.demo".into()),
            project_version: Some("0.1.0".into()),
            crate_name: None,
            crate_kind: None,
        },
        inputs: vec![InputObservation {
            path: ".".into(),
            kind: "missing".into(),
            sha256: None,
            bytes: None,
            unix_mode: None,
            readonly: None,
        }],
        preserved: vec![],
        effects: vec![],
    };
    PlannedInit {
        plan_id: crate::canonical_json::plan_id(&plan).unwrap(),
        plan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_codes_use_stable_wire_names() {
        assert_eq!(
            serde_json::to_value([
                InitDiagnosticCode::InvalidInput,
                InitDiagnosticCode::Conflict,
                InitDiagnosticCode::PlanChanged,
                InitDiagnosticCode::OperationFailed,
                InitDiagnosticCode::VerificationFailed
            ])
            .unwrap(),
            serde_json::json!([
                "FOLIO-201",
                "FOLIO-202",
                "FOLIO-203",
                "FOLIO-204",
                "FOLIO-205"
            ])
        );
    }
    #[test]
    fn preview_has_only_specified_fields() {
        let value = serde_json::to_value(PreviewEnvelope::from_plan(&canonical_fixture())).unwrap();
        assert_eq!(
            value
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                "diagnostics",
                "exit_code",
                "plan",
                "plan_id",
                "schema_version",
                "status"
            ]
        );
    }
    #[test]
    fn failure_has_null_plan_id_plan_and_path() {
        let value = serde_json::to_value(ApplyEnvelope::before_plan(InitFailure::new(
            InitDiagnosticCode::Conflict,
            None,
            "conflict",
        )))
        .unwrap();
        assert!(
            value["plan"].is_null()
                && value["plan_id"].is_null()
                && value["diagnostics"][0]["path"].is_null()
        );
        assert_eq!(
            value
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                "diagnostics",
                "exit_code",
                "plan",
                "plan_id",
                "results",
                "schema_version",
                "status",
                "temporary_paths"
            ]
        );
        assert_eq!(
            value["diagnostics"][0]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["code", "message", "path", "severity"]
        );
    }

    #[test]
    fn effects_and_results_have_exact_fields_and_numeric_indices() {
        let missing = FileState {
            kind: "missing".into(),
            sha256: None,
            bytes: None,
            unix_mode: None,
            readonly: None,
        };
        let file = FileState {
            kind: "file".into(),
            sha256: Some("0".repeat(64)),
            bytes: Some(1),
            unix_mode: Some(0o644),
            readonly: Some(false),
        };
        let effects = vec![
            Effect {
                index: 0,
                path: "a".into(),
                operation: EffectOperation::Create,
                before: missing.clone(),
                after: file.clone(),
                content: Some("a".into()),
            },
            Effect {
                index: 1,
                path: "b".into(),
                operation: EffectOperation::Create,
                before: missing,
                after: file.clone(),
                content: Some("b".into()),
            },
        ];
        let value = serde_json::to_value(&effects).unwrap();
        assert_eq!(value[0]["index"], 0);
        assert_eq!(value[1]["index"], 1);
        assert_eq!(
            value[0]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["after", "before", "content", "index", "operation", "path"]
        );
        let result = serde_json::to_value(EffectResult {
            index: 0,
            path: "a".into(),
            status: EffectResultStatus::Verified,
            observed: Some(file),
        })
        .unwrap();
        assert_eq!(
            result
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["index", "observed", "path", "status"]
        );
    }
}
