//! Pure-data leaf crate for the ACE dual-track frontend (PLAN-017).
//!
//! Zero semantic, parser, HIR, or `auto-parser-*` dependencies (std-only).
//! `ace-core` re-exports these items verbatim so all downstream crates keep
//! their existing import paths unchanged.

pub mod ast;
pub mod diag;
pub mod metadata;
pub mod profile;

pub use ast::*;
pub use diag::*;
pub use metadata::*;
pub use profile::*;
