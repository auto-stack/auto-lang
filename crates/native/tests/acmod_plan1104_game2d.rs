//! PLAN-1104 T-02/T-03: platformer-2d's reachable G2 cells as Windows
//! MACHINE code through the landed AC loadable-module lane (`acmod` /
//! `acmod_load`, PLAN-1097/1160/1161).
//!
//! The sources are the AC component-dialect migration of the PLAN-1100
//! closure (`fixtures/plan1104_ac/*.at`). Every expectation below is an
//! INDEPENDENT oracle — the original game rules (three shards + the gate ⇒
//! Won, unmet goal does not win, danger ⇒ Failed, end states freeze, the
//! `textkit.at` glyph bodies, the snapshot bit contract) — read back from the
//! mapped module's cells and text thunks. Nothing here calls an interpreter:
//! a state change can only come from the machine export the receipt names.
//!
//! What this file does NOT claim: the physics / patrol / camera / audio /
//! scene rows / `emit` relay / real window input cells are outside the
//! component front door (PLAN-1100 P-01..08 and PLAN-1104 §9). The
//! `shard_emit` case pins that boundary as a fact, not as a pass.
//!
//! The builds link the landed text runtime; a PREPARED run exports it through
//! `ACE_TEXT_RUNTIME_LIB` (`cargo t ace-native` prepares `text-runtime`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load, MnError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const ROOT: &str = include_str!("fixtures/plan1104_ac/root.at");
const HERO: &str = include_str!("fixtures/plan1104_ac/hero.at");
const SHARD_GUARD: &str = include_str!("fixtures/plan1104_ac/shard_guard.at");
const SHARD_EMIT: &str = include_str!("fixtures/plan1104_ac/shard_emit.at");

/// The PLAN-1100 AV closure, read here only as the same-source identity the
/// AC migration is checked against and as the un-migrated negative control.
const CLOSURE_MAIN: &str = include_str!("../../av/tests/fixtures_plan1100/main.at");
const CLOSURE_HERO: &str = include_str!("../../av/tests/fixtures_plan1100/hero.at");
const TEXTKIT: &str = include_str!("../../av/tests/fixtures_plan1100/textkit.at");

/// The snapshot word: held Left = bit 0, held Right = bit 1, pressed
/// Jump = bit 8 (the original `snap_axis` / `snap_jump` contract).
const HELD_LEFT: i32 = 1;
const HELD_RIGHT: i32 = 2;
const PRESSED_JUMP: i32 = 256;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// One scratch directory per test, removed on drop. Declare it BEFORE the
/// loaded modules so it is dropped after them: Windows refuses to delete a
/// mapped DLL.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1104-{tag}-{}-{seq}", std::process::id()));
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

/// The error's text, having asserted it carries `needle`.
fn text_of(error: &MnError, needle: &str) -> String {
    let text = format!("{error:?}");
    assert!(text.contains(needle), "`{needle}` is not in {text}");
    text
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

    /// The Hero seed frame `(i32 × 5) -> i32`: every model field, in
    /// declaration order.
    fn seed_hero(&self, fields: [i32; 5]) -> i32 {
        let [a, b, c, d, e] = fields;
        // Safety: as `call0`; the carriers are the receipt's five `i32`.
        unsafe {
            let f: extern "C" fn(i32, i32, i32, i32, i32) -> i32 =
                std::mem::transmute(self.entry_symbol("d___age_ev_seed").address());
            f(a, b, c, d, e)
        }
    }

    /// The current value of the `i32` state cell named `name`.
    fn cell(&self, product: &acmod::AcmodProduct, name: &str) -> i32 {
        let cell = product
            .cells
            .iter()
            .find(|c| c.name == name)
            .expect("cell named");
        assert_eq!(cell.width, 4, "an i32 carrier");
        let symbol = self.module.symbol(&cell.symbol).unwrap();
        // Safety: the cell is the module's i32 state, borrowed for the
        // symbol's lifetime.
        unsafe { *(symbol.address() as *const i32) }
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

/// The round root's `(state, coins)` — G2-06's original expectation:
/// 0 = Playing, 1 = Won, 2 = Failed.
fn round(instance: &Instance, product: &acmod::AcmodProduct) -> (i32, i32) {
    (
        instance.cell(product, "state"),
        instance.cell(product, "coins"),
    )
}

fn got(instance: &Instance, product: &acmod::AcmodProduct, times: usize) {
    for _ in 0..times {
        instance
            .dispatch(product, "Got", &[1])
            .expect("Got dispatches");
    }
}

/// `(vy, grounded, pose, facing)` after one Tick of a Hero seeded with
/// `(vy, grounded, pose, facing, snap)`.
fn hero_tick(
    instance: &Instance,
    product: &acmod::AcmodProduct,
    seed: [i32; 5],
) -> (i32, i32, i32, i32) {
    instance.seed_hero(seed);
    instance
        .dispatch(product, "Tick", &[])
        .expect("Tick dispatches");
    (
        instance.cell(product, "vy"),
        instance.cell(product, "grounded"),
        instance.cell(product, "pose"),
        instance.cell(product, "facing"),
    )
}

/// Everything from `head` up to the next closing brace on its own line.
fn node_body<'a>(source: &'a str, head: &str) -> &'a str {
    let start = source
        .find(head)
        .unwrap_or_else(|| panic!("`{head}` not found"));
    let rest = &source[start..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("node `{head}` does not close"));
    rest[..end].trim()
}

