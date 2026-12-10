//! API Code Generation Contract Crate (PLAN-1319)
//!
//! Standalone API contract types, transport classification, `api.at` surface
//! extractor, and target generators with zero dependency on legacy
//! `auto-lang-core` or `auto-ast`.

pub mod contract;
pub mod diagnostic;
pub mod parser;
pub mod targets;
pub mod types;

pub use contract::{
    is_meta_alias, is_upload_param, ApiContract, EndpointContract, ParamKind, ParamPlan,
    ParamSource, ResponseKind, META_PARAM_NAMES,
};
pub use diagnostic::{ApiDiagnostic, DiagnosticStage};
pub use parser::{ApiAnnotationParser, ApiExtractor};
pub use targets::{Target, TargetGenerator, TauriGenerator};
pub use types::{ApiAttrs, ApiEndpoint, ApiField, ApiModule, ApiParam, ApiType};
