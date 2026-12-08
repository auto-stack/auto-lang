//! PLAN-797 first bounded AutoABI candidate profile + bidirectional native
//! interop probe — host-side harness.
//!
//! Scope (plan §0/§1): freeze a bounded Windows x64 candidate profile and
//! prove three REAL native interop legs with independently compiled
//! objects — AutoABI caller -> AutoABI callee, AutoABI caller -> C callee
//! (real MSVC cl.exe object), C caller -> AutoABI callee — linked into
//! real PEs with the merged ac-core link entries and executed under the
//! contained deadline executor.
//!
//! Non-goals, stated up front so no green test can be over-claimed:
//! * This is NOT an Auto-source compiler: modules are emitted from a
//!   frozen, bounded declaration IR (see [`decl`]), never through an Auto
//!   parser. Reports must say so (plan §5.2).
//! * `v0.1-candidate` is a candidate label only; the profile is frozen
//!   after independent review + merge gates, not by this crate (§0).
//! * The internal ABI-A–E surfaces of PLAN-774 stay untouched; nothing
//!   here extends or claims compatibility with them (§1).

#[cfg(windows)]
pub mod bridge;
#[cfg(windows)]
pub mod build;
#[cfg(windows)]
pub mod cache;
#[cfg(windows)]
pub(crate) mod cache_paths;
#[cfg(windows)]
pub mod ctool;
#[cfg(windows)]
mod ctool_capture;
#[cfg(windows)]
mod ctool_dependencies;
#[cfg(windows)]
mod ctool_environment;
#[cfg(windows)]
mod ctool_output;
#[cfg(windows)]
mod ctool_text;
#[cfg(windows)]
pub mod decl;
#[cfg(windows)]
pub mod descriptor;
#[cfg(windows)]
pub mod emit;
#[cfg(windows)]
pub mod layout;
#[cfg(windows)]
pub mod link;
/// PLAN-967 T-14: the provider build cache (precise BuildIdentity
/// over the existing 783 ManagedStore).
#[cfg(any(windows, target_os = "linux"))]
pub mod provider_build_cache;
#[cfg(windows)]
pub mod resource_provider;
#[cfg(windows)]
pub mod run;

#[cfg(windows)]
pub mod py_session;
/// PLAN-967 T-03: the F0 certification recipe on the worker transport.
#[cfg(windows)]
pub mod rust_f0_worker;
/// PLAN-967 F0: the Rust provider build unit (frozen source + generated
/// shim -> one cdylib closure) and its in-process loader.
#[cfg(any(windows, target_os = "linux"))]
pub mod rust_provider;
#[cfg(windows)]
pub mod semref;
#[cfg(windows)]
mod source_crt;
#[cfg(windows)]
pub mod source_foreign;
#[cfg(windows)]
pub mod source_provider;
#[cfg(windows)]
mod source_request_work;
#[cfg(windows)]
pub mod source_store;
#[cfg(windows)]
mod source_tool_scratch;
#[cfg(windows)]
pub mod trace;
#[cfg(windows)]
pub mod typed_decl;
#[cfg(windows)]
pub mod typed_emit;
#[cfg(windows)]
pub mod validate;
#[cfg(windows)]
pub mod worker;
#[cfg(windows)]
pub mod worker_bridge;
#[cfg(windows)]
pub mod worker_source;

/// PLAN-937 CA-D1: the neutral foreign-interface contract shared with
/// the A2C C side (both real consumers bind to this one model).
pub use ace_foreign_contract;
/// Re-export the semantic contract crate so integration tests can mint
/// refs through the SAME real library the implementation binds to.
pub use ace_semantics_contract;

#[cfg(test)]
pub(crate) mod test_scratch;
