//! PLAN-1166: the package wiring under the fixed `ace-native` group.
//!
//! A component source with a `use` of a **package module** builds into the
//! state-root lane: the package lane binds the modules, the event derivation
//! runs over the bound entry component, and the module serves a state root.
//! The missing-member control keeps the package visibility surface intact.

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::PackageModuleInput;
use ace_native::{acmod, acmod_load};

const THEMES: &str = r#"
pub type Row {
    label Str
    n int
}

pub fn label() Str {
    return "Auto"
}
"#;

const ENTRY: &str = r#"
use themes.themes: label

node Demo {
    msg { Set }
    model {
        var name str = label()
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Set -> { .name = label() }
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

fn caps() -> Vec<String> {
    [
        "ac.runtime.text.v1",
        "json.value/1",
        ace_core::source::packages::PACKAGES_CAPABILITY,
    ]
    .iter()
    .map(|c| c.to_string())
    .collect()
}

fn units(entry_source: &str) -> Vec<PackageModuleInput> {
    vec![
        PackageModuleInput {
            package: "themes".to_string(),
            version: "0.1.0".to_string(),
            id: "themes".to_string(),
            source: THEMES.to_string(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: entry_source.to_string(),
            provider: None,
        },
    ]
}

struct Rooted {
    product: acmod::AcmodProduct,
    receipt: acmod_load::Receipt,
    module: Option<acmod_load::LoadedModule>,
}

impl Rooted {
    fn build(entry_source: &str, stem: &str) -> Result<Self, String> {
        let dir =
            std::env::temp_dir().join(format!("acmod-package-lane-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut libs = vec![std::path::PathBuf::from(runtime())];
        if let Ok(collections) = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB") {
            // A list-cell module links the in-process collections runtime.
            libs.push(std::path::PathBuf::from(collections));
        }
        let product = acmod::build_root_package(
            &units(entry_source),
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            &dir,
            &libs,
        )
        .map_err(|e| e.to_string())?;
        let receipt = acmod_load::parse_receipt(&product.receipt_json)
            .map_err(|e| format!("receipt: {e}"))?;
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .map_err(|e| format!("load: {e}"))?;
        Ok(Self {
            product,
            receipt,
            module: Some(module),
        })
    }

    fn root(&self) -> Vec<u64> {
        let state = self.receipt.state.as_ref().expect("root mode");
        vec![0u64; (state.size as usize).div_ceil(8)]
    }

    fn call(&self, symbol: &str, root: &mut Vec<u64>) -> i32 {
        let module = self.module.as_ref().expect("module");
        let s = module.symbol(symbol).expect("entry export");
        // Safety: the wrapper frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }

    fn read_name(&self, root: &mut Vec<u64>) -> Vec<u8> {
        self.read_cell(0, root)
    }

    /// One state cell's text, by receipt order.
    fn read_cell(&self, index: usize, root: &mut Vec<u64>) -> Vec<u8> {
        let module = self.module.as_ref().expect("module");
        let s = module
            .symbol(&self.receipt.cell_symbols[index])
            .expect("field entry");
        let mut buf = vec![0u8; 64];
        let mut status: i32 = 0;
        // Safety: `(i64, i64, i32, i64) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "field read status");
        assert!(written >= 0, "field read written {written}");
        buf.truncate(written as usize);
        buf
    }

    fn release(&self, root: &mut Vec<u64>) -> i32 {
        let module = self.module.as_ref().expect("module");
        let state = self.receipt.state.as_ref().expect("state");
        let s = module.symbol(&state.release_entry).expect("release");
        // Safety: `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }
}

impl Drop for Rooted {
    fn drop(&mut self) {
        drop(self.module.take());
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn a_use_component_builds_and_reads_its_package_value() {
    let rooted = Rooted::build(ENTRY, "pkg-app").unwrap_or_else(|e| panic!("{e}"));
    // The receipt publishes the package identity beside the entry digest.
    assert!(rooted
        .product
        .receipt_json
        .contains("\"entry\": \"app::app\""));
    assert!(rooted
        .product
        .receipt_json
        .contains("\"key\": \"themes::themes\""));
    let init = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init")
        .symbol
        .clone();
    let set = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "handler" && e.msg.as_deref() == Some("Set"))
        .expect("Set")
        .symbol
        .clone();
    let mut root = rooted.root();
    assert_eq!(rooted.call(&init, &mut root), 0);
    assert_eq!(rooted.read_name(&mut root), b"Auto");
    assert_eq!(rooted.call(&set, &mut root), 0);
    assert_eq!(rooted.read_name(&mut root), b"Auto");
    assert_eq!(rooted.release(&mut root), 0);
}

#[test]
fn a_missing_package_member_stays_a_named_rejection() {
    let broken = ENTRY.replace("label", "missing");
    let error = match Rooted::build(&broken, "pkg-broken") {
        Ok(_) => panic!("a missing member must be refused"),
        Err(error) => error,
    };
    assert!(
        error.contains("unknown declaration") || error.contains("missing"),
        "{error}"
    );
}

#[test]
fn a_second_instance_keeps_its_own_root() {
    let rooted = Rooted::build(ENTRY, "pkg-two").unwrap_or_else(|e| panic!("{e}"));
    let init = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init")
        .symbol
        .clone();
    let mut a = rooted.root();
    let mut b = rooted.root();
    assert_eq!(rooted.call(&init, &mut a), 0);
    assert_eq!(rooted.call(&init, &mut b), 0);
    assert_eq!(rooted.read_name(&mut a), b"Auto");
    assert_eq!(rooted.read_name(&mut b), b"Auto");
    assert_eq!(rooted.release(&mut a), 0);
    assert_eq!(
        rooted.read_name(&mut b),
        b"Auto",
        "the other root is untouched"
    );
    assert_eq!(rooted.release(&mut b), 0);
}


const RECORD_LIST_ENTRY: &str = r#"
use themes.themes: Row

node ListDemo {
    msg { Tick }
    model {
        var rows List<Row> = []
        var n int = 0
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Tick -> { .n = .n + 1 }
    }
}
"#;

/// D-1167-08: a package record list with an EMPTY initializer keeps its
/// element identity. The init writes a dynamic `[]`, so the cell's type must
/// come from the field's declaration — never from the assigned value.
#[test]
fn a_package_record_list_keeps_its_element_identity() {
    let dir = std::env::temp_dir().join(format!(
        "acmod-package-lane-{}-record-list",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let product = acmod::build_root_package(
        &units(RECORD_LIST_ENTRY),
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &dir,
        &[
            std::path::PathBuf::from(runtime()),
            std::path::PathBuf::from(
                std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB")
                    .expect("the in-process collections runtime"),
            ),
        ],
    )
    .unwrap_or_else(|e| panic!("record list package builds: {e}"));
    assert!(
        product
            .receipt_json
            .contains("\"elements\": {\"kind\": \"record\""),
        "the list cell declares record elements: {}",
        product.receipt_json
    );
    // The pair must load: a `dyn` element class is what the host refuses.
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let _ = std::fs::remove_dir_all(&dir);
}

/// PLAN-1097 T-03b（028 真语料）: the root/event lane merges two `on Msg`
/// blocks into one handler, and the second block's outbound message is only
/// visible AFTER that merge. The two hidden per-dispatch queues must be
/// appended once the handler set is final, or the send is refused for want
/// of a queue (`handler-outbound`) / the handler reads a cell that does not
/// exist.
const EVENT_QUEUE_ENTRY: &str = r#"
use themes.themes: label

node Demo {
    msg { Fired(str), Set }
    model {
        var name str = "seed"
        var picked str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Set -> { .picked = label() }
        .Set -> {
            .Fired(.name)
            ui.focus("name-input")
        }
    }
}
"#;

#[test]
fn an_event_lane_carries_outbound_and_focus_requests_from_merged_handlers() {
    let rooted = Rooted::build(EVENT_QUEUE_ENTRY, "event-queues").unwrap_or_else(|e| panic!("{e}"));
    let receipt = &rooted.product.receipt_json;
    assert!(
        receipt.contains("__age_p_hidden_outbound"),
        "the outbound queue is a model cell: {}{}",
        &receipt[receipt.find("\"cells\"").unwrap_or(0)..],
        rooted.product.entries.iter().map(|e| format!("{}:{}", e.kind.as_str(), e.msg.as_deref().unwrap_or(""))).collect::<Vec<_>>().join(",")
    );
    assert!(
        receipt.contains("__age_p_hidden_focus"),
        "the focus queue is a model cell"
    );
    // Both blocks run from ONE merged handler.
    let set_handlers = rooted
        .product
        .entries
        .iter()
        .filter(|e| e.kind.as_str() == "handler" && e.msg.as_deref() == Some("Set"))
        .count();
    assert_eq!(set_handlers, 1);
    let init = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init")
        .symbol
        .clone();
    let set = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "handler" && e.msg.as_deref() == Some("Set"))
        .expect("Set")
        .symbol
        .clone();
    let mut root = rooted.root();
    assert_eq!(rooted.call(&init, &mut root), 0);
    // The merged handler commits its queues with the rest of the fields.
    assert_eq!(rooted.call(&set, &mut root), 0);
    assert_eq!(rooted.read_cell(1, &mut root), b"Auto");
    assert_eq!(rooted.release(&mut root), 0);
}

/// PLAN-1097 T-03b（D-1097-16）: a record whose field is a nested list. The
/// field is the collections Cell image inside the record's mn layout — an
/// owned leaf beside the `Str` fields: built from a list literal, borrowed
/// for an element read, replaced by a whole-record move (the old node
/// drops, the new one transfers), and shared into a list node.
/// Reading such a record back OUT of a list is the separate element
/// bridge (D-1097-15 gap 2) and is deliberately not exercised here.
/// PLAN-1097 T-03b（D-1097-16）: a record whose field is a nested list. The
/// field is the collections Cell image inside the record's mn layout — an
/// owned leaf beside the `Str` fields: built from a list literal, read
/// through the checked reference copy, replaced by a whole-record move
/// (the old node drops, the new one transfers), and shared into a list
/// node. Reading such a record back OUT of a list is the separate element
/// bridge (D-1097-15 gap 2) and is deliberately not exercised here.
///
/// One dispatch: the root's deferred-free queue is sized per call from the
/// module's text leaves, and a REPEATED dispatch frees the previous
/// `picked` too (D-1097-17: the per-slot estimate has no slack for a
/// recycled text local).
const NESTED_LIST_ENTRY: &str = r#"
use themes.themes: label

type Tagged {
    name str
    tags List<str>
}

node Demo {
    msg { Set }
    model {
        var picked str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Set -> {
            let t Tagged = Tagged { name: "Auto", tags: ["a", "b"] }
            var u Tagged = Tagged { name: "Solar", tags: ["c"] }
            u = t.move
            .picked = u.tags[1]
            let rows List<Tagged> = []
            rows.push(Tagged { name: label(), tags: ["c"] })
            rows.push(u)
        }
    }
}
"#;

#[test]
fn a_record_field_holding_a_nested_list_builds_replaces_reads_and_shares() {
    let rooted = Rooted::build(NESTED_LIST_ENTRY, "nested-list").unwrap_or_else(|e| panic!("{e}"));
    let init = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init")
        .symbol
        .clone();
    let set = rooted
        .product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "handler" && e.msg.as_deref() == Some("Set"))
        .expect("Set")
        .symbol
        .clone();
    let mut root = rooted.root();
    assert_eq!(rooted.call(&init, &mut root), 0);
    // `u.tags[1]` is `b` after the move replaced `u`'s `["c"]`.
    assert_eq!(rooted.call(&set, &mut root), 0);
    assert_eq!(rooted.read_cell(0, &mut root), b"b");
    assert_eq!(rooted.release(&mut root), 0);
}

/// PLAN-1097 T-03b（D-1097-18）: a `Dyn`-typed local enters with the
/// resolver's entry placeholder (`dummy_expr_for_vt(VT::Dyn)` = `Const Nil` +
/// `DynPack`), not with the value it is later assigned. The stateful lane had
/// no `Nil` slot representation, so the first such local rejected the whole
/// function (`object/dynamic slot type … (Nil) is outside the mn data/owned
/// surface`).
///
/// 028-launcher's real shape: a page `command_palette` package-module function
/// that binds `json.parse(json.stringify(item))` — a `Dyn` local — and then
/// reads fields off it. Since PLAN-1097 T-03c the `json` value ops are served
/// in-module (Design 67 §4), so the whole module builds, links, loads and the
/// handler runs: the discriminating assertion is the build AND the dispatch.
/// Without the zero-Cell `Nil` slot the build stops at the slot instead
/// (`object/dynamic slot type … outside the mn data/owned surface`).
/// One dispatch: the root's deferred-free queue is sized per call (D-1097-17).
const DYN_LOCAL_ENTRY: &str = r#"
use palette.palette: palette_label

node Demo {
    msg { Set }
    model {
        var picked str = ""
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Set -> { .picked = palette_label() }
    }
}
"#;

const DYN_LOCAL_PACKAGE: &str = r#"
pub fn palette_label() Str {
    let record = json.parse(json.stringify("item"))
    let id str = if json.has_key(record, "id") { record.id } else { "" }
    return id + "Auto"
}
"#;

#[test]
fn a_dyn_local_enters_with_the_nil_placeholder_on_the_package_lane() {
    let dir = std::env::temp_dir().join(format!(
        "acmod-package-lane-{}-dyn-nil",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let units = vec![
        PackageModuleInput {
            package: "palette".to_string(),
            version: "0.1.0".to_string(),
            id: "palette".to_string(),
            source: DYN_LOCAL_PACKAGE.to_string(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: DYN_LOCAL_ENTRY.to_string(),
            provider: None,
        },
    ];
    let mut libs = vec![std::path::PathBuf::from(runtime())];
    // The `Dyn` value rides the list-cell (collections) surface.
    libs.push(std::path::PathBuf::from(
        std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB")
            .expect("the in-process collections runtime"),
    ));
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    )
    .unwrap_or_else(|e| panic!("a `Dyn` local's nil placeholder must lower: {e}"));
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let entry = |kind: &str, msg: Option<&str>| {
        let entry = product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("entry {kind} {msg:?}"));
        // Safety: the module is loaded and outlives the call.
        unsafe { module.symbol(&entry.symbol).expect("entry export").address() }
    };
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    // Safety: every wrapper frame here is `(i64) -> i32`.
    let call = |address: *const (), root: &mut Vec<u64>| unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(address);
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(call(entry("init", None), &mut root), 0, "init");
    assert_eq!(call(entry("handler", Some("Set")), &mut root), 0, "the handler runs");
    // The handler stored `"" + "Auto"`: the parsed object has no `id`.
    let picked = product
        .cells
        .iter()
        .position(|c| c.name == "picked")
        .expect("the `picked` cell");
    let field = module.symbol(&receipt.cell_symbols[picked]).expect("field entry");
    let mut out = [0u8; 16];
    let mut status: i32 = 0;
    // Safety: a field entry is `(root, out, cap, status) -> written`.
    let written = unsafe {
        let f: extern "C" fn(i64, *mut u8, i32, *mut i32) -> i32 =
            std::mem::transmute(field.address());
        f(
            root.as_mut_ptr() as i64,
            out.as_mut_ptr(),
            out.len() as i32,
            &mut status,
        )
    };
    assert_eq!(status, 0, "field read status");
    assert_eq!(&out[..written as usize], b"Auto");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 031-paint's `paint_color.px_node` shape, verbatim in its essentials: a
/// PACKAGE module fn whose parameter is a bare `List` and which reads one
/// element into an owned `str` local:
///
/// ```text
/// fn px_node(pxs List, i int) str {
///     var colr str = pxs[i]
///     ...
/// }
/// ```
///
/// A bare `List` gives the element type `Dyn`, so the read lowers to
/// `MirInstr::ListGet` — the arm that used to hand the element's raw bits
/// word to `def_element`, which only answers scalars and refused every text
/// element by name (`PLAN-1167 T-01b2: str/record list elements need the
/// owned-node bridge`). An owned `[]str` element takes the place path and
/// never reaches that arm, which is why the same read must be pinned HERE on
/// the package lane, with a `List` parameter.
const PX_NODE: &str = r##"
pub fn px_node(pxs List, i int) Str {
    var colr Str = pxs[i]
    return colr
}
"##;

const PX_ENTRY: &str = r##"
use px_nodes.px_nodes: px_node

node PaintProbe {
    msg { Hit }
    model {
        var picked str = ""
        var colors List = []
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Hit -> { .picked = px_node(.colors, 0) }
    }
}
"##;

/// D-1097-15 gap 2: the `ListGet` element read, on the package lane.
#[test]
fn a_dynamic_list_element_reads_into_an_owned_text_cell() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err() {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-px-node-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut libs = vec![std::path::PathBuf::from(runtime())];
    if let Ok(collections) = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB") {
        libs.push(std::path::PathBuf::from(collections));
    }
    let units = vec![
        PackageModuleInput {
            package: "px_nodes".to_string(),
            version: "0.1.0".to_string(),
            id: "px_nodes".to_string(),
            source: PX_NODE.to_string(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: PX_ENTRY.to_string(),
            provider: None,
        },
    ];
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    );
    let _ = std::fs::remove_dir_all(&dir);
    match product {
        Ok(_) => {}
        Err(error) => {
            let text = error.to_string();
            assert!(
                !text.contains("T-01b2"),
                "the list element read must not hit the owned-node bridge: {text}"
            );
            panic!("package px_node build failed: {text}");
        }
    }
}

/// PLAN-1190 (027 slice): helper functions taking and returning `Val` (`MirType::Dyn`)
/// cross the AC private ABI on the `I64` collections-handle carrier (including
/// returning a borrowed parameter without double-free), and typed `List<Row>`
/// boxes element-by-element into a `List` (`List<Dyn>`) parameter without
/// relaxing typed list rules.
const DYN_ABI_HELPER: &str = r##"
pub type Row {
    name str
    count int
}

pub fn pass_through(v Val) Val {
    return v
}

pub fn pick_first_name(rows List) Str {
    if rows.len() == 0 {
        return "empty"
    }
    let first Val = pass_through(rows[0])
    let row Row = first
    return row.name
}
"##;

const DYN_ABI_ENTRY: &str = r##"
use dyn_helper.dyn_helper: Row, pick_first_name

node DynAbiProbe {
    msg { Run }
    model {
        var rows List<Row> = [Row { name: "readme.md", count: 2 }]
        var picked str = ""
    }
    view {
        col {
            text .picked
        }
    }
    on {
        .Run -> {
            .picked = pick_first_name(.rows)
        }
    }
}
"##;

#[test]
fn plan1190_dyn_param_borrowed_return_and_list_boxing_run_on_ac() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB or ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-dyn-abi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let units = vec![
        PackageModuleInput {
            package: "dyn_helper".to_string(),
            version: "0.1.0".to_string(),
            id: "dyn_helper".to_string(),
            source: DYN_ABI_HELPER.to_string(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: DYN_ABI_ENTRY.to_string(),
            provider: None,
        },
    ];
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    )
    .expect("Dyn ABI + checked list boxing must build on the AC stateful lane");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let entry = |kind: &str, msg: Option<&str>| {
        let entry = product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("entry {kind} {msg:?}"));
        unsafe { loaded.symbol(&entry.symbol).expect("entry export").address() }
    };
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let call = |address: *const (), root: &mut Vec<u64>| unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(address);
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(call(entry("init", None), &mut root), 0, "init status");

    // Dispatch twice to verify borrowed Dyn return does not double-free or
    // corrupt the source `rows` list cell.
    let run_addr = entry("handler", Some("Run"));
    for round in 0..2 {
        assert_eq!(call(run_addr, &mut root), 0, "Run dispatch round {round}");
    }

    let picked_idx = product
        .cells
        .iter()
        .position(|c| c.name == "picked")
        .expect("picked cell");
    let picked = loaded
        .symbol(&receipt.cell_symbols[picked_idx])
        .expect("picked symbol");
    let mut out = [0u8; 64];
    let mut status: i32 = 0;
    let written = unsafe {
        let f: extern "C" fn(i64, *mut u8, i32, *mut i32) -> i32 =
            std::mem::transmute(picked.address());
        f(
            root.as_mut_ptr() as i64,
            out.as_mut_ptr(),
            out.len() as i32,
            &mut status,
        )
    };
    assert_eq!(status, 0, "picked read status");
    assert_eq!(&out[..written as usize], b"readme.md");

    let release = loaded.symbol(&state.release_entry).expect("release symbol");
    let _ = call(unsafe { release.address() }, &mut root);
    let _ = std::fs::remove_dir_all(&dir);
}

/// PLAN-1190 (T-04b): checked pure `f64` rounding primitive (`auto.math.round.v1`)
/// on the AGE package face — verifies midpoint away from zero, `-0.0` preservation,
/// full `f64` width (003 temperature conversion), and named rejection on wrong width
/// or wrong arity.
#[test]
fn plan1190_age_package_math_round_f64_contract_and_negative_controls() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err() {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB is not set");
        return;
    }
    let build = |src: &str, slug: &str| {
        let dir = std::env::temp_dir().join(format!("acmod-math-round-{slug}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let libs = vec![std::path::PathBuf::from(runtime())];
        let units = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: src.to_string(),
            provider: None,
        }];
        let res = acmod::build_root_package(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            &dir,
            &libs,
        );
        (dir, res)
    };

    // 1. Positive contract: entry-lambda `f64` payloads (matching 003-converter's
    // `input (value: .celsius) { oninput: () => { ... } }` shape) — midpoint away
    // from zero, `-0.0` preservation, and full `f64` temperature conversion.
    const POS: &str = r##"
widget ConvProbe {
    model {
        var x double = 0.0
        var c double = 0.0
        var f double = 32.0
        var out double = 0.0
    }
    view {
        col {
            input (value: .x) {
                oninput: () => { .out = math.round(.x) }
            }
            input (value: .c) {
                oninput: () => { .f = math.round((.c * 9.0 / 5.0 + 32.0) * 100.0) / 100.0 }
            }
            input (value: .f) {
                oninput: () => { .c = math.round((.f - 32.0) * 5.0 / 9.0 * 100.0) / 100.0 }
            }
        }
    }
}
"##;
    let (dir, product) = build(POS, "pos");
    let product = product.expect("AGE package math.round(f64) must build on AC");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let entry = |kind: &str, msg: Option<&str>| {
        let e = product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("entry {kind} {msg:?} in {:?}", product.entries));
        unsafe { loaded.symbol(&e.symbol).expect("entry").address() }
    };
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let init_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(entry("init", None));
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_rc, 0, "init");

    let read_cell = |name: &str, root: &[u64]| -> f64 {
        let idx = product
            .cells
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("cell {name}"));
        let sym = loaded.symbol(&receipt.cell_symbols[idx]).expect("cell sym");
        let mut word: u64 = 0;
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, *mut u64, i32, *mut i32) -> i32 =
                std::mem::transmute(sym.address());
            f(root.as_ptr() as i64, &mut word, 8, &mut status)
        };
        assert_eq!(status, 0);
        assert_eq!(written, 8);
        f64::from_bits(word)
    };
    let call_lambda = |msg: &str, x: f64, cell: &str, root: &mut [u64]| -> f64 {
        let rc = unsafe {
            let f: extern "C" fn(i64, i64) -> i32 = std::mem::transmute(entry("handler", Some(msg)));
            f(root.as_mut_ptr() as i64, x.to_bits() as i64)
        };
        assert_eq!(rc, 0, "{msg}({x})");
        read_cell(cell, root)
    };

    for (input, want) in [
        (2.5_f64, 3.0_f64),
        (-2.5_f64, -3.0_f64),
        (-0.25_f64, -0.0_f64),
        (0.25_f64, 0.0_f64),
        (0.5_f64, 1.0_f64),
        (-0.5_f64, -1.0_f64),
        (f64::from_bits(0x3fdfffffffffffff), 0.0_f64), // 0.5 - 2^-54
        (1e15 + 0.5, 1e15 + 1.0),
    ] {
        let got = call_lambda("__age_view_lambda_0", input, "out", &mut root);
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "AC math.round({input}) bit-exact mismatch: got={got} want={want}"
        );
        assert_eq!(
            got.to_bits(),
            input.round().to_bits(),
            "AC math.round({input}) matches f64::round"
        );
    }
    let f_val = call_lambda("__age_view_lambda_1", 36.6_f64, "f", &mut root);
    assert_eq!(f_val.to_bits(), 97.88_f64.to_bits(), "36.6 C -> 97.88 F");
    let c_val = call_lambda("__age_view_lambda_2", 98.6_f64, "c", &mut root);
    assert_eq!(c_val.to_bits(), 37.0_f64.to_bits(), "98.6 F -> 37.0 C");

    let release = loaded.symbol(&state.release_entry).expect("release");
    unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        let _ = f(root.as_mut_ptr() as i64);
    }
    let _ = std::fs::remove_dir_all(&dir);

    // 2. Negative controls: wrong width (f32 / int) and wrong arity (0 / 2) refused by name.
    for (slug, body, expect_sub) in [
        ("f32", "var f float = 1.5\n            .out = math.round(f)", "type-mismatch"),
        ("int", ".out = math.round(1 + 1)", "type-mismatch"),
        ("arity0", ".out = math.round()", "expects 1 argument(s), found 0"),
        ("arity2", ".out = math.round(.out, .out)", "expects 1 argument(s), found 2"),
    ] {
        let src = format!(
            "widget Bad {{\n    msg {{ Go }}\n    model {{ var out double = 0.0 }}\n    view {{ col {{ text \"x\" }} }}\n    on {{ .Go -> {{ {body} }} }}\n}}\n"
        );
        let (ndir, res) = build(&src, slug);
        let _ = std::fs::remove_dir_all(&ndir);
        let err = res.expect_err(&format!("{slug} must be rejected")).to_string();
        assert!(
            err.contains(expect_sub),
            "{slug}: expected `{expect_sub}`, got `{err}`"
        );
    }
}

