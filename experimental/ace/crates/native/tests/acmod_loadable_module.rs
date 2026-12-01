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
//! `text-runtime`). These tests require it and never compile it — the CLI
//! child gets it set explicitly.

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

/// The prepared text runtime library. Absent = the run is not prepared:
/// a named failure, never a build started from inside a test.
fn text_runtime() -> PathBuf {
    PathBuf::from(std::env::var_os("ACE_TEXT_RUNTIME_LIB").expect(
        "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)",
    ))
}

#[test]
fn a_generated_scalar_transaction_copies_out_only_a_committed_result() {
    use ace_native::acmod::generated_world::{self, Argument, Frame, ScalarKind, World, WORLD_ENTRY};
    use std::collections::BTreeMap;

    const WORLD: &str = r#"
var count = 0
var rows List<int> = List<int>.new()
fn app_start() { rows.push(0); rows.push(0) }
fn app_update(dt float) {}
fn count_value() int { return count }
fn first_row() int { return rows[0] }
fn update(i int, flag float) int {
    if flag { count = 77 }
    rows[0] = 91
    rows[i] = 5
    return count + rows[0]
}
"#;
    let scratch = Scratch::new("generated-scalar-transaction");
    let runtime = PathBuf::from(std::env::var_os("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB")
        .expect("prepare the collections-runtime-inprocess tool (cargo t ace-native)"));
    let sources = [(WORLD_ENTRY.to_owned(), WORLD)];
    let args = &[ScalarKind::Int, ScalarKind::Float];
    let mut frames = BTreeMap::from([
        ("app_start".into(), Frame::Call),
        ("app_update".into(), Frame::CallFloat),
        ("count_value".into(), Frame::Read(0)),
        ("first_row".into(), Frame::Read(0)),
        ("update".into(), Frame::Scalar { args, result: Some(ScalarKind::Int) }),
    ]);
    let err = generated_world::build(&sources, &frames, scratch.path(), &runtime).unwrap_err();
    assert!(err.to_string().contains("generated getter \"update\" has effects"));
    let read_frames = frames.clone();
    frames.insert("update".into(), Frame::Transaction { args, result: ScalarKind::Int });
    generated_world::build(&sources, &frames, scratch.path(), &runtime).unwrap();
    assert!(World::open(scratch.path(), &sources, &read_frames).is_err());
    let mut world = World::open(scratch.path(), &sources, &frames).unwrap();
    world.command("main", None).unwrap();
    world.command("app_start", None).unwrap();
    let read = |world: &mut World| {
        ["count_value", "first_row"].map(|name| world.read(name, &[]).unwrap())
    };
    assert!(world.invoke("update", &[Argument::Int(9), Argument::Float(1.0)]).is_err());
    assert_eq!(read(&mut world), [0, 0]);
    assert!(matches!(
        world.invoke("update", &[Argument::Int(1), Argument::Float(-1.0)]).unwrap(),
        Some(Argument::Int(91)),
    ));
    assert_eq!(read(&mut world), [0, 91]);
    assert!(matches!(
        world.invoke("update", &[Argument::Int(1), Argument::Float(1.0)]).unwrap(),
        Some(Argument::Int(168)),
    ));
    assert_eq!(read(&mut world), [77, 91]);
}

