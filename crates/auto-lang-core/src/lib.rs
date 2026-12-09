#![recursion_limit = "512"]

//! auto-lang-core — 纯语言 SDK（PLAN-814 / PLAN-1317 净化版）。
//!
//! 非 UI 语言栈单一来源：use/dep 扫描、解析/AST/类型、编译会话、
//! stdlib 装配模型、ACE 执行入口与纯宿主运行时设施（legacy AutoVM /
//! Trans / Interpreter 已由 PLAN-1317 物理删除）。

pub mod frontend_helpers;
pub use frontend_helpers::*;

// ---- T-02 批 1-2：扫描器/前端门面组 ----
pub mod dep_scanner;
mod dependency_scan;
pub mod ace_config;
pub mod mode;
pub mod os_paths;
pub mod sdk_identity;
pub mod use_scanner;

pub mod ast;
pub mod error;
pub mod lexer;
pub mod scope;
pub mod scope_manager;
pub mod session;
pub mod symbols;
pub mod token;

// ---- T-02 批 3+4：类型系统与 parser 骨干 ----
pub mod atom;
pub mod atom_error;
pub mod database;
pub mod dialect;
pub mod indexer;
pub mod infer;
pub mod ownership;
pub mod parser;
pub mod parser_bridge;
pub mod parser_helpers;
pub mod query;
pub mod resolver;
mod scene_grammar;
pub mod trait_checker;
pub mod type_registry;
pub mod typeck;
pub mod types;
pub mod ast_parse_ext;

// ---- 执行/编译/服务全集 ----
pub mod a2r_std;
mod ace_client;
mod ace_daemon;
mod ace_entry;
mod ace_session;
pub mod api;
pub mod back_prefix;
pub mod compile;
pub mod comptime;
pub mod config;
pub mod dep;
pub mod hash;
pub mod host;
pub mod http_service_config;
pub mod libs;
pub mod macro_;
pub mod maker;
pub mod mcp;
#[cfg(feature = "mem-profile")]
pub mod mem_profile;
pub mod module_cache;
pub mod patch;
pub mod py_ffi_types;
pub mod sse;
pub mod state_file;
pub mod stdlib_assembly;
pub mod target;
pub mod test_cases;
pub mod host_runtime;
pub mod s2s;
pub mod util;
pub mod file_session;
pub mod heavy_gate;

inventory::collect!(UiCompatInstaller);

pub use crate::error::{AutoError, AutoResult};
pub use crate::parser::Parser;
pub use std::rc::Rc;

pub use ace_client::*;
pub use ace_daemon::*;
pub use ace_entry::*;
pub use ace_session::*;
pub mod diag_scope;
