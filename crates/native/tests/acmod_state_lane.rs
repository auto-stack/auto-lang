//! PLAN-1165: the state-root lane under the fixed `ace-native` group.
//!
//! The probes under `examples/` stay the evidence walkthrough; these cases put
//! the same assertions on a gate the fixed test group actually runs:
//!
//! * two roots from one module keep their own state and release idempotently;
//! * a short field buffer is the named capacity status, never a truncation;
//! * a failing entry returns a negative status and its root stays at the last
//!   commit (an owned value restored, the new clone freed);
//! * a record cell round-trips through its field entry and releases its owned
//!   leaves.

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};

const COUNTER: &str = r#"
node Counter {
    msg { Inc, Dec, Reset }
    model {
        var count int = 0
    }
    view {
        col {
            text "Counter"
        }
    }
    on {
        .Inc -> { .count += 1 }
        .Dec -> { .count -= 1 }
        .Reset -> { .count = 0 }
    }
}
"#;

const STRING: &str = r#"
node StrProbe {
    msg { SetB, Clear }
    model {
        var name str = "Auto"
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .SetB -> { .name = "Solarized" }
        .Clear -> { .name = "" }
    }
}
"#;

const FAILING: &str = r#"
node ExitProbe {
    msg { Inc, Boom }
    model {
        var count int = 0
        var zero int = 0
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Inc -> { .count += 1 }
        .Boom -> { .count = .count / .zero }
    }
}
"#;

const RECORD: &str = r#"
type Profile {
    name str
    years int
}

widget RecordProbe {
    msg { Rename, Boom }
    model {
        var user Profile = Profile { name: "Auto", years: 0 }
        var zero int = 0
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Rename -> { .user = Profile { name: "Solarized", years: 3 } }
        .Boom -> {
            .user = Profile { name: "Changed", years: 9 }
            .zero = .zero / .zero
        }
    }
}
"#;

const INIT_FAILS: &str = r#"
node InitFail {
    model {
        var count int = 1 / 0
    }
    view {
        col {
            text "probe"
        }
    }
}
"#;

const DOUBLE: &str = r#"
node Doubles {
    msg { Bump }
    model {
        var ratio double = 1.5
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Bump -> { .ratio += 1.5 }
    }
}
"#;

/// PLAN-1177: the explicit owned copy of a whole-element record view
/// (`rows[i].clone()`). `dup` reads the copy, removes the source element, then
/// reads the copy again — an aliasing clone would read freed text.
const RECORD_COPY: &str = r#"
type Item {
    name str
    count int
}

widget RecordCopy {
    msg { Fill, Dup }
    model {
        var rows []Item = []
        var kept_name str = ""
        var after_name str = ""
        var first_count int = 0
        var second_name str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Fill -> {
            .rows.push(Item { name: "alpha", count: 1 })
            .rows.push(Item { name: "beta", count: 2 })
        }
        .Dup -> {
            let one Item = .rows[0].clone()
            .kept_name = one.name
            .first_count = one.count
            let gone Item = .rows.remove(0)
            .after_name = one.name
            .second_name = .rows[0].clone().name
        }
    }
}
"#;

/// PLAN-1177 V-02: the implicit bind of a whole-element view as a value keeps
/// its named rejection on the real front door (no silent clone at lowering).
const RECORD_IMPLICIT: &str = r#"
type Item {
    name str
    count int
}

widget RecordImplicit {
    msg { Fill, Dup }
    model {
        var rows []Item = []
        var kept_name str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Fill -> { .rows.push(Item { name: "alpha", count: 1 }) }
        .Dup -> {
            let one Item = .rows[0]
            .kept_name = one.name
        }
    }
}
"#;

/// PLAN-1177 V-02: a moved local read afterwards is the named use-after-move
/// rejection on the real lowerer, not a silent re-read.
const MOVED_READ: &str = r#"
type Item {
    name str
    count int
}

widget MovedRead {
    msg { Fill, Dup }
    model {
        var rows []Item = []
        var kept_name str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Fill -> { .rows.push(Item { name: "alpha", count: 1 }) }
        .Dup -> {
            var one Item = .rows[0].clone()
            let two Item = one.move
            .kept_name = one.name
        }
    }
}
"#;

fn runtime() -> String {
    std::env::var("ACE_TEXT_RUNTIME_LIB").unwrap_or_else(|_| {
        panic!(
            "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)"
        )
    })
}

struct Lane {
    product: acmod::AcmodProduct,
    receipt: acmod_load::Receipt,
    module: Option<acmod_load::LoadedModule>,
}

impl Lane {
    fn build(source: &str, stem: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("acmod-state-lane-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let capabilities = ["ac.runtime.text.v1".to_string(), "json.value/1".to_string()];
        // The text runtime is always first; a list-cell module needs the
        // in-process collections runtime as the second support lib.
        let mut support_libs = vec![std::path::PathBuf::from(runtime())];
        if let Ok(collections) = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB") {
            support_libs.push(std::path::PathBuf::from(collections));
        }
        let product = acmod::build_root(
            source,
            &format!("{stem}.at"),
            LegacyWidgetAlias::Accept,
            &capabilities,
            &dir,
            &support_libs,
        )
        .unwrap_or_else(|e| panic!("build_root {stem}: {e}"));
        let receipt = acmod_load::parse_receipt(&product.receipt_json)
            .unwrap_or_else(|e| panic!("receipt {stem}: {e}"));
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .unwrap_or_else(|e| panic!("load {stem}: {e}"));
        Self {
            product,
            receipt,
            module: Some(module),
        }
    }