#[test]
fn a_generated_integer_row_survives_callback_rollback_and_isolated_release() {
    use ace_native::acmod::generated_world::{self, Frame, ScalarKind, World, WORLD_ENTRY};
    use std::collections::BTreeMap;

    const WORLD: &str = r#"
var rows = [[], []]
fn app_start() {
    rows[0] = []
    rows[0].push(41)
}
fn app_update(dt float) {}
fn replace(slot int) {
    let text = "AB"
    var codes = []
    codes.push(text[1])
    rows[0] = codes
    rows[slot].push(7)
}
fn len(slot int) int { return rows[slot].len() }
fn code(slot int, i int) int { return rows[slot][i] }
fn impure_reader() int { rows[0].push(99); return 0 }
"#;
    let scratch = Scratch::new("generated-integer-rows");
    let runtime = PathBuf::from(
        std::env::var_os("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB")
            .expect("prepare the collections-runtime-inprocess tool (cargo t ace-native)"),
    );
    let sources = [(WORLD_ENTRY.to_owned(), WORLD)];
    let frames = BTreeMap::from([
        ("app_start".into(), Frame::Call),
        ("app_update".into(), Frame::CallFloat),
        ("replace".into(), Frame::CallInt),
        ("len".into(), Frame::Read(1)),
        ("code".into(), Frame::Read(2)),
    ]);
    let tables = BTreeMap::from([
        ("rows".into(), ScalarKind::Int),
        ("replace::codes".into(), ScalarKind::Int),
    ]);
    let mut impure_frames = frames.clone();
    impure_frames.insert("impure_reader".into(), Frame::Read(0));
    let error = generated_world::build_with_tables(
        &sources,
        &impure_frames,
        scratch.path(),
        &runtime,
        &tables,
    )
    .unwrap_err();
    assert!(error.to_string().contains("generated getter \"impure_reader\" has effects"));
    generated_world::build_with_tables(&sources, &frames, scratch.path(), &runtime, &tables)
        .unwrap();
    let open = || {
        let mut world = World::open_with_tables(scratch.path(), &sources, &frames, &tables)
            .unwrap();
        world.command("main", None).unwrap();
        world.command("app_start", None).unwrap();
        world
    };
    let mut first = open();
    let mut second = open();
    assert!(first.command("replace", Some(generated_world::Argument::Int(3))).is_err());
    assert_eq!(first.read("code", &[0, 0]).unwrap(), 41);
    assert_eq!(first.read("len", &[1]).unwrap(), 0);
    first.command("replace", Some(generated_world::Argument::Int(0))).unwrap();
    assert_eq!(first.read("len", &[0]).unwrap(), 2);
    assert_eq!(first.read("code", &[0, 0]).unwrap(), 66);
    assert_eq!(first.read("code", &[0, 1]).unwrap(), 7);
    drop(first);
    assert_eq!(second.read("len", &[0]).unwrap(), 1);
    assert_eq!(second.read("code", &[0, 0]).unwrap(), 41);
}

