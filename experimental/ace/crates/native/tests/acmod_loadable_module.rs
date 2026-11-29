//! PLAN-1097 T-02: a `node` component program as an AC loadable module.
//!
//! The source below is the 002 Node Counter business face (msg Inc/Dec/Reset,
//! `model var count int`, three `on` arms) — the same source the AV lane
//! executes in `ace_node_desktop`. Every expectation here is an INDEPENDENT
//! oracle read back from the machine module: the receipt is never compared
//! against itself, and a dispatch that only inspects bytes cannot move the
//! counter.
//!
//! The builds link the landed text runtime; a PREPARED run exports it
//! through `ACE_TEXT_RUNTIME_LIB` (`cargo t ace-native` prepares
//! `text-runtime`). These tests never compile it.

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load, emit};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const COUNTER: &str = r#"node Counter {
    msg { Inc, Dec, Reset }

    model {
        var count int = 0
    }

    view {
        col {
            text "Counter"
            row {
                button "-" { onclick: .Dec }
                button "Reset" { onclick: .Reset }
                button "+" { onclick: .Inc }
            }
        }
    }

    on {
        .Inc -> { .count += 1 }
        .Dec -> { .count -= 1 }
        .Reset -> { .count = 0 }
    }
}
"#;

const STR_FIELD: &str = r#"node T {
    msg { Go }

    model {
        var t str = "hi"
    }

    view {
        text "x"
    }

    on {
        .Go -> { .t = "yo" }
    }
}
"#;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// One scratch directory per test, removed on drop. Declare it BEFORE the
/// loaded modules so it is dropped after them: Windows refuses to delete a
/// mapped DLL.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("acmod-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn build(source: &str, scratch: &Scratch) -> acmod::AcmodProduct {
    let runtime = std::env::var_os("ACE_TEXT_RUNTIME_LIB").expect(
        "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)",
    );
    let libs = vec![PathBuf::from(runtime)];
    acmod::build(
        source,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        scratch.path(),
        &libs,
    )
    .expect("module build")
}

fn receipt(product: &acmod::AcmodProduct) -> acmod_load::Receipt {
    acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses")
}

/// The error's text, having asserted it carries `needle`.
fn code_of(error: &ace_native::MnError, needle: &str) -> String {
    let text = format!("{error:?}");
    assert!(text.contains(needle), "`{needle}` is not in {text}");
    text
}

/// Copy the module to `<sub>/app.acmod.dll`: one file per instance path.
fn instance_copy(scratch: &Scratch, product: &acmod::AcmodProduct, sub: &str) -> PathBuf {
    let dir = scratch.path().join(sub);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("app.acmod.dll");
    std::fs::copy(&product.module_path, &target).unwrap();
    target
}

struct Instance {
    _module: acmod_load::LoadedModule,
    cell: *mut i32,
}

impl Instance {
    fn open(path: &Path, receipt: &acmod_load::Receipt) -> Self {
        let module = acmod_load::LoadedModule::load(path, receipt).expect("module loads");
        let cell_symbol = receipt.cell_symbols[0].clone();
        let cell = module.symbol(&cell_symbol).unwrap() as *mut i32;
        Self {
            _module: module,
            cell,
        }
    }

    /// Call one entry by its def name (the receipt's `def_id`). The frame
    /// is `() -> i32`, which the receipt states for every entry used here.
    fn call(&self, receipt: &acmod_load::Receipt, def_id: &str) -> i32 {
        let symbol = receipt
            .entry_symbols
            .iter()
            .find(|s| s.ends_with(def_id))
            .unwrap_or_else(|| panic!("no entry for `{def_id}`"));
        let address = self._module.symbol(symbol).unwrap();
        // Safety: the export is a machine function with the frame the
        // receipt names, mapped for `self`'s lifetime.
        unsafe {
            let entry: extern "C" fn() -> i32 = std::mem::transmute(address);
            entry()
        }
    }

