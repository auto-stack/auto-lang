#![recursion_limit = "512"]

//! auto-lang-core — 纯语言 SDK（PLAN-814 / PLAN-1317 净化版）。
//!
//! 非 UI 语言栈单一来源：use/dep 扫描、解析/AST/类型、编译会话、
//! stdlib 装配模型、ACE 执行入口与纯宿主运行时设施（legacy AutoVM /
//! Trans / Interpreter 已由 PLAN-1317 物理删除）。

pub use auto_host_runtime::{
    a2r_std, ace_client, ace_config, ace_daemon, ace_entry, ace_session, file_session, heavy_gate,
    host, host_runtime, http_service_config, mode, os_paths, sdk_identity, sse, state_file, util,
    UiCompatInstaller,
};

pub mod frontend_helpers;
pub use frontend_helpers::*;

// ---- T-02 批 1-2：扫描器/前端门面组 ----
pub mod dep_scanner;
mod dependency_scan;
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
pub use auto_ast::resolver;
mod scene_grammar;
pub mod trait_checker;
pub mod type_registry;
pub mod typeck;
pub mod types;
pub mod ast_parse_ext;

// ---- 执行/编译/服务全集 ----
pub mod api;
pub mod back_prefix;
pub mod compile;
pub mod comptime;
pub mod config;
pub mod dep;
pub mod hash;
pub mod libs;
pub mod macro_;
pub mod maker;
pub mod mcp;
#[cfg(feature = "mem-profile")]
pub mod mem_profile;
pub mod module_cache;
pub mod patch;
pub mod py_ffi_types;
pub use auto_stdlib_assembly as stdlib_assembly;
pub mod target;
pub use auto_s2s as s2s;

pub use crate::error::{AutoError, AutoResult};
pub use crate::parser::Parser;
pub use std::rc::Rc;

pub use ace_client::*;
pub use ace_daemon::*;
pub use ace_entry::*;
pub use ace_session::*;
pub mod diag_scope;
