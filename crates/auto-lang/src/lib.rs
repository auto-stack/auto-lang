//! Thin neutral/ACE facade for `auto-lang` (PLAN-1320 Wave 5A).
//!
//! Legacy `auto-lang-core`, `auto-ast`, `auto-lex`, and `auto-parser-api` have
//! been removed; this crate re-exports the canonical neutral and ACE crates.

#![recursion_limit = "512"]

pub use a2r_std;
pub use auto_ace_config::atom;
pub use auto_ace_config::config;
pub use auto_ace_config::mcp_server;
pub use auto_api_contract as api;
pub use auto_diagnostics::error;
pub use auto_host_runtime::{
    back_prefix, compiler_thread_stack_size, config as runtime_config, database,
    dependency_scan as dep_scanner, drain_store_extra_files, file_session, find_project_root,
    get_error_limit, get_global_runtime, host, host_runtime, http_service_config, mcp, mode,
    os_paths, pac_declares_dep, pac_dep_version_violation, pac_workspace_member_dir,
    resolve_module_path, resolver, script_args, sdk_identity, session, set_error_limit,
    set_external_back_root, set_script_args, set_ui_host_install_hook, sse, state_file,
    store_name_snake, strip_line_block_comments, take_use_diags, use_diag, use_scanner, util,
};
pub use auto_macros::{atom, node, value};
pub use auto_s2s as s2s;
pub use auto_stdlib_assembly as stdlib_assembly;
pub use auto_test_cases as test_cases;
pub use atom::{Atom, AtomReader};

pub mod token {
    pub use auto_diagnostics::error::Pos;
}

// Plan 109: AutoDown Document Format
pub mod autodown;

#[cfg(test)]
pub(crate) mod tests;