    fn count(&self) -> i32 {
        unsafe { *self.cell }
    }
}

/// V-1160-MOD + V-1160-DLL-AUDIT: the receipt and the PE export table agree
/// symbol for symbol, against an oracle written from the SOURCE (one init,
/// one seed, three handlers, one text leaf, one cell).
#[test]
fn acmod_counter_module_receipt_matches_pe_exports() {
    let scratch = Scratch::new("exports");
    let product = build(COUNTER, &scratch);
    let receipt = receipt(&product);
    acmod_load::verify(&receipt, &std::fs::read(&product.module_path).unwrap()).expect("verified");

    let (exports, imports) = acmod_load::inspect(&product.module_path).unwrap();
    let mut expected: Vec<String> = receipt.symbols().into_iter().collect();
    expected.sort();
    assert_eq!(
        exports, expected,
        "PE export table must equal the receipt symbol set"
    );
    assert_eq!(
        exports.len(),
        7,
        "init + seed + 3 handlers + text leaf + 1 cell"
    );
    assert_eq!(receipt.entry_symbols.len(), 6);
    assert_eq!(receipt.cell_symbols.len(), 1);

    // Independently derived from the source, not from the receipt.
    let json: serde_json::Value = serde_json::from_str(&product.receipt_json).unwrap();
    let kinds: Vec<&str> = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["init", "seed", "handler", "handler", "handler", "text"]
    );
    let msgs: Vec<&str> = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["msg"].as_str())
        .collect();
    assert_eq!(msgs, ["Inc", "Dec", "Reset"], "one entry per `on` arm");
    assert_eq!(json["cells"][0]["name"], "count");
    assert_eq!(json["cells"][0]["type"], "int");
    assert_eq!(json["cells"][0]["width"], 4);
    assert_eq!(json["abi"], "ac.mod/1");
    assert_eq!(json["source_sha256"].as_str().unwrap().len(), 64);
    assert!(
        json["text_lib_blake3"].is_string(),
        "the runtime identity is in the receipt"
    );

    // Every entry carries its machine frame so a host can check arity first.
    for entry in json["entries"].as_array().unwrap() {
        let params = entry["params"].as_array().unwrap();
        let result = entry["result"].as_array().unwrap();
        match entry["kind"].as_str().unwrap() {
            "seed" => assert_eq!(params.len(), 1, "seed takes the declared fields"),
            "text" => assert_eq!(result.len(), 2, "a text leaf returns (ptr, len)"),
            _ => {
                assert!(params.is_empty(), "{entry} takes no payload");
                assert_eq!(
                    (result.len(), result[0].as_str().unwrap()),
                    (1, "i32"),
                    "{entry} returns i32"
                );
            }
        }
    }

    assert!(
        imports.iter().all(|dll| acmod_load::IMPORT_ALLOWLIST
            .iter()
            .any(|a| a.eq_ignore_ascii_case(dll))),
        "imports {imports:?} must stay inside the frozen link set"
    );
}

