//! Transitional compatibility facade over `crate::host_runtime::host_capabilities` (PLAN-1314).
pub use crate::host_runtime::host_capabilities::*;

/// Explicit HTTP service host assembly (PLAN-890).
pub mod http_service;
pub use crate::host_runtime::request_context;
