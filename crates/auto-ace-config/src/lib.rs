//! ACE-backed configuration, atom parsing, and MCP server facade (PLAN-1319).
//!
//! Neutral across platforms (no Windows-only `ace-abi`) and completely free of
//! legacy `auto-lang-core` / `auto-ast` / `auto-lex` dependencies.

pub mod atom {
    pub use auto_atom::{Atom, AtomBuilder, AtomError, AtomResult, EMPTY};

    #[derive(Debug, Default, Clone, Copy)]
    pub struct AtomReader;

    impl AtomReader {
        pub fn new() -> Self {
            Self
        }

        pub fn parse(&mut self, code: impl Into<auto_val::AutoStr>) -> AtomResult<Atom> {
            let code = code.into();
            crate::config_surface::eval_atom_surface(code.as_str())
        }

        pub fn read(&mut self, path: impl AsRef<std::path::Path>) -> AtomResult<Atom> {
            let path = path.as_ref();
            let content = std::fs::read_to_string(path).map_err(|e| {
                AtomError::ConversionFailed(format!("Failed to read file {}: {}", path.display(), e))
            })?;
            self.parse(content)
        }
    }
}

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