/// V-1160-STATE: the counter's state lives in the module, is moved only by
/// the machine code of its handler, follows 0→1→0→0 and is isolated per
/// instance (one module copy per instance — `state.mode: module`).
#[test]
fn acmod_machine_counter_trajectory_and_two_instance_isolation() {
    let scratch = Scratch::new("state");
    let product = build(COUNTER, &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(&instance_copy(&scratch, &product, "a"), &receipt);
    let b = Instance::open(&instance_copy(&scratch, &product, "b"), &receipt);
    assert_ne!(
        a.cell as usize, b.cell as usize,
        "two instances, two state cells"
    );

    a.call(&receipt, "d___age_ev_init");
    b.call(&receipt, "d___age_ev_init");
    let mut trajectory = vec![a.count()];
    a.call(&receipt, "d___age_ev_on_Inc");
    trajectory.push(a.count());
    // Two instances, 2:1 — B is driven while A is left alone.
    b.call(&receipt, "d___age_ev_on_Inc");
    b.call(&receipt, "d___age_ev_on_Inc");
    assert_eq!((a.count(), b.count()), (1, 2));
    a.call(&receipt, "d___age_ev_on_Dec");
    trajectory.push(a.count());
    a.call(&receipt, "d___age_ev_on_Reset");
    trajectory.push(a.count());
    assert_eq!(trajectory, vec![0, 1, 0, 0], "the 002 Counter trajectory");
    assert_eq!(b.count(), 2, "A's dispatch never touches B's state");
}

/// The measured limit of `state.mode: module` (Q-63-01): the SAME path maps
/// ONE module, so two "instances" of one file share state. Per-instance
/// isolation therefore needs one file per instance; a caller-side state root
/// (B1) would remove that requirement. This pins the fact the host backend
/// must honour — it is not a pass for isolation.
#[test]
fn acmod_same_path_maps_one_module_and_shares_state() {
    let scratch = Scratch::new("same-path");
    let product = build(COUNTER, &scratch);
    let receipt = receipt(&product);
    let first = Instance::open(&product.module_path, &receipt);
    let second = Instance::open(&product.module_path, &receipt);
    assert_eq!(first.cell as usize, second.cell as usize);
    first.call(&receipt, "d___age_ev_init");
    first.call(&receipt, "d___age_ev_on_Inc");
    assert_eq!(second.count(), 1, "one mapped module, one state");
}

/// V-1160-NEG: the receipt is the only thing a host binds to. A deleted
/// export, an unnamed extra export, a changed fingerprint, a truncated
/// module, a foreign ABI and an unresolved name are each a named rejection
/// BEFORE anything is loaded or called.
#[test]
fn acmod_negative_controls_reject_before_any_call() {
    let scratch = Scratch::new("negatives");
    let product = build(COUNTER, &scratch);
    let good = receipt(&product);
    let bytes = std::fs::read(&product.module_path).unwrap();

    // (a) A receipt that names an export the module does not have — the
    // "deleted export" case: verification names the missing symbol.
    let mut deleted = good.clone();
    deleted.entry_symbols[2] = "ac8.99b9d50df509ff55.d___age_ev_on_Inc".to_string() + "_gone";
    let err = acmod_load::verify(&deleted, &bytes).unwrap_err();
    assert!(
        code_of(&err, "acmod.module.mismatch").contains("d___age_ev_on_Inc_gone"),
        "{err:?}"
    );

    // (b) A module that exports a symbol the receipt does not name.
    let mut unnamed = good.clone();
    unnamed.cell_symbols.clear();
    let err = acmod_load::verify(&unnamed, &bytes).unwrap_err();
    assert!(
        code_of(&err, "acmod.module.mismatch").contains("does not name"),
        "{err:?}"
    );

    // (c) A changed fingerprint.
    let mut stale = good.clone();
    stale.module_sha256 = "0".repeat(64);
    code_of(
        &acmod_load::verify(&stale, &bytes).unwrap_err(),
        "acmod.module.mismatch",
    );

    // (d) A truncated module.
    code_of(
        &acmod_load::verify(&good, &bytes[..bytes.len() / 2]).unwrap_err(),
        "acmod.module.mismatch",
    );

    // (e) A receipt of another ABI is not read best-effort.
    let foreign = product.receipt_json.replace("\"ac.mod/1\"", "\"ac.mod/2\"");
    code_of(
        &acmod_load::parse_receipt(&foreign).unwrap_err(),
        "acmod.module.mismatch",
    );

    // (f) Loading against a tampered receipt refuses, and nothing maps.
    let tampered = acmod_load::parse_receipt(&{
        let mut json: serde_json::Value = serde_json::from_str(&product.receipt_json).unwrap();
        json["entries"][0]["symbol"] = serde_json::json!("ac8.no_such.export");
        json.to_string()
    })
    .unwrap();
    let refused = match acmod_load::LoadedModule::load(&product.module_path, &tampered) {
        Ok(_) => panic!("a tampered receipt must not load the module"),
        Err(err) => err,
    };
    code_of(&refused, "acmod.module.mismatch");

    // (g) A loaded module only lends the symbols its receipt names.
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &good).unwrap();
    code_of(
        &loaded.symbol("ExitProcess").unwrap_err(),
        "acmod.module.mismatch",
    );
    drop(loaded);
}

