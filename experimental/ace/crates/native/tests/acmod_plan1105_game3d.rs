//! PLAN-1105 T-02/T-03: platformer-3d's reachable G3 cells as Windows
//! MACHINE code through the landed AC loadable-module lane (`acmod` /
//! `acmod_load`, PLAN-1097/1160/1161).
//!
//! The sources are the AC component-dialect migration of the PLAN-1101
//! closure (`fixtures/plan1105_ac/*.at`). Every expectation below is an
//! INDEPENDENT oracle — the original game rules (three coins + the goal ⇒
//! Won, unmet goal does not win, hazard and both pits ⇒ Failed, end states
//! freeze, the `hudmap.at` glyph bodies, the gravity/jump/facing/speed
//! arithmetic of the original `player.at`) — read back from the mapped
//! module's cells and text thunks. Nothing here calls an interpreter: a state
//! change can only come from the machine export the receipt names.
//!
//! What this file does NOT claim: physics / camera services / real trigger
//! pools / GLB + texture closure / audio cues / scene rows / the parent→child
//! instance calls are outside the component front door (PLAN-1101 P-01..08
//! and this plan's §9). The `coin_emit` case pins that boundary as a fact,
//! not as a pass.
//!
//! The builds link the landed text runtime; a PREPARED run exports it through
//! `ACE_TEXT_RUNTIME_LIB` (`cargo t ace-native` prepares `text-runtime`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const ROOT: &str = include_str!("fixtures/plan1105_ac/root.at");
const PLAYER: &str = include_str!("fixtures/plan1105_ac/player.at");
const COIN: &str = include_str!("fixtures/plan1105_ac/coin.at");
const COIN_EMIT: &str = include_str!("fixtures/plan1105_ac/coin_emit.at");

/// The PLAN-1101 AV closure, read here only as the same-source identity the
/// AC migration is checked against and as the un-migrated negative control.
const CLOSURE_MAIN: &str = include_str!("../../av/tests/fixtures_plan1101/main.at");
const CLOSURE_PLAYER: &str = include_str!("../../av/tests/fixtures_plan1101/player.at");
const CLOSURE_COIN: &str = include_str!("../../av/tests/fixtures_plan1101/coin.at");
const HUDMAP: &str = include_str!("../../av/tests/fixtures_plan1101/hudmap.at");

/// The original 3D level's fixed tick (`level.json.tick_dt`), which the
/// migration carries as the literal the original `.Move(dt)` received.
const TICK_DT: f32 = 0.016666668;
/// The original gravity step: `vy = vy - 20.0 * dt`.
const GRAVITY: f32 = 20.0;
/// The original single jump impulse.
const JUMP_VY: f32 = 8.0;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// One scratch directory per test, removed on drop. Declare it BEFORE the
/// loaded modules so it is dropped after them: Windows refuses to delete a
/// mapped DLL.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1105-{tag}-{}-{seq}", std::process::id()));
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

/// Build `source` into `<scratch>/<stem>.acmod.dll` under the capabilities
/// the CLI admits by default.
fn build(source: &str, stem: &str, scratch: &Scratch) -> acmod::AcmodProduct {
    acmod::build(
        source,
        stem,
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

/// Assert `needle` appears in `text`.
fn assert_mentions(text: &str, needle: &str) {
    assert!(text.contains(needle), "`{needle}` is not in {text}");
}

/// Copy the module to `<sub>/<name>.dll`: one file per instance path
/// (`state.mode: module` maps one module per path).
fn instance_copy(
    scratch: &Scratch,
    product: &acmod::AcmodProduct,
    sub: &str,
    name: &str,
) -> PathBuf {
    let dir = scratch.path().join(sub);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join(name);
    std::fs::copy(&product.module_path, &target).unwrap();
    target
}

/// One loaded module instance. Every reach into it re-borrows through
/// `symbol`, so no address is held past the module.
struct Instance {
    module: acmod_load::LoadedModule,
    receipt: acmod_load::Receipt,
}

impl Instance {
    fn open(path: &Path, receipt: acmod_load::Receipt) -> Self {
        Self {
            module: acmod_load::LoadedModule::load(path, &receipt).expect("module loads"),
            receipt,
        }
    }

    fn open_in_place(product: &acmod::AcmodProduct) -> Self {
        Self::open(&product.module_path, receipt(product))
    }

    fn entry_symbol(&self, def_id: &str) -> acmod_load::Symbol<'_> {
        let symbol = self
            .receipt
            .entry_symbols
            .iter()
            .find(|s| s.ends_with(def_id))
            .unwrap_or_else(|| panic!("no entry for `{def_id}`"));
        self.module.symbol(symbol).unwrap()
    }

    /// `() -> i32` (init, a payload-less handler).
    fn call0(&self, def_id: &str) -> i32 {
        // Safety: the export is a machine function with the frame the receipt
        // names, mapped and borrowed for the symbol's lifetime.
        unsafe {
            let f: extern "C" fn() -> i32 =
                std::mem::transmute(self.entry_symbol(def_id).address());
            f()
        }
    }

    /// `(i32) -> i32` (a one-`int`-payload handler).
    fn call1(&self, def_id: &str, arg: i32) -> i32 {
        // Safety: as `call0`; the payload carrier is the receipt's `i32`.
        unsafe {
            let f: extern "C" fn(i32) -> i32 =
                std::mem::transmute(self.entry_symbol(def_id).address());
            f(arg)
        }
    }

    /// The Player seed frame `(i32 × 14) -> i32`: every model field in
    /// declaration order. Float fields travel as their IEEE bit pattern.
    fn seed_player(&self, v: [i32; 14]) -> i32 {
        type Seed = extern "C" fn(
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
            i32,
        ) -> i32;
        // Safety: as `call0`; the carriers are the receipt's fourteen `i32`.
        unsafe {
            let f: Seed = std::mem::transmute(self.entry_symbol("d___age_ev_seed").address());
            f(
                v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12],
                v[13],
            )
        }
    }

    /// The current raw 32-bit word of the state cell named `name`.
    fn raw(&self, product: &acmod::AcmodProduct, name: &str) -> u32 {
        let cell = product
            .cells
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("cell `{name}`"));
        assert_eq!(cell.width, 4, "a 4-byte scalar carrier for `{name}`");
        let symbol = self.module.symbol(&cell.symbol).unwrap();
        // Safety: the cell is the module's 4-byte state, borrowed for the
        // symbol's lifetime.
        unsafe { *(symbol.address() as *const u32) }
    }

    /// The `i32` value of an int cell.
    fn cell(&self, product: &acmod::AcmodProduct, name: &str) -> i32 {
        self.raw(product, name) as i32
    }

    /// The `f32` value of a float cell. The carrier is a real IEEE f32 — the
    /// upgrade over the 1104 int projection — but note the original VM keeps
    /// float STATE in f64 (`Value::Float(f64)`), so f32 reproduces the original
    /// statement order and constants, not the original numeric width: the
    /// gravity step already differs by ~1 ulp at the first tick.
    fn fcell(&self, product: &acmod::AcmodProduct, name: &str) -> f32 {
        f32::from_bits(self.raw(product, name))
    }

    /// Read text leaf `ordinal` through its receipt-named host thunk
    /// `(out: i64, cap: i32) -> i32`.
    fn text(&self, product: &acmod::AcmodProduct, ordinal: usize) -> String {
        let entry = product
            .entries
            .iter()
            .find(|e| e.ordinal as usize == ordinal)
            .expect("entry");
        let thunk = entry.thunk.as_deref().expect("a text leaf carries a thunk");
        assert!(
            self.receipt.symbols().contains(thunk),
            "the thunk is a receipt-named export"
        );
        let mut buffer = vec![0u8; 64];
        let symbol = self.module.symbol(thunk).unwrap();
        // Safety: the thunk is a machine function with the frame the receipt
        // names for it; the buffer is writable for its whole length.
        let len = unsafe {
            let f: extern "C" fn(i64, i32) -> i32 = std::mem::transmute(symbol.address());
            f(buffer.as_mut_ptr() as i64, buffer.len() as i32)
        };
        assert!(len > 0, "the leaf's text fits the buffer (got {len})");
        String::from_utf8(buffer[..len as usize].to_vec()).expect("UTF-8 text")
    }

    /// Dispatch `msg` with `payload` the way the host backend must: find the
    /// receipt's entry for the message, check the carrier arity BEFORE any
    /// call frame exists, then call the machine function. No entry (a
    /// `body_foreign` handler) or a wrong arity is a named refusal — nothing
    /// runs and no state is read.
    fn dispatch(
        &self,
        product: &acmod::AcmodProduct,
        msg: &str,
        payload: &[i32],
    ) -> Result<i32, String> {
        let Some(entry) = product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
        else {
            return Err(format!("no machine entry for message `{msg}`"));
        };
        if entry.params.len() != payload.len() {
            return Err(format!(
                "message `{msg}` carries {} i32 value(s), the dispatch built {}",
                entry.params.len(),
                payload.len()
            ));
        }
        Ok(match payload {
            [] => self.call0(&entry.def_id),
            [one] => self.call1(&entry.def_id, *one),
            _ => panic!("this file dispatches at most one payload value"),
        })
    }
}

