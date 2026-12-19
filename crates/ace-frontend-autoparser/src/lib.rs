//! Isolated AOT-generated ACE frontend crate (PLAN-017 / PLAN-018).
//!
//! Zero `auto-parser-*` and zero `ace-core` dependencies; consumes only the
//! pure-data `ace-source-ast` leaf crate and the shared `ace-syntax-{runtime,grammar}`
//! CST engine (PLAN-929 single-engine invariant).

pub mod generated;
pub mod shadow_diff;
pub mod wave1;
pub mod wave2;
pub mod wave3;

pub use generated::wave0_pilot::{
    PilotDispatch, PILOT_GENERATOR_VERSION, PILOT_GRAMMAR_ID, PILOT_SOURCE_HASH,
};
pub use generated::wave1_decls::{
    classify_decl_kind, HostDeclKind, GRAMMAR_ID as WAVE1_GRAMMAR_ID, HOST_DIAG_RULES,
    SOURCE_HASH as WAVE1_SOURCE_HASH,
};
pub use generated::wave3_diags::{
    GRAMMAR_ID as WAVE3_GRAMMAR_ID, HOST_DIAG_RULES as WAVE3_HOST_DIAG_RULES,
    SOURCE_HASH as WAVE3_SOURCE_HASH,
};
pub use wave1::{Wave1Cx, Wave1Kinds, Wave1Out};
pub use wave2::{Wave2Cx, Wave2Kinds};
pub use wave3::{Wave3Cx, Wave3Kinds};