fn build(source: &str, scratch: &Scratch) -> acmod::AcmodProduct {
    acmod::build(
        source,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        scratch.path(),
        &[text_runtime()],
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

/// One loaded module instance. Every reach into it re-borrows through
/// `symbol`, so no address is held past the module.
struct Instance {
    _module: acmod_load::LoadedModule,
}

impl Instance {
    fn open(path: &Path, receipt: &acmod_load::Receipt) -> Self {
        Self {
            _module: acmod_load::LoadedModule::load(path, receipt).expect("module loads"),
        }
    }

    fn cell_address(&self, receipt: &acmod_load::Receipt) -> usize {
        // Safety: the address is only compared here, while the borrow lives.
        unsafe {
            self._module
                .symbol(&receipt.cell_symbols[0])
                .unwrap()
                .address() as usize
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
        let entry = self._module.symbol(symbol).unwrap();
        // Safety: the export is a machine function with the frame the
        // receipt names, mapped and borrowed for `entry`'s lifetime.
        unsafe {
            let entry: extern "C" fn() -> i32 = std::mem::transmute(entry.address());
            entry()
        }
    }

    fn count(&self, receipt: &acmod_load::Receipt) -> i32 {
        let cell = self._module.symbol(&receipt.cell_symbols[0]).unwrap();
        // Safety: the cell is the module's i32 state (`width: 4` in the
        // receipt), borrowed for `cell`'s lifetime.
        unsafe { *(cell.address() as *const i32) }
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
    let bytes = std::fs::read(&product.module_path).unwrap();
    acmod_load::verify(&receipt, &bytes).expect("verified");

    let summary = acmod_load::inspect_bytes(&bytes).unwrap();
    let expected: Vec<String> = receipt.symbols().iter().cloned().collect();
    assert_eq!(
        summary.exports, expected,
        "PE export table must equal the receipt symbol set"
    );
    assert_eq!(
        summary.exports.len(),
        8,
        "init + seed + 3 handlers + text leaf + its thunk + 1 cell"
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
        summary
            .import_dlls
            .iter()
            .all(|dll| acmod_load::IMPORT_ALLOWLIST
                .iter()
                .any(|a| a.eq_ignore_ascii_case(dll))),
        "imports {:?} must stay inside the frozen link set",
        summary.import_dlls
    );
    assert!(
        summary.delay_import_dlls.is_empty(),
        "a module has no delay-load imports: {:?}",
        summary.delay_import_dlls
    );

    // The product directory carries the pair and nothing else.
    let mut left: Vec<String> = std::fs::read_dir(scratch.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["app.acmod.dll", "app.acmod.json"]);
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
        a.cell_address(&receipt),
        b.cell_address(&receipt),
        "two instances, two state cells"
    );

    a.call(&receipt, "d___age_ev_init");
    b.call(&receipt, "d___age_ev_init");
    let mut trajectory = vec![a.count(&receipt)];
    assert_eq!(
        trajectory[0], 0,
        "a fresh instance starts at the declared 0"
    );
    a.call(&receipt, "d___age_ev_on_Inc");
    trajectory.push(a.count(&receipt));
    // Two instances, 2:1 — B is driven while A is left alone.
    b.call(&receipt, "d___age_ev_on_Inc");
    b.call(&receipt, "d___age_ev_on_Inc");
    assert_eq!((a.count(&receipt), b.count(&receipt)), (1, 2));
    a.call(&receipt, "d___age_ev_on_Dec");
    trajectory.push(a.count(&receipt));
    a.call(&receipt, "d___age_ev_on_Reset");
    trajectory.push(a.count(&receipt));
    assert_eq!(trajectory, vec![0, 1, 0, 0], "the 002 Counter trajectory");
    assert_eq!(b.count(&receipt), 2, "A's dispatch never touches B's state");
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
    assert_eq!(first.cell_address(&receipt), second.cell_address(&receipt));
    first.call(&receipt, "d___age_ev_init");
    first.call(&receipt, "d___age_ev_on_Inc");
    assert_eq!(second.count(&receipt), 1, "one mapped module, one state");
}

/// V-1160-NEG: the receipt is the only thing a host binds to. A deleted
/// export, an unnamed extra export, a changed fingerprint, a truncated
/// module, a foreign ABI and an unresolvable entry are each a named
/// rejection BEFORE anything is loaded or called.
#[test]
fn acmod_negative_controls_reject_before_any_call() {
    let scratch = Scratch::new("negatives");
    let product = build(COUNTER, &scratch);
    let good = receipt(&product);
    let bytes = std::fs::read(&product.module_path).unwrap();
    let json = || serde_json::from_str::<serde_json::Value>(&product.receipt_json).unwrap();
    let parse = |value: &serde_json::Value| acmod_load::parse_receipt(&value.to_string());
    let load = |value: &serde_json::Value| {
        acmod_load::LoadedModule::load(&product.module_path, &parse(value).unwrap())
    };
    let refused = |result: Result<acmod_load::LoadedModule, ace_native::MnError>| match result {
        Ok(_) => panic!("the module must not load"),
        Err(err) => err,
    };

    // (a) A receipt that names an export the module does not have — the
    // "deleted export" case: verification names the missing symbol.
    let mut deleted = json();
    deleted["entries"][2]["symbol"] = serde_json::json!(format!("{}_gone", good.entry_symbols[2]));
    let err = acmod_load::verify(&parse(&deleted).unwrap(), &bytes).unwrap_err();
    assert!(
        code_of(&err, "acmod.module.mismatch").contains("d___age_ev_on_Inc_gone"),
        "{err:?}"
    );

    // (b) A module that really exports a symbol the receipt does not name
    // (the state cell dropped from the receipt): refused at LOAD, naming it.
    let mut unnamed = json();
    unnamed["cells"] = serde_json::json!([]);
    let err = refused(load(&unnamed));
    assert!(
        code_of(&err, "acmod.module.mismatch").contains(&good.cell_symbols[0]),
        "{err:?}"
    );

    // (c) A changed fingerprint.
    let mut stale = json();
    stale["module"]["sha256"] = serde_json::json!("0".repeat(64));
    code_of(
        &acmod_load::verify(&parse(&stale).unwrap(), &bytes).unwrap_err(),
        "acmod.module.mismatch",
    );

    // (d) A truncated module.
    code_of(
        &acmod_load::verify(&good, &bytes[..bytes.len() / 2]).unwrap_err(),
        "acmod.module.mismatch",
    );

    // (e) A receipt of another ABI is not read best-effort.
    let foreign =
        acmod_load::parse_receipt(&product.receipt_json.replace("\"ac.mod/1\"", "\"ac.mod/2\""));
    code_of(&foreign.unwrap_err(), "acmod.module.mismatch");

    // (f) Loading against a receipt whose entry resolves to nothing.
    let mut tampered = json();
    tampered["entries"][0]["symbol"] = serde_json::json!("ac8.no_such.export");
    code_of(&refused(load(&tampered)), "acmod.module.mismatch");

    // (g) A loaded module only lends the symbols its receipt names. The
    // refusal is the RECEIPT's doing, not a failed lookup: its text says so.
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &good).unwrap();
    for name in [
        "ExitProcess",
        "acg.no.such.cell",
        "ExitProcess".to_lowercase().as_str(),
    ] {
        match loaded.symbol(name) {
            Ok(_) => panic!("`{name}` is outside the receipt"),
            Err(err) => {
                let text = code_of(&err, "acmod.module.mismatch");
                assert!(text.contains("not named by the receipt"), "{text}");
            }
        };
    }
    for symbol in good.symbols() {
        assert!(
            loaded.symbol(symbol).is_ok(),
            "every receipt symbol resolves"
        );
    }
    drop(loaded);
}

/// A receipt is checked for COMPLETENESS: a host dispatches by these keys,
/// so a missing or ill-typed one is a mismatch, not a default.
#[test]
fn acmod_incomplete_receipts_are_a_named_rejection() {
    let scratch = Scratch::new("receipt-shape");
    let product = build(COUNTER, &scratch);
    let base = serde_json::from_str::<serde_json::Value>(&product.receipt_json).unwrap();
    let rejects = |label: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = base.clone();
        edit(&mut value);
        match acmod_load::parse_receipt(&value.to_string()) {
            Ok(_) => panic!("{label} must be a mismatch"),
            Err(err) => code_of(&err, "acmod.module.mismatch"),
        }
    };
    let text = rejects("no entries", &|v| v["entries"] = serde_json::json!([]));
    assert!(text.contains("no entry"), "{text}");
    rejects("no params", &|v| {
        v["entries"][0].as_object_mut().unwrap().remove("params");
    });
    rejects("no def_id", &|v| {
        v["entries"][3].as_object_mut().unwrap().remove("def_id");
    });
    rejects("no cell width", &|v| {
        v["cells"][0].as_object_mut().unwrap().remove("width");
    });
    rejects("no state_mode", &|v| {
        v["module"].as_object_mut().unwrap().remove("state_mode");
    });
    let text = rejects("bad ordinal", &|v| {
        v["entries"][1]["ordinal"] = serde_json::json!(5)
    });
    assert!(text.contains("ordinal"), "{text}");
    let text = rejects("bad kind", &|v| {
        v["entries"][0]["kind"] = serde_json::json!("ctor")
    });
    assert!(text.contains("kind"), "{text}");
    let text = rejects("non-machine carrier", &|v| {
        v["entries"][1]["params"] = serde_json::json!(["str"]);
    });
    assert!(text.contains("carrier"), "{text}");
    let text = rejects("bad width", &|v| {
        v["cells"][0]["width"] = serde_json::json!(3)
    });
    assert!(text.contains("width"), "{text}");
    let text = rejects("short fingerprint", &|v| {
        v["module"]["sha256"] = serde_json::json!("abc");
    });
    assert!(text.contains("SHA-256"), "{text}");
    rejects("other state mode", &|v| {
        v["module"]["state_mode"] = serde_json::json!("root");
    });
    let text = rejects("symbol named twice", &|v| {
        v["cells"][0]["symbol"] = v["entries"][0]["symbol"].clone();
    });
    assert!(text.contains("more than once"), "{text}");
}

/// The PE image is untrusted input. Counts, offsets and tables read from a
/// corrupt or crafted image are bounded by the bytes present: every case
/// returns the named rejection — none allocates unchecked, loops or reads
/// out of bounds.
#[test]
fn acmod_pe_reader_treats_the_image_as_untrusted() {
    let scratch = Scratch::new("pe-reader");
    let product = build(COUNTER, &scratch);
    let good = std::fs::read(&product.module_path).unwrap();
    assert_eq!(acmod_load::inspect_bytes(&good).unwrap().exports.len(), 8);
    let rejected = |label: &str, bytes: &[u8]| match acmod_load::inspect_bytes(bytes) {
        Ok(summary) => panic!("{label} was accepted: {} exports", summary.exports.len()),
        Err(err) => code_of(&err, "acmod.module.mismatch"),
    };
    let tables = PeTables::of(&good);
    let put = |bytes: &mut [u8], at: usize, value: u32| {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes())
    };

    // An export count that cannot fit in the image.
    let mut bytes = good.clone();
    put(&mut bytes, tables.export_dir + 24, u32::MAX);
    let message = rejected("huge NumberOfNames", &bytes);
    assert!(message.contains("exceeds the image"), "{message}");
    let mut bytes = good.clone();
    put(&mut bytes, tables.export_dir + 20, u32::MAX);
    rejected("huge NumberOfFunctions", &bytes);
    // A section count outside the format's ceiling, and a header offset
    // past the image.
    let mut bytes = good.clone();
    bytes[tables.pe + 6..tables.pe + 8].copy_from_slice(&0xFFFFu16.to_le_bytes());
    let message = rejected("65535 sections", &bytes);
    assert!(message.contains("sections"), "{message}");
    let mut bytes = good.clone();
    put(&mut bytes, 0x3C, 0x7FFF_FFFF);
    rejected("header offset past the image", &bytes);
    // Not a PE at all.
    rejected("empty", &[] as &[u8]);
    rejected("MZ only", &b"MZ"[..]);
    rejected("zeros", &vec![0u8; 4096]);
    let mut noise = vec![0u8; 8192];
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    for byte in noise.iter_mut() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *byte = state as u8;
    }
    noise[0] = b'M';
    noise[1] = b'Z';
    rejected("noise with an MZ signature", &noise);
    // Every prefix of the real image. A prefix that ends before the last
    // export name string is complete cuts a byte the reader needs, so it is
    // the named rejection — every one, not a ratio. A longer prefix may
    // still read the same seven exports. No prefix is a panic, a hang or a
    // different error.
    let length = good.len();
    assert!(
        tables.last_export_name_end < length,
        "the fixture has bytes past the export names"
    );
    for cut in 0..length {
        let verdict = acmod_load::inspect_bytes(&good[..cut]);
        if cut < tables.last_export_name_end {
            rejected(&format!("prefix of {cut} bytes"), &good[..cut]);
        } else {
            match verdict {
                Err(err) => {
                    code_of(&err, "acmod.module.mismatch");
                }
                Ok(summary) => assert_eq!(summary.exports.len(), 8, "prefix of {cut} bytes"),
            }
        }
    }
    // Single bit flips over the headers: each is the named rejection or
    // still reads the same seven exports — never an abort, a hang or a
    // different error.
    for at in (0..tables.pe + 400).step_by(7) {
        let mut bytes = good.clone();
        bytes[at] ^= 0x01;
        match acmod_load::inspect_bytes(&bytes) {
            Err(err) => {
                code_of(&err, "acmod.module.mismatch");
            }
            Ok(summary) => assert_eq!(summary.exports.len(), 8, "bit {at}"),
        }
    }
}

