use std::{
    collections::HashSet,
    fs::OpenOptions,
    io::Write,
    path::{Component, Path},
};

use sha2::{Digest, Sha256};

use crate::{
    canonical_json::plan_id,
    model::{
        ApplyEnvelope, ApplyStatus, Effect, EffectOperation, EffectResult, EffectResultStatus,
        FileState, InitDiagnostic, InitDiagnosticCode, InitFailure, InitOptions, InitPlan,
        InitSeverity, InputObservation, PlannedInit, PreservationReason, PreservedPath,
    },
    observe::{observe, observe_result},
    path::{canonical_destination, relative_path, CanonicalRoot, RelativePath},
};

pub(crate) struct InitPlanBuilder {
    root: CanonicalRoot,
    options: InitOptions,
    inputs: Vec<InputObservation>,
    preserved: Vec<PreservedPath>,
    effects: Vec<Effect>,
}

impl InitPlanBuilder {
    pub(crate) fn new(root: CanonicalRoot, options: InitOptions) -> Self {
        Self {
            root,
            options,
            inputs: vec![],
            preserved: vec![],
            effects: vec![],
        }
    }
    pub(crate) fn add_input(&mut self, observation: InputObservation) -> Result<(), InitFailure> {
        if self.inputs.iter().any(|old| old.path == observation.path) {
            return Err(invalid(Some(observation.path), "Duplicate observed path."));
        }
        self.inputs.push(observation);
        Ok(())
    }
    pub(crate) fn capture(&mut self, value: &str) -> Result<InputObservation, InitFailure> {
        let path = relative_path(Path::new(value))?;
        let observation = observe(&self.root, &path)?;
        self.add_input(observation.clone())?;
        Ok(observation)
    }
    pub(crate) fn preserve(&mut self, path: RelativePath, reason: PreservationReason) {
        self.preserved.push(PreservedPath {
            path: path.0,
            reason,
        });
    }
    pub(crate) fn mkdir(
        &mut self,
        path: RelativePath,
        before: FileState,
    ) -> Result<(), InitFailure> {
        if before.kind != "missing" {
            return Err(conflict(Some(path.0), "Directory destination is occupied."));
        }
        self.effects.push(Effect {
            index: 0,
            path: path.0,
            operation: EffectOperation::Mkdir,
            before,
            after: directory_state(),
            content: None,
        });
        Ok(())
    }
    pub(crate) fn write(
        &mut self,
        path: RelativePath,
        before: FileState,
        content: String,
    ) -> Result<(), InitFailure> {
        let operation = match before.kind.as_str() {
            "missing" => EffectOperation::Create,
            "file" => EffectOperation::Replace,
            _ => {
                return Err(conflict(
                    Some(path.0),
                    "File destination is not a regular file.",
                ))
            }
        };
        let mode = if operation == EffectOperation::Replace {
            before.unix_mode
        } else {
            new_file_mode()
        };
        let readonly = if operation == EffectOperation::Replace {
            before.readonly
        } else {
            Some(false)
        };
        let after = content_state(&content, mode, readonly);
        self.effects.push(Effect {
            index: 0,
            path: path.0,
            operation,
            before,
            after,
            content: Some(content),
        });
        Ok(())
    }
    pub(crate) fn seal(mut self) -> Result<PlannedInit, InitFailure> {
        self.inputs.sort_by(|a, b| a.path.cmp(&b.path));
        self.preserved.sort_by(|a, b| a.path.cmp(&b.path));
        self.effects
            .sort_by(|a, b| effect_key(a).cmp(&effect_key(b)));
        for (index, effect) in self.effects.iter_mut().enumerate() {
            effect.index = index;
        }
        let plan = InitPlan {
            schema_version: 1,
            command: "init".into(),
            root: self.root.display,
            options: self.options,
            inputs: self.inputs,
            preserved: self.preserved,
            effects: self.effects,
        };
        validate_plan(&plan)?;
        let id = plan_id(&plan).map_err(|e| invalid(None, e.to_string()))?;
        Ok(PlannedInit { plan, plan_id: id })
    }
}

fn effect_key(effect: &Effect) -> (u8, usize, &str) {
    if effect.path == ".folio.lock" {
        (2, 0, &effect.path)
    } else if effect.operation == EffectOperation::Mkdir {
        (0, effect.path.matches('/').count(), &effect.path)
    } else {
        (1, 0, &effect.path)
    }
}

/// Applies an M1 init plan and verifies every effect as defined in `docs/design/folio-init.md`.
pub fn apply_init(planned: &PlannedInit, expected_plan: Option<&str>) -> ApplyEnvelope {
    apply_init_with_hook(planned, expected_plan, &mut NoopHook)
}