/// The round root's `(taken, status)` — G3-04/G3-05's original expectation:
/// 0 = Playing, 1 = Won, 2 = Failed.
fn round(instance: &Instance, product: &acmod::AcmodProduct) -> (i32, i32) {
    (
        instance.cell(product, "taken"),
        instance.cell(product, "status"),
    )
}

/// The root's hit flags: `(b1, b2, b3, bn)`.
fn flags(instance: &Instance, product: &acmod::AcmodProduct) -> (i32, i32, i32, i32) {
    (
        instance.cell(product, "b1"),
        instance.cell(product, "b2"),
        instance.cell(product, "b3"),
        instance.cell(product, "bn"),
    )
}

/// Fire the root's trigger word `pr` (`triggers {…}` declaration order:
/// 0 ca / 1 cb / 2 cc / 3 hazard / 4 goal / 5 void1 / 6 void2).
fn trigger(instance: &Instance, product: &acmod::AcmodProduct, pr: i32) {
    instance
        .dispatch(product, "Trigger", &[pr])
        .expect("Trigger dispatches");
}

fn collect(instance: &Instance, product: &acmod::AcmodProduct, times: usize) {
    for _ in 0..times {
        trigger(instance, product, 0);
    }
}

/// The source with `//` comment lines removed: the head comments NAME the
/// constructs the migration dropped, so "the code does not contain X" must be
/// asked of the code alone.
fn code_only(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

/// Everything from `head` up to the next closing brace on its own line, with
/// leading/trailing whitespace trimmed — the byte-identity helper.
fn decl_body<'a>(source: &'a str, head: &str) -> &'a str {
    let start = source
        .find(head)
        .unwrap_or_else(|| panic!("`{head}` not found"));
    let rest = &source[start..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("`{head}` does not close"));
    rest[..end].trim()
}

/// Pointer identity of the AC root against the PLAN-1101 AV closure: the
/// `node Game { … }` body is byte-for-byte the PLAN-1101 root's, and the two
/// HUD glyph bodies are the original `hudmap.at` function bodies (only the
/// package face's `pub` is dropped). The migration removed exactly the
/// constructs the component face lacks.
/// Remove the `view-3d { … }` member of the 1101 root (the one package-face
/// block the AC component face does not take).
fn without_view3d(source: &str) -> String {
    let node_at = source.find("node Game {").expect("the 1101 root");
    let scene = "    view-3d {";
    let start = node_at
        + source[node_at..]
            .find(scene)
            .expect("the 1101 root has a view-3d block");
    let end = start
        + source[start..]
            .find(
                "
    }
",
            )
            .expect("the view-3d block closes")
        + "
    }
"
        .len();
    format!("{}{}", &source[..start], &source[end..])
}

#[test]
fn p1105_root_is_the_1101_node_and_the_original_hudmap_bodies() {
    let stripped = without_view3d(CLOSURE_MAIN);
    assert!(
        !decl_body(&stripped, "node Game {").contains("view-3d"),
        "only the Game scene block is gone from the 1101 root"
    );
    assert!(
        stripped.contains("text count_text(taken) {}"),
        "the rest of the 1101 root stays"
    );
    assert_eq!(
        decl_body(ROOT, "node Game {"),
        decl_body(&stripped, "node Game {"),
        "the AC root's node is the PLAN-1101 node minus its view-3d block, byte for byte"
    );

    for glyph in ["count_text", "status_text"] {
        assert_eq!(
            decl_body(ROOT, &format!("fn {glyph}")),
            decl_body(HUDMAP, &format!("pub fn {glyph}"))
                .strip_prefix("pub ")
                .unwrap(),
            "{glyph} body is the original hudmap.at body"
        );
    }
    assert!(
        ROOT.contains("text count_text(taken) {}"),
        "the HUD count leaf stays"
    );
    assert!(
        ROOT.contains("text status_text(status) {}"),
        "the HUD status leaf stays"
    );
    // The removals are exactly the constructs the component face lacks. The
    // head comment NAMES them, so this is asked of the code alone.
    let root_code = code_only(ROOT);
    for dropped in [
        "use ",
        "view-3d",
        "objects3d",
        "presentation3d",
        "camera3d",
        "Life.Tick",
        "model3d",
        "solid:",
    ] {
        assert!(
            !root_code.contains(dropped),
            "`{dropped}` is not a component-face construct"
        );
    }
}