/// Publishing must never leave a receipt beside a module it does not
/// describe. The realistic failure is a rebuild over a module that another
/// process still has mapped: on Windows the module cannot be replaced. The
/// build then either succeeds or fails — and in BOTH cases the directory
/// holds one consistent pair afterwards: on failure the previous pair is
/// untouched and still loads.
#[test]
fn acmod_rebuild_over_a_mapped_module_keeps_one_consistent_pair() {
    let scratch = Scratch::new("republish");
    let first = build(COUNTER, &scratch);
    let first_bytes = std::fs::read(&first.module_path).unwrap();
    let mapped = acmod_load::LoadedModule::load(&first.module_path, &receipt(&first)).unwrap();

    // A different source, same stem: the same two product names.
    let second_source = COUNTER.replacen("var count int = 0", "var count int = 7", 1);
    let second = acmod::build(
        &second_source,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        scratch.path(),
        &[text_runtime()],
    );
    let on_disk = std::fs::read(&first.module_path).unwrap();
    match second {
        Ok(rebuilt) => {
            // The module was replaced: the mapped copy is the old image, the
            // published pair is the new one and verifies.
            assert_ne!(on_disk, first_bytes);
            acmod_load::verify(&receipt(&rebuilt), &on_disk).expect("the new pair verifies");
        }
        Err(error) => {
            let text = format!("{error:?}");
            assert!(text.contains("publish"), "{text}");
            assert!(text.contains("previous pair is kept"), "{text}");
            assert_eq!(on_disk, first_bytes, "the previous module is untouched");
            let kept: acmod_load::Receipt =
                acmod_load::parse_receipt(&std::fs::read_to_string(&first.receipt_path).unwrap())
                    .unwrap();
            acmod_load::verify(&kept, &on_disk).expect("the previous pair is whole");
            let mut left: Vec<String> = std::fs::read_dir(scratch.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            left.sort();
            assert_eq!(
                left,
                ["app.acmod.dll", "app.acmod.json"],
                "no leftover of the failed publish"
            );
        }
    }
    drop(mapped);
    // Unmapped, the same rebuild goes through.
    let rebuilt = acmod::build(
        &second_source,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        scratch.path(),
        &[text_runtime()],
    )
    .expect("rebuild once the module is unmapped");
    let on_disk = std::fs::read(&first.module_path).unwrap();
    acmod_load::verify(&receipt(&rebuilt), &on_disk).unwrap();
    let instance = Instance::open(&first.module_path, &receipt(&rebuilt));
    instance.call(&receipt(&rebuilt), "d___age_ev_init");
    assert_eq!(
        instance.count(&receipt(&rebuilt)),
        7,
        "the rebuilt module is the new source"
    );
}

/// An export whose address points back into the export directory is a
/// FORWARDER: loading it would resolve a dependency the import audit never
/// saw. It is refused even when the receipt's fingerprint matches the
/// crafted image.
#[test]
fn acmod_forwarded_export_is_refused_with_a_matching_fingerprint() {
    let scratch = Scratch::new("forwarder");
    let product = build(COUNTER, &scratch);
    let mut bytes = std::fs::read(&product.module_path).unwrap();
    let tables = PeTables::of(&bytes);
    // Address-table slot 0 -> inside the export directory.
    let inside = tables.export_rva + 0x10;
    bytes[tables.eat..tables.eat + 4].copy_from_slice(&inside.to_le_bytes());
    let mut crafted = acmod_load::parse_receipt(&product.receipt_json).unwrap();
    crafted.module_sha256 = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    let message = code_of(
        &acmod_load::verify(&crafted, &bytes).unwrap_err(),
        "acmod.module.mismatch",
    );
    assert!(message.contains("forwarder"), "{message}");
    // The unmodified image passes with its own receipt.
    acmod_load::verify(
        &receipt(&product),
        &std::fs::read(&product.module_path).unwrap(),
    )
    .unwrap();
}

/// The file offsets of the export tables of a PE32+ image, for the tests
/// that craft an image.
struct PeTables {
    pe: usize,
    export_rva: u32,
    export_dir: usize,
    eat: usize,
    /// File offset just past the last export name string: every shorter
    /// prefix of the image cuts a byte the export reader needs.
    last_export_name_end: usize,
}

impl PeTables {
    fn of(bytes: &[u8]) -> Self {
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let u32_at = |at: usize| {
            u16::from_le_bytes([bytes[at], bytes[at + 1]]) as u32
                | (u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]) as u32) << 16
        };
        let pe = u32_at(0x3C) as usize;
        assert_eq!(u16_at(pe + 24), 0x20B, "PE32+");
        let sections = pe + 24 + u16_at(pe + 20) as usize;
        let to_offset = |rva: u32| {
            for index in 0..u16_at(pe + 6) as usize {
                let section = sections + index * 40;
                let vaddr = u32_at(section + 12);
                let raw_size = u32_at(section + 16);
                let raw_ptr = u32_at(section + 20);
                if rva >= vaddr && rva < vaddr + raw_size.max(1) {
                    return (rva - vaddr + raw_ptr) as usize;
                }
            }
            panic!("rva {rva:#x} in no section");
        };
        let export_rva = u32_at(pe + 24 + 112);
        let export_dir = to_offset(export_rva);
        let names = u32_at(export_dir + 24) as usize;
        let name_table = to_offset(u32_at(export_dir + 32));
        let mut last_export_name_end = 0;
        for index in 0..names {
            let start = to_offset(u32_at(name_table + index * 4));
            let end = start + bytes[start..].iter().position(|&b| b == 0).unwrap() + 1;
            last_export_name_end = last_export_name_end.max(end);
        }
        Self {
            pe,
            export_rva,
            export_dir,
            eat: to_offset(u32_at(export_dir + 28)),
            last_export_name_end,
        }
    }
}

