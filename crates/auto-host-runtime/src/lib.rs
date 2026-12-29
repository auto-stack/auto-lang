#![recursion_limit = "512"]

//! `auto-host-runtime` — Neutral host runtime, ACE facade contracts,
//! `native_std`, SSE, `file_session`, OS/SDK path helpers, and configuration
//! primitives with zero legacy frontend (`parser`/`ast`/`typeck`) dependencies (PLAN-1319).

pub use auto_diagnostics::error;
pub use auto_diagnostics::error::{AutoError, AutoResult};

pub mod native_std;
/// Previous public name used by generated Auto-to-Rust clients.
pub use native_std as a2r_std;
pub mod aace_cli;
pub mod ace_client;
pub mod ace_config;
pub mod ace_daemon;
pub mod ace_entry;
pub mod ace_impl;
pub mod ace_session;
pub mod back_prefix;
pub mod config;
pub mod database;
pub mod dependency_scan;
pub mod file_session;
pub mod heavy_gate;
pub mod host;
pub mod host_runtime;
pub mod http_service_config;
pub mod inprocess_contract;
pub mod mcp;
pub mod mode;
pub mod module_resolver;
pub mod os_paths;
pub mod runtime_globals;
pub mod sdk_identity;
pub mod service_authority;
pub mod service_diagnostic;
pub mod service_session;
pub mod session;
pub mod sse;
pub mod state_file;
pub mod use_scanner;
pub mod util;
pub mod versioned_save;

pub use ace_client::*;
pub use ace_daemon::*;
pub use ace_entry::*;
pub use ace_impl::*;
pub use ace_session::*;
pub use module_resolver as resolver;
pub use runtime_globals::*;
pub use service_diagnostic::*;

inventory::collect!(UiCompatInstaller);
