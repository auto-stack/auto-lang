//! PLAN-1191 F5 + G2/G3 package-lane receipt & root-component identity tests:
//! - F5: package-lane `ac.mod/1` receipts record `root_component` (`name` +
//!   entry-module byte span + 1-based `line`/`col`), and `acmod_load` verifies
//!   that identity against the actual entry source while staying compatible
//!   with legacy receipts that omit `root_component`.
//! - G2 8-unit checked package (`fixtures_plan1100/*`) builds as a state-root
//!   AC module, records `Game` + exact source span, and runs G2-06/09 root
//!   state machine + HUD thunks on x86_64 machine code.
//! - D-1104-G2-AC-02 / D-1105-G3-AC-02: `body_foreign` (`emit`) handlers are
//!   explicitly recorded in `absent_handlers` with their named reason.
//!
//! Uses prebuilt `ACE_TEXT_RUNTIME_LIB` (no compilation inside tests).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::PackageModuleInput;
use ace_native::{acmod, acmod_load};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const G2_MAIN: &str = include_str!("../../av/tests/fixtures_plan1100/main.at");
const G2_HERO: &str = include_str!("../../av/tests/fixtures_plan1100/hero.at");
const G2_SHARD: &str = include_str!("../../av/tests/fixtures_plan1100/shard.at");
const G2_CRAWLER: &str = include_str!("../../av/tests/fixtures_plan1100/crawler.at");
const G2_GATE: &str = include_str!("../../av/tests/fixtures_plan1100/gate.at");
const G2_BRINK: &str = include_str!("../../av/tests/fixtures_plan1100/brink.at");
const G2_RESOURCES: &str = include_str!("../../av/tests/fixtures_plan1100/resources.at");
const G2_TEXTKIT: &str = include_str!("../../av/tests/fixtures_plan1100/textkit.at");
const SHARD_EMIT: &str = include_str!("fixtures/plan1104_ac/shard_emit.at");

const G3_MAIN: &str = include_str!("../../av/tests/fixtures_plan1101/main.at");
const G3_PLAYER: &str = include_str!("../../av/tests/fixtures_plan1101/player.at");
const G3_COIN: &str = include_str!("../../av/tests/fixtures_plan1101/coin.at");
const G3_BOUNDARY: &str = include_str!("../../av/tests/fixtures_plan1101/boundary.at");
const G3_HUDMAP: &str = include_str!("../../av/tests/fixtures_plan1101/hudmap.at");
const COIN_EMIT: &str = include_str!("fixtures/plan1105_ac/coin_emit.at");

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1191f5-{tag}-{}-{seq}", std::process::id()));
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

fn text_runtime() -> PathBuf {
    PathBuf::from(std::env::var_os("ACE_TEXT_RUNTIME_LIB").expect(
        "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)",
    ))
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

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".to_string(),
        version: "1.0.0".to_string(),
        id: id.to_string(),
        source: source.to_string(),
        provider: None,
    }
}

fn g2_closure() -> Vec<PackageModuleInput> {
    vec![
        unit("main", G2_MAIN),
        unit("hero", G2_HERO),
        unit("shard", G2_SHARD),
        unit("crawler", G2_CRAWLER),
        unit("gate", G2_GATE),
        unit("brink", G2_BRINK),
        unit("resources", G2_RESOURCES),
        unit("textkit", G2_TEXTKIT),
    ]
}

fn g3_closure() -> Vec<PackageModuleInput> {
    vec![
        unit("main", G3_MAIN),
        unit("player", G3_PLAYER),
        unit("coin", G3_COIN),
        unit("boundary", G3_BOUNDARY),
        unit("hudmap", G3_HUDMAP),
    ]
}

fn build(
    scratch: &Scratch,
    units: &[PackageModuleInput],
    node: Option<&str>,
) -> Result<acmod::AcmodProduct, String> {
    acmod::build_root_package_with_node(
        units,
        "app::main",
        node,
        LegacyWidgetAlias::Reject,
        &caps(),
        scratch.path(),
        &[text_runtime()],
        None,
    )
    .map_err(|e| format!("{e:?}"))
}