/// A model field without a scalar carrier is a build-time rejection that
/// NAMES the field; no module is produced for it. An oversized source is
/// refused the same way the exe lane refuses it.
#[test]
fn acmod_build_rejections_name_their_subject_and_leave_no_product() {
    let scratch = Scratch::new("str-field");
    let error = acmod::build(
        STR_FIELD,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string()],
        scratch.path(),
        &[text_runtime()],
    )
    .unwrap_err();
    let text = code_of(&error, "acmod.state.unsupported-carrier");
    assert!(text.contains("`t`") && text.contains("`str`"), "{text}");
    assert!(!scratch.path().join("app.acmod.dll").exists());

    let oversized = format!(
        "{COUNTER}{}",
        " ".repeat(ace_native::config::MAX_INPUT_BYTES)
    );
    let error = acmod::build(
        &oversized,
        "app.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string()],
        scratch.path(),
        &[text_runtime()],
    )
    .unwrap_err();
    code_of(&error, "input-size");
    let left = match std::fs::read_dir(scratch.path()) {
        Ok(entries) => entries.count(),
        // A build refused before it stages anything never creates the
        // output directory at all.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => panic!("read scratch: {e}"),
    };
    assert_eq!(left, 0, "a refused build leaves nothing behind");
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
/// module loads through it. It reads a legacy `widget` header the way the
/// production hosts do; a non-component source and a rejected header exit
/// non-zero and publish nothing.
#[test]
fn ac_native_build_module_publishes_a_loadable_module() {
    let scratch = Scratch::new("cli");
    let out = scratch.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let source = scratch.path().join("app.at");
    std::fs::write(&source, COUNTER).unwrap();
    let run = |file: &Path, extra: &[&str]| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_ac-native"));
        command
            .arg("build-module")
            .arg(file)
            .arg("--output")
            .arg(&out)
            .arg("--support-lib")
            .arg(text_runtime())
            .args(extra);
        command.output().expect("run ac-native")
    };

    let built = run(&source, &[]);
    assert!(
        built.status.success(),
        "build-module failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let mut left: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        ["app.acmod.dll", "app.acmod.json"],
        "the pair, nothing else"
    );
    let receipt =
        acmod_load::parse_receipt(&std::fs::read_to_string(out.join("app.acmod.json")).unwrap())
            .expect("receipt parses");
    drop(acmod_load::LoadedModule::load(&out.join("app.acmod.dll"), &receipt).expect("loads"));

    let bad = scratch.path().join("bad.at");
    std::fs::write(&bad, "fn main() { }").unwrap();
    let refused = run(&bad, &[]);
    assert!(
        !refused.status.success(),
        "a non-component source is a named build rejection"
    );
    assert!(!out.join("bad.acmod.dll").exists());

    let legacy = scratch.path().join("legacy.at");
    std::fs::write(
        &legacy,
        COUNTER.replacen("node Counter", "widget Counter", 1),
    )
    .unwrap();
    let accepted = run(&legacy, &[]);
    assert!(
        accepted.status.success(),
        "the product door reads a legacy `widget` header like the production hosts: {}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let strict = scratch.path().join("strict.at");
    std::fs::copy(&legacy, &strict).unwrap();
    let refused = run(&strict, &["--node-alias", "reject"]);
    assert!(
        !refused.status.success(),
        "`--node-alias reject` keeps the canonical-`node` reading"
    );
    assert!(!out.join("strict.acmod.dll").exists());
}

