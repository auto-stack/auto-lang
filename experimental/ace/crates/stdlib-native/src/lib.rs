//! PLAN-1300: Unified `stdlib-native` offline pack, SHA-256 manifest
//! verification, and 4-tier local discovery/staging protocol.

pub mod discovery;
pub mod manifest;
pub mod pack;
pub mod sha256;

pub use discovery::{
    resolve_library, stage_for_app_output, ResolveContext, ResolveTier, ResolvedNativeLib,
};
pub use manifest::{
    host_target_triple, NativeLibId, StdlibNativeError, StdlibNativeLibraryEntry,
    StdlibNativeManifest, APP_SIBLING_MANIFEST_FILENAME, DEFAULT_TOOLCHAIN_VERSION,
    ENV_STDLIB_NATIVE_DIR, MANIFEST_FILENAME, MANIFEST_SCHEMA_VERSION,
    STDLIB_NATIVE_ABI_VERSION,
};
pub use pack::{build_offline_pack_dir, import_offline_pack_dir};
pub use sha256::{sha256_bytes, sha256_file, sha256_hex};