fn root_json(product: &acmod::AcmodProduct) -> serde_json::Value {
    let json: serde_json::Value =
        serde_json::from_str(&product.receipt_json).expect("receipt json");
    json["root_component"].clone()
}

fn call_state(module: &acmod_load::LoadedModule, symbol: &str, root: &mut [u64]) -> i32 {
    unsafe {
        let f: extern "C" fn(i64) -> i32 =
            std::mem::transmute(module.symbol(symbol).expect("state export").address());
        f(root.as_mut_ptr() as i64)
    }
}

fn call_handler(
    module: &acmod_load::LoadedModule,
    symbol: &str,
    root: &mut [u64],
    payload: i32,
) -> i32 {
    unsafe {
        let f: extern "C" fn(i64, i32) -> i32 =
            std::mem::transmute(module.symbol(symbol).expect("handler export").address());
        f(root.as_mut_ptr() as i64, payload)
    }
}

fn read_cell_i32(module: &acmod_load::LoadedModule, symbol: &str, root: &[u64]) -> i32 {
    let mut buf = [0u8; 8];
    let mut status = 0i32;
    let written = unsafe {
        let f: extern "C" fn(i64, i64, i32, i64) -> i32 =
            std::mem::transmute(module.symbol(symbol).expect("cell export").address());
        f(
            root.as_ptr() as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i32,
            &mut status as *mut i32 as i64,
        )
    };
    assert_eq!(status, 0);
    assert!(written >= 4);
    i32::from_ne_bytes(buf[..4].try_into().unwrap())
}

fn read_text(module: &acmod_load::LoadedModule, thunk: &str, root: &[u64]) -> String {
    let mut buf = [0u8; 64];
    let written = unsafe {
        let f: extern "C" fn(i64, i64, i32) -> i32 =
            std::mem::transmute(module.symbol(thunk).expect("text thunk").address());
        f(
            root.as_ptr() as i64,
            buf.as_mut_ptr() as i64,
            buf.len() as i32,
        )
    };
    assert!(written >= 0, "thunk returned error {written}");
    String::from_utf8(buf[..written as usize].to_vec()).expect("utf8 text")
}

/// V-01 · 2D 8-unit checked package (`fixtures_plan1100/*`) builds as a
/// state-root AC module, binds `Game` in `root_component`, and runs the G2-06
/// / G2-09 root state machine & HUD thunks on x86_64 machine code.
#[test]
fn g2_8unit_checked_package_builds_runs_and_verifies_root_component() {
    let scratch = Scratch::new("g2-pkg");
    let units = g2_closure();
    let product = build(&scratch, &units, Some("Game")).expect("8-unit G2 package builds");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses");
    let root_meta = receipt
        .root_component
        .as_ref()
        .expect("G2 package receipt carries root_component");
    assert_eq!(root_meta.name, "Game");
    assert_eq!(&G2_MAIN[root_meta.start..root_meta.end], "node Game");

    let sources: Vec<(String, &str)> = units
        .iter()
        .map(|u| (format!("app::{}", u.id), u.source.as_str()))
        .collect();
    receipt
        .verify_package_root("app::main", Some("Game"), &sources)
        .expect("G2 package sources and root component verify");

    let loaded = acmod_load::LoadedModule::load(&product.module_path, &receipt)
        .expect("G2 state-root DLL loads");
    let state = receipt.state.as_ref().expect("root state");
    let mut root = vec![0u64; (state.size as usize).div_ceil(8)];
    assert_eq!(call_state(&loaded, &state.open_entry, &mut root), 0);
    let init = product
        .entries
        .iter()
        .find(|e| e.kind == acmod::AcmodEntryKind::Init)
        .expect("init entry");
    assert_eq!(call_state(&loaded, &init.symbol, &mut root), 0);

    let got = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Got"))
        .expect("Got handler");
    let reached = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Reached"))
        .expect("Reached handler");
    let texts: Vec<&str> = product
        .entries
        .iter()
        .filter_map(|e| e.thunk.as_deref())
        .collect();
    assert_eq!(texts.len(), 2, "2 HUD text leaves");
    assert_eq!(read_text(&loaded, texts[0], &root), "0");
    assert_eq!(read_text(&loaded, texts[1], &root), "Playing");

    // 2 coins + gate => still Playing; 3rd coin + gate => Won.
    assert_eq!(call_handler(&loaded, &got.symbol, &mut root, 1), 0);
    assert_eq!(call_handler(&loaded, &got.symbol, &mut root, 1), 0);
    assert_eq!(call_handler(&loaded, &reached.symbol, &mut root, 1), 0);
    assert_eq!(read_cell_i32(&loaded, &receipt.cell_symbols[0], &root), 0);
    assert_eq!(read_cell_i32(&loaded, &receipt.cell_symbols[1], &root), 2);
    assert_eq!(call_handler(&loaded, &got.symbol, &mut root, 1), 0);
    assert_eq!(call_handler(&loaded, &reached.symbol, &mut root, 1), 0);
    assert_eq!(read_cell_i32(&loaded, &receipt.cell_symbols[0], &root), 1);
    assert_eq!(read_cell_i32(&loaded, &receipt.cell_symbols[1], &root), 3);
    assert_eq!(read_text(&loaded, texts[0], &root), "3");
    assert_eq!(read_text(&loaded, texts[1], &root), "Won");
    assert_eq!(call_state(&loaded, &state.release_entry, &mut root), 0);
}