/// A text leaf returns a `Str` — two machine return values no host can call.
/// The build gives it a thunk `(out: i64, cap: i32) -> i32` that copies the
/// leaf's bytes into a host buffer: the length when it fits, `-length` when
/// it does not.
#[test]
fn acmod_text_thunk_copies_the_leaf_text_into_a_host_buffer() {
    let scratch = Scratch::new("text-thunk");
    let product = build(COUNTER, &scratch);
    let receipt = receipt(&product);
    let json: serde_json::Value = serde_json::from_str(&product.receipt_json).unwrap();
    let thunk = json["entries"][5]["thunk"].as_str().unwrap();
    assert_eq!(json["entries"][5]["kind"], "text");
    assert_eq!(thunk, "acmod.text.5.v1");
    assert!(
        receipt.symbols().contains(thunk),
        "the thunk is a receipt-named export"
    );
    // Only a text leaf carries a thunk.
    for entry in json["entries"].as_array().unwrap().iter().take(5) {
        assert!(entry["thunk"].is_null(), "{entry}");
    }

    let instance = Instance::open(&product.module_path, &receipt);
    let copy = |capacity: usize| -> (i32, Vec<u8>) {
        let mut buffer = vec![0xCCu8; capacity.max(1)];
        let symbol = instance._module.symbol(thunk).unwrap();
        // Safety: the thunk is a machine function with the frame the receipt
        // names for it, borrowed for `symbol`'s lifetime; the buffer is
        // writable for `capacity` bytes.
        let len = unsafe {
            let thunk: extern "C" fn(i64, i32) -> i32 = std::mem::transmute(symbol.address());
            thunk(buffer.as_mut_ptr() as i64, capacity as i32)
        };
        buffer.truncate(len.max(0) as usize);
        (len, buffer)
    };
    assert_eq!(copy(7), (7, b"Counter".to_vec()), "an exact-size buffer");
    assert_eq!(
        copy(64),
        (7, b"Counter".to_vec()),
        "a larger buffer, length returned"
    );
    assert_eq!(copy(6).0, -7, "a short buffer reports the length it needs");
    assert_eq!(copy(0).0, -7, "no room reports the length it needs");

    // A text leaf without a frame a thunk can call is refused at the build.
    let exports = acmod_load::inspect(&product.module_path).unwrap().exports;
    assert!(exports.iter().any(|name| name == thunk));
}

