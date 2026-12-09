//! VM-free host runtime utilities, capabilities, and shims extracted from `vm/` (PLAN-1314).
pub mod backend_abi;
pub mod budget_policy;
pub mod c_ffi_manifest;
pub mod exit_audit;
pub mod host_bridge;
pub mod host_capabilities;
pub mod http_service_launch;
pub mod http_service_messages;
pub mod http_shims;
pub mod native_intrinsics;
pub mod request_context;
pub mod shell_shims;
pub mod storage;
pub mod time_shims;
pub mod ui_console;
