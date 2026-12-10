//! Shell jump-list / recent-docs OS shim extracted from `vm/native.rs` (PLAN-1314).

/// Non-Windows + test-visible core: cfg(windows) FFI one-call; elsewhere a
/// false no-op. Exposed so generated rust/host code shares the implementation.
pub fn shell_add_recent(path: &str) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        extern "system" {
            fn SHAddToRecentDocs(flags: u32, path: *const core::ffi::c_void);
        }
        const SHARD_PATHW: u32 = 0x0000_0002;
        if path.is_empty() {
            return false;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            SHAddToRecentDocs(SHARD_PATHW, wide.as_ptr() as *const core::ffi::c_void);
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}
