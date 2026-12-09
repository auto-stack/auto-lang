//! Built-in and JSON C-header manifest loaders extracted from `vm/ffi/c_ffi.rs` (PLAN-1314).
use auto_bindgen::manifest::CHeaderManifest;

/// Load a built-in manifest JSON from the embedded c_bindings directory.
///
/// Returns `None` if the header is not recognized.
pub fn load_builtin_manifest(header: &str) -> Option<CHeaderManifest> {
    if let Some(m) = auto_bindgen::extractor::get_builtin_manifest(header) {
        return Some(m);
    }
    let clean = header.trim_start_matches('<').trim_end_matches('>');
    auto_bindgen::extractor::get_builtin_manifest(clean)
}

/// Plan 597 (004 §5③): load a manifest from a JSON file path (non-builtin
/// datasets, e.g. the autoterm engine scalar subset shipped next to a
/// fixture). Resolution is as-given (absolute or CWD-relative) — callers
/// that need source-relative placement must resolve beforehand.
pub fn load_manifest_file(path: &str) -> Option<CHeaderManifest> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::load_manifest_file;

    /// Plan 597: JSON-file manifest loading (non-builtin datasets).
    #[test]
    fn load_manifest_file_reads_engine_subset() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../auto-lang/test/vm_engine_face/engine_face.json"
        );
        let m = load_manifest_file(path).expect("engine_face.json loads");
        assert_eq!(m.library, "autoterm_core");
        assert_eq!(m.functions.len(), 8);
        assert!(m
            .functions
            .iter()
            .any(|f| f.name == "autoterm_engine_spawn"));
        assert!(!m
            .functions
            .iter()
            .any(|f| f.name == "autoterm_engine_row_text"));
    }
}