/// V-04 · F5: the named root's receipt fields equal the real `node Game`
/// header in `main.at` (byte span and 1-based line/col), the loader parses
/// them, and `verify_package_root` confirms them against the module source.
#[test]
fn f5_receipt_binds_the_named_root_to_its_source_location() {
    let scratch = Scratch::new("root-loc");
    let units = g3_closure();
    let product = build(&scratch, &units, Some("Game")).expect("build names Game");
    let root = root_json(&product);
    let name = root["name"].as_str().expect("root name");
    let start = root["span"]["start"].as_u64().expect("start") as usize;
    let end = root["span"]["end"].as_u64().expect("end") as usize;
    assert_eq!(name, "Game");
    let slice = &G3_MAIN[start..end];
    let mut parts = slice.split_whitespace();
    assert_eq!(parts.next(), Some("node"));
    assert_eq!(parts.next(), Some("Game"));
    assert_eq!(parts.next(), None, "span covers only the header: {slice:?}");
    assert!(
        G3_MAIN.find("node Platform").unwrap() < start,
        "Platform is declared before Game in main.at"
    );
    let line = G3_MAIN[..start].bytes().filter(|&b| b == b'\n').count() + 1;
    assert_eq!(root["span"]["line"].as_u64(), Some(line as u64));
    let line_start = G3_MAIN[..start].rfind('\n').map_or(0, |i| i + 1);
    let col = G3_MAIN[line_start..start].chars().count() + 1;
    assert_eq!(root["span"]["col"].as_u64(), Some(col as u64));

    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses");
    let recorded = receipt.root_component.clone().expect("root component");
    assert_eq!(recorded.name, "Game");
    let sources: Vec<(String, &str)> = units
        .iter()
        .map(|u| (format!("app::{}", u.id), u.source.as_str()))
        .collect();
    receipt
        .verify_package_root("app::main", Some("Game"), &sources)
        .expect("the recorded root verifies against the entry source");
    let wrong = receipt
        .verify_package_root("app::main", Some("Platform"), &sources)
        .unwrap_err();
    assert!(
        format!("{wrong:?}").contains("expected `Platform`"),
        "{wrong:?}"
    );
}