/// The `node Game { … }` of the AC root is byte-for-byte the PLAN-1100 root
/// minus its `view-2d` block (the one member the AC migration removes), and
/// the two HUD glyph functions are the original `textkit.at` bodies (only
/// the package face's `pub` is dropped): the same source, not a re-statement
/// of it.
#[test]
fn p1104_root_is_the_1100_node_and_the_original_textkit_bodies() {
    let scene = "    view-2d {";
    let start = CLOSURE_MAIN
        .find(scene)
        .expect("the PLAN-1100 root has a scene block");
    let end = start
        + CLOSURE_MAIN[start..]
            .find("\n    }\n")
            .expect("the scene block closes");
    let end = end + "\n    }\n".len();
    let without_scene = format!("{}{}", &CLOSURE_MAIN[..start], &CLOSURE_MAIN[end..]);
    assert!(
        without_scene.contains("text hud_coins_glyphs(coins) {}"),
        "the rest of the node stays"
    );
    assert!(
        !without_scene.contains("view-2d"),
        "only the scene block is gone"
    );
    assert_eq!(
        node_body(ROOT, "node Game {"),
        node_body(&without_scene, "node Game {")
    );
    for glyph in ["hud_coins_glyphs", "hud_phase_glyphs"] {
        assert_eq!(
            node_body(ROOT, &format!("fn {glyph}")),
            node_body(TEXTKIT, &format!("pub fn {glyph}"))
                .strip_prefix("pub ")
                .unwrap(),
            "{glyph} body"
        );
    }
    // The migration's two removals are the two package-face constructs (the
    // head comment may NAME them; neither is a member of the source).
    assert!(
        ROOT.contains("text hud_coins_glyphs(coins) {}"),
        "the HUD leaf stays"
    );
    assert!(!ROOT.contains("\nuse "), "no `use` on the component face");
    assert!(
        !ROOT.contains("\n    view-2d {"),
        "no `view-2d` member on the component face"
    );
}

/// V-AC-RECEIPT: the receipt names exactly what the SOURCE says — one init,
/// one two-field seed, three one-`int` handlers, two text leaves with host
/// thunks, and the two state cells. Written from the source, never from the
/// product.
#[test]
fn p1104_root_receipt_matches_the_source_oracle() {
    let scratch = Scratch::new("root-receipt");
    let product = build(ROOT, "root.at", &scratch);
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["state", "coins"]
    );

    let handlers: Vec<(&str, &str, usize)> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Handler)
        .map(|e| (e.msg.as_deref().unwrap(), e.def_id.as_str(), e.params.len()))
        .collect();
    assert_eq!(
        handlers,
        [
            ("Got", "d___age_ev_on_Got", 1),
            ("Reached", "d___age_ev_on_Reached", 1),
            ("Perished", "d___age_ev_on_Perished", 1),
        ],
        "the three block-form payload arms, in source order"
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
    assert_eq!(
        product
            .entries
            .iter()
            .filter(|e| e.kind == acmod::AcmodEntryKind::Seed)
            .count(),
        1
    );
    assert_eq!(
        product
            .entries
            .iter()
            .filter(|e| e.kind == acmod::AcmodEntryKind::Init)
            .count(),
        1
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
        "a fresh instance starts Playing with no shard"
    );
}

