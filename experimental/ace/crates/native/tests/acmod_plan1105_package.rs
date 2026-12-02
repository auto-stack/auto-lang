//! PLAN-1105 T-06: the PLAN-1101 3D closure as a **package-lane** AC module.
//!
//! The component face (`acmod::build`, single file/single `node`) refuses four
//! of the five PLAN-1101 modules (`use`, `view-3d`, a bare `msg` tag, and a
//! function-only module) — see `acmod_plan1105_game3d` for that bounded set.
//! The package lane (`acmod::build_root_package*`, PLAN-1166 T-03) binds the
//! whole graph and produces a **state-root** module instead, and it accepts the
//! original closure unmodified: multi-module `use`, `view-3d` scene and
//! instance rows, `Life.Tick(dt)`, `objects3d`/`triggers`/`presentation3d`
//! declarations, resource modules.
//!
//! The one thing that did NOT work (a defect this plan fixed): an entry module
//! that declares several components had no root selector. The derivation took
//! the first component in the entry module, so the PLAN-1101 root — which
//! declares `Platform` and `Marker` ahead of `Game` — silently produced a
//! module with zero cells and zero handlers, and the build still exited 0.
//! Now the root is named, and an unnamed ambiguous entry module is a named
//! refusal.
//!
//! What this file does NOT claim: the host service table (`input.*`,
//! `camera3d.*`, `refs.body.*`, `clips.*`, `sfx.play`, `round.request`,
//! `events.*`, `objects.despawn_batch`, `spawn`/`bind`) is still outside the
//! module: those calls are resolved as service ids the host must supply, and
//! running the game end-to-end needs that host. This file proves the closure
//! compiles, maps, and answers the root's own state machine.
//!
//! The builds link the landed text runtime; a PREPARED run exports it through
//! `ACE_TEXT_RUNTIME_LIB` (`cargo t ace-native` prepares `text-runtime`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::PackageModuleInput;
use ace_native::{acmod, acmod_load};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The PLAN-1101 AV closure, byte for byte — the same-source input the AV lane
/// runs. No AC-dialect re-migration: this is the original 3D game.
const MAIN: &str = include_str!("../../av/tests/fixtures_plan1101/main.at");
const PLAYER: &str = include_str!("../../av/tests/fixtures_plan1101/player.at");
const COIN: &str = include_str!("../../av/tests/fixtures_plan1101/coin.at");
const BOUNDARY: &str = include_str!("../../av/tests/fixtures_plan1101/boundary.at");
const HUDMAP: &str = include_str!("../../av/tests/fixtures_plan1101/hudmap.at");

/// The original `triggers { ca_hit, cb_hit, cc_hit, hazard_hit, goal_hit,
/// void1_hit, void2_hit }` declaration order.
const TRIGGER_COINS: [i32; 3] = [0, 1, 2];
const TRIGGER_HAZARD: i32 = 3;
const TRIGGER_GOAL: i32 = 4;
const TRIGGER_PITS: [i32; 2] = [5, 6];

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1105pkg-{tag}-{}-{seq}", std::process::id()));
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