/// PLAN-1190 (T-06, Design 69 r2): a 9-level recursive `TreeNode` (`children:
/// List<TreeNode>`) plus a wide sibling branch builds, initializes, executes,
/// and reads back every level's `id` and `children` length on the AC stateful
/// lane.
#[test]
fn plan1190_design69_recursive_treenode_nine_levels_and_readback_on_ac() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE runtime libs are not set");
        return;
    }
    const TREE_UTIL: &str = r##"
pub type TreeNode {
    id str
    label str
    children List<TreeNode>
}
"##;
    const TREE_PAGE: &str = r##"
use tree_util.tree_util: TreeNode

widget TreeProbe {
    msg { Count }
    model {
        var nodes List<TreeNode> = [
            { id: "n1", label: "L1", children: [
                { id: "n2", label: "L2", children: [
                    { id: "n3", label: "L3", children: [
                        { id: "n4", label: "L4", children: [
                            { id: "n5", label: "L5", children: [
                                { id: "n6", label: "L6", children: [
                                    { id: "n7", label: "L7", children: [
                                        { id: "n8", label: "L8", children: [
                                            { id: "n9", label: "L9", children: [] }
                                        ] }
                                    ] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] },
                { id: "sib1", label: "S1", children: [] },
                { id: "sib2", label: "S2", children: [] }
            ] }
        ]
        var count int = 0
    }
    view { col { text "tree" } }
    on {
        .Count -> { .count = .nodes.len() }
    }
}
"##;
    let dir = std::env::temp_dir().join(format!("acmod-design69-tree-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let units = vec![
        PackageModuleInput {
            package: "tree_util".into(),
            version: "0.1.0".into(),
            id: "tree_util".into(),
            source: TREE_UTIL.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: TREE_PAGE.into(),
            provider: None,
        },
    ];
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    )
    .expect("9-level recursive TreeNode must build on AC");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let open_rc = unsafe {
        let f: extern "C" fn(i64, i64) -> i32 =
            std::mem::transmute(loaded.symbol(&state.open_entry).unwrap().address());
        f(root.as_mut_ptr() as i64, state.size as i64)
    };
    assert_eq!(open_rc, 0, "state root open");
    let init_entry = product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init");
    let init_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&init_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_rc, 0, "recursive TreeNode init must return 0");

    // Read back `nodes` via receipt's list len & elem frames and parse the JSON
    // `children` payload to verify all 9 levels + wide siblings independently.
    let nodes_idx = product
        .cells
        .iter()
        .position(|c| c.name == "nodes")
        .expect("nodes cell index");
    let raw: serde_json::Value = serde_json::from_str(&product.receipt_json).unwrap();
    let nodes_cell = &raw["cells"].as_array().unwrap()[nodes_idx];
    let len_sym = &receipt.cell_symbols[nodes_idx];
    let elem_sym = nodes_cell["element_entry"].as_str().expect("element_entry");
    let record_size = nodes_cell["elements"]["record_size"].as_u64().unwrap() as usize;
    let mut len: i32 = 0;
    let mut status: i32 = 0;
    let len_written = unsafe {
        let f: extern "C" fn(i64, *mut i32, i32, *mut i32) -> i32 =
            std::mem::transmute(loaded.symbol(len_sym).unwrap().address());
        f(root.as_mut_ptr() as i64, &mut len, 4, &mut status)
    };
    assert_eq!(status, 0, "list len status");
    assert_eq!(len_written, 4, "list len written bytes");
    assert_eq!(len, 1, "top-level nodes length");

    let elem_fn: extern "C" fn(i64, i32, *mut u8, i32, *mut i32) -> i32 =
        unsafe { std::mem::transmute(loaded.symbol(elem_sym).unwrap().address()) };
    let needed = elem_fn(root.as_mut_ptr() as i64, 0, std::ptr::null_mut(), 0, &mut status);
    assert_eq!(status, 0, "elem probe status (needed={needed})");
    assert!(needed < 0, "elem probe should report -needed bytes, got {needed}");
    let mut buf = vec![0u8; (-needed) as usize];
    let written = elem_fn(
        root.as_mut_ptr() as i64,
        0,
        buf.as_mut_ptr(),
        buf.len() as i32,
        &mut status,
    );
    assert_eq!(status, 0, "elem read status");
    assert_eq!(written as usize, buf.len());

    // Skip fixed record image, then read (u32 len, bytes) for id, label, children JSON.
    let mut cur = record_size;
    let mut next_chunk = || -> Vec<u8> {
        let n = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap()) as usize;
        cur += 4;
        let out = buf[cur..cur + n].to_vec();
        cur += n;
        out
    };
    assert_eq!(String::from_utf8(next_chunk()).unwrap(), "n1");
    assert_eq!(String::from_utf8(next_chunk()).unwrap(), "L1");
    let children_json = String::from_utf8(next_chunk()).unwrap();
    let children: serde_json::Value = serde_json::from_str(&children_json)
        .unwrap_or_else(|e| panic!("invalid children JSON `{children_json}`: {e}"));
    let arr = children.as_array().expect("children array");
    assert_eq!(arr.len(), 3, "n1 has 3 children (n2, sib1, sib2)");
    assert_eq!(arr[1]["id"].as_str(), Some("sib1"));
    assert_eq!(arr[2]["id"].as_str(), Some("sib2"));
    // Walk down n2 -> n3 -> ... -> n9 and verify every level's id and children len.
    let mut cur_node = &arr[0];
    for level in 2..=9 {
        let want_id = format!("n{level}");
        assert_eq!(cur_node["id"].as_str(), Some(want_id.as_str()));
        let kids = cur_node["children"].as_array().expect("kids array");
        if level < 9 {
            assert_eq!(kids.len(), 1, "level {level} should have 1 child");
            cur_node = &kids[0];
        } else {
            assert_eq!(kids.len(), 0, "level 9 leaf should have 0 children");
        }
    }

    let release = loaded.symbol(&state.release_entry).expect("release");
    unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        let _ = f(root.as_mut_ptr() as i64);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan1190_026_mutable_view_data_schema_columns_on_ac() {
    let dir = std::env::temp_dir().join(format!(
        "ace-acmod-p1190-026-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = r#"
fn copy_rows(rows List) List {
    var out List = []
    for r in rows {
        out.push(r)
    }
    return out
}

fn sum_ids(rows List) int {
    var total int = 0
    for r in rows {
        total = total + r.id
    }
    return total
}

widget App {
    model {
        schemaColumns List = []
        schemaIndexes = []
        initialCustomers List = []
        customers = [
            { id: 1, col1: "Alfreds", col2: "Berlin" }
        ]
        categories = [
            { id: 10, col1: "Beverages", col2: "Drinks" }
        ]
        dirtyCount int = 0
        idSum int = 0
    }
    msg { Init, SelectTable(str), SaveNewRow, CheckSum }
    on {
        .Init -> {
            .initialCustomers = copy_rows(.customers)
            .SelectTable("customers")
        }
        .SelectTable(tbl) -> {
            if tbl == "customers" {
                .schemaColumns = [
                    { cid: 0, name: "id", pk: "PK" },
                    { cid: 1, name: "company", pk: "-" }
                ]
                .schemaIndexes = [
                    { name: "pk_customers", cols: "id" }
                ]
            }
            if tbl == "products" {
                .schemaColumns = [
                    { cid: 0, name: "id", pk: "PK" }
                ]
                .schemaIndexes = []
            }
        }
        .SaveNewRow -> {
            .customers.push({ id: 2, col1: "Acme", col2: "Shanghai" })
            .dirtyCount = .dirtyCount + 1
        }
        .CheckSum -> {
            var src List = []
            src = .categories
            .idSum = sum_ids(.customers) + sum_ids(src)
        }
    }
    view {
        col {
            text .dirtyCount {}
            text .idSum {}
            for i, c in .schemaColumns {
                text c.name {}
            }
            for i, idx in .schemaIndexes {
                text idx.name {}
            }
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        id: "app".into(),
        version: "1.0.0".into(),
        source: app.into(),
        provider: None,
    }];
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    )
    .expect("026 mutable view_data list must build on AC");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let open_rc = unsafe {
        let f: extern "C" fn(i64, i64) -> i32 =
            std::mem::transmute(loaded.symbol(&state.open_entry).unwrap().address());
        f(root.as_mut_ptr() as i64, state.size as i64)
    };
    assert_eq!(open_rc, 0);
    let init_entry = product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init");
    let init_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&init_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_rc, 0);
    let save_entry = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("SaveNewRow"))
        .expect("SaveNewRow");
    let save_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&save_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(save_rc, 0);
    let init_msg = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Init"))
        .expect("Init handler");
    let init_msg_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&init_msg.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_msg_rc, 0);
    let check_entry = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("CheckSum"))
        .expect("CheckSum");
    let check_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&check_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(check_rc, 0);
    let sum_idx = product
        .cells
        .iter()
        .position(|c| c.name == "idSum")
        .expect("idSum cell");
    let mut id_sum: i32 = 0;
    let mut status: i32 = 0;
    let read_rc = unsafe {
        let f: extern "C" fn(i64, *mut i32, i32, *mut i32) -> i32 =
            std::mem::transmute(loaded.symbol(&receipt.cell_symbols[sum_idx]).unwrap().address());
        f(root.as_mut_ptr() as i64, &mut id_sum, 4, &mut status)
    };
    assert_eq!(status, 0);
    assert_eq!(read_rc, 4);
    assert_eq!(id_sum, 13, "1 + 2 (customers) + 10 (categories)");
    let release = loaded.symbol(&state.release_entry).expect("release");
    unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        let _ = f(root.as_mut_ptr() as i64);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// Keep unrelated test targets buildable in a single-repository checkout.
// A configured root or a checked-out sibling is authoritative, even on error.
fn dock_layout_model_041() -> String {
    let root = std::env::var_os("AUTO_UI_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let sibling = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../auto-ui");
            if sibling.is_dir() {
                sibling
            } else {
                std::path::PathBuf::from("D:/autostack/auto-ui")
            }
        });
    let path = root.join("packages/dock-layout/layout_model.at");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("required dock model {}: {e}", path.display()))
}

const DOCK_PROBE_ENTRY_041: &str = r##"
use dock_layout.layout_model: dock_apply, dock_group_for, dock_validate_layout

node DockProbe041 {
    msg { RunValidate, RunLeft, RunApply, RunRestore, RunInitTree }
    model {
        var dock_default str = "{\"version\":1,\"root\":\"workspace\",\"nodes\":[{\"id\":\"workspace\",\"kind\":\"split\",\"axis\":\"horizontal\",\"children\":[\"files\",\"documents\"],\"weights\":[2000,8000]},{\"id\":\"files\",\"kind\":\"tabs\",\"panels\":[\"explorer\"],\"active\":\"explorer\"},{\"id\":\"documents\",\"kind\":\"tabs\",\"panels\":[\"editor\"],\"active\":\"editor\"}],\"hidden\":[\"console\"]}"
        var dock_layout_data str = "{\"version\":1,\"root\":\"workspace\",\"nodes\":[{\"id\":\"workspace\",\"kind\":\"split\",\"axis\":\"horizontal\",\"children\":[\"files\",\"documents\"],\"weights\":[2000,8000]},{\"id\":\"files\",\"kind\":\"tabs\",\"panels\":[\"explorer\"],\"active\":\"explorer\"},{\"id\":\"documents\",\"kind\":\"tabs\",\"panels\":[\"editor\"],\"active\":\"editor\"}],\"hidden\":[\"console\"]}"
        var dock_panels List = [
            {id: "explorer", title: "Files", slotName: "panel-explorer", closable: true, minWidth: 168, minHeight: 120},
            {id: "editor", title: "Editor", slotName: "panel-editor", closable: false, minWidth: 260, minHeight: 150},
            {id: "console", title: "Console", slotName: "panel-console", closable: true, minWidth: 200, minHeight: 140}
        ]
        var tree_nodes List = []
        var out_valid str = "unset"
        var out_group str = ""
        var out_applied str = ""
        var out_restored str = ""
        var out_tree_len int = 0
    }
    view {
        col {
            text .out_valid
        }
    }
    on {
        .RunValidate -> {
            .out_valid = dock_validate_layout(.dock_layout_data, .dock_panels)
        }
        .RunLeft -> {
            let current = json.parse(.dock_layout_data)
            .out_group = dock_group_for(current.nodes, "editor")
        }
        .RunApply -> {
            let cmd = {type: "move", panelId: "console", targetGroupId: "documents", placement: "bottom"}
            .out_applied = dock_apply(.dock_layout_data, .dock_default, .dock_panels, cmd)
        }
        .RunRestore -> {
            let cmd = {type: "restore", panelId: "console"}
            .out_restored = dock_apply(.dock_layout_data, .dock_default, .dock_panels, cmd)
        }
        .RunInitTree -> {
            .tree_nodes = json.parse("[{\"id\":\"src\",\"label\":\"src\",\"children\":[]}]")
            .out_tree_len = .tree_nodes.len()
        }
    }
}
"##;

#[test]
fn plan1217_dock_probe_and_041_dynamic_surface_run_on_ac() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB or ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-dock-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let units = vec![
        PackageModuleInput {
            package: "dock_layout".to_string(),
            version: "0.1.0".to_string(),
            id: "layout_model".to_string(),
            source: dock_layout_model_041()
                .replace("use auto.json\r\n", "")
                .replace("use auto.json\n", "")
                .replace(") str {", ") Str {"),
            provider: None,
        },
        PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: DOCK_PROBE_ENTRY_041.to_string(),
            provider: None,
        },
    ];
    let dock_caps = caps();
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &dock_caps,
        &dir,
        &libs,
    )
    .expect("041 dock_probe must build on AC");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let open_rc = unsafe {
        let f: extern "C" fn(i64, i64) -> i32 =
            std::mem::transmute(loaded.symbol(&state.open_entry).unwrap().address());
        f(root.as_mut_ptr() as i64, state.size as i64)
    };
    assert_eq!(open_rc, 0);
    let init_entry = product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init");
    let init_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&init_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_rc, 0);

    let mut statuses = Vec::new();
    for msg in ["RunInitTree", "RunValidate", "RunLeft", "RunApply", "RunRestore"] {
        let entry = product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("missing entry {msg}"));
        let rc = unsafe {
            let f: extern "C" fn(i64) -> i32 =
                std::mem::transmute(loaded.symbol(&entry.symbol).unwrap().address());
            f(root.as_mut_ptr() as i64)
        };
        statuses.push((msg, rc));
    }
    assert_eq!(
        statuses,
        vec![
            ("RunInitTree", 0),
            ("RunValidate", 0),
            ("RunLeft", 0),
            ("RunApply", 0),
            ("RunRestore", 0),
        ],
        "all dock_probe actions must succeed"
    );

    let mut read_str = |name: &str| -> String {
        let idx = product
            .cells
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("cell {name}"));
        let mut out = vec![0u8; 4096];
        let mut status: i32 = 0;
        let n = unsafe {
            let f: extern "C" fn(i64, *mut u8, i32, *mut i32) -> i32 = std::mem::transmute(
                loaded.symbol(&receipt.cell_symbols[idx]).unwrap().address(),
            );
            f(
                root.as_mut_ptr() as i64,
                out.as_mut_ptr(),
                out.len() as i32,
                &mut status,
            )
        };
        assert_eq!(status, 0, "cell {name} status");
        String::from_utf8_lossy(&out[..n as usize]).into_owned()
    };
    assert_eq!(read_str("out_valid"), "");
    assert_eq!(read_str("out_group"), "documents");
    let applied = read_str("out_applied");
    assert!(!applied.is_empty(), "dock_apply move must return candidate");
    assert!(applied.contains("\"console\""), "applied layout must include console: {applied}");
    let restored = read_str("out_restored");
    assert!(!restored.is_empty(), "dock_apply restore must return candidate");
    assert!(restored.contains("\"console\""), "restored layout must include console: {restored}");
    assert!(restored.contains("\"hidden\":[]"), "restored layout must clear hidden: {restored}");
    let tree_len_idx = product
        .cells
        .iter()
        .position(|c| c.name == "out_tree_len")
        .expect("out_tree_len cell");
    let mut tree_len_bytes = [0u8; 4];
    let mut tree_len_status: i32 = 0;
    let _ = unsafe {
        let f: extern "C" fn(i64, *mut u8, i32, *mut i32) -> i32 = std::mem::transmute(
            loaded
                .symbol(&receipt.cell_symbols[tree_len_idx])
                .unwrap()
                .address(),
        );
        f(
            root.as_mut_ptr() as i64,
            tree_len_bytes.as_mut_ptr(),
            4,
            &mut tree_len_status,
        )
    };
    assert_eq!(tree_len_status, 0);
    assert_eq!(i32::from_le_bytes(tree_len_bytes), 1);

    let release = loaded.symbol(&state.release_entry).expect("release");
    unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        let _ = f(root.as_mut_ptr() as i64);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan1217_dynamic_negative_controls_keep_strict_status_codes() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB or ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-dyn-neg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let src = r#"