/// V-AC-RECEIPT: the receipt names exactly what the SOURCE says — one init,
/// one six-field seed, one one-`int` handler, two text leaves with host
/// thunks, and the six state cells in declaration order.
#[test]
fn p1105_root_receipt_matches_the_source_oracle() {
    let scratch = Scratch::new("root-receipt");
    let product = build(ROOT, "root.at", &scratch);
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["taken", "status", "b1", "b2", "b3", "bn"],
        "the six int cells in declaration order"
    );
    assert!(
        product.cells.iter().all(|c| c.width == 4),
        "every root cell is a 4-byte i32 carrier"
    );

    let handlers: Vec<(&str, &str, usize)> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Handler)
        .map(|e| (e.msg.as_deref().unwrap(), e.def_id.as_str(), e.params.len()))
        .collect();
    assert_eq!(
        handlers,
        [("Trigger", "d___age_ev_on_Trigger", 1)],
        "the one block-form payload arm"
    );
    assert_eq!(
        product.entries[1].params.len(),
        6,
        "the seed frame names all six cells"
    );
    let texts: Vec<_> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Text)
        .collect();
    assert_eq!(texts.len(), 2, "two HUD leaves");
    assert!(
        texts.iter().all(|e| e.thunk.is_some()),
        "every text leaf has a thunk"
    );

    // The mapped module is the receipt's module: export table, fingerprint
    // and import set agree before any entry is called.
    let receipt = receipt(&product);
    acmod_load::verify(&receipt, &std::fs::read(&product.module_path).unwrap())
        .expect("the module is its receipt");
    let instance = Instance::open_in_place(&product);
    assert_eq!(instance.call0("d___age_ev_init"), 0, "init returns 0");
    assert_eq!(
        round(&instance, &product),
        (0, 0),
        "a fresh instance starts Playing with no coin"
    );
}

/// G3-04/G3-05 on machine code — the win route: all three coins and then the
/// goal ⇒ Won; two coins or none at the goal do not win (the original
/// `taken == 3` gate). Each trigger word is one event of the original
/// snapshot; `pr` is the `triggers {…}` declaration order.
#[test]
fn p1105_root_round_win_requires_all_coins() {
    let scratch = Scratch::new("root-win");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "game.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");

    // Three coins + the goal ⇒ Won.
    collect(&a, &product, 3);
    assert_eq!(
        round(&a, &product),
        (3, 0),
        "three coins, still Playing before the goal"
    );
    trigger(&a, &product, 4);
    assert_eq!(round(&a, &product), (3, 1), "three coins + the goal ⇒ Won");

    // Two coins at the goal: no win.
    let b = Instance::open(
        &instance_copy(&scratch, &product, "b", "game.dll"),
        receipt.clone(),
    );
    b.call0("d___age_ev_init");
    collect(&b, &product, 2);
    trigger(&b, &product, 4);
    assert_eq!(
        round(&b, &product),
        (2, 0),
        "two coins at the goal do not win"
    );

    // No coin at the goal: no win.
    let c = Instance::open(
        &instance_copy(&scratch, &product, "c", "game.dll"),
        receipt.clone(),
    );
    c.call0("d___age_ev_init");
    trigger(&c, &product, 4);
    assert_eq!(
        round(&c, &product),
        (0, 0),
        "no coin at the goal does not win"
    );

    // Early arrival does not win later: reach the goal first, then collect
    // every coin — the round stays Playing (the goal was already consumed).
    let d = Instance::open(&instance_copy(&scratch, &product, "d", "game.dll"), receipt);
    d.call0("d___age_ev_init");
    trigger(&d, &product, 4);
    collect(&d, &product, 3);
    assert_eq!(
        round(&d, &product),
        (3, 0),
        "an early goal never becomes a win"
    );
    // … and the same coin twice still counts twice: the migration has no
    // per-coin despawning (object services are outside the door). This pins
    // the honest boundary rather than papering over it.
    trigger(&d, &product, 0);
    assert_eq!(
        round(&d, &product),
        (4, 0),
        "a repeated coin trigger adds again — one-shot collection is NOT delivered"
    );
}

/// G3-05 on machine code — the fail routes and the end-state freeze: hazard
/// (`pr == 3`) and both pits (`pr == 5`, `pr == 6`) ⇒ Failed; Won then a
/// hazard keeps the round; the gate is `status == 0` ("Playing"), not "not
/// Won", so a Failed round never counts again; another instance of the same
/// definition is untouched.
#[test]
fn p1105_root_round_fail_routes_and_endstate_freeze() {
    let scratch = Scratch::new("root-fail");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "game.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");

    // Hazard ⇒ Failed.
    trigger(&a, &product, 3);
    assert_eq!(round(&a, &product), (0, 2), "the hazard ⇒ Failed");

    // Both pits ⇒ Failed, independently.
    for pr in [5, 6] {
        let pit = Instance::open(
            &instance_copy(&scratch, &product, &format!("pit{pr}"), "game.dll"),
            receipt.clone(),
        );
        pit.call0("d___age_ev_init");
        trigger(&pit, &product, pr);
        assert_eq!(round(&pit, &product), (0, 2), "pit {pr} ⇒ Failed");
    }

    // Won freezes: a hazard afterwards does not change the round.
    let b = Instance::open(
        &instance_copy(&scratch, &product, "b", "game.dll"),
        receipt.clone(),
    );
    b.call0("d___age_ev_init");
    collect(&b, &product, 3);
    trigger(&b, &product, 4);
    assert_eq!(round(&b, &product), (3, 1));
    trigger(&b, &product, 3);
    assert_eq!(
        round(&b, &product),
        (3, 1),
        "Won then a hazard keeps the round"
    );

    // The gate is `status == 0` — "Playing", not "not Won": a Failed round
    // does not keep counting coins.
    let f = Instance::open(
        &instance_copy(&scratch, &product, "f", "game.dll"),
        receipt.clone(),
    );
    f.call0("d___age_ev_init");
    trigger(&f, &product, 3);
    collect(&f, &product, 3);
    trigger(&f, &product, 4);
    assert_eq!(
        round(&f, &product),
        (0, 2),
        "Failed then all coins + the goal does not win, and no coin counts"
    );
    assert_eq!(
        flags(&f, &product),
        (0, 0, 0, 0),
        "a Failed round never reaches the flag block"
    );

    // Untouched third instance is isolated from both trajectories.
    let c = Instance::open(&instance_copy(&scratch, &product, "c", "game.dll"), receipt);
    c.call0("d___age_ev_init");
    assert_eq!(round(&c, &product), (0, 0), "the third instance never ran");
}