/// A model field without a scalar carrier is a build-time rejection that
/// NAMES the field; no module is produced for it.
#[test]
fn acmod_non_scalar_model_field_is_a_named_build_rejection() {
    let scratch = Scratch::new("str-field");
    let runtime =
        std::env::var_os("ACE_TEXT_RUNTIME_LIB").expect("ACE_TEXT_RUNTIME_LIB is not set");
    let err = acmod::build(
        STR_FIELD,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string()],
        scratch.path(),
        &[PathBuf::from(runtime)],
    )
    .unwrap_err();
    let text = code_of(&err, "acmod.state.unsupported-carrier");
    assert!(text.contains("`t`") && text.contains("`str`"), "{text}");
    assert!(!scratch.path().join("app.acmod.dll").exists());
}

/// A unit that touches module globals is outside every lane but `Program`:
/// feeding it to the ordinary `Numeric` emitter keeps the existing
/// `mn.surface` rejection (the module lane does not loosen it).
#[test]
fn acmod_global_cells_stay_outside_the_numeric_lane() {
    let units = lowered_counter_units();
    let init = units
        .iter()
        .find(|u| u.funcs[0].name == "d___age_ev_init")
        .expect("init unit");
    let err = emit::emit_unit_coff(init).expect_err("the Numeric emitter must reject global cells");
    assert!(
        format!("{err:?}").contains("module global cells"),
        "the existing mn.surface rejection: {err:?}"
    );
    // The same unit is admitted on the Program lane.
    assert!(emit::emit_program_unit_coff(init).is_ok());
}

fn lowered_counter_units() -> Vec<ace_av_core::mir::MirModule> {
    let program = ace_core::source::age_component::compile_component_event_program(
        COUNTER,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string()],
        None,
        true,
    )
    .unwrap();
    let init = [program.init_def_id.clone()];
    let module = ace_lowering::lower_checked_owned_with_init(
        &program.checked,
        &program.init_def_id,
        0,
        &init,
    )
    .unwrap();
    ace_av::cache::split_units(&module).unwrap()
}

/// The product door: `ac-native build-module` publishes exactly the module
/// and its receipt, the receipt binds to the published bytes, and the
/// module loads through it. A source the component slice does not admit
/// exits non-zero and publishes nothing.
#[test]
fn ac_native_build_module_publishes_a_loadable_module() {
    let scratch = Scratch::new("cli");
    let out = scratch.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let source = scratch.path().join("app.at");
    std::fs::write(&source, COUNTER).unwrap();

    let run = std::process::Command::new(env!("CARGO_BIN_EXE_ac-native"))
        .args([
            "build-module",
            source.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("run ac-native");
    assert!(
        run.status.success(),
        "build-module failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        2,
        "the module and its receipt, nothing else"
    );
    let product = acmod::AcmodProduct {
        module_path: out.join("app.acmod.dll"),
        receipt_path: out.join("app.acmod.json"),
        receipt_json: std::fs::read_to_string(out.join("app.acmod.json")).unwrap(),
        entries: Vec::new(),
        cells: Vec::new(),
        owner_axis: String::new(),
        hir_profile: String::new(),
        mir_profile: String::new(),
        unit_count: 0,
    };
    let receipt = receipt(&product);
    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("loads");
    drop(module);

    let bad = scratch.path().join("bad.at");
    std::fs::write(&bad, "fn main() { }").unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_ac-native"))
        .args([
            "build-module",
            bad.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("run ac-native");
    assert!(
        !run.status.success(),
        "a non-component source is a named build rejection"
    );
    assert!(!out.join("bad.acmod.dll").exists());
}