trait ApplyHook {
    fn before_effect(&mut self, _effect: &Effect, _root: &CanonicalRoot) -> std::io::Result<()> {
        Ok(())
    }
    fn after_write(&mut self, _effect: &Effect, _path: &Path) -> std::io::Result<()> {
        Ok(())
    }
    fn before_create_open(&mut self, _effect: &Effect, _destination: &Path) -> std::io::Result<()> {
        Ok(())
    }
    fn before_replace_rename(&mut self, _temp: &Path, _destination: &Path) -> std::io::Result<()> {
        Ok(())
    }
    fn cleanup_temp(&mut self, temp: &Path) -> std::io::Result<()> {
        cleanup_owned_temp(temp)
    }
}
struct NoopHook;
impl ApplyHook for NoopHook {}

fn apply_init_with_hook(
    planned: &PlannedInit,
    expected_plan: Option<&str>,
    hook: &mut dyn ApplyHook,
) -> ApplyEnvelope {
    if expected_plan.is_some_and(|id| id != planned.plan_id) {
        return rejected(
            planned,
            InitDiagnosticCode::PlanChanged,
            None,
            "The expected plan ID does not match the current plan.",
        );
    }
    let computed = match plan_id(&planned.plan) {
        Ok(value) => value,
        Err(error) => {
            return rejected(
                planned,
                InitDiagnosticCode::InvalidInput,
                None,
                error.to_string(),
            )
        }
    };
    if computed != planned.plan_id {
        return rejected(
            planned,
            InitDiagnosticCode::PlanChanged,
            None,
            "The sealed plan hash is stale.",
        );
    }
    if let Err(failure) = validate_plan(&planned.plan) {
        return from_failure(planned, failure);
    }
    let root = match canonical_destination(Path::new(&planned.plan.root)) {
        Ok(root) => root,
        Err(failure)
            if failure.diagnostics.first().is_some_and(|diagnostic| {
                diagnostic.code == InitDiagnosticCode::OperationFailed
            }) =>
        {
            return from_failure(planned, failure);
        }
        Err(_) => {
            return rejected(
                planned,
                InitDiagnosticCode::PlanChanged,
                Some(".".into()),
                "The destination root changed after planning.",
            )
        }
    };
    if root.display != planned.plan.root {
        return rejected(
            planned,
            InitDiagnosticCode::PlanChanged,
            Some(".".into()),
            "The destination root changed after planning.",
        );
    }

    for input in &planned.plan.inputs {
        let path = match relative_path(Path::new(&input.path)) {
            Ok(path) => path,
            Err(failure) => return from_failure(planned, failure),
        };
        match observe(&root, &path) {
            Ok(current) if current == *input => {}
            Ok(_) => {
                return rejected(
                    planned,
                    InitDiagnosticCode::PlanChanged,
                    Some(input.path.clone()),
                    "An observed input changed after planning.",
                )
            }
            Err(_) => {
                return rejected(
                    planned,
                    InitDiagnosticCode::PlanChanged,
                    Some(input.path.clone()),
                    "An observed input can no longer be read safely.",
                )
            }
        }
    }

    let mut results = Vec::with_capacity(planned.plan.effects.len());
    let mut temporary_paths = vec![];
    for effect in &planned.plan.effects {
        let hook_result = hook.before_effect(effect, &root);
        let result = match hook_result {
            Ok(()) => apply_effect(&root, effect, hook),
            Err(error) => Err(operation_error(error, None)),
        };
        if let Err(error) = result {
            let (code, message, observed, leftover) = *error;
            let observed = observed.or_else(|| {
                relative_path(Path::new(&effect.path))
                    .ok()
                    .and_then(|path| observe_result(&root, &path).ok())
            });
            if let Some(path) = leftover {
                temporary_paths.push(path);
            }
            results.push(EffectResult {
                index: effect.index,
                path: effect.path.clone(),
                status: EffectResultStatus::Failed,
                observed,
            });
            for later in &planned.plan.effects[effect.index + 1..] {
                results.push(EffectResult {
                    index: later.index,
                    path: later.path.clone(),
                    status: EffectResultStatus::NotAttempted,
                    observed: None,
                });
            }
            return ApplyEnvelope {
                schema_version: 1,
                status: ApplyStatus::Failed,
                exit_code: if matches!(
                    code,
                    InitDiagnosticCode::Conflict | InitDiagnosticCode::PlanChanged
                ) {
                    1
                } else {
                    2
                },
                plan_id: Some(planned.plan_id.clone()),
                plan: Some(planned.plan.clone()),
                results,
                temporary_paths,
                diagnostics: vec![diagnostic(code, Some(effect.path.clone()), message)],
            };
        }
        let path = relative_path(Path::new(&effect.path)).expect("validated effect path");
        let observed = observe(&root, &path).ok().map(|value| value.state());
        results.push(EffectResult {
            index: effect.index,
            path: effect.path.clone(),
            status: EffectResultStatus::Verified,
            observed,
        });
    }
    ApplyEnvelope {
        schema_version: 1,
        status: ApplyStatus::Applied,
        exit_code: 0,
        plan_id: Some(planned.plan_id.clone()),
        plan: Some(planned.plan.clone()),
        results,
        temporary_paths,
        diagnostics: vec![],
    }
}