/// G2-06 on machine code — the win route: all three shards and then the
/// gate ⇒ Won; two shards or none at the gate do not win (the original
/// unmet-goal rule).
#[test]
fn p1104_root_round_win_requires_all_shards() {
    let scratch = Scratch::new("root-win");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "game.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");

    // Three shards + the gate ⇒ Won.
    got(&a, &product, 3);
    assert_eq!(
        round(&a, &product),
        (0, 3),
        "three shards, still Playing before the gate"
    );
    a.dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(round(&a, &product), (1, 3), "three shards + the gate ⇒ Won");

    // Two shards at the gate: no win.
    let b = Instance::open(
        &instance_copy(&scratch, &product, "b", "game.dll"),
        receipt.clone(),
    );
    b.call0("d___age_ev_init");
    got(&b, &product, 2);
    b.dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(
        round(&b, &product),
        (0, 2),
        "two shards at the gate do not win"
    );

    // No shard at the gate: no win.
    let c = Instance::open(&instance_copy(&scratch, &product, "c", "game.dll"), receipt);
    c.call0("d___age_ev_init");
    c.dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(
        round(&c, &product),
        (0, 0),
        "no shard at the gate does not win"
    );
}

/// G2-06 on machine code — the fail route and the end-state freeze: danger ⇒
/// Failed; Won then Perished keeps the round (the count still follows the
/// event); Failed then all shards + the gate does not win; another instance
/// of the same definition is untouched.
#[test]
fn p1104_root_round_fail_and_endstate_freeze() {
    let scratch = Scratch::new("root-fail");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "game.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");

    // Danger ⇒ Failed.
    a.dispatch(&product, "Perished", &[1])
        .expect("Perished dispatches");
    assert_eq!(round(&a, &product), (2, 0), "a foe / the fall ⇒ Failed");

    // Won freezes: Perished afterwards does not change the round; the count
    // still follows its own event.
    let b = Instance::open(
        &instance_copy(&scratch, &product, "b", "game.dll"),
        receipt.clone(),
    );
    b.call0("d___age_ev_init");
    got(&b, &product, 3);
    b.dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    b.dispatch(&product, "Perished", &[1])
        .expect("Perished dispatches");
    got(&b, &product, 1);
    assert_eq!(
        round(&b, &product),
        (1, 4),
        "Won then Perished keeps the round"
    );

    // Failed freezes: all shards + the gate afterwards do not win. The
    // untouched third instance is isolated from both trajectories.
    let c = Instance::open(&instance_copy(&scratch, &product, "c", "game.dll"), receipt);
    c.call0("d___age_ev_init");
    got(&a, &product, 3);
    a.dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(
        round(&a, &product),
        (2, 3),
        "Failed then all shards + the gate does not win"
    );
    assert_eq!(
        round(&c, &product),
        (0, 0),
        "the third instance was never dispatched"
    );
}