/// The root's hit flags follow each trigger and reset at the head of every
/// dispatch: coin 0 ⇒ `b1`, coin 1 ⇒ `b2`, coin 2 ⇒ `b3`, each adding one to
/// `bn`; a hazard resets all flags and adds nothing.
#[test]
fn p1105_root_hit_flags_follow_each_trigger() {
    let scratch = Scratch::new("root-flags");
    let product = build(ROOT, "root.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    assert_eq!(flags(&instance, &product), (0, 0, 0, 0), "a fresh round");
    for (pr, expected) in [(0, (1, 0, 0, 1)), (1, (0, 1, 0, 1)), (2, (0, 0, 1, 1))] {
        trigger(&instance, &product, pr);
        assert_eq!(
            flags(&instance, &product),
            expected,
            "trigger {pr} raises its own flag only"
        );
    }
    // A hazard clears the flags and adds nothing.
    trigger(&instance, &product, 3);
    assert_eq!(
        flags(&instance, &product),
        (0, 0, 0, 0),
        "every trigger resets the flag block first"
    );
}

/// G3-08's text face on machine code: the `n/3` coin glyph and the end-state
/// glyph follow the round through the host thunks. The bodies are the
/// original `hudmap.at` ones, so the original `wronghud` mutation is
/// distinguishable here.
#[test]
fn p1105_hud_text_follows_the_round() {
    let scratch = Scratch::new("root-hud");
    let product = build(ROOT, "root.at", &scratch);
    let instance = Instance::open_in_place(&product);
    let hud = |instance: &Instance| [instance.text(&product, 3), instance.text(&product, 4)];

    instance.call0("d___age_ev_init");
    assert_eq!(hud(&instance), ["0/3", "Playing"], "a fresh round");
    collect(&instance, &product, 2);
    assert_eq!(hud(&instance), ["2/3", "Playing"]);
    collect(&instance, &product, 1);
    trigger(&instance, &product, 4);
    assert_eq!(hud(&instance), ["3/3", "Won"], "three coins and the goal");

    let failed = Instance::open_in_place(&product);
    failed.call0("d___age_ev_init");
    trigger(&failed, &product, 3);
    assert_eq!(hud(&failed), ["0/3", "Failed"]);
}

/// The Player source keeps the original statement order and the original
/// float constants bit for bit — the migration only swaps the trigger spelling
/// and the service reads.
#[test]
fn p1105_player_is_the_1101_migration_in_the_component_dialect() {
    let statements = [
        "if jump == 1 {",
        "if grounded == 1 {",
        "vy = 8.0",
        "vy = vy - 20.0 * 0.016666668",
        "speed = 4.0",
        "moving = 0",
        "if mx != 0 {",
        "if mz != 0 {",
        "speed = 2.82842712",
        "if support == 1 {",
        "vy = 0.0",
        "was_air = 0",
        "if support == 0 {",
        "was_air = 1",
        "grounded = support",
        "clip = 0",
        "if moving == 1 {",
        "clip = 1",
        "yaw = cam_yaw * 0.01745329252",
        "yaw = yaw + 3.14159265359",
        "yaw = yaw - 0.78539816339",
        "yaw = yaw + 0.78539816339",
        "yaw = yaw + 1.57079632679",
        "yaw = yaw - 1.57079632679",
        "if grounded == 0 {",
        "clip = 2",
        "phase = phase + 0.016666668",
    ];
    // Order is checked inside the `.Tick` arm: `Frozen` also writes
    // `moving = 0`, and it comes first in the source.
    let tick_at = PLAYER.find("        .Tick -> {").expect("the Tick arm");
    let tick_body = &PLAYER[tick_at..];
    let mut last = 0usize;
    for statement in statements {
        let at = tick_body
            .find(statement)
            .unwrap_or_else(|| panic!("`{statement}` is in the AC Player's Tick arm"));
        assert!(
            at >= last,
            "`{statement}` is out of the original statement order"
        );
        last = at;
    }
    // The float fields keep their original type — no int projection here.
    for field in [
        "vy float = 0.0",
        "phase float = 0.0",
        "yaw float = 0.0",
        "speed float = 4.0",
        "cam_yaw float = 0.0",
    ] {
        assert!(PLAYER.contains(field), "`{field}` keeps its float type");
    }
    // The service surfaces the door lacks are absent from the CODE (the head
    // comment names each of them).
    let player_code = code_only(PLAYER);
    for service in [
        "input.",
        "camera3d.",
        "refs.body",
        "clips.",
        "sfx.play",
        "round.request",
        "model3d",
        "character3d",
        "Life.Tick",
        "view-3d",
    ] {
        assert!(
            !player_code.contains(service),
            "`{service}` is not a component-face construct"
        );
    }
    // The original 1101 AV Player HAS those services — the same-source anchor.
    for service in ["input.", "camera3d.", "refs.body", "clips."] {
        assert!(
            CLOSURE_PLAYER.contains(service),
            "the 1101 closure does use `{service}`; the migration replaces it"
        );
    }
    assert!(
        CLOSURE_PLAYER.contains("Life.Tick"),
        "the 1101 Player trigger is `Life.Tick`; the AC arm is a plain `Tick`"
    );
}

/// The Player receipt names what the source says: fourteen 4-byte cells (five
/// of them genuine IEEE f32), one fourteen-word seed, three payload-less
/// handlers, five observation leaves.
#[test]
fn p1105_player_receipt_matches_the_source_oracle() {
    let scratch = Scratch::new("player-receipt");
    let product = build(PLAYER, "player.at", &scratch);

    let names: Vec<&str> = product.cells.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "grounded", "vy", "phase", "yaw", "moving", "was_air", "ended", "speed", "clip",
            "jump", "mx", "mz", "cam_yaw", "support"
        ],
        "declaration order"
    );
    let float_cells: Vec<&str> = product
        .cells
        .iter()
        .filter(|c| c.spelling == "float")
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(
        float_cells,
        ["vy", "phase", "yaw", "speed", "cam_yaw"],
        "exactly the five float fields, with no int projection"
    );
    assert_eq!(
        product.entries[1].params.len(),
        14,
        "the seed frame names all fourteen cells"
    );
    let handlers: Vec<&str> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Handler)
        .map(|e| e.msg.as_deref().unwrap())
        .collect();
    assert_eq!(
        handlers,
        ["Frozen", "Ended", "Tick"],
        "three payload-less arms in source order"
    );
    assert!(
        product
            .entries
            .iter()
            .filter(|e| e.kind == acmod::AcmodEntryKind::Handler)
            .all(|e| e.params.is_empty()),
        "no handler carries a payload"
    );
    assert_eq!(
        product
            .entries
            .iter()
            .filter(|e| e.kind == acmod::AcmodEntryKind::Text)
            .count(),
        5,
        "five observation leaves"
    );

    let receipt = receipt(&product);
    acmod_load::verify(&receipt, &std::fs::read(&product.module_path).unwrap())
        .expect("the module is its receipt");
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");
    assert!((instance.fcell(&product, "vy") - 0.0).abs() < f32::EPSILON);
    assert!((instance.fcell(&product, "speed") - 4.0).abs() < f32::EPSILON);
}

