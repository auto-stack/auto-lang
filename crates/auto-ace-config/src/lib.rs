//! ACE-backed configuration, atom parsing, and MCP server facade (PLAN-1319).
//!
//! Neutral across platforms (no Windows-only `ace-abi`) and completely free of
//! legacy `auto-lang-core` / `auto-ast` / `auto-lex` dependencies.

pub mod config;
pub mod config_document;
mod config_surface;
pub mod mcp_server;

pub use config::{
    api_contract_fn_names, api_contract_fn_names_for_front, external_backend_dir, parse_atom,
    resolve_back_api, resolve_local_back_api, AutoConfig, AutoConfigReader, BackendConfig,
    BackendType,
};
pub use mcp_server::McpServer;
