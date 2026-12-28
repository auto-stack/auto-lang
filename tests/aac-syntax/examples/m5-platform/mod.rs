//! Native host identity and filesystem checks shared by the two M5 tools.

#[cfg(windows)]
pub(super) const TOOL_REL: &str = "tool/ace-aac-frontend-sdk.exe";
#[cfg(not(windows))]
pub(super) const TOOL_REL: &str = "tool/ace-aac-frontend-sdk";

pub(super) fn current_target() -> String {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    let env = if cfg!(target_env = "gnu") {
        "gnu"
    } else if cfg!(target_env = "musl") {
        "musl"
    } else if cfg!(target_env = "msvc") {
        "msvc"
    } else {
        "unknown"
    };
    let vendor = if cfg!(windows) { "pc" } else { "unknown" };
    format!("{arch}-{vendor}-{os}-{env}")
}

pub(super) fn is_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}
