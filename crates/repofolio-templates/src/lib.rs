//! Synchronous planning and application for M1 `folio init`.

mod apply;
mod bundle;
mod canonical_json;
mod lock;
mod model;
mod observe;
mod path;
mod planner;
mod rust_name;

pub use apply::apply_init;
pub use model::{
    ApplyEnvelope, ApplyStatus, Effect, EffectOperation, EffectResult, EffectResultStatus,
    InitDiagnostic, InitDiagnosticCode, InitFailure, InitOptions, InitPlan, InitSeverity,
    InputObservation, PlannedInit, PreservationReason, PreservedPath, PreviewEnvelope,
};
pub use planner::{plan_init, CrateKind, EcosystemSelection, InitRequest};
