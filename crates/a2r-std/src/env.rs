/// Environment variable operations
/// Transpiled from auto-lang/stdlib/auto/env.at + env.rs.at

/// Get an environment variable value.
///
/// Returns the value, or an empty string if not found — matching the AutoVM
/// `auto.env.get` native (`shim_env_get` uses `env::var(...).unwrap_or_default()`).
/// Plan 368 (consumer-mode parity): aligning the a2r backend's missing-key
/// convention with the VM's keeps three-way parity well-defined.
pub fn get(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

/// Get an environment variable value with a default fallback
pub fn get_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Set an environment variable
pub fn set(key: &str, value: &str) {
    unsafe { std::env::set_var(key, value) }
}

/// Remove an environment variable
pub fn remove(key: &str) {
    unsafe { std::env::remove_var(key) }
}

/// Platform local user data directory (`XDG_DATA_HOME` or `$HOME/.local/share` on Unix;
/// `LOCALAPPDATA` or `APPDATA` on Windows). Returns empty string if unavailable.
pub fn local_data_dir() -> String {
    #[cfg(windows)]
    {
        if let Ok(v) = std::env::var("LOCALAPPDATA") {
            if !v.is_empty() {
                return v;
            }
        }
        if let Ok(v) = std::env::var("APPDATA") {
            if !v.is_empty() {
                return v;
            }
        }
        String::new()
    }
    #[cfg(not(windows))]
    {
        if let Ok(v) = std::env::var("XDG_DATA_HOME") {
            if !v.is_empty() {
                return v;
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return format!("{home}/.local/share");
            }
        }
        String::new()
    }
}

#[cfg(test)]
mod plan1413_env_tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[cfg(not(windows))]
    #[test]
    fn v03_local_data_dir_prefers_xdg_then_home_fallback() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev_xdg = std::env::var("XDG_DATA_HOME").ok();
        let prev_home = std::env::var("HOME").ok();

        set("XDG_DATA_HOME", "/tmp/plan1413-xdg");
        set("HOME", "/tmp/plan1413-home");
        assert_eq!(local_data_dir(), "/tmp/plan1413-xdg");

        remove("XDG_DATA_HOME");
        assert_eq!(local_data_dir(), "/tmp/plan1413-home/.local/share");

        match prev_xdg {
            Some(v) => set("XDG_DATA_HOME", &v),
            None => remove("XDG_DATA_HOME"),
        }
        match prev_home {
            Some(v) => set("HOME", &v),
            None => remove("HOME"),
        }
    }

    #[cfg(windows)]
    struct EnvRestore {
        key: &'static str,
        prev: Option<String>,
    }

    #[cfg(windows)]
    impl Drop for EnvRestore {
        fn drop(&mut self) {
            match &self.prev {
                Some(v) => set(self.key, v),
                None => remove(self.key),
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn v03_local_data_dir_prefers_localappdata_then_appdata_fallback() {
        let _guard = ENV_LOCK.lock().unwrap();
        let _restore_local = EnvRestore {
            key: "LOCALAPPDATA",
            prev: std::env::var("LOCALAPPDATA").ok(),
        };
        let _restore_roaming = EnvRestore {
            key: "APPDATA",
            prev: std::env::var("APPDATA").ok(),
        };

        set("LOCALAPPDATA", r"C:\plan1413-local");
        set("APPDATA", r"C:\plan1413-roaming");
        assert_eq!(local_data_dir(), r"C:\plan1413-local");

        remove("LOCALAPPDATA");
        assert_eq!(local_data_dir(), r"C:\plan1413-roaming");

        remove("APPDATA");
        assert_eq!(local_data_dir(), "");
    }
}