/// G2-09's text face on machine code: the `n/3` shard glyph and the phase
/// glyph follow the round through the host thunks.
#[test]
fn p1104_hud_text_follows_the_round() {
    let scratch = Scratch::new("root-hud");
    let product = build(ROOT, "root.at", &scratch);
    let instance = Instance::open_in_place(&product);
    let hud = |instance: &Instance| [instance.text(&product, 5), instance.text(&product, 6)];

    instance.call0("d___age_ev_init");
    assert_eq!(hud(&instance), ["0", "Playing"], "a fresh round");
    got(&instance, &product, 2);
    assert_eq!(hud(&instance), ["2", "Playing"]);
    got(&instance, &product, 1);
    instance
        .dispatch(&product, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(hud(&instance), ["3", "Won"], "three shards and the gate");

    let failed = Instance::open_in_place(&product);
    failed.call0("d___age_ev_init");
    failed
        .dispatch(&product, "Perished", &[1])
        .expect("Perished dispatches");
    assert_eq!(hud(&failed), ["0", "Failed"]);
}

/// G2-02's single-jump gate and G2-08's pose on machine code. The input word
/// stands in for the input snapshot service (outside the front door): held
/// Left = bit 0, held Right = bit 1, pressed Jump = bit 8. `vy` is the
/// migration's int projection of the original float (reachable values 0 and
/// 8 only — the gravity step is outside the door, so the domain is closed).
#[test]
fn p1104_hero_jump_gate_and_pose() {
    let scratch = Scratch::new("hero-jump");
    let product = build(HERO, "hero.at", &scratch);
    assert_eq!(
        product
            .entries
            .iter()
            .map(|c| c.def_id.as_str())
            .collect::<Vec<_>>(),
        [
            "d___age_ev_init",
            "d___age_ev_seed",
            "d___age_ev_on_Tick",
            "d___age_ev_text_0",
            "d___age_ev_text_1"
        ]
    );
    assert_eq!(
        product.entries[2].params,
        Vec::<String>::new(),
        "the Tick arm carries no payload"
    );
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    // Seed order is the declaration order: (vy, grounded, pose, facing, snap).
    // Standing still: idle(0).
    assert_eq!(
        hero_tick(&instance, &product, [0, 1, 9, 1, 0]),
        (0, 1, 0, 1),
        "grounded, no input ⇒ idle"
    );
    // Grounded + pressed Jump: the single jump (vy = 8).
    assert_eq!(
        hero_tick(&instance, &product, [0, 1, 9, 1, PRESSED_JUMP]),
        (8, 1, 0, 1),
        "grounded jump"
    );
    // Pressing Jump again in the air: no second jump (vy is kept).
    assert_eq!(
        hero_tick(&instance, &product, [0, 0, 9, 1, PRESSED_JUMP]),
        (0, 0, 3, 1),
        "no double jump"
    );
    // Airborne rising: rise(2); airborne falling: fall(3).
    assert_eq!(
        hero_tick(&instance, &product, [8, 0, 9, 1, 0]),
        (8, 0, 2, 1),
        "rise"
    );
    assert_eq!(
        hero_tick(&instance, &product, [0, 0, 9, 1, 0]),
        (0, 0, 3, 1),
        "fall"
    );
}

/// G2-08's facing on machine code: walking right ⇒ facing 1, walking left ⇒
/// facing -1; walking on the ground is run(1).
#[test]
fn p1104_hero_facing_follows_the_input_word() {
    let scratch = Scratch::new("hero-facing");
    let product = build(HERO, "hero.at", &scratch);
    let instance = Instance::open_in_place(&product);
    instance.call0("d___age_ev_init");

    assert_eq!(
        hero_tick(&instance, &product, [0, 1, 9, -1, HELD_RIGHT]),
        (0, 1, 1, 1),
        "right: run, facing right"
    );
    assert_eq!(
        hero_tick(&instance, &product, [0, 1, 9, 1, HELD_LEFT]),
        (0, 1, 1, -1),
        "left: run, facing left"
    );
    // Nothing held: the facing is kept.
    assert_eq!(
        hero_tick(&instance, &product, [0, 0, 9, -1, 0]),
        (0, 0, 3, -1),
        "no input keeps the facing"
    );
}

/// G2-04's one-shot `present` guard on machine code: the first Grab clears
/// it, a second Grab changes nothing, and another instance keeps its own.
/// This is the guard WITHOUT the original `emit .Got(1)` — the relay to the
/// root's count is not reachable here (see the `shard_emit` case).
#[test]
fn p1104_shard_present_guard_is_one_shot() {
    let scratch = Scratch::new("shard-guard");
    let product = build(SHARD_GUARD, "shard_guard.at", &scratch);
    let receipt = receipt(&product);
    let a = Instance::open(
        &instance_copy(&scratch, &product, "a", "shard.dll"),
        receipt.clone(),
    );
    a.call0("d___age_ev_init");
    assert_eq!(a.cell(&product, "present"), 1, "an uncollected shard");

    a.dispatch(&product, "Grab", &[1]).expect("Grab dispatches");
    assert_eq!(a.cell(&product, "present"), 0, "the first Grab collects");
    a.dispatch(&product, "Grab", &[1]).expect("Grab dispatches");
    assert_eq!(
        a.cell(&product, "present"),
        0,
        "a second Grab finds nothing"
    );

    let b = Instance::open(
        &instance_copy(&scratch, &product, "b", "shard.dll"),
        receipt,
    );
    b.call0("d___age_ev_init");
    assert_eq!(
        b.cell(&product, "present"),
        1,
        "the other instance is not collected by A's Grab"
    );

    // The arity check runs before any call frame: a payload-less Grab is a
    // named refusal and leaves the state alone.
    let refused = a.dispatch(&product, "Grab", &[]).unwrap_err();
    assert!(refused.contains("carries 1 i32 value(s)"), "{refused}");
    assert_eq!(a.cell(&product, "present"), 0);
}

/// An honest boundary, NOT a pass for G2-04: the Shard whose Grab keeps the
/// original `emit .Got(1)` builds (exit 0) but its receipt has NO handler
/// entry — a `body_foreign` handler gets no check function (the PLAN-980 #6o
/// contract), so the AC module has nothing to dispatch. The host refuses by
/// name and never runs a partial body; the cell stays at its initial value.
/// The build itself does not flag the omission (a named debt candidate).
#[test]
fn p1104_shard_with_emit_has_no_machine_entry() {
    let scratch = Scratch::new("shard-emit");
    let product = build(SHARD_EMIT, "shard_emit.at", &scratch);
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
    let refused = instance.dispatch(&product, "Grab", &[1]).unwrap_err();
    assert_eq!(refused, "no machine entry for message `Grab`");
    assert_eq!(instance.cell(&product, "present"), 1, "nothing ran");
}

/// The oracles above can tell a wrong implementation: the original
/// `verify_game2d.py` mutation (`winatfirst`) and five
/// statement-level mutations each change the machine module AND break the
/// original expectation. A mutation that only moved an anchor would not
/// count — every case here asserts the divergent VALUE.
#[test]
fn p1104_named_mutations_break_the_original_oracle() {
    let scratch = Scratch::new("mutants");
    let original = build(ROOT, "root.at", &scratch);
    let original_sha = std::fs::read(&original.module_path).unwrap();

    let replace = |source: &'static str, from: &'static str, to: &'static str| -> &'static str {
        assert!(source.contains(from), "`{from}` is in the source");
        assert_ne!(from, to);
        Box::leak(source.replacen(from, to, 1).into_boxed_str())
    };

    // `winatfirst`: collecting sets Won ⇒ the "two shards at the gate do not
    // win" expectation goes red.
    let winatfirst = replace(
        ROOT,
        "coins = coins + 1",
        "coins = coins + 1\n            state = 1",
    );
    let mutant = build(winatfirst, "winatfirst.at", &scratch);
    assert_ne!(
        std::fs::read(&mutant.module_path).unwrap(),
        original_sha,
        "a source change is a new module"
    );
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    got(&m, &mutant, 2);
    m.dispatch(&mutant, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(round(&m, &mutant), (1, 2), "the original (0, 2) goes red");

    // The gate's phase parameter: `ph == 1` → `ph == 2` ⇒ three shards at
    // the gate no longer win.
    let gate_param = replace(ROOT, "if ph == 1 {", "if ph == 2 {");
    let mutant = build(gate_param, "gate_param.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    got(&m, &mutant, 3);
    m.dispatch(&mutant, "Reached", &[1])
        .expect("Reached dispatches");
    assert_eq!(round(&m, &mutant), (0, 3), "the original (1, 3) goes red");

    // `keepcoin` (a statement-level mutation, not the verifier's `misscoin`,
    // which drops the `emit`): the shard is never cleared.
    let keepcoin = replace(
        SHARD_GUARD,
        "                present = 0",
        "                present = 1",
    );
    let mutant = build(keepcoin, "keepcoin.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    m.dispatch(&mutant, "Grab", &[1]).expect("Grab dispatches");
    assert_eq!(m.cell(&mutant, "present"), 1, "the original 0 goes red");

    // The jump: `vy = 8` → `vy = 9`.
    let jump = replace(HERO, "vy = 8\n", "vy = 9\n");
    let mutant = build(jump, "jump9.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    assert_eq!(
        hero_tick(&m, &mutant, [0, 1, 9, 1, PRESSED_JUMP]).0,
        9,
        "the original 8 goes red"
    );

    // The pose threshold reversed: rising is judged as falling.
    let threshold = replace(
        HERO,
        "    if vy > 0 {\n        return 2",
        "    if vy < 0 {\n        return 2",
    );
    let mutant = build(threshold, "threshold.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    assert_eq!(
        hero_tick(&m, &mutant, [8, 0, 9, 1, 0]).2,
        3,
        "the original rise(2) goes red"
    );

    // Facing: left keeps facing right.
    let facing = replace(HERO, "facing = -1", "facing = 1");
    let mutant = build(facing, "facing.at", &scratch);
    let m = Instance::open_in_place(&mutant);
    m.call0("d___age_ev_init");
    assert_eq!(
        hero_tick(&m, &mutant, [0, 1, 9, 1, HELD_LEFT]).3,
        1,
        "the original -1 goes red"
    );
}

/// The un-migrated closure is not quietly admitted by the AC door: the
/// PLAN-1100 AV root (its `use` imports) is refused by name; its Hero (the
/// package-face `view-2d` block) and a `Life.Tick` arm are refused with a
/// structure diagnostic at the offending construct; a float state cell is
/// refused at verify.
#[test]
fn p1104_closure_original_shape_is_refused_by_the_ac_door() {
    let scratch = Scratch::new("refusals");
    let attempt = |source: &str, stem: &str| -> String {
        let error = acmod::build(
            source,
            stem,
            LegacyWidgetAlias::Reject,
            &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
            scratch.path(),
            &[text_runtime()],
        )
        .expect_err("the original shape does not build");
        format!("{error:?}")
    };

    let main = attempt(CLOSURE_MAIN, "closure_main.at");
    assert!(
        main.contains("`use` is not part of this source profile"),
        "{main}"
    );

    // The PLAN-1100 Hero is refused at its `view-2d` block (a package-face
    // member): a structure diagnostic at the offending construct.
    let hero = attempt(CLOSURE_HERO, "closure_hero.at");
    assert!(
        hero.contains("unexpected token in a `model` field"),
        "{hero}"
    );

    // The same Hero with only the trigger kept as the original `Life.Tick`
    // (the qualified name exists on the package face only).
    const LIFE_TICK: &str = "node Hero {\n    model {\n        vy int = 0\n    }\n    view {\n        text \"0\" (text: .vy)\n    }\n    on Life.Tick {\n        vy = 1\n    }\n}\n";
    let tick = attempt(LIFE_TICK, "life_tick.at");
    assert!(tick.contains("source.age.structure"), "{tick}");

    // A payload-less arm built against a payload-carrying message is refused
    // before any module exists.
    let arity = attempt(
        &SHARD_GUARD.replace(".Grab(ph) -> {", ".Grab -> {"),
        "arity.at",
    );
    assert!(arity.contains("component-frontdoor"), "{arity}");

    // A float state cell: the reason the migration projects `vy` as an int.
    // `float` parses as a model type, but an assigned float cell is refused
    // at verify — the carrier is an i32.
    let float_cell = HERO.replace(
        "        vy int = 0
",
        "        vy float = 0.0
",
    );
    assert_ne!(float_cell, HERO, "the variant carries a float cell");
    let float = attempt(&float_cell, "float_cell.at");
    assert!(float.contains("expected i32, found f32"), "{float}");
}

/// The off-repository cold copy: module + receipt copied OUTSIDE any repo
/// (the system temp dir), loaded from there, driven, released — and the
/// released file is deletable (Windows refuses to delete a mapped DLL, so a
/// successful delete proves the module was unmapped). A tampered copy is
/// refused before any entry is called.
#[test]
fn p1104_off_repo_cold_copy_release_and_tamper() {
    let scratch = Scratch::new("cold");
    let product = build(ROOT, "root.at", &scratch);
    let receipt = receipt(&product);

    // Cold copy: a sibling of the build dir in the system temp dir — outside
    // every repo, and removed with the scratch on drop (after the module it
    // holds has been released), also when a step below panics.
    let cold_dir = scratch.path().join("冷包 copy");
    std::fs::create_dir_all(&cold_dir).unwrap();
    let cold = &cold_dir;
    let dll = cold.join("platformer2d root 冷包.dll");
    std::fs::copy(&product.module_path, &dll).unwrap();
    std::fs::copy(
        &product.receipt_path,
        cold.join("platformer2d root 冷包.json"),
    )
    .unwrap();

    {
        let instance = Instance::open(&dll, receipt.clone());
        instance.call0("d___age_ev_init");
        got(&instance, &product, 3);
        instance
            .dispatch(&product, "Reached", &[1])
            .expect("Reached dispatches");
        assert_eq!(
            round(&instance, &product),
            (1, 3),
            "the cold copy plays the win route"
        );
        assert_eq!(instance.text(&product, 6), "Won");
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
    text_of(&refused, "acmod.module.mismatch");
}