/// The five closure modules, all in one package (the closure's `use` lines are
/// single-segment module imports).
fn closure() -> Vec<PackageModuleInput> {
    vec![
        unit("main", MAIN),
        unit("player", PLAYER),
        unit("coin", COIN),
        unit("boundary", BOUNDARY),
        unit("hudmap", HUDMAP),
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

/// One loaded state-root module: the root region the entries take, plus the
/// receipt's field readers.
struct Rooted {
    module: acmod_load::LoadedModule,
    receipt: acmod_load::Receipt,
}

impl Rooted {
    fn open(product: &acmod::AcmodProduct, path: &Path) -> Self {
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
        let module = acmod_load::LoadedModule::load(path, &receipt).expect("module loads");
        Self { module, receipt }
    }

    /// The zeroed root region the module's entries operate on.
    fn root(&self) -> Vec<u64> {
        let state = self.receipt.state.as_ref().expect("root mode");
        vec![0u64; (state.size as usize).div_ceil(8)]
    }

    fn symbol(&self, name: &str) -> acmod_load::Symbol<'_> {
        self.module.symbol(name).expect("export")
    }

    /// `(root: i64) -> i32` — init, seed, release.
    fn call_state(&self, symbol: &str, root: &mut [u64]) -> i32 {
        // Safety: the wrapper frame is `(i64) -> i32` per the receipt.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(self.symbol(symbol).address());
            f(root.as_mut_ptr() as i64)
        }
    }

    /// `(root: i64, payload: i32) -> i32` — a handler with one `int` carrier.
    fn call_handler(&self, symbol: &str, root: &mut [u64], payload: i32) -> i32 {
        // Safety: the wrapper frame is `(i64, i32) -> i32` per the receipt.
        unsafe {
            let f: extern "C" fn(i64, i32) -> i32 =
                std::mem::transmute(self.symbol(symbol).address());
            f(root.as_mut_ptr() as i64, payload)
        }
    }

    /// Read one `int` state cell by receipt order. The field reader's frame is
    /// `(state: i64, out: i64, cap: i32, status: i64) -> i32` (the same shape
    /// `acmod_package_lane` reads text cells with; an `int` cell writes four
    /// bytes).
    fn cell(&self, index: usize, root: &[u64]) -> i32 {
        let s = self.symbol(&self.receipt.cell_symbols[index]);
        let mut buffer = vec![0u8; 8];
        let mut status: i32 = 0;
        // Safety: the export is the receipt-named field reader; the buffer is
        // writable for its whole length.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_ptr() as i64,
                buffer.as_mut_ptr() as i64,
                buffer.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "field read status");
        assert!(
            written >= 4,
            "an int cell answers at least four bytes (got {written})"
        );
        i32::from_ne_bytes(buffer[..4].try_into().unwrap())
    }

    /// Read a text leaf through its receipt-named host thunk.
    fn text(&self, product: &acmod::AcmodProduct, ordinal: usize, root: &[u64]) -> String {
        let entry = product
            .entries
            .iter()
            .find(|e| e.ordinal as usize == ordinal)
            .expect("text entry");
        let thunk = entry.thunk.as_deref().expect("a thunk");
        let mut buffer = vec![0u8; 64];
        // Safety: `(root: i64, out: i64, cap: i32) -> i32` thunk frame.
        let len = unsafe {
            let f: extern "C" fn(i64, i64, i32) -> i32 =
                std::mem::transmute(self.symbol(thunk).address());
            f(
                root.as_ptr() as i64,
                buffer.as_mut_ptr() as i64,
                buffer.len() as i32,
            )
        };
        assert!(len > 0, "text fits the buffer (got {len})");
        String::from_utf8(buffer[..len as usize].to_vec()).expect("UTF-8")
    }

    fn entry(&self, product: &acmod::AcmodProduct, kind: &str, msg: Option<&str>) -> String {
        product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("no {kind} entry for {msg:?}"))
            .symbol
            .clone()
    }
}

/// The root's `(taken, status)`.
fn round(r: &Rooted, root: &mut [u64]) -> (i32, i32) {
    (r.cell(0, root), r.cell(1, root))
}

/// The original closure compiles as a state-root module under the named root
/// `Game`: the six model cells, one `Trigger(int)` handler, two HUD leaves, and
/// a package receipt naming every bound module.
#[test]
fn p1105pkg_the_original_3d_closure_builds_as_a_state_root_module() {
    let scratch = Scratch::new("build");
    let product = build(&scratch, &closure(), Some("Game")).expect("the original closure builds");

    // The receipt is the package identity: entry + every bound module.
    for key in [
        "app::main",
        "app::player",
        "app::coin",
        "app::boundary",
        "app::hudmap",
    ] {
        assert!(
            product
                .receipt_json
                .contains(&format!("\"key\": \"{key}\"")),
            "the receipt names `{key}`"
        );
    }
    assert!(
        product.receipt_json.contains("\"state_mode\": \"root\""),
        "the package lane's product is a state root"
    );
    assert_eq!(product.hir_profile, "AgePackage");

    // The root's own surface — the same six fields the original `main.at`
    // declares, in declaration order.
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["taken", "status", "b1", "b2", "b3", "bn"],
        "the root's model fields, in the original declaration order"
    );
    assert!(
        product.cells.iter().all(|c| c.width == 4),
        "every root cell is a 4-byte carrier"
    );

    let handlers: Vec<(&str, &str)> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Handler)
        .map(|e| (e.msg.as_deref().unwrap(), e.def_id.as_str()))
        .collect();
    assert_eq!(
        handlers,
        [("Trigger", "d___age_ev_on_Trigger")],
        "the root's one event arm"
    );
    let trigger = product
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Trigger"))
        .unwrap();
    assert_eq!(
        trigger.payload,
        vec!["int".to_string()],
        "the arm carries the original `int` trigger word"
    );

    let texts: Vec<_> = product
        .entries
        .iter()
        .filter(|e| e.kind == acmod::AcmodEntryKind::Text)
        .collect();
    assert_eq!(
        texts.len(),
        2,
        "the two HUD leaves (`count_text`, `status_text`)"
    );
    assert!(
        texts.iter().all(|e| e.thunk.is_some()),
        "each HUD leaf reaches the host through a thunk"
    );

    // The module is its receipt before any entry runs.
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
    acmod_load::verify(&receipt, &std::fs::read(&product.module_path).unwrap())
        .expect("the module is its receipt");
}