/// G3-02's single-jump gate and gravity, on real f32 cells: grounded + jump
/// ⇒ `vy = 8`; the gravity step is IEEE f32 arithmetic over the original
/// statement order and constants (the original VM's state is f64, so this is a
/// documented narrowing, not bit-parity); pressing jump in the air adds
/// nothing; `support` landing zeroes `vy` and clears `was_air`.
#[test]
fn p1105_player_tick_jump_gate_and_gravity() {
    let scratch = Scratch::new("player-jump");
    let product = build(PLAYER, "player.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    // Seed order: (grounded, vy, phase, yaw, moving, was_air, ended, speed,
    // clip, jump, mx, mz, cam_yaw, support).
    let seed = |grounded: i32, vy: f32, jump: i32, support: i32| -> [i32; 14] {
        [
            grounded,
            vy.to_bits() as i32,
            0.0f32.to_bits() as i32,
            0.0f32.to_bits() as i32,
            0,
            0,
            0,
            4.0f32.to_bits() as i32,
            0,
            jump,
            0,
            0,
            0.0f32.to_bits() as i32,
            support,
        ]
    };

    // Grounded + pressed Jump: the single jump, then the gravity step, then
    // the landing branch — the net reading is 0 with `support == 1`.
    instance.seed_player(seed(1, 0.0, 1, 1));
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(
        instance.fcell(&product, "vy"),
        0.0,
        "the landing branch wins the same tick (support == 1)"
    );
    assert_eq!(instance.cell(&product, "grounded"), 1);

    // Airborne + pressed Jump: no second jump; the gravity step shows.
    instance.seed_player(seed(0, 8.0, 1, 0));
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    let expected = JUMP_VY - GRAVITY * TICK_DT;
    assert_eq!(instance.fcell(&product, "vy"), expected);
    assert_eq!(
        instance.fcell(&product, "vy"),
        7.666_666_5,
        "the exact IEEE f32 this f32 statement order yields (the original VM's          f64 state gives 7.666666649281979 — same order, different width)"
    );
    assert_eq!(instance.cell(&product, "was_air"), 1);
    assert_eq!(
        instance.cell(&product, "clip"),
        2,
        "airborne ⇒ the jump clip"
    );

    // Grounded, no jump: the gravity step still runs, then landing zeroes it.
    instance.seed_player(seed(1, 0.0, 0, 1));
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(instance.fcell(&product, "vy"), 0.0);
    assert_eq!(instance.cell(&product, "was_air"), 0);

    // Falling in the air: the gravity step accumulates, the clip is jump.
    instance.seed_player(seed(0, 1.0, 0, 0));
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(
        instance.fcell(&product, "vy"),
        1.0 - 20.0 * TICK_DT,
        "the fall accumulates one step"
    );
    assert_eq!(instance.cell(&product, "clip"), 2);
}

/// G3-01's camera-relative facing on machine code: the eight yaw offsets are
/// the original statement order, and an idle body keeps the camera yaw.
/// `cam_yaw` is in degrees (the original `camera3d.yaw()`).
///
/// The "two additions, not one" shape is a property of THIS f32 migration: in
/// f32 the sequential adds round differently from one combined offset, while
/// the original f64 state gives the same value either way. The test pins the
/// migration's own operation order (a real regression oracle), not f64 parity.
#[test]
fn p1105_player_tick_facing_follows_camera_yaw() {
    let scratch = Scratch::new("player-facing");
    let product = build(PLAYER, "player.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    // (mx, mz) reflect the offsets the source adds, applied in the source's
    // own operation order (two additions are not one: f32 rounding differs).
    let cases: [(i32, i32, &[f32]); 8] = [
        (1, 0, &[1.57079632679]),                 // right
        (-1, 0, &[-1.57079632679]),               // left
        (0, 1, &[3.14159265359]),                 // back
        (0, -1, &[]),                             // forward
        (1, 1, &[3.14159265359, -0.78539816339]), // back-right
        (-1, 1, &[3.14159265359, 0.78539816339]), // back-left
        (1, -1, &[1.57079632679]),                // front-right
        (-1, -1, &[-1.57079632679]),              // front-left
    ];
    let cam_yaw = 90.0f32;
    for (mx, mz, offsets) in cases {
        instance.seed_player([
            1,
            0.0f32.to_bits() as i32,
            0.0f32.to_bits() as i32,
            0.0f32.to_bits() as i32,
            0,
            0,
            0,
            4.0f32.to_bits() as i32,
            0,
            0,
            mx,
            mz,
            cam_yaw.to_bits() as i32,
            1,
        ]);
        instance
            .dispatch(&product, "Tick", &[])
            .expect("Tick dispatches");
        assert_eq!(instance.cell(&product, "moving"), 1, "({mx}, {mz}) moves");
        assert_eq!(
            instance.cell(&product, "clip"),
            1,
            "({mx}, {mz}) on the ground walks"
        );
        let mut expected = cam_yaw * 0.01745329252;
        for offset in offsets {
            expected += offset;
        }
        assert_eq!(
            instance.fcell(&product, "yaw"),
            expected,
            "({mx}, {mz}) ⇒ the camera-relative yaw"
        );
    }

    // Idle keeps the yaw: no movement ⇒ no yaw write.
    let mut idle = [0i32; 14];
    idle[0] = 1;
    idle[2] = 0.0f32.to_bits() as i32;
    idle[3] = 1.234_5f32.to_bits() as i32; // a sentinel yaw
    idle[7] = 4.0f32.to_bits() as i32;
    idle[13] = 1;
    instance.seed_player(idle);
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(
        instance.fcell(&product, "yaw"),
        1.234_5,
        "an idle body keeps its yaw"
    );
    assert_eq!(instance.cell(&product, "moving"), 0);
    assert_eq!(instance.cell(&product, "clip"), 0, "idle clip");
}

/// G3-01's diagonal normalization on machine code: a single axis walks at
/// `speed = 4`, a diagonal at `speed = 2.82842712` — the original constant,
/// not the sum.
#[test]
fn p1105_player_tick_diagonal_speed_is_normalized() {
    let scratch = Scratch::new("player-diag");
    let product = build(PLAYER, "player.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    let tick = |mx: i32, mz: i32| -> f32 {
        let mut seed = [0i32; 14];
        seed[0] = 1;
        seed[7] = 4.0f32.to_bits() as i32;
        seed[10] = mx;
        seed[11] = mz;
        seed[13] = 1;
        instance.seed_player(seed);
        instance
            .dispatch(&product, "Tick", &[])
            .expect("Tick dispatches");
        instance.fcell(&product, "speed")
    };
    assert_eq!(tick(1, 0), 4.0, "single axis keeps the base speed");
    assert_eq!(tick(0, 1), 4.0, "single axis keeps the base speed");
    assert_eq!(tick(1, 1), 2.828_427_12, "diagonal is normalized");
    assert_eq!(tick(-1, 1), 2.828_427_12, "every diagonal normalizes");
}

/// G3-02's grounded pose and G3-07's clip choice on machine code: idle when
/// grounded and still, walk when grounded and moving, jump when airborne
/// (even while moving horizontally).
#[test]
fn p1105_player_tick_clip_choice() {
    let scratch = Scratch::new("player-clip");
    let product = build(PLAYER, "player.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    let tick = |grounded: i32, mx: i32| -> i32 {
        let mut seed = [0i32; 14];
        seed[0] = grounded;
        seed[7] = 4.0f32.to_bits() as i32;
        seed[10] = mx;
        seed[13] = grounded;
        instance.seed_player(seed);
        instance
            .dispatch(&product, "Tick", &[])
            .expect("Tick dispatches");
        instance.cell(&product, "clip")
    };
    assert_eq!(tick(1, 0), 0, "grounded and still ⇒ idle");
    assert_eq!(tick(1, 1), 1, "grounded and moving ⇒ walk");
    assert_eq!(tick(0, 1), 2, "airborne while moving ⇒ jump, not walk");
    assert_eq!(tick(0, 0), 2, "airborne and still ⇒ jump");
}

/// The Player's `Frozen` / `Ended` arms on machine code: Frozen stops the
/// body; Ended latches, and after it a Tick changes nothing (the original
/// `if .ended == 0 { … }` gate).
#[test]
fn p1105_player_frozen_ended_and_tick_freezes() {
    let scratch = Scratch::new("player-freeze");
    let product = build(PLAYER, "player.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    // Frozen clears `moving` only.
    let mut seed = [0i32; 14];
    seed[0] = 1;
    seed[4] = 1; // moving
    seed[7] = 4.0f32.to_bits() as i32;
    seed[13] = 1;
    instance.seed_player(seed);
    instance.dispatch(&product, "Frozen", &[]).expect("Frozen");
    assert_eq!(
        instance.cell(&product, "moving"),
        0,
        "Frozen stops the body"
    );

    // Ended latches, and a following Tick is fully inert — including the
    // phase, which the original advances only past the end gate.
    instance.seed_player([0i32; 14]);
    instance.dispatch(&product, "Ended", &[]).expect("Ended");
    assert_eq!(instance.cell(&product, "ended"), 1);
    let before = (
        instance.fcell(&product, "phase"),
        instance.fcell(&product, "vy"),
        instance.cell(&product, "clip"),
    );
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(
        (
            instance.fcell(&product, "phase"),
            instance.fcell(&product, "vy"),
            instance.cell(&product, "clip"),
        ),
        before,
        "an ended body ignores the Tick"
    );
    assert_eq!(instance.fcell(&product, "phase"), 0.0, "no phase advance");

    // The phase does advance on a live body: one tick = one `dt`.
    instance.seed_player([0i32; 14]);
    instance
        .dispatch(&product, "Tick", &[])
        .expect("Tick dispatches");
    assert_eq!(
        instance.fcell(&product, "phase"),
        TICK_DT,
        "a live tick advances the phase by the frozen dt"
    );
}

/// G3-04's per-coin state on machine code: the `alive` flag clears on `Hit`
/// and its float `vx` parks off-map at `-50.0` (the original `.vx = -50.0`),
/// a second Hit is idempotent, and another instance keeps its own state.
/// This is the coin WITHOUT the relay to the root's counter — object
/// despawn/batch is outside the door (see the `coin_emit` case).
#[test]
fn p1105_coin_hit_clears_alive_per_instance() {
    let scratch = Scratch::new("coin-hit");
    let product = build(COIN, "coin.at", &scratch);
    let receipt = receipt(&product);
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| (c.name.as_str(), c.spelling.as_str()))
            .collect::<Vec<_>>(),
        [("alive", "int"), ("vx", "float")],
        "the coin keeps a real float vx"
    );
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "coin.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");
    assert_eq!(a.cell(&product, "alive"), 1, "an uncollected coin");
    assert_eq!(a.fcell(&product, "vx"), 0.0);

    a.dispatch(&product, "Hit", &[]).expect("Hit dispatches");
    assert_eq!(a.cell(&product, "alive"), 0, "the hit hides the coin");
    assert_eq!(
        a.fcell(&product, "vx"),
        -50.0,
        "the coin parks off-map at the original -50.0"
    );
    a.dispatch(&product, "Hit", &[]).expect("Hit dispatches");
    assert_eq!(a.cell(&product, "alive"), 0, "a second hit is idempotent");
    assert_eq!(a.fcell(&product, "vx"), -50.0);

    let b = Instance::open(&instance_copy(&scratch, &product, "b", "coin.dll"), receipt);
    b.call0("d___age_ev_init");
    assert_eq!(
        b.cell(&product, "alive"),
        1,
        "the other instance is not collected by A's hit"
    );

    // The arity check runs before any call frame: a one-`int` Hit on a
    // payload-less arm is a named refusal and leaves the state alone.
    let refused = a.dispatch(&product, "Hit", &[1]).unwrap_err();
    assert!(refused.contains("carries 0 i32 value(s)"), "{refused}");
    assert_eq!(a.cell(&product, "alive"), 0);
}

