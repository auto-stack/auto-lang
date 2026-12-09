//! Source-to-source lowering (`s2s`) and canonical AST emitter extracted from `trans/` (PLAN-1314).
pub mod auto_s2s;
pub mod emit;
pub mod py_known;
pub mod s2s_rules;
pub mod source_map;

pub use source_map::SourceMapEntry;