/// A stateless component (no `model`) still builds: init returns 0, seed
/// takes no parameters, and the one text leaf reaches the host through its
/// thunk. The strict AV admission keeps refusing it — only the module build
/// uses the stateless entry.
#[test]
fn acmod_stateless_component_builds_and_reads_its_text() {
    let scratch = Scratch::new("stateless");
    let source = "node Hello {
    view {
        text \"你好 Auto\"
    }
}
";
    // The strict admission still refuses it: the AV state face has nothing to observe.
    let strict = ace_core::source::age_component::compile_component_event_program(
        source,
        "app.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string()],
        None,
        true,
    )
    .err()
    .expect("the strict entry refuses a stateless component");
    assert!(format!("{strict:?}").contains("at least one"), "{strict:?}");

    let product = acmod::build(
        source,
        "app.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string()],
        scratch.path(),
        &[text_runtime()],
    )
    .expect("the module build admits it");
    assert!(product.cells.is_empty(), "no state cells");
    let receipt = receipt(&product);
    let kinds: Vec<&str> = product
        .entries
        .iter()
        .map(|entry| entry.kind.as_str())
        .collect();
    assert_eq!(kinds, ["init", "seed", "text"]);
    assert!(receipt.cell_symbols.is_empty(), "no state cells");
    let instance = Instance::open(&product.module_path, &receipt);
    let json: serde_json::Value = serde_json::from_str(&product.receipt_json).unwrap();
    let thunk = json["entries"][2]["thunk"].as_str().expect("the text thunk");
    let symbol = instance._module.symbol(thunk).unwrap();
    let mut buffer = vec![0u8; 64];
    // Safety: the thunk has the `(out, cap) -> len` frame the receipt names
    // for it; the buffer is writable for its length.
    let len = unsafe {
        let thunk: extern "C" fn(i64, i32) -> i32 = std::mem::transmute(symbol.address());
        thunk(buffer.as_mut_ptr() as i64, buffer.len() as i32)
    };
    assert_eq!(len, "你好 Auto".len() as i32, "the machine evaluated the literal");
    buffer.truncate(len as usize);
    assert_eq!(String::from_utf8(buffer).unwrap(), "你好 Auto");
}
