//! Source-to-source lowering (`s2s`) and canonical Auto AST emitter (PLAN-1320; self-contained AST).
pub mod ast;
pub mod auto_s2s;
pub mod emit;
pub mod py_known;
pub mod s2s_rules;
pub mod script_parser;
pub mod source_map;

pub use source_map::SourceMapEntry;