/// V-04 · F5 negative controls: a wrong location, inverted span, out-of-bounds
/// span, wrong line/col, or wrong root name in the receipt are named refusals;
/// restoring the original receipt passes again.
#[test]
fn f5_wrong_root_name_or_location_is_a_named_refusal() {
    let scratch = Scratch::new("root-neg");
    let units = g3_closure();
    let product = build(&scratch, &units, Some("Game")).expect("build names Game");
    let sources: Vec<(String, &str)> = units
        .iter()
        .map(|u| (format!("app::{}", u.id), u.source.as_str()))
        .collect();
    let check = |json: &str| {
        acmod_load::parse_receipt(json)
            .unwrap()
            .verify_package_root("app::main", Some("Game"), &sources)
    };
    let root = root_json(&product);
    let start = root["span"]["start"].as_u64().unwrap();
    let end = root["span"]["end"].as_u64().unwrap();
    let line = root["span"]["line"].as_u64().unwrap();

    // 1) Inverted span (start >= end) refused at parse.
    let inverted = product.receipt_json.replace(
        &format!("\"start\": {start}, \"end\": {end}"),
        &format!("\"start\": {end}, \"end\": {start}"),
    );
    assert!(
        acmod_load::parse_receipt(&inverted).is_err(),
        "inverted span must be refused at parse"
    );

    // 2) Shifted start byte: slice no longer begins with `node Game`.
    let moved = product.receipt_json.replace(
        &format!("\"start\": {start},"),
        &format!("\"start\": {},", start + 1),
    );
    let err = check(&moved).unwrap_err();
    assert!(
        format!("{err:?}").contains("does not match component header"),
        "{err:?}"
    );

    // 3) Out-of-bounds end byte refused.
    let oob = product.receipt_json.replace(
        &format!("\"end\": {end},"),
        &format!("\"end\": {},", G3_MAIN.len() + 50),
    );
    let err = check(&oob).unwrap_err();
    assert!(format!("{err:?}").contains("out of bounds"), "{err:?}");

    // 4) Wrong line number refused.
    let bad_line = product.receipt_json.replace(
        &format!("\"line\": {line},"),
        &format!("\"line\": {},", line + 1),
    );
    let err = check(&bad_line).unwrap_err();
    assert!(
        format!("{err:?}").contains("disagrees with entry source"),
        "{err:?}"
    );

    // 5) Wrong root name refused.
    let renamed = product
        .receipt_json
        .replace("\"name\": \"Game\"", "\"name\": \"Gamex\"");
    let err = acmod_load::parse_receipt(&renamed)
        .unwrap()
        .verify_package_root("app::main", Some("Game"), &sources)
        .unwrap_err();
    assert!(format!("{err:?}").contains("expected `Game`"), "{err:?}");

    // 6) Shifted entry source refused by verify_root_component.
    let shifted_main = format!("// shifted\n{G3_MAIN}");
    let err = acmod_load::parse_receipt(&product.receipt_json)
        .unwrap()
        .verify_root_component(Some("Game"), &shifted_main)
        .unwrap_err();
    assert!(
        format!("{err:?}").contains("does not match component header"),
        "{err:?}"
    );

    // 7) Original receipt still passes after every negative control.
    check(&product.receipt_json).expect("original receipt still verifies");
}

/// V-04 · 旧回执兼容: a receipt without `root_component` (every package built
/// before this plan) still parses and loads; a caller that asks for an
/// explicit root is refused by name instead of silently passing.
#[test]
fn f5_legacy_receipt_without_root_component_still_loads() {
    let scratch = Scratch::new("legacy");
    let units = g3_closure();
    let product = build(&scratch, &units, Some("Game")).expect("build");
    let mut legacy: serde_json::Value =
        serde_json::from_str(&product.receipt_json).expect("receipt json");
    legacy.as_object_mut().unwrap().remove("root_component");
    let legacy_text = serde_json::to_string(&legacy).unwrap();
    let receipt = acmod_load::parse_receipt(&legacy_text).expect("legacy receipt parses");
    assert_eq!(receipt.root_component, None);
    assert!(receipt.absent_handlers.is_empty());
    let sources: Vec<(String, &str)> = units
        .iter()
        .map(|u| (format!("app::{}", u.id), u.source.as_str()))
        .collect();
    receipt
        .verify_package_root("app::main", None, &sources)
        .expect("legacy receipt verifies when no explicit root is asked");
    let err = receipt
        .verify_package_root("app::main", Some("Game"), &sources)
        .unwrap_err();
    assert!(
        format!("{err:?}").contains("legacy receipt has no `root_component`"),
        "{err:?}"
    );
    acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("legacy receipt loads");
}