    fn build_package(
        units: &[ace_core::source::packages::PackageModuleInput],
        entry: &str,
        stem: &str,
    ) -> Self {
        let dir =
            std::env::temp_dir().join(format!("acmod-state-lane-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let capabilities = [
            "ac.runtime.text.v1".to_string(),
            "json.value/1".to_string(),
            ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
        ];
        let mut support_libs = vec![std::path::PathBuf::from(runtime())];
        if let Ok(collections) = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB") {
            support_libs.push(std::path::PathBuf::from(collections));
        }
        let product = acmod::build_root_package(
            units,
            entry,
            LegacyWidgetAlias::Accept,
            &capabilities,
            &dir,
            &support_libs,
        )
        .unwrap_or_else(|e| panic!("build_root_package {stem}: {e}"));
        let receipt = acmod_load::parse_receipt(&product.receipt_json)
            .unwrap_or_else(|e| panic!("receipt {stem}: {e}"));
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .unwrap_or_else(|e| panic!("load {stem}: {e}"));
        Self {
            product,
            receipt,
            module: Some(module),
        }
    }

    fn read_elem(
        &self,
        ordinal: usize,
        index: i32,
        root: &mut Vec<u64>,
        cap: usize,
    ) -> Result<Vec<u8>, i32> {
        let symbol = format!("acmod.list.{ordinal}.elem.v1");
        let s = self
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(&symbol)
            .unwrap_or_else(|_| panic!("missing element export {symbol}"));
        let mut buf = vec![0u8; cap.max(1)];
        let mut status: i32 = 0;
        // Safety: `(state, index, out, cap, status) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i32, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                index,
                buf.as_mut_ptr() as i64,
                cap as i32,
                &mut status as *mut i32 as i64,
            )
        };
        if status != 0 {
            return Err(status);
        }
        if written < 0 {
            return Err(written);
        }
        buf.truncate(written as usize);
        Ok(buf)
    }

    fn cell_record_size(&self, name: &str) -> u64 {
        let v: serde_json::Value =
            serde_json::from_str(&self.product.receipt_json).expect("receipt json");
        v["cells"]
            .as_array()
            .expect("cells array")
            .iter()
            .find(|row| row["name"].as_str() == Some(name))
            .expect("named cell")["elements"]["record_size"]
            .as_u64()
            .expect("record_size")
    }

    /// PLAN-1178: call a root-mode entry with one borrowed `str` payload
    /// (frame `(state, ptr, len) -> i32`).
    fn call_str(&self, symbol: &str, root: &mut Vec<u64>, text: &str) -> i32 {
        let s = self
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(symbol)
            .expect("entry export");
        // Safety: the payload is borrowed for the call only.
        unsafe {
            let f: extern "C" fn(i64, i64, i32) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64, text.as_ptr() as i64, text.len() as i32)
        }
    }

    fn root(&self) -> Vec<u64> {
        let state = self.receipt.state.as_ref().expect("root mode state block");
        vec![0u64; (state.size as usize).div_ceil(8)]
    }

    fn entry(&self, kind: &str, msg: Option<&str>) -> String {
        self.product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("no {kind} entry {msg:?}"))
            .symbol
            .clone()
    }

    fn call(&self, symbol: &str, root: &mut Vec<u64>) -> i32 {
        let s = self
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(symbol)
            .expect("entry export");
        // Safety: the exported wrapper frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }

    fn field(&self, ordinal: usize) -> String {
        self.receipt.cell_symbols[ordinal].clone()
    }

    /// The receipt ordinal of a model field's cell (the cell table's
    /// `ordinal`, not the program field index).
    fn ordinal(&self, name: &str) -> usize {
        self.product
            .cells
            .iter()
            .find(|cell| cell.name == name)
            .unwrap_or_else(|| panic!("no cell named `{name}`"))
            .ordinal
    }

    fn read(&self, ordinal: usize, root: &mut Vec<u64>, cap: usize) -> Result<Vec<u8>, i32> {
        let s = self
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(&self.field(ordinal))
            .expect("field entry");
        let mut buf = vec![0u8; cap.max(1)];
        let mut status: i32 = 0;
        // Safety: `(state, out, cap, status) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                cap as i32,
                &mut status as *mut i32 as i64,
            )
        };
        if status != 0 {
            return Err(status);
        }
        if written < 0 {
            return Err(written);
        }
        buf.truncate(written as usize);
        Ok(buf)
    }

    fn read_int(&self, ordinal: usize, root: &mut Vec<u64>) -> i32 {
        let bytes = self.read(ordinal, root, 8).expect("int read");
        i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    fn release(&self, root: &mut Vec<u64>) -> i32 {
        let state = self.receipt.state.as_ref().expect("state block");
        let s = self
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(&state.release_entry)
            .expect("release");
        // Safety: `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        // Unmap first: Windows refuses to delete a mapped image.
        drop(self.module.take());
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Build the same state-root front door and return its named rejection text
/// (PLAN-1177 V-02 negatives are checked before any module exists).
fn build_error(source: &str, stem: &str) -> String {
    let dir = std::env::temp_dir().join(format!(
        "acmod-state-lane-err-{}-{stem}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let capabilities = ["ac.runtime.text.v1".to_string(), "json.value/1".to_string()];
    let mut support_libs = vec![std::path::PathBuf::from(runtime())];
    if let Ok(collections) = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB") {
        support_libs.push(std::path::PathBuf::from(collections));
    }
    let result = acmod::build_root(
        source,
        &format!("{stem}.at"),
        LegacyWidgetAlias::Accept,
        &capabilities,
        &dir,
        &support_libs,
    );
    let _ = std::fs::remove_dir_all(&dir);
    match result {
        Ok(_) => panic!("{stem}: expected a named rejection, the module built"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn an_implicit_whole_element_bind_refuses_on_the_root_front_door() {
    let error = build_error(RECORD_IMPLICIT, "record_implicit");
    assert!(error.contains("source.view-escape"), "{error}");
}

#[test]
fn a_moved_local_read_is_the_named_use_after_move() {
    let error = build_error(MOVED_READ, "moved_read");
    assert!(
        error.contains("use-after-move"),
        "expected the named use-after-move rejection, got: {error}"
    );
}

#[test]
fn two_roots_from_one_module_keep_their_own_state() {
    let lane = Lane::build(COUNTER, "counter");
    assert_eq!(lane.receipt.state_mode, acmod_load::STATE_MODE_ROOT);
    let init = lane.entry("init", None);
    let inc = lane.entry("handler", Some("Inc"));
    let mut a = lane.root();
    let mut b = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    assert_eq!(lane.call(&init, &mut b), 0);
    assert_eq!(lane.call(&inc, &mut a), 0);
    assert_eq!(lane.call(&inc, &mut a), 0);
    assert_eq!(lane.call(&inc, &mut b), 0);
    assert_eq!(lane.read_int(0, &mut a), 2);
    assert_eq!(lane.read_int(0, &mut b), 1);
    // A short buffer is the named capacity status, never a truncation.
    assert_eq!(lane.read(0, &mut a, 0), Err(-30));
    assert_eq!(lane.release(&mut a), 0);
    assert_eq!(lane.release(&mut a), 0, "release is idempotent");
    assert_eq!(lane.read_int(0, &mut a), 0);
    assert_eq!(lane.release(&mut b), 0);
}

#[test]
fn owned_str_cells_replace_once_and_release() {
    let lane = Lane::build(STRING, "string");
    let init = lane.entry("init", None);
    let set = lane.entry("handler", Some("SetB"));
    let clear = lane.entry("handler", Some("Clear"));
    let mut a = lane.root();
    let mut b = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    assert_eq!(lane.call(&init, &mut b), 0);
    assert_eq!(lane.read(0, &mut a, 64).unwrap(), b"Auto");
    // A short buffer on a `str` cell is `-len` with status 0.
    assert_eq!(lane.read(0, &mut a, 2), Err(-4));
    assert_eq!(lane.call(&set, &mut a), 0);
    assert_eq!(lane.call(&set, &mut a), 0, "replace frees the old value");
    assert_eq!(lane.read(0, &mut a, 64).unwrap(), b"Solarized");
    assert_eq!(lane.read(0, &mut b, 64).unwrap(), b"Auto");
    assert_eq!(lane.call(&clear, &mut a), 0);
    assert!(lane.read(0, &mut a, 64).unwrap().is_empty());
    assert_eq!(lane.release(&mut a), 0);
    assert_eq!(lane.release(&mut b), 0);
    assert!(lane.read(0, &mut a, 64).unwrap().is_empty());
}

#[test]
fn a_failing_entry_returns_a_status_and_keeps_the_last_commit() {
    let lane = Lane::build(FAILING, "failing");
    let init = lane.entry("init", None);
    let inc = lane.entry("handler", Some("Inc"));
    let boom = lane.entry("handler", Some("Boom"));
    let mut a = lane.root();
    let mut b = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    assert_eq!(lane.call(&init, &mut b), 0);
    assert_eq!(lane.call(&inc, &mut a), 0);
    assert_eq!(lane.call(&inc, &mut a), 0);
    let status = lane.call(&boom, &mut a);
    assert!(status < 0, "the failing entry answered {status}");
    assert_eq!(
        lane.read_int(0, &mut a),
        2,
        "the root stays at its last commit"
    );
    assert_eq!(lane.call(&inc, &mut a), 0, "the instance survives");
    assert_eq!(lane.read_int(0, &mut a), 3);
    assert_eq!(
        lane.call(&inc, &mut b),
        0,
        "the other instance is untouched"
    );
    assert_eq!(lane.read_int(0, &mut b), 1);
}

#[test]
fn a_record_cell_round_trips_and_rolls_back() {
    let lane = Lane::build(RECORD, "record");
    let init = lane.entry("init", None);
    let rename = lane.entry("handler", Some("Rename"));
    let boom = lane.entry("handler", Some("Boom"));
    // A canary after the published size catches any write past the root
    // (the owned-leaf table must fit inside `state.size`).
    let mut a = lane.root();
    a.push(0xDEAD_BEEF_DEAD_BEEF);
    a.push(0xDEAD_BEEF_DEAD_BEEF);
    let mut b = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    assert_eq!(lane.call(&init, &mut b), 0);
    assert_eq!(
        (a[a.len() - 2], a[a.len() - 1]),
        (0xDEAD_BEEF_DEAD_BEEF, 0xDEAD_BEEF_DEAD_BEEF),
        "open/init wrote past state.size"
    );
    let width = lane.product.cells[0].width;
    assert!(width >= 16, "record width {width}");
    assert_eq!(
        lane.read(0, &mut a, width as usize).unwrap().len(),
        width as usize
    );
    assert_eq!(lane.call(&rename, &mut a), 0);
    let image = lane.read(0, &mut a, width as usize).unwrap();
    let name_len = i32::from_le_bytes([image[8], image[9], image[10], image[11]]);
    let years = i32::from_le_bytes([image[12], image[13], image[14], image[15]]);
    assert_eq!((name_len, years), (9, 3));
    // The failing entry first replaces the record, then divides by zero: the
    // rollback restores the previous record (name_len 9, years 3).
    let status = lane.call(&boom, &mut a);
    assert!(status < 0, "the failing record entry answered {status}");
    let image = lane.read(0, &mut a, width as usize).unwrap();
    let name_len = i32::from_le_bytes([image[8], image[9], image[10], image[11]]);
    let years = i32::from_le_bytes([image[12], image[13], image[14], image[15]]);
    assert_eq!(
        (name_len, years),
        (9, 3),
        "the record rollback restored the old value"
    );
    // The other instance is untouched by this one's writes and rollback.
    let other = lane.read(0, &mut b, width as usize).unwrap();
    let other_len = i32::from_le_bytes([other[8], other[9], other[10], other[11]]);
    assert_eq!(other_len, 4, "the other root still reads \"Auto\"");
    assert_eq!(lane.release(&mut a), 0);
    assert_eq!(lane.release(&mut a), 0, "record release is idempotent");
    assert_eq!(lane.release(&mut b), 0);
    assert_eq!(
        (a[a.len() - 2], a[a.len() - 1]),
        (0xDEAD_BEEF_DEAD_BEEF, 0xDEAD_BEEF_DEAD_BEEF),
        "release wrote past state.size"
    );
}

/// PLAN-1177 V-01: `rows[i].clone()` on the stateful lane materializes an
/// independent deep copy of the whole-element record view. The source element
/// is later removed (freeing its text); the copy still reads its own text and
/// the next element keeps its order and value, so an aliasing clone would
/// fail here.
#[test]
fn a_whole_element_record_view_clone_is_an_independent_copy() {
    let lane = Lane::build(RECORD_COPY, "record_copy");
    let init = lane.entry("init", None);
    let fill = lane.entry("handler", Some("Fill"));
    let dup = lane.entry("handler", Some("Dup"));
    let mut a = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    assert_eq!(lane.call(&fill, &mut a), 0);
    let kept_name = lane.ordinal("kept_name");
    let after_name = lane.ordinal("after_name");
    let first_count = lane.ordinal("first_count");
    let second_name = lane.ordinal("second_name");
    assert_eq!(lane.call(&dup, &mut a), 0);
    assert_eq!(lane.read(kept_name, &mut a, 64).unwrap(), b"alpha");
    assert_eq!(
        lane.read(after_name, &mut a, 64).unwrap(),
        b"alpha",
        "the copy still reads its own text after the source element is removed"
    );
    assert_eq!(lane.read_int(first_count, &mut a), 1);
    assert_eq!(
        lane.read(second_name, &mut a, 64).unwrap(),
        b"beta",
        "the surviving element keeps its order and value"
    );
    assert_eq!(lane.release(&mut a), 0);
}

#[test]
fn a_failing_init_reports_a_status_and_leaves_the_root_zeroed() {
    let lane = Lane::build(INIT_FAILS, "initfail");
    let init = lane.entry("init", None);
    let mut a = lane.root();
    let status = lane.call(&init, &mut a);
    assert!(status < 0, "the failing init answered {status}");
    assert_eq!(
        lane.read_int(0, &mut a),
        0,
        "the root is back at its empty state"
    );
    assert_eq!(lane.release(&mut a), 0);
}

#[test]
fn a_double_cell_crosses_as_f64() {
    let lane = Lane::build(DOUBLE, "doubles");
    let init = lane.entry("init", None);
    let bump = lane.entry("handler", Some("Bump"));
    let mut a = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);
    let read = |lane: &Lane, root: &mut Vec<u64>| -> f64 {
        let bytes = lane.read(0, root, 8).expect("f64 read");
        f64::from_le_bytes(bytes.try_into().expect("8 bytes"))
    };
    assert_eq!(read(&lane, &mut a), 1.5);
    assert_eq!(lane.call(&bump, &mut a), 0);
    assert_eq!(
        read(&lane, &mut a),
        3.0,
        "the numeric lane runs in the root"
    );
    assert_eq!(lane.release(&mut a), 0);
}


const REMAINDER: &str = r#"
node Remainder {
    msg { Exact, Zero }
    model {
        var r double = 0.0
        var x double = 7.5
        var y double = 2.0
        var z double = 0.0
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Exact -> { .r = .x % .y }
        .Zero -> { .r = .x % .z }
    }
}
"#;

/// D-1167-04: `%` on a `double` emits an `fmod` import; an AC module links no
/// CRT, so the text runtime defines it — the exact remainder crosses back
/// through the f64 cell, and a zero divisor is NaN (never a link failure).
#[test]
fn a_float_remainder_resolves_without_the_crt() {
    let lane = Lane::build(REMAINDER, "remainder");
    let init = lane.entry("init", None);
    let exact = lane.entry("handler", Some("Exact"));
    let zero = lane.entry("handler", Some("Zero"));
    let mut root = lane.root();
    assert_eq!(lane.call(&init, &mut root), 0);
    let read = |lane: &Lane, root: &mut Vec<u64>| -> f64 {
        let bytes = lane.read(0, root, 8).expect("f64 read");
        f64::from_le_bytes(bytes.try_into().expect("8 bytes"))
    };
    assert_eq!(lane.call(&exact, &mut root), 0);
    assert_eq!(read(&lane, &mut root), 1.5, "7.5 % 2.0 is exact");
    assert_eq!(lane.call(&zero, &mut root), 0);
    assert!(read(&lane, &mut root).is_nan(), "a zero divisor answers NaN");
    assert_eq!(lane.release(&mut root), 0);
}

/// 028-launcher's own shape: a `str` model cell and a list model cell (the
/// list field is what puts the page on the `Auto` profile, which is where the
/// `.lower()`/`.upper()` intrinsics resolve).
const CASE_PROBE: &str = r#"
widget CaseProbe {
    msg { Lower, Upper }
    model {
        var text str = "ΟΔΟΣ Straße"
        var names []str = []
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Lower -> { .text = .text.lower() }
        .Upper -> { .text = .text.upper() }
    }
}
"#;

/// PLAN-1097 T-03d: `av.text.case/1` on the stateful lane. 028-launcher's
/// `.q.lower()` handler was the first W2 page to reach these instructions;
/// before this arm every AC build refused the page with
/// `av.text.case/1 instructions are outside the native profile`.
///
/// The Unicode oracle is the AV interpreter's own reference
/// (`av-core/src/av.rs:6910`, `text.to_lowercase()` / `:6875`
/// `char::to_uppercase`), so the assertions are the strings Rust's own
/// `str::to_lowercase` / `str::to_uppercase` answer for the same input —
/// including the Final_Sigma pair (`ΟΔΟΣ` → `οδος`, not `οδοσ`).
#[test]
fn the_case_instructions_lower_on_the_stateful_lane() {
    let lane = Lane::build(CASE_PROBE, "case-probe");
    let init = lane.entry("init", None);
    let lower = lane.entry("handler", Some("Lower"));
    let upper = lane.entry("handler", Some("Upper"));
    let mut root = lane.root();
    assert_eq!(lane.call(&init, &mut root), 0);
    let text = |lane: &Lane, root: &mut Vec<u64>| -> String {
        String::from_utf8(lane.read(0, root, 256).expect("text read")).expect("UTF-8 model cell")
    };
    let source = "ΟΔΟΣ Straße";
    assert_eq!(text(&lane, &mut root), source, "the model's initial text");
    assert_eq!(lane.call(&lower, &mut root), 0);
    assert_eq!(text(&lane, &mut root), source.to_lowercase());
    // The Final_Sigma half is what a context-free lowercaser gets wrong.
    assert_eq!(text(&lane, &mut root), "οδος straße");
    assert_eq!(lane.call(&upper, &mut root), 0);
    assert_eq!(text(&lane, &mut root), "ΟΔΟΣ STRASSE");
    assert_eq!(lane.release(&mut root), 0);
}

/// PLAN-1174 (V-01/V-02 real native PE): a package-derived page with BOTH a
/// bare store list `var items = []` (uniquely inferred to `List<Article>`) and
/// an optional record `var current ?Article = None`.
/// Verifies on two isolated state roots (A and B):
/// - Initial state: both `st_items` and `st_current` read len=0 (`[]` / `None`).
/// - After `Select` on A: `st_items` len=1 (`Article{7, "Hello"}`) and
///   `st_current` len=1 (`Some(Article{7, "Hello"})`), while B remains `(0, 0)`.
/// - After `Clear` on A: `st_current` returns to len=0 (`None`), `st_items`
///   stays len=1, and B remains untouched.
#[test]
fn a_store_bare_list_and_optional_record_roundtrip_with_instance_isolation() {
    let store = r#"
pub type Article {
    id int
    title str
}

store BlogStore {
    model {
        var items = []
        var current ?Article = None
    }
    msg { Select, Clear }
    on {
        .Select -> {
            .items.push(Article { id: 7, title: "Hello" })
            .current = Some(Article { id: 7, title: "Hello" })
        }
        .Clear -> {
            .current = None
        }
    }
}
"#;
    let app = r#"
use blog_store: BlogStore, Article

widget App {
    msg { Select, Clear }
    model {
        var ready bool = true
    }
    view { text "blog" {} }
    on {
        .Select -> { store.Select() }
        .Clear -> { store.Clear() }
    }
}
"#;
    let units = vec![
        ace_core::source::packages::PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app.into(),
            provider: None,
        },
        ace_core::source::packages::PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "blog_store".into(),
            source: store.into(),
            provider: None,
        },
    ];
    let lane = Lane::build_package(&units, "app::app", "p1174-store-opt");
    let init = lane.entry("init", None);
    let select = lane.entry("handler", Some("Select"));
    let clear = lane.entry("handler", Some("Clear"));
    let items_idx = lane.ordinal("st_items");
    let current_idx = lane.ordinal("st_current");

    let mut root_a = lane.root();
    let mut root_b = lane.root();
    assert_eq!(lane.call(&init, &mut root_a), 0);
    assert_eq!(lane.call(&init, &mut root_b), 0);

    let read_i32 = |cell: usize, root: &mut Vec<u64>| -> i32 {
        let bytes = lane.read(cell, root, 4).expect("list/option len read");
        i32::from_le_bytes(bytes.try_into().unwrap())
    };
    let read_article_title = |cell_name: &str, cell: usize, idx: i32, root: &mut Vec<u64>| -> (i32, String) {
        let bytes = lane
            .read_elem(cell, idx, root, 256)
            .expect("record element read");
        let rec_size = lane.cell_record_size(cell_name) as usize;
        let id = i32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let len = u32::from_le_bytes(bytes[rec_size..rec_size + 4].try_into().unwrap()) as usize;
        let title =
            String::from_utf8(bytes[rec_size + 4..rec_size + 4 + len].to_vec()).expect("utf8");
        (id, title)
    };

    // 1) Initial empty / None state on both instances.
    assert_eq!(read_i32(items_idx, &mut root_a), 0);
    assert_eq!(read_i32(current_idx, &mut root_a), 0);
    assert_eq!(read_i32(items_idx, &mut root_b), 0);
    assert_eq!(read_i32(current_idx, &mut root_b), 0);

    // 2) Select on A: both bare list and optional record carry Article{7, "Hello"}; B untouched.
    assert_eq!(lane.call(&select, &mut root_a), 0);
    assert_eq!(read_i32(items_idx, &mut root_a), 1);
    assert_eq!(read_i32(current_idx, &mut root_a), 1);
    assert_eq!(read_article_title("st_items", items_idx, 0, &mut root_a), (7, "Hello".to_string()));
    assert_eq!(read_article_title("st_current", current_idx, 0, &mut root_a), (7, "Hello".to_string()));
    assert_eq!(read_i32(items_idx, &mut root_b), 0, "instance B isolated");
    assert_eq!(read_i32(current_idx, &mut root_b), 0, "instance B isolated");

    // 3) Clear on A: optional record returns to None (len=0); items stays 1; B untouched.
    assert_eq!(lane.call(&clear, &mut root_a), 0);
    assert_eq!(read_i32(current_idx, &mut root_a), 0);
    assert_eq!(read_i32(items_idx, &mut root_a), 1);
    assert_eq!(read_i32(current_idx, &mut root_b), 0);

    assert_eq!(lane.release(&mut root_a), 0);
    assert_eq!(lane.release(&mut root_b), 0);
}

/// PLAN-1175 (V-01/V-02 real native PE): a Dyn-element list state cell
/// (`var ranked = []` filled with heterogeneous JSON rows) and a Dyn text
/// display leaf.
/// - Empty list reads back length 0.
/// - After `Fill`, the list reads back as JSON: each element keeps its real
///   leaf types (text, int, float), and the display leaf renders the actual
///   boxed kind (raw text, not a quoted JSON string).
/// - A second state root stays untouched (instance isolation).
/// - A non-displayable Dyn (a list) in a text leaf is a controlled refusal
///   (reason 34 = `-1034`), never a masked integer.
#[test]
fn a_dyn_list_cell_and_dyn_text_display_read_back_on_the_stateful_lane() {
    let src = r#"
widget App {
    msg { Fill, Replace, ShowBad }
    model {
        var ranked List = []
        var label str = "(empty)"
    }
    view { text "probe" {} }
    on {
        .Fill -> {
            let parsed List = json.parse("[\"alpha\", 42, true, {\"i\":7,\"name\":\"beta\"}]")
            .ranked = parsed
            let s0 str = __fstr(.ranked[0])
            let s1 str = __fstr(.ranked[1])
            let s2 str = __fstr(.ranked[2])
            .label = s0 + "|" + s1 + "|" + s2
        }
        .Replace -> {
            let next List = json.parse("[{\"i\":9,\"name\":\"gamma\"}]")
            .ranked = next
            .label = __fstr(.ranked[0].name)
        }
        .ShowBad -> {
            .label = __fstr(.ranked[0])
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let lane = Lane::build_package(&units, "app::app", "dyn-list-probe");
    let init = lane.entry("init", None);
    let fill = lane.entry("handler", Some("Fill"));
    let replace = lane.entry("handler", Some("Replace"));
    let show_bad = lane.entry("handler", Some("ShowBad"));
    let ranked = lane.ordinal("ranked");
    let label = lane.ordinal("label");
    let mut root_a = lane.root();
    let mut root_b = lane.root();
    assert_eq!(lane.call(&init, &mut root_a), 0);
    assert_eq!(lane.call(&init, &mut root_b), 0);
    assert_eq!(lane.read_int(ranked, &mut root_a), 0, "empty dyn list");
    assert_eq!(lane.read_int(ranked, &mut root_b), 0, "empty dyn list on B");

    let text = |lane: &Lane, root: &mut Vec<u64>| -> String {
        String::from_utf8(lane.read(label, root, 256).expect("label read")).expect("UTF-8")
    };
    let elem_json = |idx: i32, root: &mut Vec<u64>| -> serde_json::Value {
        let bytes = lane
            .read_elem(ranked, idx, root, 1024)
            .expect("dyn element read");
        serde_json::from_slice(&bytes).expect("valid JSON element")
    };

    // 1) Fill with mixed Dyn leaves (str, int, bool, object); TextDisplay renders raw leaf values.
    assert_eq!(lane.call(&fill, &mut root_a), 0);
    assert_eq!(lane.read_int(ranked, &mut root_a), 4);
    assert_eq!(
        text(&lane, &mut root_a),
        "alpha|42|true",
        "Dyn TextDisplay renders actual leaf kinds without masking as int"
    );
    assert_eq!(elem_json(0, &mut root_a), serde_json::json!("alpha"));
    assert_eq!(elem_json(1, &mut root_a), serde_json::json!(42));
    assert_eq!(elem_json(2, &mut root_a), serde_json::json!(true));
    assert_eq!(elem_json(3, &mut root_a), serde_json::json!({"i": 7, "name": "beta"}));
    assert_eq!(lane.read_int(ranked, &mut root_b), 0, "instance B isolated");

    // 2) Replace the list with an object row and read back both element and object-field TextDisplay.
    assert_eq!(lane.call(&replace, &mut root_a), 0);
    assert_eq!(lane.read_int(ranked, &mut root_a), 1);
    assert_eq!(text(&lane, &mut root_a), "gamma");
    assert_eq!(elem_json(0, &mut root_a), serde_json::json!({"i": 9, "name": "gamma"}));
    assert_eq!(lane.read_int(ranked, &mut root_b), 0, "instance B still isolated");

    // 3) Negative control: TextDisplay on a non-displayable Dyn object traps with -1034 and rolls back.
    let bad = lane.call(&show_bad, &mut root_a);
    assert_eq!(bad, -1034, "non-displayable Dyn object must trap reason 34: {bad}");
    assert_eq!(text(&lane, &mut root_a), "gamma", "failed dispatch rolled back");
    assert_eq!(lane.read_int(ranked, &mut root_a), 1);

    assert_eq!(lane.release(&mut root_a), 0);
    assert_eq!(lane.release(&mut root_b), 0);
}

/// PLAN-1178 (V-01 real PE): a failing dispatch in a module whose root holds
/// a hidden per-dispatch queue (`__age_p_hidden_outbound`) beside owned text
/// and a list. `Set` commits a text and one queued outbound entry. `Go` takes
/// a `str` payload, overwrites the text, clones it into a second cell, queues
/// another entry, then fails at run time (out-of-range list read).
/// Oracle: every cell — text, the hidden queue and its element — reads back
/// exactly as before the failed call; the named status is returned; a second
/// dispatch on the same root succeeds; release leaves nothing behind.
#[test]
fn a_failed_dispatch_restores_text_and_hidden_queue_cells_to_the_snapshot() {
    let src = r#"
widget App {
    msg { Out(str), Set(str), Go(str) }
    model {
        var a str = "init"
        var b str = ""
        var xs []int = [1, 2]
        var n int = 0
    }
    view { col { text "probe" } }
    on {
        .Set(s) -> {
            .a = s
            .Out(s)
        }
        .Go(s) -> {
            .a = s
            .b = .a
            .Out("from-go")
            .n = .xs[9]
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let lane = Lane::build_package(&units, "app::app", "hidden-rollback");
    let init = lane.entry("init", None);
    let entries: Vec<(String, String, Option<String>, Vec<String>)> = lane
        .product
        .entries
        .iter()
        .map(|e| (format!("{:?}", e.kind), e.symbol.clone(), e.msg.clone(), e.params.clone()))
        .collect();
    let names: Vec<String> = lane.product.cells.iter().map(|c| c.name.clone()).collect();
    let find = |msg: &str| -> String {
        lane.product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == "handler" && e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("no {msg} entry: entries={entries:?} cells={names:?}"))
            .symbol
            .clone()
    };
    let set = find("Set");
    let go = find("Go");
    assert!(
        names.iter().any(|n| n == "__age_p_hidden_outbound"),
        "the module must carry the hidden outbound queue: {names:?} entries={entries:?}"
    );
    let a = lane.ordinal("a");
    let b = lane.ordinal("b");
    let n = lane.ordinal("n");
    let q = lane.ordinal("__age_p_hidden_outbound");
    let text = |ord: usize, root: &mut Vec<u64>| -> String {
        String::from_utf8(lane.read(ord, root, 256).expect("text read")).expect("UTF-8")
    };
    let mut root_a = lane.root();
    let mut root_b = lane.root();
    assert_eq!(lane.call(&init, &mut root_a), 0);
    assert_eq!(lane.call(&init, &mut root_b), 0);
    assert_eq!(lane.call_str(&set, &mut root_a, "committed"), 0);
    assert_eq!(text(a, &mut root_a), "committed");
    // An outbound entry is queued as two rows: the message name, then payloads.
    assert_eq!(lane.read_int(q, &mut root_a), 2, "one queued outbound entry");

    // The failing dispatch: named negative status, nothing adopted.
    let status = lane.call_str(&go, &mut root_a, "changed");
    assert!(status < 0, "the out-of-range read must fail the dispatch: {status}");
    assert_eq!(text(a, &mut root_a), "committed", "text restored from the snapshot");
    assert_eq!(text(b, &mut root_a), "", "the failed clone left nothing behind");
    assert_eq!(lane.read_int(n, &mut root_a), 0);
    assert_eq!(lane.read_int(q, &mut root_a), 2, "the hidden queue is restored");
    let mut row = |i: i32| lane.read_elem(q, i, &mut root_a, 256).expect("queued entry readable");
    assert_eq!(row(0), b"Out");
    assert_eq!(row(1), b"committed");

    // The same root still serves; the other instance was never touched.
    assert_eq!(lane.call_str(&set, &mut root_a, "again"), 0);
    assert_eq!(text(a, &mut root_a), "again");
    // The queue is per dispatch: the next call starts it over.
    assert_eq!(lane.read_int(q, &mut root_a), 2);
    let mut row = |i: i32| lane.read_elem(q, i, &mut root_a, 256).expect("queued entry readable");
    assert_eq!(row(0), b"Out");
    assert_eq!(row(1), b"again");
    assert_eq!(text(a, &mut root_b), "init");
    assert_eq!(lane.read_int(q, &mut root_b), 0);
    assert_eq!(lane.release(&mut root_a), 0);
    assert_eq!(lane.release(&mut root_b), 0);
}


const CAUGHT: &str = r#"
widget App {
    msg { Run, Bad }
    model {
        var rows []int = [7, 9]
        var note str = "none"
        var n int = 3
    }
    view { col { text "probe" } }
    on {
        .Run -> {
            try { .n = .rows[5] } catch { .note = "caught" }
        }
        .Bad -> { .n = .rows[5] }
    }
}
"#;

/// PLAN-1190 (D-1174-01): on the state-root lane a `try`/`catch` around a
/// failing call takes the handler instead of failing the entry — the guarded
/// write does not land, the handler's writes commit, the same entry succeeds
/// again, and the same failure without a `try` still fails and rolls back.
#[test]
fn a_caught_failure_takes_the_handler_and_commits_on_the_stateful_lane() {
    let lane = Lane::build(CAUGHT, "caught");
    let run = lane.entry("handler", Some("Run"));
    let bad = lane.entry("handler", Some("Bad"));
    let (rows, note, n) = (
        lane.ordinal("rows"),
        lane.ordinal("note"),
        lane.ordinal("n"),
    );
    let mut a = lane.root();
    let mut b = lane.root();
    let init = lane.entry("init", None);
    assert_eq!(lane.call(&init, &mut a), 0, "init");
    assert_eq!(lane.call(&init, &mut b), 0, "init");
    assert_eq!(lane.read_int(n, &mut a), 3);
    // The unguarded failure keeps its named status and the last commit.
    let status = lane.call(&bad, &mut a);
    assert!(status < 0, "the unguarded read fails: {status}");
    assert_eq!(lane.read_int(n, &mut a), 3, "rolled back to the last commit");
    // The guarded failure takes the handler and the entry commits.
    assert_eq!(lane.call(&run, &mut a), 0, "the caught entry succeeds");
    assert_eq!(
        String::from_utf8(lane.read(note, &mut a, 32).expect("note read")).unwrap(),
        "caught",
        "the handler ran"
    );
    assert_eq!(lane.read_int(n, &mut a), 3, "the guarded write did not land");
    // The failure is consumed: the same entry succeeds again.
    assert_eq!(lane.call(&run, &mut a), 0, "the caught entry succeeds again");
    assert_eq!(lane.read_int(n, &mut a), 3);
    // The other instance is untouched.
    assert_eq!(
        String::from_utf8(lane.read(note, &mut b, 32).expect("note read")).unwrap(),
        "none"
    );
    assert_eq!(lane.read_int(n, &mut b), 3);
    let _ = rows;
    assert_eq!(lane.release(&mut a), 0);
    assert_eq!(lane.release(&mut b), 0);
}

/// PLAN-1190 (023 `st_me: User`): a record state cell also publishes a
/// serialized `acmod.record.<ord>.v1` read-back frame (`record_size` raw scalar
/// bytes followed by each `str` field as `(u32 LE len, UTF-8)`), without
/// changing `acmod.field.<ord>.v1`'s raw-image contract.
#[test]
fn a_record_cell_publishes_a_serialized_read_back_frame() {
    let lane = Lane::build(RECORD, "record_serialized");
    let init = lane.entry("init", None);
    let rename = lane.entry("handler", Some("Rename"));
    let mut a = lane.root();
    assert_eq!(lane.call(&init, &mut a), 0);

    let receipt: serde_json::Value =
        serde_json::from_str(&lane.product.receipt_json).expect("receipt json");
    let cell = &receipt["cells"][0];
    let sym = cell["record_entry"]
        .as_str()
        .expect("record cell publishes record_entry");
    let rec_size = cell["record"]["record_size"]
        .as_u64()
        .expect("record_size") as usize;
    let fields = cell["record"]["fields"].as_array().expect("fields");
    assert_eq!(fields.len(), 2);

    let read_record = |root: &mut [u64]| -> (String, i32) {
        let s = lane
            .module
            .as_ref()
            .expect("module loaded")
            .symbol(sym)
            .expect("record_entry symbol");
        let f: extern "C" fn(i64, i64, i32, i64) -> i32 = unsafe { std::mem::transmute(s.address()) };
        let mut status: i32 = 0;
        let needed = f(root.as_mut_ptr() as i64, 0, 0, &mut status as *mut i32 as i64);
        assert_eq!(status, 0);
        assert!(needed < 0, "probe should report -total, got {needed}");
        let total = (-needed) as usize;
        let mut buf = vec![0u8; total];
        let written = f(
            root.as_mut_ptr() as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i32,
            &mut status as *mut i32 as i64,
        );
        assert_eq!(status, 0);
        assert_eq!(written as usize, total);
        let years_off = fields[1]["offset"].as_u64().unwrap() as usize;
        let years = i32::from_le_bytes(buf[years_off..years_off + 4].try_into().unwrap());
        let slen = u32::from_le_bytes(buf[rec_size..rec_size + 4].try_into().unwrap()) as usize;
        let name = String::from_utf8(buf[rec_size + 4..rec_size + 4 + slen].to_vec()).unwrap();
        (name, years)
    };

    assert_eq!(read_record(&mut a), ("Auto".to_string(), 0));
    assert_eq!(lane.call(&rename, &mut a), 0);
    assert_eq!(read_record(&mut a), ("Solarized".to_string(), 3));
    assert_eq!(lane.release(&mut a), 0);
}

const CAUGHT_BOUND: &str = r#"
widget App {
    msg { Run }
    model {
        var note str = "none"
        var zero int = 0
        var n int = 6
    }
    view { col { text "probe" } }
    on {
        .Run -> {
            try {
                .n = .n / .zero
            } catch (err) {
                .note = err
            }
        }
    }
}
"#;

/// PLAN-1190 (D-1174-01): the component statement surface is the unbound
/// `try { … } catch { … }` of PLAN-117 — a bound `catch (err)` has no
/// component form and is refused by the front door before any lane runs.
/// (017/018 use the unbound form.) This pins that boundary: no handler
/// message wording is contracted on this lane, so there is no AC/AV
/// message divergence to reconcile for the pages this plan owns.
#[test]
fn a_bound_catch_is_outside_the_component_statement_surface() {
    let error = build_error(CAUGHT_BOUND, "caught_bound");
    assert!(
        error.contains("component-frontdoor") && error.contains("source.age.structure"),
        "{error}"
    );
}

#[test]
fn scalar_returns_share_cleanup_without_losing_the_result_or_the_state() {
    let src = r#"
fn choose(s str) int {
    var owned str = s + "!"
    if owned == "a!" { return 7 }
    if owned == "b!" { return 31 }
    return 49
}

widget App {
    msg Msg { Pick(str) }
    model {
        var result int = 0
        var label str = ""
    }
    view { col { text "probe" } }
    on {
        .Pick(s) -> {
            .label = s
            .result = choose(s)
        }
    }
}
"#;
    let units = [ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let lane = Lane::build_package(&units, "app::app", "scalar-exits");
    let mut root = lane.root();
    assert_eq!(lane.call(&lane.entry("init", None), &mut root), 0);
    let pick = lane.entry("handler", Some("Pick"));
    for (text, expected) in [("a", 7), ("b", 31), ("文本", 49), ("a", 7)] {
        assert_eq!(lane.call_str(&pick, &mut root, text), 0);
        assert_eq!(lane.read_int(lane.ordinal("result"), &mut root), expected);
        assert_eq!(
            lane.read(lane.ordinal("label"), &mut root, 64).unwrap(),
            text.as_bytes()
        );
    }
    assert_eq!(lane.release(&mut root), 0);
}
