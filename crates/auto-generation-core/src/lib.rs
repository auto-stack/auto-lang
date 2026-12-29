//! Restricted shared generation mechanisms, single-source HTTP/non-HTTP foundation.
//! No server policy, HTTP template, UI/Man/Tauri dependency or facade back edge.
pub mod commit;
pub mod generated_build;
pub mod rust_workspace;
#[cfg(feature = "web-generation")]
pub mod shared_generation;
pub mod sidecar;
pub mod source_owner;
#[cfg(feature = "web-generation")]
pub mod web_provider;
