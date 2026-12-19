//! Isolated AOT-generated ACE frontend crate (PLAN-017).
//!
//! Zero `auto-parser-*` and zero `ace-core` dependencies; consumes only the
//! pure-data `ace-source-ast` leaf crate and the shared `ace-syntax-{runtime,grammar}`
//! CST engine (PLAN-929 single-engine invariant).

pub mod generated;
pub mod shadow_diff;

pub use generated::wave0_pilot::{
    PilotDispatch, PILOT_GENERATOR_VERSION, PILOT_GRAMMAR_ID, PILOT_SOURCE_HASH,
};