/// An honest boundary, NOT a pass for the root/coin relay: the Coin whose Hit
/// keeps an `emit` builds (exit 0) but its receipt has NO handler entry — a
/// `body_foreign` handler gets no check function (the PLAN-980 #6o contract),
/// so the AC module has nothing to dispatch. The host refuses by name and
/// never runs a partial body; the cell stays at its initial value. The build
/// itself does not flag the omission (a named debt candidate — the same one
/// PLAN-1104 recorded).
#[test]
fn p1105_coin_with_emit_has_no_machine_entry() {
    let scratch = Scratch::new("coin-emit");
    let product = build(COIN_EMIT, "coin_emit.at", &scratch);
    assert!(
        !product
            .entries
            .iter()
            .any(|e| e.kind == acmod::AcmodEntryKind::Handler),
        "the `emit` handler is omitted from the module: {:?}",
        product
            .entries
            .iter()
            .map(|e| e.def_id.as_str())
            .collect::<Vec<_>>()
    );
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");
    let refused = instance.dispatch(&product, "Hit", &[1]).unwrap_err();
    assert_eq!(refused, "no machine entry for message `Hit`");
    assert_eq!(instance.cell(&product, "alive"), 1, "nothing ran");
}

/// The oracles above can tell a wrong implementation: the original
/// `verify_game3d.py` mutations (`winatfirst`, `wronghud`, `gravity30`,
/// `speed6`) and two statement-level mutations each change the machine module
/// AND break the original expectation. A mutation that only moved an anchor
/// would not count — every case here asserts the divergent VALUE.
#[test]
fn p1105_named_mutations_break_the_original_oracle() {
    let scratch = Scratch::new("mutants");
    let original = build(ROOT, "root.at", &scratch);
    let original_sha = std::fs::read(&original.module_path).unwrap();

    let replace = |source: &'static str, from: &'static str, to: &'static str| -> &'static str {
        assert!(source.contains(from), "`{from}` is in the source");
        assert_ne!(from, to);
        Box::leak(source.replacen(from, to, 1).into_boxed_str())
    };

    // `winatfirst` (the original verifier's mutant): a coin sets Won ⇒ the
    // "two coins at the goal do not win" expectation goes red.
    let winatfirst = replace(
        ROOT,
        ".bn = .bn + 1",
        ".bn = .bn + 1\n                    .status = 1",
    );
    let mutant = build(winatfirst, "winatfirst.at", &scratch);
    assert_ne!(
        std::fs::read(&mutant.module_path).unwrap(),
        original_sha,
        "a source change is a new module"
    );
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    collect(&m, &mutant, 2);
    trigger(&m, &mutant, 4);
    assert_eq!(
        round(&m, &mutant),
        (1, 1),
        "the original (2, 0) goes red with winatfirst: the first coin wins and          freezes the count"
    );

    // `wronghud` (the original verifier's mutant): the empty-count glyph
    // says `1/3`.
    let wronghud = replace(ROOT, "return \"0/3\"", "return \"1/3\"");
    let mutant = build(wronghud, "wronghud.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    assert_eq!(
        m.text(&mutant, 3),
        "1/3",
        "the original `0/3` goes red with wronghud"
    );

    // `gravity30` (the original verifier's mutant): the step is `30·dt`.
    let gravity30 = replace(
        PLAYER,
        "vy = vy - 20.0 * 0.016666668",
        "vy = vy - 30.0 * 0.016666668",
    );
    let mutant = build(gravity30, "gravity30.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    let mut seed = [0i32; 14];
    seed[1] = 8.0f32.to_bits() as i32; // airborne, rising
    m.seed_player(seed);
    m.dispatch(&mutant, "Tick", &[]).expect("Tick dispatches");
    assert_eq!(
        m.fcell(&mutant, "vy"),
        8.0 - 30.0 * TICK_DT,
        "the original 7.6666665 goes red with gravity30"
    );

    // `speed6` (the original verifier's mutant): the base speed is 6.
    let speed6 = replace(PLAYER, "speed = 4.0", "speed = 6.0");
    let mutant = build(speed6, "speed6.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    let mut seed = [0i32; 14];
    seed[0] = 1;
    seed[7] = 4.0f32.to_bits() as i32;
    seed[10] = 1;
    seed[13] = 1;
    m.seed_player(seed);
    m.dispatch(&mutant, "Tick", &[]).expect("Tick dispatches");
    assert_eq!(
        m.fcell(&mutant, "speed"),
        6.0,
        "the original 4.0 goes red with speed6"
    );

    // A statement-level mutant: the diagonal is not normalized (speed stays
    // the base 4 while both axes are held).
    let flat = replace(PLAYER, "speed = 2.82842712", "speed = 4.0");
    let mutant = build(flat, "flatdiag.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    let mut seed = [0i32; 14];
    seed[0] = 1;
    seed[7] = 4.0f32.to_bits() as i32;
    seed[10] = 1;
    seed[11] = 1;
    seed[13] = 1;
    m.seed_player(seed);
    m.dispatch(&mutant, "Tick", &[]).expect("Tick dispatches");
    assert_eq!(
        m.fcell(&mutant, "speed"),
        4.0,
        "the original 2.82842712 goes red when the diagonal is flattened"
    );

    // A statement-level mutant: the win gate drops the coin requirement.
    let freewin = replace(ROOT, "if .taken == 3 {", "if .taken == 0 {");
    let mutant = build(freewin, "freewin.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    trigger(&m, &mutant, 4);
    assert_eq!(
        round(&m, &mutant),
        (0, 1),
        "the original (0, 0) goes red when the coin gate is dropped"
    );
}

/// The un-migrated closure is not quietly admitted by the AC door: the
/// PLAN-1101 AV root, Player and Coin are refused by name — the root and the
/// Coin on their `use` imports, the Player on its package-face `view-3d`
/// block once the `use` line is gone. The component face also refuses every
/// 3D construct the migration had to drop, and a mixed int/float compare.
#[test]
fn p1105_closure_original_shape_is_refused_by_the_ac_door() {
    let scratch = Scratch::new("refusals");
    let attempt = |source: &str, stem: &str| -> String {
        let error = acmod::build(
            source,
            stem,
            LegacyWidgetAlias::Reject,
            &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
            scratch.path(),
            &[text_runtime()],
        );
        format!(
            "{:?}",
            error.expect_err("the original shape does not build")
        )
    };

    let main = attempt(CLOSURE_MAIN, "closure_main.at");
    assert_mentions(&main, "`use` is not part of this source profile");

    // The 1101 Player stops on its first package-face member: the bare
    // `Frozen` / `Ended` message tags (a `spacer` is expected at the declared
    // bare-tag slot).
    let player = attempt(CLOSURE_PLAYER, "closure_player.at");
    assert_mentions(&player, "source.age.structure");
    assert_mentions(&player, "bare-tag");

    // The 1101 Coin fixture is already component-shaped (no `use`, no
    // `view-3d`, no `model3d`): it builds on the AC door as it stands, which
    // is why the 1105 Coin only adds the original float `vx` state.
    let coin = build(CLOSURE_COIN, "closure_coin.at", &scratch);
    assert!(
        coin.entries.iter().any(|e| e.msg.as_deref() == Some("Hit")),
        "the 1101 Coin is admitted: {:?}",
        coin.entries
            .iter()
            .map(|e| e.def_id.as_str())
            .collect::<Vec<_>>()
    );

    // A bare `view-3d` scene row is not a component-face member.
    const VIEW3D: &str = "node T {\n    model {\n        n int = 0\n    }\n    view-3d {\n        cylinder3d mark {\n            position: (-30.0, 1.0, -30.0)\n            visible: false\n        }\n    }\n}\n";
    let scene = attempt(VIEW3D, "view3d.at");
    assert!(
        scene.contains("source.age.slot") || scene.contains("source.age.structure"),
        "{scene}"
    );

    // The qualified `Life.Tick` trigger exists on the package face only.
    const LIFE_TICK: &str = "node T {\n    model {\n        n int = 0\n    }\n    on Life.Tick {\n        n = 1\n    }\n}\n";
    let tick = attempt(LIFE_TICK, "life_tick.at");
    assert_mentions(&tick, "source.age.structure");

    // `model3d` is not a component-face construct.
    const MODEL3D: &str = "node T {\n    model {\n        n int = 0\n    }\n    view {\n        text \"n\" (text: .n)\n    }\n    view-3d {\n        model3d body {\n            scale: (1.0, 1.0, 1.0)\n        }\n    }\n}\n";
    let model = attempt(MODEL3D, "model3d.at");
    assert!(
        model.contains("source.age.slot") || model.contains("source.age.structure"),
        "{model}"
    );

    // A `float` cell is a genuine carrier — but a helper that takes one is
    // refused at bind (`no record type named float`), which is why the
    // original's inline statements stay inline in the migration.
    let float_helper = attempt(
        "node T {\n    model {\n        vy float = 0.0\n        g int = 1\n        pose int = 0\n    }\n    msg {\n        Tick\n    }\n    on {\n        .Tick -> {\n            pose = pose_of(g, vy)\n        }\n    }\n}\n\nfn pose_of(g int, vy float) int {\n    if g == 1 {\n        return 0\n    }\n    if vy > 0.0 {\n        return 2\n    }\n    return 3\n}\n",
        "float_helper.at",
    );
    assert_mentions(&float_helper, "no record type named `float`");

    // A mixed int/float comparison is refused: the widths must match.
    let mixed = attempt(
        "node T {\n    model {\n        n int = 0\n        vy float = 0.0\n    }\n    msg {\n        Tick\n    }\n    on {\n        .Tick -> {\n            if n > vy {\n                n = 1\n            }\n        }\n    }\n}\n",
        "mixed_cmp.at",
    );
    assert!(
        mixed.contains("same-type numeric operands") || mixed.contains("i32 vs f32"),
        "{mixed}"
    );
}

/// The off-repository cold copy: module + receipt copied OUTSIDE any repo
/// (the system temp dir), loaded from there, driven — and the released file
/// is deletable (Windows refuses to delete a mapped DLL, so a successful
/// delete proves the module was unmapped). A tampered copy is refused before
/// any entry is called.
#[test]
fn p1105_off_repo_cold_copy_release_and_tamper() {
    let scratch = Scratch::new("cold");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);

    // Cold copy: a sibling of the build dir in the system temp dir — outside
    // every repo, and removed with the scratch on drop (after the module it
    // holds has been released), also when a step below panics.
    let cold_dir = scratch.path().join("冷包 copy");
    std::fs::create_dir_all(&cold_dir).unwrap();
    let dll = cold_dir.join("platformer3d root 冷包.dll");
    std::fs::copy(&product.module_path, &dll).unwrap();
    std::fs::copy(
        &product.receipt_path,
        cold_dir.join("platformer3d root 冷包.json"),
    )
    .unwrap();

    {
        let instance = Instance::open(&dll, receipt.clone());
        instance.call0("d___age_ev_init");
        collect(&instance, &product, 3);
        trigger(&instance, &product, 4);
        assert_eq!(
            round(&instance, &product),
            (3, 1),
            "the cold copy plays the win route"
        );
        assert_eq!(instance.text(&product, 4), "Won");
    }
    std::fs::remove_file(&dll).expect("the released module is deletable: no mapping is left");

    // Tamper: one flipped byte in a copy ⇒ the module is not its receipt.
    let mut bytes = std::fs::read(&product.module_path).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    let tampered = scratch.path().join("tampered.dll");
    std::fs::write(&tampered, &bytes).unwrap();
    let refused = match acmod_load::LoadedModule::load(&tampered, &receipt) {
        Ok(_) => panic!("a tampered module does not load"),
        Err(error) => error,
    };
    assert_mentions(&format!("{refused:?}"), "acmod.module.mismatch");
}
