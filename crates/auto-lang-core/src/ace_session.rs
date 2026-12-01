//! The neutral ACE session contract shared by the language facade and AV REPL.

pub use auto_ace_session::*;

#[cfg(test)]
pub(crate) mod test_registry {
    pub static REGISTRY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
}