/// 错根诊断: naming a non-root component yields a module whose receipt
/// records THAT component (not `Game`), so a host asking for `Game` is
/// refused by name instead of running an empty state machine.
#[test]
fn f5_naming_a_non_root_component_is_recorded_and_refused_for_game() {
    let scratch = Scratch::new("non-root");
    let units = g3_closure();
    let product = build(&scratch, &units, Some("Platform")).expect("build names Platform");
    let root = root_json(&product);
    assert_eq!(root["name"].as_str(), Some("Platform"));
    let start = root["span"]["start"].as_u64().unwrap() as usize;
    let end = root["span"]["end"].as_u64().unwrap() as usize;
    let slice = &G3_MAIN[start..end];
    let mut parts = slice.split_whitespace();
    assert_eq!(parts.next(), Some("node"));
    assert_eq!(parts.next(), Some("Platform"));
    assert!(product.cells.is_empty(), "Platform has no state cells");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses");
    let sources: Vec<(String, &str)> = units
        .iter()
        .map(|u| (format!("app::{}", u.id), u.source.as_str()))
        .collect();
    let err = receipt
        .verify_package_root("app::main", Some("Game"), &sources)
        .unwrap_err();
    assert!(
        format!("{err:?}").contains("is `Platform`, expected `Game`"),
        "{err:?}"
    );
    receipt
        .verify_package_root("app::main", Some("Platform"), &sources)
        .expect("asking for the component actually selected verifies");
}

/// D-1104-G2-AC-02 / D-1105-G3-AC-02 closure: `body_foreign` (`emit`) handlers
/// in both 2D (`shard_emit.at`) and 3D (`coin_emit.at`) are recorded in the
/// receipt's `absent_handlers` with their message and named reason.
#[test]
fn absent_foreign_handlers_are_listed_in_the_receipt() {
    let scratch = Scratch::new("absent");
    for (src, stem, expected_msg) in [
        (SHARD_EMIT, "shard_emit.at", "Grab"),
        (COIN_EMIT, "coin_emit.at", "Hit"),
    ] {
        let product = acmod::build(
            src,
            stem,
            LegacyWidgetAlias::Reject,
            &["ac.runtime.text.v1".to_string()],
            scratch.path(),
            &[text_runtime()],
        )
        .expect("build");
        assert!(
            !product
                .entries
                .iter()
                .any(|e| e.kind == acmod::AcmodEntryKind::Handler),
            "the `emit` handler in {stem} is omitted from exports"
        );
        let json: serde_json::Value =
            serde_json::from_str(&product.receipt_json).expect("receipt json");
        let absent = json["absent_handlers"].as_array().expect("absent_handlers");
        assert_eq!(absent.len(), 1, "{stem}: {absent:?}");
        assert_eq!(absent[0]["msg"].as_str(), Some(expected_msg));
        assert!(
            absent[0]["reason"]
                .as_str()
                .unwrap()
                .contains("foreign host effect"),
            "{stem}: {absent:?}"
        );
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses");
        assert_eq!(receipt.absent_handlers.len(), 1);
        assert_eq!(receipt.absent_handlers[0].msg, expected_msg);
        // Malformed row is rejected before any module byte is read.
        let broken = product.receipt_json.replace(
            &format!("\"msg\": \"{expected_msg}\", \"reason\":"),
            &format!("\"msg\": \"{expected_msg}\", \"reason\": 7, \"x\":"),
        );
        assert!(acmod_load::parse_receipt(&broken).is_err());
    }
}