type EffectError = (
    InitDiagnosticCode,
    String,
    Option<FileState>,
    Option<String>,
);

fn apply_effect(
    root: &CanonicalRoot,
    effect: &Effect,
    hook: &mut dyn ApplyHook,
) -> Result<(), Box<EffectError>> {
    let relative = relative_path(Path::new(&effect.path)).map_err(|f| failure_tuple(f, None))?;
    let before = observe(root, &relative).map_err(|f| failure_tuple(f, None))?;
    if before.state() != effect.before {
        return Err(Box::new((
            InitDiagnosticCode::PlanChanged,
            "Effect destination changed before application.".into(),
            Some(before.state()),
            None,
        )));
    }
    let full = if effect.path == "." {
        root.path.clone()
    } else {
        root.path.join(&effect.path)
    };
    match effect.operation {
        EffectOperation::Mkdir => {
            std::fs::create_dir(&full).map_err(|e| operation_error(e, None))?;
            set_permissions(&full, effect.after.unix_mode, effect.after.readonly)
                .map_err(|e| operation_error(e, None))?;
        }
        EffectOperation::Create => {
            let content = effect.content.as_deref().ok_or_else(|| {
                operation_error(std::io::Error::other("missing effect content"), None)
            })?;
            hook.before_create_open(effect, &full)
                .map_err(|error| operation_error(error, None))?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&full)
                .map_err(|e| operation_error(e, None))?;
            file.write_all(content.as_bytes())
                .and_then(|_| file.sync_all())
                .map_err(|e| operation_error(e, None))?;
            set_permissions(&full, effect.after.unix_mode, effect.after.readonly)
                .map_err(|e| operation_error(e, None))?;
        }
        EffectOperation::Replace => {
            let content = effect.content.as_deref().ok_or_else(|| {
                operation_error(std::io::Error::other("missing effect content"), None)
            })?;
            let parent = full
                .parent()
                .ok_or_else(|| operation_error(std::io::Error::other("missing parent"), None))?;
            let temp_name = format!(".folio.tmp-{}-{}", std::process::id(), effect.index);
            let temp = parent.join(&temp_name);
            let temp_relative = relative_temp(root, &temp);
            let mut created = false;
            let result = (|| -> std::io::Result<()> {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temp)?;
                created = true;
                file.write_all(content.as_bytes())?;
                file.sync_all()?;
                drop(file);
                set_permissions(&temp, effect.after.unix_mode, effect.after.readonly)?;
                hook.before_replace_rename(&temp, &full)?;
                let original_readonly = make_replaceable(&full)?;
                if let Err(error) = std::fs::rename(&temp, &full) {
                    restore_replace_permissions(&full, original_readonly);
                    return Err(error);
                }
                Ok(())
            })();
            if let Err(error) = result {
                let leftover = if created && temp.exists() && hook.cleanup_temp(&temp).is_err() {
                    Some(temp_relative)
                } else {
                    None
                };
                return Err(operation_error(error, leftover));
            }
        }
    }
    hook.after_write(effect, &full)
        .map_err(|error| operation_error(error, None))?;
    let observed = observe(root, &relative).map_err(|failure| failure_tuple(failure, None))?;
    if observed.state() != effect.after {
        return Err(Box::new((
            InitDiagnosticCode::VerificationFailed,
            "Written state differs from the planned effect.".into(),
            Some(observed.state()),
            None,
        )));
    }
    Ok(())
}

