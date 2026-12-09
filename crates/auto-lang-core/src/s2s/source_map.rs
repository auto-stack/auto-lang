//! Source map entry shared by `s2s` and transpiler outputs (PLAN-1314).

/// A single entry in the source map, mapping a source line to an output line.
/// Both line numbers are 1-based.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SourceMapEntry {
    pub source_line: usize,
    pub output_line: usize,
    /// Optional source file path/name that this entry originates from.
    /// Used by multi-file project transpilers to map output lines back to
    /// the correct input module.
    pub source_file: Option<String>,
}
