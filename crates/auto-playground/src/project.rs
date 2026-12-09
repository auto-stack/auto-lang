use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A single source file of a project example. `path` is the plain file name
/// (project examples are flat directories of `.at` files).
#[derive(Serialize, Deserialize, Clone)]
pub struct ProjectFile {
    pub path: String,
    pub source: String,
}

pub fn project_examples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("examples/playground-demo"))
        .unwrap_or_else(|| PathBuf::from("examples/playground-demo"))
}