fn validate_plan(plan: &InitPlan) -> Result<(), InitFailure> {
    if plan.schema_version != 1 || plan.command != "init" {
        return Err(invalid(None, "Unsupported or malformed init plan."));
    }
    let root = Path::new(&plan.root);
    if !root.is_absolute()
        || root
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(invalid(None, "Plan root is not canonical."));
    }
    let mut inputs = HashSet::new();
    let mut prior_input = None;
    for input in &plan.inputs {
        relative_path(Path::new(&input.path))?;
        if !inputs.insert(input.path.as_str())
            || prior_input.is_some_and(|old: &str| old >= input.path.as_str())
        {
            return Err(invalid(
                Some(input.path.clone()),
                "Input paths must be unique and sorted.",
            ));
        }
        validate_state(&input.state(), true)?;
        prior_input = Some(&input.path);
    }
    let mut effects = HashSet::new();
    let mut expected_order = plan.effects.clone();
    expected_order.sort_by(|a, b| effect_key(a).cmp(&effect_key(b)));
    if expected_order
        .iter()
        .map(|e| &e.path)
        .ne(plan.effects.iter().map(|e| &e.path))
    {
        return Err(invalid(None, "Effects are not in deterministic order."));
    }
    for (index, effect) in plan.effects.iter().enumerate() {
        if effect.index != index || !effects.insert(effect.path.as_str()) {
            return Err(invalid(
                Some(effect.path.clone()),
                "Effect indices and paths must be unique and consecutive.",
            ));
        }
        relative_path(Path::new(&effect.path))?;
        if effect.path == ".folio.lock" && effect.operation == EffectOperation::Mkdir {
            return Err(invalid(
                Some(effect.path.clone()),
                "The lock effect must be a file write.",
            ));
        }
        let input = plan
            .inputs
            .iter()
            .find(|input| input.path == effect.path)
            .ok_or_else(|| {
                invalid(
                    Some(effect.path.clone()),
                    "Effect is missing its before observation.",
                )
            })?;
        if input.state() != effect.before {
            return Err(invalid(
                Some(effect.path.clone()),
                "Effect before state differs from its input.",
            ));
        }
        validate_state(&effect.before, true)?;
        validate_state(&effect.after, true)?;
        match effect.operation {
            EffectOperation::Mkdir
                if effect.before.kind == "missing"
                    && effect.after.kind == "directory"
                    && effect.content.is_none()
                    && effect.after.unix_mode == new_dir_mode()
                    && effect.after.readonly == Some(false) => {}
            EffectOperation::Create
                if effect.before.kind == "missing"
                    && effect.after.kind == "file"
                    && effect.content.is_some()
                    && effect.after.unix_mode == new_file_mode()
                    && effect.after.readonly == Some(false) =>
            {
                validate_content(effect)?
            }
            EffectOperation::Replace
                if effect.before.kind == "file"
                    && effect.after.kind == "file"
                    && effect.content.is_some()
                    && effect.after.unix_mode == effect.before.unix_mode
                    && effect.after.readonly == effect.before.readonly =>
            {
                validate_content(effect)?
            }
            _ => {
                return Err(invalid(
                    Some(effect.path.clone()),
                    "Effect operation and states are inconsistent.",
                ))
            }
        }
    }
    let mut seen_preserved = HashSet::new();
    let mut old = None;
    for item in &plan.preserved {
        relative_path(Path::new(&item.path))?;
        if !seen_preserved.insert(item.path.as_str())
            || old.is_some_and(|path: &str| path >= item.path.as_str())
        {
            return Err(invalid(
                Some(item.path.clone()),
                "Preserved paths must be unique and sorted.",
            ));
        }
        old = Some(&item.path);
        if effects.contains(item.path.as_str()) {
            return Err(invalid(
                Some(item.path.clone()),
                "A path cannot be both preserved and changed.",
            ));
        }
    }
    if !inputs.contains(".") {
        return Err(invalid(None, "The plan must observe its repository root."));
    }
    Ok(())
}

fn validate_content(effect: &Effect) -> Result<(), InitFailure> {
    let content = effect.content.as_ref().expect("checked");
    if effect.after != content_state(content, effect.after.unix_mode, effect.after.readonly) {
        return Err(invalid(
            Some(effect.path.clone()),
            "Effect content does not match its after state.",
        ));
    }
    Ok(())
}

fn validate_state(state: &FileState, planned: bool) -> Result<(), InitFailure> {
    let okay = match state.kind.as_str() {
        "missing" => {
            state.sha256.is_none()
                && state.bytes.is_none()
                && state.unix_mode.is_none()
                && state.readonly.is_none()
        }
        "directory" => state.sha256.is_none() && state.bytes.is_none() && permission_shape(state),
        "file" => {
            state.sha256.as_ref().is_some_and(|v| {
                v.len() == 64
                    && v.bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            }) && state.bytes.is_some()
                && permission_shape(state)
        }
        "symlink" | "other" if !planned => state.sha256.is_none() && state.bytes.is_none(),
        _ => false,
    };
    if okay {
        Ok(())
    } else {
        Err(invalid(None, "Malformed filesystem state in init plan."))
    }
}

#[cfg(unix)]
fn permission_shape(state: &FileState) -> bool {
    state.unix_mode.is_some() && state.readonly.is_some()
}
#[cfg(windows)]
fn permission_shape(state: &FileState) -> bool {
    state.unix_mode.is_none() && state.readonly.is_some()
}
#[cfg(unix)]
fn new_file_mode() -> Option<u32> {
    Some(0o644)
}
#[cfg(windows)]
fn new_file_mode() -> Option<u32> {
    None
}
#[cfg(unix)]
fn new_dir_mode() -> Option<u32> {
    Some(0o755)
}
#[cfg(windows)]
fn new_dir_mode() -> Option<u32> {
    None
}
fn directory_state() -> FileState {
    FileState {
        kind: "directory".into(),
        sha256: None,
        bytes: None,
        unix_mode: new_dir_mode(),
        readonly: Some(false),
    }
}
fn content_state(content: &str, unix_mode: Option<u32>, readonly: Option<bool>) -> FileState {
    FileState {
        kind: "file".into(),
        sha256: Some(format!("{:x}", Sha256::digest(content.as_bytes()))),
        bytes: Some(content.len() as u64),
        unix_mode,
        readonly,
    }
}