/// G3-04/G3-05 on the ORIGINAL source: three coins then the goal ⇒ Won; two
/// coins or none at the goal do not win; the hazard and both pits ⇒ Failed;
/// the end states freeze; each trigger resets the flag block.
#[test]
fn p1105pkg_the_original_root_state_machine_runs() {
    let scratch = Scratch::new("machine");
    let product = build(&scratch, &closure(), Some("Game")).expect("build");
    let rooted = Rooted::open(&product, &product.module_path);
    let init = rooted.entry(&product, "init", None);
    let trigger = rooted.entry(&product, "handler", Some("Trigger"));

    let mut root = rooted.root();
    assert_eq!(rooted.call_state(&init, &mut root), 0, "init");
    assert_eq!(
        round(&rooted, &mut root),
        (0, 0),
        "a fresh round is Playing"
    );

    // Three coins, one trigger word each.
    for pr in TRIGGER_COINS {
        assert_eq!(rooted.call_handler(&trigger, &mut root, pr), 0);
    }
    assert_eq!(
        round(&rooted, &mut root),
        (3, 0),
        "three coins, still Playing before the goal"
    );
    assert_eq!(rooted.call_handler(&trigger, &mut root, TRIGGER_GOAL), 0);
    assert_eq!(
        round(&rooted, &mut root),
        (3, 1),
        "three coins + the goal ⇒ Won"
    );

    // Two coins at the goal do not win.
    let mut second = rooted.root();
    rooted.call_state(&init, &mut second);
    for pr in &TRIGGER_COINS[..2] {
        rooted.call_handler(&trigger, &mut second, *pr);
    }
    rooted.call_handler(&trigger, &mut second, TRIGGER_GOAL);
    assert_eq!(
        round(&rooted, &mut second),
        (2, 0),
        "two coins at the goal do not win"
    );

    // The hazard and both pits ⇒ Failed.
    for pr in std::iter::once(TRIGGER_HAZARD).chain(TRIGGER_PITS) {
        let mut failed = rooted.root();
        rooted.call_state(&init, &mut failed);
        rooted.call_handler(&trigger, &mut failed, pr);
        assert_eq!(round(&rooted, &mut failed), (0, 2), "trigger {pr} ⇒ Failed");
    }

    // Won freezes: a hazard afterwards keeps the round.
    let mut won = rooted.root();
    rooted.call_state(&init, &mut won);
    for pr in TRIGGER_COINS {
        rooted.call_handler(&trigger, &mut won, pr);
    }
    rooted.call_handler(&trigger, &mut won, TRIGGER_GOAL);
    rooted.call_handler(&trigger, &mut won, TRIGGER_HAZARD);
    assert_eq!(
        round(&rooted, &mut won),
        (3, 1),
        "Won then a hazard keeps the round"
    );

    // The gate is `status == 0` ("Playing"), not "not Won": a Failed round
    // never counts again.
    let mut frozen = rooted.root();
    rooted.call_state(&init, &mut frozen);
    rooted.call_handler(&trigger, &mut frozen, TRIGGER_HAZARD);
    for pr in TRIGGER_COINS {
        rooted.call_handler(&trigger, &mut frozen, pr);
    }
    rooted.call_handler(&trigger, &mut frozen, TRIGGER_GOAL);
    assert_eq!(
        round(&rooted, &mut frozen),
        (0, 2),
        "Failed stays Failed and no coin counts"
    );
    // … and the flag block never opened on that instance.
    for index in 2..6 {
        assert_eq!(rooted.cell(index, &mut frozen), 0, "cell {index} stays 0");
    }

    assert_eq!(
        rooted.call_state(
            &rooted.receipt.state.as_ref().unwrap().release_entry.clone(),
            &mut root
        ),
        0,
        "release"
    );
}

/// G3-08 on the ORIGINAL source: the HUD glyph bodies are the original
/// `hudmap.at` ones and follow the round through the host thunks.
#[test]
fn p1105pkg_the_original_hud_text_follows_the_round() {
    let scratch = Scratch::new("hud");
    let product = build(&scratch, &closure(), Some("Game")).expect("build");
    let rooted = Rooted::open(&product, &product.module_path);
    let init = rooted.entry(&product, "init", None);
    let trigger = rooted.entry(&product, "handler", Some("Trigger"));

    let mut root = rooted.root();
    rooted.call_state(&init, &mut root);
    assert_eq!(
        [
            rooted.text(&product, 3, &mut root),
            rooted.text(&product, 4, &mut root)
        ],
        ["0/3".to_string(), "Playing".to_string()],
        "a fresh round"
    );
    for pr in &TRIGGER_COINS[..2] {
        rooted.call_handler(&trigger, &mut root, *pr);
    }
    assert_eq!(
        [
            rooted.text(&product, 3, &mut root),
            rooted.text(&product, 4, &mut root)
        ],
        ["2/3".to_string(), "Playing".to_string()]
    );
    rooted.call_handler(&trigger, &mut root, TRIGGER_COINS[2]);
    rooted.call_handler(&trigger, &mut root, TRIGGER_GOAL);
    assert_eq!(
        [
            rooted.text(&product, 3, &mut root),
            rooted.text(&product, 4, &mut root)
        ],
        ["3/3".to_string(), "Won".to_string()],
        "three coins and the goal"
    );

    let mut failed = rooted.root();
    rooted.call_state(&init, &mut failed);
    rooted.call_handler(&trigger, &mut failed, TRIGGER_HAZARD);
    assert_eq!(
        [
            rooted.text(&product, 3, &mut failed),
            rooted.text(&product, 4, &mut failed)
        ],
        ["0/3".to_string(), "Failed".to_string()]
    );
}

