//! PLAN-1167 T-03 (AC-HOST): the in-module widget-host storage service.
//!
//! A state-root module whose handlers call `storage.set`/`storage.get` serves
//! them from the collections runtime's storage table: a written key reads back,
//! an unwritten key reads back empty (the AV localStorage contract), and the
//! page still hosts in process (no service DLL, no process exit).
//!
//! Preparation (never inside a case): the text runtime (`ACE_TEXT_RUNTIME_LIB`)
//! and the in-process collections runtime
//! (`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`, `collections-runtime-inprocess`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};

const STORAGE: &str = r#"
node StorageProbe {
    msg { Save, Load, LoadMissing }
    model {
        var v str = ""
        var n int = 0
    }
    view { col { text "probe" } }
    on {
        .Save -> { storage.set("k", "hi") }
        .Load -> { .v = storage.get("k") }
        .LoadMissing -> { .v = storage.get("absent") }
    }
}
"#;

fn libs() -> Option<(String, String)> {
    let text = std::env::var("ACE_TEXT_RUNTIME_LIB").ok()?;
    let collections = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").ok()?;
    Some((text, collections))
}

struct Lane {
    product: acmod::AcmodProduct,
    receipt: acmod_load::Receipt,
    module: Option<acmod_load::LoadedModule>,
    root: Vec<u64>,
}

impl Lane {
    fn build(source: &str, stem: &str) -> Self {
        let (text, collections) = libs().expect("prepared runtimes");
        let dir =
            std::env::temp_dir().join(format!("acmod-storage-host-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let product = acmod::build_root(
            source,
            &format!("{stem}.at"),
            LegacyWidgetAlias::Accept,
            &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
            &dir,
            &[
                std::path::PathBuf::from(text),
                std::path::PathBuf::from(collections),
            ],
        )
        .unwrap_or_else(|e| panic!("build_root {stem}: {e}"));
        let receipt = acmod_load::parse_receipt(&product.receipt_json)
            .unwrap_or_else(|e| panic!("receipt {stem}: {e}"));
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .unwrap_or_else(|e| panic!("load {stem}: {e}"));
        let state = receipt.state.as_ref().expect("state block");
        let root = vec![0u64; (state.size as usize).div_ceil(8)];
        Self {
            product,
            receipt,
            module: Some(module),
            root,
        }
    }

    fn call_symbol(&mut self, symbol: &str) -> i32 {
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(symbol)
            .expect("export");
        // Safety: a root-mode entry frame is `(state) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }

    fn init(&mut self) -> i32 {
        let symbol = self
            .product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == "init")
            .expect("init entry")
            .symbol
            .clone();
        self.call_symbol(&symbol)
    }

    fn call(&mut self, msg: &str) -> i32 {
        let symbol = self
            .product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("no {msg} entry"))
            .symbol
            .clone();
        self.call_symbol(&symbol)
    }

    fn read_str(&mut self, ordinal: usize) -> String {
        let symbol = self.receipt.cell_symbols[ordinal].clone();
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(&symbol)
            .expect("field export");
        // Safety: the str field frame is `(state, out, cap, status) -> i32`.
        let f: extern "C" fn(i64, i64, i32, i64) -> i32 =
            unsafe { std::mem::transmute(s.address()) };
        let mut status = 0;
        let needed = f(
            self.root.as_mut_ptr() as i64,
            0,
            0,
            &mut status as *mut i32 as i64,
        );
        assert_eq!(status, 0, "probe status");
        let len = (-needed).max(0) as usize;
        let mut buf = vec![0u8; len];
        if len > 0 {
            let written = f(
                self.root.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                len as i32,
                &mut status as *mut i32 as i64,
            );
            assert_eq!(status, 0);
            assert_eq!(written, len as i32);
        }
        String::from_utf8(buf).expect("utf8")
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        drop(self.module.take());
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn skip_if_unprepared() -> bool {
    if libs().is_none() {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB / ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB are not set");
        return true;
    }
    false
}

/// `storage.set` then `storage.get` on the same instance round-trips the value;
/// an unwritten key reads back empty (AV localStorage semantics).
#[test]
fn storage_set_then_get_round_trips_in_process() {
    if skip_if_unprepared() {
        return;
    }
    let mut lane = Lane::build(STORAGE, "storage_round_trip");
    assert_eq!(lane.init(), 0, "init");
    assert_eq!(lane.call("Save"), 0, "storage.set");
    assert_eq!(lane.call("Load"), 0, "storage.get");
    assert_eq!(lane.read_str(0), "hi");
    assert_eq!(lane.call("LoadMissing"), 0, "storage.get of an absent key");
    assert_eq!(lane.read_str(0), "");
}

/// The storage service survives a handler boundary (a second call sees the
/// first call's write) and the module keeps the process alive on success.
#[test]
fn storage_keeps_its_table_across_calls() {
    if skip_if_unprepared() {
        return;
    }
    let mut lane = Lane::build(STORAGE, "storage_across_calls");
    assert_eq!(lane.init(), 0, "init");
    assert_eq!(lane.call("Save"), 0);
    assert_eq!(lane.call("Load"), 0);
    assert_eq!(lane.read_str(0), "hi");
    // A second read still sees the stored value (the table is module state).
    assert_eq!(lane.call("Load"), 0);
    assert_eq!(lane.read_str(0), "hi");
}