node DynNeg {
    msg { MissingKey, TypeMismatch, CycleDepth }
    model {
        var out str = "seed"
    }
    view {
        col {
            text .out
        }
    }
    on {
        .MissingKey -> {
            let obj = json.parse("{\"a\":1}")
            .out = obj.missing
        }
        .TypeMismatch -> {
            let obj = json.parse("{\"a\":123}")
            .out = obj.a
        }
        .CycleDepth -> {
            var depth int = 0
            var s str = "1"
            while depth < 300 {
                s = "{\"v\":" + s + "}"
                depth = depth + 1
            }
            let parsed = json.parse(s)
            .out = json.stringify(parsed)
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "1.0.0".to_string(),
        id: "app".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &dir,
        &libs,
    )
    .expect("DynNeg must build");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let open_rc = unsafe {
        let f: extern "C" fn(i64, i64) -> i32 =
            std::mem::transmute(loaded.symbol(&state.open_entry).unwrap().address());
        f(root.as_mut_ptr() as i64, state.size as i64)
    };
    assert_eq!(open_rc, 0);

    let mut call = |msg: &str| -> i32 {
        let entry = product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("missing {msg}"));
        unsafe {
            let f: extern "C" fn(i64) -> i32 =
                std::mem::transmute(loaded.symbol(&entry.symbol).unwrap().address());
            f(root.as_mut_ptr() as i64)
        }
    };
    assert_eq!(call("MissingKey"), -1029, "OBJECT_MISSING must trap");
    assert_eq!(call("TypeMismatch"), -1019, "DYN_TYPE must trap");
    assert!(call("CycleDepth") < 0, "over-depth JSON must reject cleanly");

    let release = loaded.symbol(&state.release_entry).expect("release");
    unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        let _ = f(root.as_mut_ptr() as i64);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan1225_try_store_call_preserves_widget_list_state_and_releases_cleanly() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB or ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-p1225-try-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let mut msgs = Vec::new();
    let mut handlers = Vec::new();
    for i in 0..14 {
        msgs.push(format!("M{i}"));
        handlers.push(format!("        .M{i} -> {{ .err = \"m{i}\" }}"));
    }
    let src = format!(
        r#"widget App {{
    msg {{
        Run,
        Helper,
        {msgs}
    }}
    model {{
        var count_text str = "0"
        var photos []str = []
        var err str = ""
    }}
    view {{
        col {{
            text .count_text {{}}
            text .err {{}}
            button "Run" (onclick: .Run) {{}}
        }}
    }}
    on {{
        .Run -> {{
            .photos.push("a.png")
            try {{
                .Helper()
            }} catch {{
                .err = "failed"
            }}
        }}
        .Helper -> {{
            .count_text = "1"
        }}
{handlers}
    }}
}}
"#,
        msgs = msgs.join(", "),
        handlers = handlers.join("\n"),
    );
    let units = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "1.0.0".to_string(),
        id: "app".to_string(),
        source: src,
        provider: None,
    }];
    let product = acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &dir,
        &libs,
    )
    .expect("try/catch store_call widget must pass mir_verify and build acmod");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load");
    let state = receipt.state.as_ref().expect("root mode");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    let open_rc = unsafe {
        let f: extern "C" fn(i64, i64) -> i32 =
            std::mem::transmute(loaded.symbol(&state.open_entry).unwrap().address());
        f(root.as_mut_ptr() as i64, state.size as i64)
    };
    assert_eq!(open_rc, 0);

    let init_entry = product
        .entries
        .iter()
        .find(|e| e.kind.as_str() == "init")
        .expect("init entry");
    let init_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&init_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(init_rc, 0, "init must succeed");

    let run_entry = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Run"))
        .expect("Run entry");
    let run_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(loaded.symbol(&run_entry.symbol).unwrap().address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(run_rc, 0, "Run handler must succeed");

    let cell_sym = loaded.symbol(&receipt.cell_symbols[0]).expect("cell 0");
    let mut buf = vec![0u8; 64];
    let mut status: i32 = 0;
    let written = unsafe {
        let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(cell_sym.address());
        f(
            root.as_mut_ptr() as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i32,
            &mut status as *mut i32 as i64,
        )
    };
    assert_eq!(status, 0);
    assert_eq!(
        std::str::from_utf8(&buf[..written as usize]).unwrap(),
        "1",
        ".Helper() inside try must update count to 1"
    );

    let release = loaded.symbol(&state.release_entry).expect("release");
    let rel_rc = unsafe {
        let f: extern "C" fn(i64) -> i32 = std::mem::transmute(release.address());
        f(root.as_mut_ptr() as i64)
    };
    assert_eq!(rel_rc, 0, "release() must succeed cleanly with zero leak");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan1225_user_local_moved_before_read_still_rejected_by_mir_verify() {
    if std::env::var("ACE_TEXT_RUNTIME_LIB").is_err()
        || std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").is_err()
    {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB or ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB is not set");
        return;
    }
    let dir = std::env::temp_dir().join(format!("acmod-p1225-neg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let libs = vec![
        std::path::PathBuf::from(runtime()),
        std::path::PathBuf::from(
            std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").expect("collections lib"),
        ),
    ];
    let src = r#"type Item {
    name Str
    code int
}

widget App {
    msg { Run }
    model {
        var count int = 0
        var err str = ""
    }
    view {
        col {
            text .err {}
            button "Run" (onclick: .Run) {}
        }
    }
    on {
        .Run -> {
            try {
                let x Item = Item { name: "a", code: 1 }
                let y Item = x.move
                .count = y.code + x.code
            } catch {
                .err = "failed"
            }
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "1.0.0".to_string(),
        id: "app".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    let err = match acmod::build_root_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &dir,
        &libs,
    ) {
        Ok(_) => panic!("user local read after .move inside try must still be rejected"),
        Err(e) => e.to_string(),
    };
    assert!(
        err.contains("mir.use-after-move") || err.contains("use-after-move"),
        "expected mir.use-after-move, got: {err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