#[cfg(unix)]
fn set_permissions(path: &Path, mode: Option<u32>, _readonly: Option<bool>) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(mode) = mode {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}
#[cfg(windows)]
fn set_permissions(path: &Path, _mode: Option<u32>, readonly: Option<bool>) -> std::io::Result<()> {
    let mut p = std::fs::metadata(path)?.permissions();
    p.set_readonly(readonly.unwrap_or(false));
    std::fs::set_permissions(path, p)
}

#[cfg(unix)]
fn make_replaceable(_path: &Path) -> std::io::Result<Option<bool>> {
    Ok(None)
}
#[cfg(windows)]
fn make_replaceable(path: &Path) -> std::io::Result<Option<bool>> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    let readonly = permissions.readonly();
    if readonly {
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
    }
    Ok(Some(readonly))
}
#[cfg(unix)]
fn restore_replace_permissions(_path: &Path, _readonly: Option<bool>) {}
#[cfg(windows)]
fn restore_replace_permissions(path: &Path, readonly: Option<bool>) {
    if let Ok(metadata) = std::fs::metadata(path) {
        let mut permissions = metadata.permissions();
        permissions.set_readonly(readonly.unwrap_or(false));
        let _ = std::fs::set_permissions(path, permissions);
    }
}
#[cfg(unix)]
fn cleanup_owned_temp(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)
}
#[cfg(windows)]
fn cleanup_owned_temp(path: &Path) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
    }
    std::fs::remove_file(path)
}
fn relative_temp(root: &CanonicalRoot, path: &Path) -> String {
    path.strip_prefix(&root.path)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
fn operation_error(error: std::io::Error, leftover: Option<String>) -> Box<EffectError> {
    Box::new((
        InitDiagnosticCode::OperationFailed,
        error.to_string(),
        None,
        leftover,
    ))
}
fn failure_tuple(failure: InitFailure, leftover: Option<String>) -> Box<EffectError> {
    let diagnostic = failure
        .diagnostics
        .into_iter()
        .next()
        .expect("failure has diagnostic");
    Box::new((diagnostic.code, diagnostic.message, None, leftover))
}
fn diagnostic(
    code: InitDiagnosticCode,
    path: Option<String>,
    message: impl Into<String>,
) -> InitDiagnostic {
    InitDiagnostic {
        code,
        severity: InitSeverity::Error,
        path,
        message: message.into(),
    }
}
fn invalid(path: Option<String>, message: impl Into<String>) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::InvalidInput, path, message)
}
fn conflict(path: Option<String>, message: impl Into<String>) -> InitFailure {
    InitFailure::new(InitDiagnosticCode::Conflict, path, message)
}
fn rejected(
    planned: &PlannedInit,
    code: InitDiagnosticCode,
    path: Option<String>,
    message: impl Into<String>,
) -> ApplyEnvelope {
    let failure = InitFailure::new(code, path, message);
    from_failure(planned, failure)
}
fn from_failure(planned: &PlannedInit, failure: InitFailure) -> ApplyEnvelope {
    ApplyEnvelope {
        schema_version: 1,
        status: ApplyStatus::Failed,
        exit_code: failure.exit_code,
        plan_id: Some(planned.plan_id.clone()),
        plan: Some(planned.plan.clone()),
        results: planned
            .plan
            .effects
            .iter()
            .map(|effect| EffectResult {
                index: effect.index,
                path: effect.path.clone(),
                status: EffectResultStatus::NotAttempted,
                observed: None,
            })
            .collect(),
        temporary_paths: vec![],
        diagnostics: failure.diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multi_file_plan(root_path: &Path) -> PlannedInit {
        let root = canonical_destination(root_path).unwrap();
        let mut builder = InitPlanBuilder::new(
            root,
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        builder.capture(".").unwrap();
        for (path, content) in [
            ("A", "a\n"),
            ("README.md", "# demo\n"),
            (".folio.lock", "schema_version = 1\n"),
        ] {
            let before = builder.capture(path).unwrap().state();
            builder
                .write(
                    relative_path(Path::new(path)).unwrap(),
                    before,
                    content.into(),
                )
                .unwrap();
        }
        builder.seal().unwrap()
    }

    fn replacement_plan(root_path: &Path) -> PlannedInit {
        std::fs::write(root_path.join("README.md"), "old\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                root_path.join("README.md"),
                std::fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
        let root = canonical_destination(root_path).unwrap();
        let mut builder = InitPlanBuilder::new(
            root,
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        builder.capture(".").unwrap();
        let before = builder.capture("README.md").unwrap().state();
        builder
            .write(
                relative_path(Path::new("README.md")).unwrap(),
                before,
                "new\n".into(),
            )
            .unwrap();
        builder.seal().unwrap()
    }

    fn assert_structurally_rejected(
        root: &Path,
        mut planned: PlannedInit,
        mutate: impl FnOnce(&mut InitPlan),
        reseal: bool,
    ) {
        mutate(&mut planned.plan);
        if reseal {
            planned.plan_id = plan_id(&planned.plan).unwrap();
        }
        let envelope = apply_init(&planned, None);
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert!(root.read_dir().unwrap().next().is_none());
    }
    #[test]
    fn expected_plan_mismatch_writes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let root_path = temp.path().join("demo");
        let root = canonical_destination(&root_path).unwrap();
        let mut builder = InitPlanBuilder::new(
            root.clone(),
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        let before = builder.capture(".").unwrap().state();
        builder
            .mkdir(relative_path(Path::new(".")).unwrap(), before)
            .unwrap();
        let planned = builder.seal().unwrap();
        let envelope = apply_init(&planned, Some("different-id"));
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(
            envelope.diagnostics()[0].code,
            InitDiagnosticCode::PlanChanged
        );
        assert!(!root_path.exists());
    }
    #[test]
    fn creates_and_verifies_directory_and_file() {
        let temp = tempfile::tempdir().unwrap();
        let root_path = temp.path().join("demo");
        let root = canonical_destination(&root_path).unwrap();
        let mut builder = InitPlanBuilder::new(
            root.clone(),
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        let root_before = builder.capture(".").unwrap().state();
        let file_before = builder.capture("README.md").unwrap().state();
        builder
            .mkdir(relative_path(Path::new(".")).unwrap(), root_before)
            .unwrap();
        builder
            .write(
                relative_path(Path::new("README.md")).unwrap(),
                file_before,
                "# demo\n".into(),
            )
            .unwrap();
        let planned = builder.seal().unwrap();
        let envelope = apply_init(&planned, Some(planned.plan_id()));
        assert_eq!(envelope.status(), ApplyStatus::Applied);
        assert!(envelope
            .results()
            .iter()
            .all(|r| r.status() == EffectResultStatus::Verified));
        assert_eq!(
            std::fs::read_to_string(root_path.join("README.md")).unwrap(),
            "# demo\n"
        );
    }

    #[test]
    fn malformed_or_tampered_plans_are_rejected_before_mutation() {
        macro_rules! rejected {
            ($body:expr) => {{
                let temp = tempfile::tempdir().unwrap();
                assert_structurally_rejected(
                    temp.path(),
                    multi_file_plan(temp.path()),
                    $body,
                    true,
                );
            }};
        }
        rejected!(|plan: &mut InitPlan| plan.schema_version = 2);
        rejected!(|plan: &mut InitPlan| plan.command = "other".into());
        rejected!(|plan: &mut InitPlan| plan.root = "relative".into());
        rejected!(|plan: &mut InitPlan| plan.inputs.push(plan.inputs[0].clone()));
        rejected!(|plan: &mut InitPlan| plan.effects[0].index = 4);
        rejected!(|plan: &mut InitPlan| plan.effects[0].path = "../escape".into());
        rejected!(|plan: &mut InitPlan| {
            let path = plan.effects[0].path.clone();
            plan.inputs.retain(|input| input.path != path);
        });
        rejected!(|plan: &mut InitPlan| plan.effects[0].operation = EffectOperation::Replace);
        rejected!(|plan: &mut InitPlan| {
            plan.effects[0].operation = EffectOperation::Mkdir;
            plan.effects[0].after = directory_state();
        });
        rejected!(|plan: &mut InitPlan| plan.effects[0].content = None);
        rejected!(|plan: &mut InitPlan| plan.effects[0].after.sha256 = Some("0".repeat(64)));
        rejected!(|plan: &mut InitPlan| plan.effects[0].after.bytes = Some(99));
        rejected!(|plan: &mut InitPlan| plan.effects[0].after.readonly = Some(true));
        #[cfg(unix)]
        rejected!(|plan: &mut InitPlan| plan.effects[0].after.unix_mode = Some(0o600));
        rejected!(|plan: &mut InitPlan| {
            plan.effects.swap(0, 1);
            for (index, effect) in plan.effects.iter_mut().enumerate() {
                effect.index = index;
            }
        });
        rejected!(|plan: &mut InitPlan| {
            let lock = plan.effects.pop().unwrap();
            plan.effects.insert(0, lock);
            for (index, effect) in plan.effects.iter_mut().enumerate() {
                effect.index = index;
            }
        });

        let temp = tempfile::tempdir().unwrap();
        assert_structurally_rejected(
            temp.path(),
            multi_file_plan(temp.path()),
            |plan| plan.command = "tampered".into(),
            false,
        );
    }

    #[test]
    fn mkdir_with_read_only_after_state_is_rejected_before_mutation() {
        let temp = tempfile::tempdir().unwrap();
        let root_path = temp.path().join("demo");
        let root = canonical_destination(&root_path).unwrap();
        let mut builder = InitPlanBuilder::new(
            root,
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        let before = builder.capture(".").unwrap().state();
        builder
            .mkdir(relative_path(Path::new(".")).unwrap(), before)
            .unwrap();
        let planned = builder.seal().unwrap();

        assert_structurally_rejected(
            temp.path(),
            planned,
            |plan| plan.effects[0].after.readonly = Some(true),
            true,
        );
    }

    #[test]
    fn replacement_with_changed_read_only_state_is_rejected_before_mutation() {
        let temp = tempfile::tempdir().unwrap();
        let mut planned = replacement_plan(temp.path());
        let before_readonly = planned.plan.effects[0].before.readonly.unwrap();
        planned.plan.effects[0].after.readonly = Some(!before_readonly);
        planned.plan_id = plan_id(&planned.plan).unwrap();

        let envelope = apply_init(&planned, None);
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(
            envelope.diagnostics()[0].code,
            InitDiagnosticCode::InvalidInput
        );
        assert_eq!(
            std::fs::read_to_string(temp.path().join("README.md")).unwrap(),
            "old\n"
        );
    }

    struct FailBefore(usize);
    impl ApplyHook for FailBefore {
        fn before_effect(&mut self, effect: &Effect, _root: &CanonicalRoot) -> std::io::Result<()> {
            if effect.index == self.0 {
                Err(std::io::Error::other("injected failure"))
            } else {
                Ok(())
            }
        }
    }

    struct CorruptAfterWrite;
    impl ApplyHook for CorruptAfterWrite {
        fn after_write(&mut self, effect: &Effect, path: &Path) -> std::io::Result<()> {
            if effect.index == 0 {
                std::fs::write(path, "corrupted\n")?;
            }
            Ok(())
        }
    }

    #[test]
    fn partial_failure_reports_verified_failed_and_not_attempted_without_lock() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut FailBefore(1));
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(envelope.results()[0].status(), EffectResultStatus::Verified);
        assert_eq!(envelope.results()[1].status(), EffectResultStatus::Failed);
        assert_eq!(
            envelope.results()[2].status(),
            EffectResultStatus::NotAttempted
        );
        assert!(!temp.path().join(".folio.lock").exists());
    }

    #[test]
    fn post_write_divergence_is_a_verification_failure() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut CorruptAfterWrite);
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(
            envelope.diagnostics()[0].code,
            InitDiagnosticCode::VerificationFailed
        );
        assert_eq!(envelope.results()[0].status(), EffectResultStatus::Failed);
    }

    #[cfg(unix)]
    #[test]
    fn replacement_retains_original_mode_and_verifies_bytes() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let planned = replacement_plan(temp.path());
        let envelope = apply_init(&planned, None);
        assert_eq!(envelope.status(), ApplyStatus::Applied);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("README.md")).unwrap(),
            "new\n"
        );
        assert_eq!(
            std::fs::metadata(temp.path().join("README.md"))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777,
            0o600
        );
        assert!(envelope.temporary_paths().is_empty());
    }

    struct IntroduceBeforeEffectCreate;
    impl ApplyHook for IntroduceBeforeEffectCreate {
        fn before_effect(&mut self, effect: &Effect, root: &CanonicalRoot) -> std::io::Result<()> {
            if effect.index == 0 {
                std::fs::write(root.path.join(&effect.path), "external\n")?;
            }
            Ok(())
        }
    }

    #[test]
    fn destination_recheck_rejects_a_file_introduced_before_the_effect() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut IntroduceBeforeEffectCreate);
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(envelope.results()[0].status(), EffectResultStatus::Failed);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("A")).unwrap(),
            "external\n"
        );
    }

    struct IntroduceAfterRecheckCreate;
    impl ApplyHook for IntroduceAfterRecheckCreate {
        fn before_create_open(
            &mut self,
            effect: &Effect,
            destination: &Path,
        ) -> std::io::Result<()> {
            if effect.index == 0 {
                std::fs::write(destination, "external after recheck\n")?;
            }
            Ok(())
        }
    }

    #[test]
    fn exclusive_create_rejects_a_race_after_recheck_without_overwriting() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut IntroduceAfterRecheckCreate);

        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(envelope.results()[0].status(), EffectResultStatus::Failed);
        assert!(envelope.results()[1..]
            .iter()
            .all(|result| result.status() == EffectResultStatus::NotAttempted));
        assert_eq!(
            std::fs::read_to_string(temp.path().join("A")).unwrap(),
            "external after recheck\n"
        );
        assert!(!temp.path().join(".folio.lock").exists());
    }

    #[cfg(unix)]
    struct IntroduceSymlink;
    #[cfg(unix)]
    impl ApplyHook for IntroduceSymlink {
        fn before_effect(&mut self, effect: &Effect, root: &CanonicalRoot) -> std::io::Result<()> {
            std::os::unix::fs::symlink("target", root.path.join(&effect.path))
        }
    }

    #[cfg(unix)]
    #[test]
    fn readable_symlink_race_reports_concrete_observed_kind() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut IntroduceSymlink);
        assert_eq!(
            envelope.results()[0].observed.as_ref().unwrap().kind,
            "symlink"
        );
    }

    #[cfg(unix)]
    struct IntroduceSocket {
        listener: Option<std::os::unix::net::UnixListener>,
    }
    #[cfg(unix)]
    impl ApplyHook for IntroduceSocket {
        fn before_effect(&mut self, effect: &Effect, root: &CanonicalRoot) -> std::io::Result<()> {
            self.listener = Some(std::os::unix::net::UnixListener::bind(
                root.path.join(&effect.path),
            )?);
            Ok(())
        }
    }

    #[cfg(unix)]
    #[test]
    fn readable_special_file_race_reports_other_observed_kind() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope =
            apply_init_with_hook(&planned, None, &mut IntroduceSocket { listener: None });
        assert_eq!(
            envelope.results()[0].observed.as_ref().unwrap().kind,
            "other"
        );
    }

    #[cfg(unix)]
    struct DivergePermission;
    #[cfg(unix)]
    impl ApplyHook for DivergePermission {
        fn after_write(&mut self, effect: &Effect, path: &Path) -> std::io::Result<()> {
            if effect.index == 0 {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            }
            Ok(())
        }
    }

    #[cfg(unix)]
    #[test]
    fn post_write_permission_divergence_is_verification_failure() {
        let temp = tempfile::tempdir().unwrap();
        let planned = multi_file_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut DivergePermission);
        assert_eq!(
            envelope.diagnostics()[0].code,
            InitDiagnosticCode::VerificationFailed
        );
        assert_eq!(envelope.results()[0].status(), EffectResultStatus::Failed);
    }

    struct FailReplaceAndCleanup;
    impl ApplyHook for FailReplaceAndCleanup {
        fn before_replace_rename(
            &mut self,
            _temp: &Path,
            _destination: &Path,
        ) -> std::io::Result<()> {
            Err(std::io::Error::other("injected rename failure"))
        }
        fn cleanup_temp(&mut self, _temp: &Path) -> std::io::Result<()> {
            Err(std::io::Error::other("injected cleanup failure"))
        }
    }

    #[test]
    fn replacement_cleanup_failure_reports_leftover_temp_and_preserves_old_file() {
        let temp = tempfile::tempdir().unwrap();
        let planned = replacement_plan(temp.path());
        let envelope = apply_init_with_hook(&planned, None, &mut FailReplaceAndCleanup);
        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("README.md")).unwrap(),
            "old\n"
        );
        assert_eq!(envelope.temporary_paths().len(), 1);
        assert!(temp
            .path()
            .join(envelope.temporary_paths()[0].as_str())
            .exists());
    }

    #[cfg(windows)]
    #[test]
    fn read_only_replacement_retains_windows_permission_state() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("README.md");
        std::fs::write(&path, "old\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        let root = canonical_destination(temp.path()).unwrap();
        let mut builder = InitPlanBuilder::new(
            root,
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        builder.capture(".").unwrap();
        let before = builder.capture("README.md").unwrap().state();
        builder
            .write(
                relative_path(Path::new("README.md")).unwrap(),
                before,
                "new\n".into(),
            )
            .unwrap();
        let planned = builder.seal().unwrap();
        let envelope = apply_init(&planned, None);
        assert_eq!(envelope.status(), ApplyStatus::Applied);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
        assert!(std::fs::metadata(path).unwrap().permissions().readonly());
    }

    #[cfg(windows)]
    #[test]
    fn failed_read_only_replacement_cleans_its_owned_temporary() {
        struct FailRename;
        impl ApplyHook for FailRename {
            fn before_replace_rename(
                &mut self,
                _temp: &Path,
                _destination: &Path,
            ) -> std::io::Result<()> {
                Err(std::io::Error::other("injected rename failure"))
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("README.md");
        std::fs::write(&path, "old\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        let root = canonical_destination(temp.path()).unwrap();
        let mut builder = InitPlanBuilder::new(
            root,
            InitOptions {
                ecosystem: None,
                name: Some("io.example.demo".into()),
                project_version: Some("0.1.0".into()),
                crate_name: None,
                crate_kind: None,
            },
        );
        builder.capture(".").unwrap();
        let before = builder.capture("README.md").unwrap().state();
        builder
            .write(
                relative_path(Path::new("README.md")).unwrap(),
                before,
                "new\n".into(),
            )
            .unwrap();
        let planned = builder.seal().unwrap();
        let envelope = apply_init_with_hook(&planned, None, &mut FailRename);

        assert_eq!(envelope.status(), ApplyStatus::Failed);
        assert!(envelope.temporary_paths().is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\n");
        assert!(std::fs::metadata(path).unwrap().permissions().readonly());
    }
}
