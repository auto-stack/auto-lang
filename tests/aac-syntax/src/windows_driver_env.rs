//! Per-process serialization of Windows AV driver environment overrides.
//! Hold the returned guard until the driver has completed. Use child-specific
//! Command::env for subprocesses instead.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

static DRIVER_LOCK: Mutex<()> = Mutex::new(());

// Win32PlatformIo consults the process environment. Scope the driver's private
// inputs to the run and restore even when AV returns an error or unwinds.
pub struct DriverEnvironment {
    previous: Vec<(String, Option<std::ffi::OsString>)>,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Drop for DriverEnvironment {
    fn drop(&mut self) {
        for (key, value) in &self.previous {
            match value {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

pub fn scoped_environment(env: &BTreeMap<String, String>) -> Result<DriverEnvironment, String> {
    let mut names = BTreeSet::new();
    for (key, value) in env {
        if key.is_empty()
            || !key.is_ascii()
            || key.contains(['=', '\0'])
            || value.contains('\0')
            || value.encode_utf16().count() >= 32767
            || !names.insert(key.to_ascii_uppercase())
        {
            return Err(format!("invalid driver environment entry {key:?}"));
        }
    }
    let lock = DRIVER_LOCK
        .lock()
        .map_err(|_| "driver environment lock poisoned")?;
    let restore = DriverEnvironment {
        previous: env
            .keys()
            .map(|key| (key.clone(), std::env::var_os(key)))
            .collect(),
        _guard: lock,
    };
    for (key, value) in env {
        std::env::set_var(key, value);
    }
    Ok(restore)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_previous_value_and_rejects_case_aliases_before_mutation() {
        let name = format!("M5_AV_SCOPED_{}", std::process::id());
        let prior = std::env::var_os(&name);
        let env = BTreeMap::from([(name.clone(), "Windows 中文".to_string())]);
        {
            let _guard = scoped_environment(&env).unwrap();
            assert_eq!(std::env::var(&name).unwrap(), "Windows 中文");
        }
        assert_eq!(std::env::var_os(&name), prior);
        let mut conflict = env;
        conflict.insert(name.to_lowercase(), String::new());
        assert!(scoped_environment(&conflict).is_err());
        assert_eq!(std::env::var_os(&name), prior);
    }
}