/// The defect this phase fixed, pinned: an entry module that declares several
/// components and names none is a NAMED refusal, not a silently empty module.
/// Naming a component the module does not declare is refused with the declared
/// names. Both were previously indistinguishable from success.
#[test]
fn p1105pkg_an_ambiguous_entry_module_is_a_named_refusal() {
    let scratch = Scratch::new("ambiguous");

    let unnamed =
        build(&scratch, &closure(), None).expect_err("an unnamed 3-component root refuses");
    assert!(
        unnamed.contains("declares 3 components") && unnamed.contains("name the root node"),
        "the refusal counts the components and asks for the root: {unnamed}"
    );
    for declared in ["Platform", "Marker", "Game"] {
        assert!(
            unnamed.contains(declared),
            "the refusal lists the declared component `{declared}`: {unnamed}"
        );
    }

    let missing = build(&scratch, &closure(), Some("Nope")).expect_err("an unknown node refuses");
    assert!(
        missing.contains("no component named `Nope`"),
        "the refusal names the missing component: {missing}"
    );
    assert!(
        missing.contains("Platform, Marker, Game"),
        "the refusal lists what the module does declare: {missing}"
    );

    // A single-component entry module still needs no selector.
    let solo = vec![unit(
        "main",
        "node Game {\n    model {\n        taken int = 0\n    }\n    msg {\n        Trigger(int)\n    }\n    on {\n        .Trigger(pr) -> {\n            if pr == 0 {\n                .taken = .taken + 1\n            }\n        }\n    }\n}\n",
    )];
    let product = build(&scratch, &solo, None).expect("a single-component entry builds unnamed");
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["taken"]
    );
}

/// A root name is resolved within the entry module, so a local component may
/// share a name with an import from another module without the selector
/// becoming ambiguous: the entry's own `Game` is picked, and the imported
/// `Player` stays the import.
#[test]
fn p1105pkg_a_root_name_may_collide_with_an_import_name() {
    let scratch = Scratch::new("collide");
    let main = "use player: Player

node Player {
    model {
        m int = 0
    }
}

node Game {
    model {
        taken int = 0
    }
    msg {
        Trigger(int)
    }
    on {
        .Trigger(pr) -> {
            if pr == 0 {
                .taken = .taken + 1
            }
        }
    }
}
";
    let player = "node Player {
    model {
        n int = 0
    }
}
";
    let units = vec![unit("main", main), unit("player", player)];
    let product = build(&scratch, &units, Some("Game")).expect("the root resolves");
    // `Game`'s field is `taken`; the entry's own `Player` declares `m` and the
    // imported `Player` declares `n`. Only `taken` proves the named root was
    // selected in preference to both.
    assert_eq!(
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["taken"],
        "the entry's own Game is the root — neither local Player (`m`) nor imported Player (`n`)"
    );
    assert!(
        product
            .entries
            .iter()
            .any(|e| e.msg.as_deref() == Some("Trigger")),
        "the root's handler is present (only Game declares one)"
    );
    // And the components stay distinguishable: naming the local `Player` picks
    // the entry's `m`, naming nothing but a two-component module refuses.
    let local_player = build(&scratch, &units, Some("Player")).expect("the local Player builds");
    assert_eq!(
        local_player
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["m"],
        "naming Player picks the entry-module Player, not the imported one"
    );
}

/// The selected root is reported honestly: naming `Platform` builds (it is a
/// real component) but serves the deck row, not the round — no cells, no
/// handler. This pins that `entry_node` selects, it does not validate intent.
#[test]
fn p1105pkg_naming_a_non_root_component_selects_it_literally() {
    let scratch = Scratch::new("plat");
    let product = build(&scratch, &closure(), Some("Platform")).expect("Platform is a component");
    assert!(
        product.cells.is_empty(),
        "the deck row declares no model fields: {:?}",
        product
            .cells
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        product
            .entries
            .iter()
            .all(|e| e.kind == acmod::AcmodEntryKind::Init || e.kind == acmod::AcmodEntryKind::Seed),
        "the deck row declares no handlers either"
    );
}
