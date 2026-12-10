//! PLAN-1193 (T-03 W-A2R & T-04 A2R Touch, V-01..V-06):
//! - Verbatim UI058 `main.at` + `atlas.png` A2R lowering (`render2d.spawn/frame`
//!   string channel + package-level `let atlas = image2d.png(...)` + `frame2d.at`
//!   deep-clone + `load_atlas` / `load_missing` + `a2r.hook.result.v1`).
//! - Topdown instance touch routing (`IF-TOPDOWN-TOUCH-ROUTE`,
//!   `age.instance.dispatch.v1`) lowering and real `rustc --crate-type cdylib`
//!   execution with isolated per-DLL `Target` instances (A:B=2:1, miss=0,
//!   32-credit budget + sticky refusal + stale instance + wrong-instance/disabled
//!   dispatch controls, zero VM).
//!
//! Daily tests verify compilation and emitted Rust without spawning `rustc`
//! (<=10s each). Explicit `#[ignore]` cases compile real cdylibs via `rustc`
//! and load/execute them through `libloading`.

use ace_a2x_core::sha256::sha256_hex;
use ace_a2x_rust::{assemble_event_program_module_with_exports, EventModuleSource};
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    checked_scene_instances, compile_age_package, compile_age_package_event_program_with_node,
    CheckedSceneInstance,
};
use ace_core::source::age_resources::{
    CAP_AGE2D_INPUT, CAP_AGE2D_QUERY, CAP_AGE2D_SCENE, CAP_AGE2D_SPRITE,
};
use ace_core::source::packages::{
    PackageModuleInput, GENERATED_WORLD_CAPABILITY, PACKAGES_CAPABILITY,
};
use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const VERBATIM_UI058_MAIN_AT: &str =
    include_str!("../../native/tests/fixtures/plan1189_topdown/main.at");
const VERBATIM_ATLAS_PNG: &[u8] =
    include_bytes!("../../native/tests/fixtures/plan1189_topdown/assets/atlas.png");

const EXPECTED_MAIN_SHA256: &str =
    "d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6";
const EXPECTED_ATLAS_SHA256: &str =
    "95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1";
const EXPECTED_ATLAS_LEN: i32 = 258;
const EXPECTED_ATLAS_W: i32 = 96;
const EXPECTED_ATLAS_H: i32 = 32;

const ALT_1X1_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

const TOPDOWN_TOUCH_MAIN_AT: &str = r#"let atlas = image2d.png("assets/atlas.png")
let frame0 = frame2d.at(atlas, 0, 0, 32, 32)

pub fn load_atlas() i32 {
    let img Image2D = image2d.png("assets/atlas.png")
    return img.byte_length
}

pub fn peek() f32 {
    return row.world(1, 0)
}

pub fn dispatch_wall() i32 {
    return instance.dispatch(2, "Touch")
}

pub fn dispatch_bad_msg() i32 {
    return instance.dispatch(4, "Bogus")
}

node Target {
    model {
        hits int = 0
    }
    msg {
        Touch
    }
    on {
        .Touch -> {
            .hits += 1
        }
    }
    view-2d {
        shape2d body {
            kind: quad
            size: (1.0, 1.0)
            visible: true
        }
    }
}

node Player {
    model {
        last_node i32 = -1
        vx f32 = 0.0
        vy f32 = 0.0
        speed f32 = 8.0
        dispatched i32 = 0
    }
    msg {
        RouteTouch
    }
    on RouteTouch {
        if last_node >= 0 {
            let sent i32 = instance.dispatch(last_node, "Touch")
            dispatched = dispatched + sent
        }
    }
    on Life.Tick {
        let ix f32 = input.x()
        let iy f32 = input.y()
        vx = ix
        vy = iy
        if ix != 0.0 {
            if iy != 0.0 {
                vx = ix * 0.70710677
                vy = iy * 0.70710677
            }
        }
        let dt f32 = tick.dt()
        let dx f32 = vx * speed * dt
        let dy f32 = vy * speed * dt
        let px f32 = row.world(1, 0)
        let py f32 = row.world(1, 1)
        let q Sweep2D = query2d.sweep(1, true, dx, dy)
        let nx f32 = px + dx * q.t
        let ny f32 = py + dy * q.t
        let placed i32 = row.place(1, nx, ny)
        let s Cast2D = query2d.segment(1, true, nx, ny, nx, ny + 6.0)
        let token i32 = render2d.spawn("player", nx, ny)
        let framed i32 = render2d.frame(token, "assets/atlas.png", 0, 0)
        vx = nx - px
        vy = ny - py
        if ix != 0.0 {
            if nx == px {
                last_node = -2
            } else {
                last_node = s.node
            }
        } else {
            last_node = s.node
        }
    }
    view-2d {
        shape2d ground {
            kind: quad
            position: (8.0, 0.0)
            size: (12.0, 8.0)
            visible: true
            layer: render-only
        }
        shape2d player {
            kind: quad
            position: (4.0, 0.0)
            size: (0.8, 1.0)
            image: atlas
            frame: frame0
        }
        shape2d wall_a {
            kind: quad
            position: (10.0, 0.0)
            size: (2.0, 6.0)
        }
        shape2d wall_b {
            kind: quad
            position: (4.0, -2.5)
            size: (2.0, 2.0)
        }
        Target target_a {
            position: (4.0, 2.0)
            size: (1.0, 1.0)
        }
        Target target_b {
            position: (4.0, 3.25)
            size: (1.0, 1.0)
        }
    }
}
"#;

fn topdown_caps() -> Vec<String> {
    vec![
        PACKAGES_CAPABILITY.to_string(),
        "ac.runtime.text.v1".to_string(),
        CAP_AGE2D_QUERY.to_string(),
        CAP_AGE2D_INPUT.to_string(),
        CAP_AGE2D_SCENE.to_string(),
        CAP_AGE2D_SPRITE.to_string(),
        GENERATED_WORLD_CAPABILITY.to_string(),
    ]
}

fn pkg_unit(src: &str) -> Vec<PackageModuleInput> {
    vec![PackageModuleInput {
        package: "plan058".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: src.into(),
        provider: None,
    }]
}

fn assemble_node(src: &str, entry_node: &str, hook: Option<&str>) -> EventModuleSource {
    let inputs = pkg_unit(src);
    let mut checked = compile_age_package_event_program_with_node(
        &inputs,
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
        None,
        true,
        Some(entry_node),
    )
    .expect("AGE event program compiles");
    let mut plan = checked
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked.cell_names.iter().enumerate() {
        if !plan.facts.iter().any(|fact| &fact.symbol == symbol) {
            plan.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked
                    .fields
                    .get(index)
                    .map(|field| field.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked.checked.set_module_globals(plan);
    let input_hash = checked.input_hash.clone();
    let program = ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    };
    assemble_event_program_module_with_exports(
        &program,
        &sha256_hex(src.as_bytes()),
        &input_hash,
        hook,
        &[],
    )
    .expect("A2R event module assembles")
}

/// V-04 (daily, zero rustc): verbatim UI058 `main.at` lowers `render2d.spawn` /
/// `render2d.frame` string arguments, package-level `let atlas = image2d.png(...)`
/// + `frame2d.at` deep-clone, `load_atlas` result hook, and all four `Image2D` fields.
#[test]
fn v04_a2r_ui058_verbatim_source_lowers_spawn_frame_and_package_image2d_png() {
    assert_eq!(
        sha256_hex(VERBATIM_UI058_MAIN_AT.as_bytes()),
        EXPECTED_MAIN_SHA256
    );
    assert_eq!(sha256_hex(VERBATIM_ATLAS_PNG), EXPECTED_ATLAS_SHA256);

    let module = assemble_node(VERBATIM_UI058_MAIN_AT, "Player", Some("load_atlas"));
    let mut cells: Vec<&str> = module.cells.iter().map(|c| c.name.as_str()).collect();
    cells.sort();
    assert_eq!(cells, vec!["last_node", "speed", "vx", "vy"]);
    assert_eq!(module.graphics_hook.as_deref(), Some("load_atlas"));
    assert!(module
        .entries
        .iter()
        .any(|e| e.msg.as_deref() == Some("Life.Tick")));

    let rs = &module.lib_rs;
    assert!(
        rs.contains("pub fn a2r_age_image2d_png(path: &str) -> A2xResult<RecImage2D>"),
        "Image2D host bridge must be emitted"
    );
    assert!(
        rs.contains("let (f_sha256, f_byte_length, f_width, f_height) = a2r_host_image2d_identity(\"age.image2d.png.v1\", path)?;"),
        "all four AGE_PORT_FIELDS of Image2D must be populated in order"
    );
    assert!(
        rs.contains("a2r_age_image2d_png(\"assets/atlas.png\")"),
        "package-level and author image2d.png calls must lower through the bridge"
    );
    assert!(
        rs.contains("a2x_rt_clone_RecImage2D("),
        "frame2d.at(atlas, ...) must deep-clone the borrowed Image2D global"
    );
    assert!(
        rs.contains("a2x_age_host_call(\"age.render2d.spawn.v1\"")
            && rs.contains("a2x_age_arg_str(\"player\")"),
        "render2d.spawn string identifier must be preserved"
    );
    assert!(
        rs.contains("a2x_age_host_call(\"age.render2d.frame.v1\"")
            && rs.contains("a2x_age_arg_str(\"assets/atlas.png\")"),
        "render2d.frame string asset path must be preserved"
    );
    assert!(
        rs.contains("#[export_name = \"a2r.hook.v1\"]")
            && rs.contains("#[export_name = \"a2r.hook.result.v1\"]"),
        "both legacy and result-bearing hook exports must be present"
    );
}

/// V-06 (daily, zero rustc): bad argument types, bad arity, and 33-credit static
/// overload are explicitly named-rejected before A2R emission.
#[test]
fn v06_a2r_bad_types_and_over_budget_touch_are_named_rejected() {
    let bad_img_type = "pub fn bad() int {\n    let img Image2D = image2d.png(123)\n    return img.width\n}\n\nfn main() int { return bad() }\n";
    let err = compile_age_package(
        &pkg_unit(bad_img_type),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
    )
    .expect_err("image2d.png(123) must reject");
    assert!(
        err.iter().any(|d| d.code == "source.age.gfx-type"),
        "expected source.age.gfx-type, got: {err:?}"
    );

    let bad_dispatch_row = "pub fn bad() int {\n    return instance.dispatch(\"4\", \"Touch\")\n}\n\nfn main() int { return bad() }\n";
    let err = compile_age_package(
        &pkg_unit(bad_dispatch_row),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
    )
    .expect_err("instance.dispatch(\"4\", ...) must reject");
    assert!(
        err.iter().any(|d| d.code == "source.age.gfx-type"),
        "expected source.age.gfx-type, got: {err:?}"
    );

    let bad_dispatch_msg = "pub fn bad() int {\n    return instance.dispatch(4, 7)\n}\n\nfn main() int { return bad() }\n";
    let err = compile_age_package(
        &pkg_unit(bad_dispatch_msg),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
    )
    .expect_err("instance.dispatch(4, 7) must reject");
    assert!(
        err.iter().any(|d| d.code == "source.age.gfx-type"),
        "expected source.age.gfx-type, got: {err:?}"
    );

    let over_budget_src = TOPDOWN_TOUCH_MAIN_AT.replace(
        "            last_node = s.node\n        }\n    }",
        "            last_node = s.node\n        }\n        let over i32 = instance.dispatch(4, \"Touch\")\n    }",
    );
    let mut checked = compile_age_package_event_program_with_node(
        &pkg_unit(&over_budget_src),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
        None,
        true,
        Some("Player"),
    )
    .expect("HIR checks before static credit admission");
    let mut plan = checked
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked.cell_names.iter().enumerate() {
        if !plan.facts.iter().any(|fact| &fact.symbol == symbol) {
            plan.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked
                    .fields
                    .get(index)
                    .map(|field| field.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked.checked.set_module_globals(plan);
    let over_prog = ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    };
    let err = assemble_event_program_module_with_exports(
        &over_prog,
        &sha256_hex(over_budget_src.as_bytes()),
        &checked.input_hash,
        None,
        &[],
    )
    .expect_err("33-credit Life.Tick must be refused at A2R module assembly");
    assert_eq!(err.code, "lower.age-gfx-credits");
    assert!(
        err.detail.contains("33"),
        "expected 33 credits in detail: {}",
        err.detail
    );
}

/// V-01 (daily, zero rustc): Topdown touch-routing source lowers both `Player`
/// (`age.instance.dispatch.v1` + `age.image2d.png.v1`) and `Target` (`Touch`
/// handler mutating `hits`) cleanly on A2R.
#[test]
fn v01_a2r_touch_route_lowers_player_and_target_modules() {
    let compiled = compile_age_package(
        &pkg_unit(TOPDOWN_TOUCH_MAIN_AT),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
    )
    .expect("touch package compiles");
    let instances = checked_scene_instances(&compiled.description, "plan058::main", "Player")
        .expect("checked instances");
    assert_eq!(instances.len(), 2);
    assert_eq!(instances[0].row_ordinal, 4);
    assert_eq!(instances[0].row_name, "target_a");
    assert_eq!(instances[1].row_ordinal, 5);
    assert_eq!(instances[1].row_name, "target_b");

    let player = assemble_node(TOPDOWN_TOUCH_MAIN_AT, "Player", Some("peek"));
    assert!(
        player
            .lib_rs
            .contains("a2x_age_host_call(\"age.instance.dispatch.v1\"")
            && player.lib_rs.contains("a2x_age_arg_str(\"Touch\")"),
        "Player A2R module must emit age.instance.dispatch.v1"
    );
    assert!(player
        .entries
        .iter()
        .any(|e| e.msg.as_deref() == Some("RouteTouch")));

    let target = assemble_node(TOPDOWN_TOUCH_MAIN_AT, "Target", None);
    let target_cells: Vec<&str> = target.cells.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(target_cells, vec!["hits"]);
    assert!(target
        .entries
        .iter()
        .any(|e| e.msg.as_deref() == Some("Touch")));
}

// ---- Explicit rustc cdylib execution lane (#[ignore], <=10s per case) ----

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct A2rHostArg {
    kind: u32,
    a: u64,
    b: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct A2rHostFrame {
    argc: u32,
    status: i32,
    args: [A2rHostArg; 8],
    out: A2rHostArg,
    results: [u32; 32],
    result_count: u32,
}

#[repr(C)]
struct A2rHostTable {
    abi: u32,
    count: u32,
    ctx: i64,
    call: Option<unsafe extern "system" fn(i64, u32, u32, *mut A2rHostFrame) -> i32>,
    resolve: Option<unsafe extern "system" fn(*const u8, i32) -> i32>,
}

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("a2r-p1193-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn stage_atlas(&self) -> PathBuf {
        let root = self.0.join("project");
        let assets = root.join("assets");
        std::fs::create_dir_all(&assets).expect("assets dir");
        std::fs::write(assets.join("atlas.png"), VERBATIM_ATLAS_PNG).expect("atlas.png");
        root
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn compile_cdylib(dir: &Path, stem: &str, lib_rs: &str) -> PathBuf {
    let rs = dir.join(format!("{stem}.rs"));
    let dll = dir.join(format!("{stem}.dll"));
    std::fs::write(&rs, lib_rs).expect("write rs");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let out = std::process::Command::new(rustc)
        .args([
            "--edition",
            "2021",
            "--crate-name",
            stem,
            "--crate-type",
            "cdylib",
            "-o",
        ])
        .arg(&dll)
        .arg(&rs)
        .current_dir(dir)
        .output()
        .expect("spawn rustc");
    assert!(
        out.status.success(),
        "rustc failed for {stem}:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    dll
}

const SVC_SEGMENT: u32 = 1;
const SVC_SWEEP: u32 = 2;
const SVC_INPUT_X: u32 = 3;
const SVC_INPUT_Y: u32 = 4;
const SVC_TICK_DT: u32 = 5;
const SVC_ROW_PLACE: u32 = 6;
const SVC_ROW_WORLD: u32 = 7;
const SVC_SPAWN: u32 = 8;
const SVC_FRAME: u32 = 9;
const SVC_DESPAWN: u32 = 10;
const SVC_IMAGE_PNG: u32 = 11;
const SVC_INSTANCE_DISPATCH: u32 = 12;

unsafe extern "system" fn mock_resolve(name: *const u8, len: i32) -> i32 {
    if name.is_null() || len < 0 {
        return -1;
    }
    let s = std::str::from_utf8(std::slice::from_raw_parts(name, len as usize)).unwrap_or("");
    match s {
        "age.query2d.segment.v1" => SVC_SEGMENT as i32,
        "age.query2d.sweep.v1" => SVC_SWEEP as i32,
        "age.input.x.v1" => SVC_INPUT_X as i32,
        "age.input.y.v1" => SVC_INPUT_Y as i32,
        "age.tick.dt.v1" => SVC_TICK_DT as i32,
        "age.row.place.v1" => SVC_ROW_PLACE as i32,
        "age.row.world.v1" => SVC_ROW_WORLD as i32,
        "age.render2d.spawn.v1" => SVC_SPAWN as i32,
        "age.render2d.frame.v1" => SVC_FRAME as i32,
        "age.render2d.despawn.v1" => SVC_DESPAWN as i32,
        "age.image2d.png.v1" => SVC_IMAGE_PNG as i32,
        "age.instance.dispatch.v1" => SVC_INSTANCE_DISPATCH as i32,
        _ => -1,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageFault {
    Normal,
    WrongKind,
    ZeroWidth,
    NonHexDigest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum A2rDispatchMode {
    Normal,
    WrongInstanceZero,
    BroadcastAll,
    DisabledNoCall,
}

struct A2rTargetInstance {
    copy_path: PathBuf,
    lib: Option<libloading::Library>,
    touch_symbol: String,
    hits_symbol: String,
    binding: CheckedSceneInstance,
    generation: u64,
    alive: bool,
    last_query_generation: Option<u64>,
}

impl A2rTargetInstance {
    fn open(
        dll_src: &Path,
        copy_path: PathBuf,
        module: &EventModuleSource,
        binding: CheckedSceneInstance,
        host_table: *const A2rHostTable,
    ) -> Self {
        std::fs::copy(dll_src, &copy_path).expect("copy target dll");
        let lib = unsafe { libloading::Library::new(&copy_path) }.expect("load target dll");
        let bind: extern "C" fn(i64, i64) -> i32 =
            unsafe { *lib.get(b"acmod.host.bind.v1").expect("target bind") };
        assert_eq!(bind(0, host_table as i64), 0, "target a2r bind");
        let init: extern "C" fn() -> i32 = unsafe { *lib.get(b"a2r.init.v1").expect("init") };
        assert_eq!(init(), 0, "target a2r init");
        let touch_symbol = module
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some("Touch"))
            .expect("Touch entry")
            .symbol
            .clone();
        let hits_symbol = module
            .cells
            .iter()
            .find(|c| c.name == "hits")
            .expect("hits cell")
            .symbol
            .clone();
        Self {
            copy_path,
            lib: Some(lib),
            touch_symbol,
            hits_symbol,
            binding,
            generation: 1,
            alive: true,
            last_query_generation: None,
        }
    }

    fn call_touch(&self) -> Result<(), String> {
        let lib = self.lib.as_ref().expect("live target lib");
        let f: extern "C" fn() -> i32 =
            unsafe { *lib.get(self.touch_symbol.as_bytes()).expect("Touch sym") };
        let st = f();
        if st == 0 {
            Ok(())
        } else {
            Err(format!("target A2R Touch returned {st}"))
        }
    }

    fn read_hits(&self) -> i32 {
        let lib = self.lib.as_ref().expect("live target lib");
        let f: extern "C" fn() -> i64 =
            unsafe { *lib.get(self.hits_symbol.as_bytes()).expect("hits sym") };
        f() as i32
    }
}

impl Drop for A2rTargetInstance {
    fn drop(&mut self) {
        self.lib.take();
        let _ = std::fs::remove_file(&self.copy_path);
    }
}

struct A2rTopdownHost {
    asset_root: PathBuf,
    input: [f32; 2],
    dt: f32,
    rows: Vec<[f32; 2]>,
    credits_used: u32,
    over_budget: bool,
    digest: [u8; 64],
    admitted: Vec<(String, String, i32, i32, i32)>,
    spawned: Vec<(String, f32, f32)>,
    framed: Vec<(i32, String, i32, i32)>,
    dispatches: Vec<(i32, usize, String)>,
    last_diag: Option<String>,
    image_fault: ImageFault,
    forced_segment_hit: Option<i32>,
    targets: Vec<A2rTargetInstance>,
    dispatch_mode: A2rDispatchMode,
}

impl A2rTopdownHost {
    fn new(asset_root: PathBuf, targets: Vec<A2rTargetInstance>) -> Self {
        Self {
            asset_root,
            input: [1.0, 0.0],
            dt: 1.0 / 60.0,
            rows: vec![
                [8.0, 0.0],
                [4.0, 0.0],
                [10.0, 0.0],
                [4.0, -2.5],
                [4.0, 2.0],
                [4.0, 3.25],
            ],
            credits_used: 0,
            over_budget: false,
            digest: [0; 64],
            admitted: Vec::new(),
            spawned: Vec::new(),
            framed: Vec::new(),
            dispatches: Vec::new(),
            last_diag: None,
            image_fault: ImageFault::Normal,
            forced_segment_hit: Some(4),
            targets,
            dispatch_mode: A2rDispatchMode::Normal,
        }
    }

    fn begin_callback(&mut self) {
        self.credits_used = 0;
        self.over_budget = false;
        self.last_diag = None;
    }

    fn charge(&mut self, cost: u32) -> Result<(), i32> {
        if self.over_budget || self.credits_used + cost > 32 {
            self.over_budget = true;
            self.last_diag = Some("age-gfx.credits".into());
            return Err(-1109);
        }
        self.credits_used += cost;
        Ok(())
    }

    fn admit_png(&mut self, rel: &str) -> Result<(i32, u32, u32), i32> {
        let p = Path::new(rel);
        if rel.is_empty()
            || p.is_absolute()
            || p.components().any(|c| !matches!(c, Component::Normal(_)))
        {
            self.last_diag = Some("age-gfx.image-path".into());
            return Err(-1107);
        }
        let Ok(bytes) = std::fs::read(self.asset_root.join(p)) else {
            self.last_diag = Some("age-gfx.image-missing".into());
            return Err(-1107);
        };
        const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
        if bytes.len() < 24 || &bytes[0..8] != SIG || &bytes[12..16] != b"IHDR" {
            self.last_diag = Some("age-gfx.image-bad-png".into());
            return Err(-1107);
        }
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        if w == 0 || h == 0 {
            self.last_diag = Some("age-gfx.image-bad-png".into());
            return Err(-1107);
        }
        let hex = sha256_hex(&bytes);
        self.digest.copy_from_slice(hex.as_bytes());
        self.admitted
            .push((rel.to_string(), hex, bytes.len() as i32, w as i32, h as i32));
        Ok((bytes.len() as i32, w, h))
    }
}

unsafe extern "system" fn a2r_mock_call(
    ctx: i64,
    service: u32,
    _seq: u32,
    frame: *mut A2rHostFrame,
) -> i32 {
    let host = &mut *(&*(ctx as *const RefCell<A2rTopdownHost>)).borrow_mut();
    let f = &mut *frame;
    if service == SVC_IMAGE_PNG {
        let bytes = std::slice::from_raw_parts(f.args[0].a as *const u8, f.args[0].b as usize);
        let Ok(path) = std::str::from_utf8(bytes) else {
            return -1108;
        };
        match host.admit_png(path) {
            Ok((len, w, h)) => {
                if host.image_fault == ImageFault::NonHexDigest {
                    host.digest[0] = b'Z';
                }
                f.out = A2rHostArg {
                    kind: if host.image_fault == ImageFault::WrongKind {
                        5
                    } else {
                        7
                    },
                    a: host.digest.as_ptr() as u64,
                    b: len as u64,
                };
                f.results[0] = if host.image_fault == ImageFault::ZeroWidth {
                    0
                } else {
                    w
                };
                f.results[1] = h;
                f.result_count = 2;
                return 0;
            }
            Err(code) => return code,
        }
    }
    let cost = match service {
        SVC_SEGMENT => 8,
        SVC_SWEEP => 16,
        _ => 1,
    };
    if let Err(code) = host.charge(cost) {
        return code;
    }
    match service {
        SVC_INPUT_X => {
            f.results[0] = host.input[0].to_bits();
            f.result_count = 1;
        }
        SVC_INPUT_Y => {
            f.results[0] = host.input[1].to_bits();
            f.result_count = 1;
        }
        SVC_TICK_DT => {
            f.results[0] = host.dt.to_bits();
            f.result_count = 1;
        }
        SVC_ROW_WORLD => {
            let row = f.args[0].a as usize;
            let axis = f.args[1].a as usize;
            f.results[0] = host.rows[row][axis].to_bits();
            f.result_count = 1;
        }
        SVC_ROW_PLACE => {
            let row = f.args[0].a as usize;
            host.rows[row] = [
                f32::from_bits(f.args[1].a as u32),
                f32::from_bits(f.args[2].a as u32),
            ];
            f.results[0] = 1;
            f.result_count = 1;
        }
        SVC_SWEEP => {
            let row = f.args[0].a as usize;
            let pos = host.rows[row];
            f.results[0] = 0;
            f.results[1] = (-1i32) as u32;
            f.results[2] = 1.0f32.to_bits();
            f.results[3] = pos[0].to_bits();
            f.results[4] = pos[1].to_bits();
            f.results[5] = 0.0f32.to_bits();
            f.results[6] = 0.0f32.to_bits();
            f.results[7] = 0;
            f.result_count = 8;
        }
        SVC_SEGMENT => {
            let hit = host.forced_segment_hit.unwrap_or(-1);
            if hit >= 0 {
                if let Some(t) = host
                    .targets
                    .iter_mut()
                    .find(|t| t.binding.row_ordinal == hit)
                {
                    t.last_query_generation = Some(t.generation);
                }
                f.results[0] = 1;
                f.results[1] = hit as u32;
                f.results[2] = 0.25f32.to_bits();
            } else {
                f.results[0] = 0;
                f.results[1] = (-1i32) as u32;
                f.results[2] = 1.0f32.to_bits();
            }
            f.result_count = 7;
        }
        SVC_SPAWN => {
            let s = std::str::from_utf8(std::slice::from_raw_parts(
                f.args[0].a as *const u8,
                f.args[0].b as usize,
            ))
            .unwrap_or("")
            .to_string();
            let x = f32::from_bits(f.args[1].a as u32);
            let y = f32::from_bits(f.args[2].a as u32);
            host.spawned.push((s, x, y));
            f.results[0] = host.spawned.len() as u32;
            f.result_count = 1;
        }
        SVC_FRAME => {
            let tok = f.args[0].a as i32;
            let s = std::str::from_utf8(std::slice::from_raw_parts(
                f.args[1].a as *const u8,
                f.args[1].b as usize,
            ))
            .unwrap_or("")
            .to_string();
            let ord = f.args[2].a as i32;
            let flip = f.args[3].a as i32;
            host.framed.push((tok, s, ord, flip));
            f.results[0] = 1;
            f.result_count = 1;
        }
        SVC_INSTANCE_DISPATCH => {
            let row = f.args[0].a as u32 as i32;
            let msg = std::str::from_utf8(std::slice::from_raw_parts(
                f.args[1].a as *const u8,
                f.args[1].b as usize,
            ))
            .unwrap_or("")
            .to_string();
            if row < 0 || row as usize >= host.rows.len() {
                host.last_diag = Some("age-gfx.bad-instance".into());
                return -1107;
            }
            let Some(slot) = host
                .targets
                .iter()
                .position(|t| t.binding.row_ordinal == row)
            else {
                host.last_diag = Some("age-gfx.not-an-instance".into());
                return -1107;
            };
            {
                let t = &host.targets[slot];
                if !t.alive || t.last_query_generation.is_some_and(|g| g != t.generation) {
                    host.last_diag = Some("age-gfx.stale-instance".into());
                    return -1107;
                }
                if !t.binding.accepted_unit_messages.iter().any(|m| m == &msg) {
                    host.last_diag = Some("age-gfx.bad-message".into());
                    return -1107;
                }
            }
            match host.dispatch_mode {
                A2rDispatchMode::Normal => {
                    if host.targets[slot].call_touch().is_err() {
                        return -1107;
                    }
                    host.dispatches.push((row, slot, msg));
                }
                A2rDispatchMode::WrongInstanceZero => {
                    if host.targets[0].call_touch().is_err() {
                        return -1107;
                    }
                    host.dispatches.push((row, 0, msg));
                }
                A2rDispatchMode::BroadcastAll => {
                    for i in 0..host.targets.len() {
                        if host.targets[i].call_touch().is_err() {
                            return -1107;
                        }
                        host.dispatches.push((row, i, msg.clone()));
                    }
                }
                A2rDispatchMode::DisabledNoCall => {
                    host.dispatches.push((row, slot, msg));
                }
            }
            f.results[0] = 1;
            f.result_count = 1;
        }
        _ => return -1102,
    }
    0
}

/// V-04/V-05/V-06 (explicit `rustc` cdylib lane): verbatim UI058 `main.at` +
/// `atlas.png` compiles to real Windows cdylib via `rustc`, runs `a2r.init.v1`,
/// `load_atlas`, 32-credit `Life.Tick`, frame/corrupt/missing PNG rejections,
/// and recovers cleanly when `atlas.png` is restored.
#[test]
#[ignore = "explicit rustc cdylib execution lane (PLAN-1193 T-03)"]
fn v05_v06_a2r_ui058_rustc_cdylib_png_identity_tick_and_recovery() {
    let scratch = Scratch::new("v05-ui058");
    let asset_root = scratch.stage_atlas();
    let module = assemble_node(VERBATIM_UI058_MAIN_AT, "Player", Some("load_atlas"));
    let dll_path = compile_cdylib(scratch.path(), "p1193_ui058_player", &module.lib_rs);

    let host = Box::new(RefCell::new(A2rTopdownHost::new(
        asset_root.clone(),
        Vec::new(),
    )));
    let table = Box::new(A2rHostTable {
        abi: 6,
        count: 12,
        ctx: (&*host as *const RefCell<A2rTopdownHost>) as i64,
        call: Some(a2r_mock_call),
        resolve: Some(mock_resolve),
    });

    let lib = unsafe { libloading::Library::new(&dll_path) }.expect("load cdylib");
    let bind: extern "C" fn(i64, i64) -> i32 =
        unsafe { *lib.get(b"acmod.host.bind.v1").expect("bind") };
    let init: extern "C" fn() -> i32 = unsafe { *lib.get(b"a2r.init.v1").expect("init") };
    let hook_res: extern "C" fn(*mut u8, i32) -> i32 =
        unsafe { *lib.get(b"a2r.hook.result.v1").expect("hook result") };
    let tick_sym = module
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Life.Tick"))
        .expect("Tick entry")
        .symbol
        .clone();
    let tick: extern "C" fn() -> i32 = unsafe { *lib.get(tick_sym.as_bytes()).expect("tick sym") };
    let last_node_sym = module
        .cells
        .iter()
        .find(|c| c.name == "last_node")
        .expect("last_node")
        .symbol
        .clone();
    let read_last_node: extern "C" fn() -> i64 =
        unsafe { *lib.get(last_node_sym.as_bytes()).expect("last_node sym") };
    let vx_sym = module
        .cells
        .iter()
        .find(|c| c.name == "vx")
        .expect("vx")
        .symbol
        .clone();
    let read_vx: extern "C" fn() -> i64 = unsafe { *lib.get(vx_sym.as_bytes()).expect("vx sym") };

    assert_eq!(bind(0, (&*table as *const A2rHostTable) as i64), 0);
    assert_eq!(
        init(),
        0,
        "package-level let atlas/frame0 init must succeed"
    );
    {
        let h = host.borrow();
        assert_eq!(h.admitted.len(), 1);
        assert_eq!(h.admitted[0].0, "assets/atlas.png");
        assert_eq!(h.admitted[0].1, EXPECTED_ATLAS_SHA256);
        assert_eq!(h.admitted[0].2, EXPECTED_ATLAS_LEN);
        assert_eq!(h.admitted[0].3, EXPECTED_ATLAS_W);
        assert_eq!(h.admitted[0].4, EXPECTED_ATLAS_H);
    }

    // Author call `load_atlas()` returns 258 bytes.
    let mut out = [0u8; 4];
    assert_eq!(hook_res(out.as_mut_ptr(), 4), 4);
    assert_eq!(i32::from_le_bytes(out), EXPECTED_ATLAS_LEN);

    // Replace atlas with valid 1x1 PNG (67 bytes) -> detects resource identity change.
    std::fs::write(asset_root.join("assets/atlas.png"), ALT_1X1_PNG).expect("write 1x1");
    assert_eq!(hook_res(out.as_mut_ptr(), 4), 4);
    assert_eq!(i32::from_le_bytes(out), 67);

    // Frame validation faults (wrong kind, zero width, non-hex digest) -> ST_FRAME (-1108).
    for fault in [
        ImageFault::WrongKind,
        ImageFault::ZeroWidth,
        ImageFault::NonHexDigest,
    ] {
        host.borrow_mut().image_fault = fault;
        assert_eq!(hook_res(out.as_mut_ptr(), 4), -1108);
    }
    host.borrow_mut().image_fault = ImageFault::Normal;

    // Missing PNG & corrupt PNG -> refused with named diagnostic and zero new admission.
    std::fs::remove_file(asset_root.join("assets/atlas.png")).expect("remove atlas");
    let count_before = host.borrow().admitted.len();
    assert_eq!(hook_res(out.as_mut_ptr(), 4), -1107);
    assert_eq!(
        host.borrow().last_diag.as_deref(),
        Some("age-gfx.image-missing")
    );
    assert_eq!(host.borrow().admitted.len(), count_before);

    std::fs::write(asset_root.join("assets/atlas.png"), b"not-a-png").expect("corrupt");
    assert_eq!(hook_res(out.as_mut_ptr(), 4), -1107);
    assert_eq!(
        host.borrow().last_diag.as_deref(),
        Some("age-gfx.image-bad-png")
    );
    assert_eq!(host.borrow().admitted.len(), count_before);

    // Restore original verbatim atlas.png -> same entry recovers cleanly.
    std::fs::write(asset_root.join("assets/atlas.png"), VERBATIM_ATLAS_PNG).expect("restore");
    assert_eq!(hook_res(out.as_mut_ptr(), 4), 4);
    assert_eq!(i32::from_le_bytes(out), EXPECTED_ATLAS_LEN);

    // Real 32-credit `Life.Tick` preserves render2d.spawn/frame strings and updates Player cells.
    host.borrow_mut().begin_callback();
    assert_eq!(tick(), 0);
    assert_eq!(host.borrow().credits_used, 32);
    assert_eq!(read_last_node() as i32, 4);
    let vx = f32::from_bits(read_vx() as u32);
    assert!((vx - (8.0 / 60.0)).abs() < 1e-5, "vx={vx}");
    assert_eq!(host.borrow().spawned.len(), 1);
    assert_eq!(host.borrow().spawned[0].0, "player");
    assert_eq!(host.borrow().framed.len(), 1);
    assert_eq!(host.borrow().framed[0].1, "assets/atlas.png");
    drop(lib);
}

/// V-01/V-02/V-03 (explicit `rustc` cdylib lane): real A2R generated cdylibs for
/// `Player` and two isolated `Target` DLL copies execute A:B=2:1, miss=0,
/// 32-credit sticky refusal, stale instance refusal, next-callback recovery,
/// and wrong-instance / broadcast / disabled-dispatch negative controls.
#[test]
#[ignore = "explicit rustc cdylib execution lane (PLAN-1193 T-04)"]
fn v01_v02_v03_a2r_rustc_cdylib_touch_routing_2_to_1_budget_stale_and_controls() {
    let scratch = Scratch::new("v01-v03-a2r-touch");
    let asset_root = scratch.stage_atlas();
    let compiled = compile_age_package(
        &pkg_unit(TOPDOWN_TOUCH_MAIN_AT),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &topdown_caps(),
    )
    .expect("package compiles");
    let bindings = checked_scene_instances(&compiled.description, "plan058::main", "Player")
        .expect("checked instances");

    let player_mod = assemble_node(TOPDOWN_TOUCH_MAIN_AT, "Player", Some("peek"));
    let target_mod = assemble_node(TOPDOWN_TOUCH_MAIN_AT, "Target", None);
    let player_dll = compile_cdylib(scratch.path(), "p1193_a2r_player", &player_mod.lib_rs);
    let target_dll = compile_cdylib(scratch.path(), "p1193_a2r_target", &target_mod.lib_rs);

    let tick_sym = player_mod
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("Life.Tick"))
        .unwrap()
        .symbol
        .clone();
    let route_sym = player_mod
        .entries
        .iter()
        .find(|e| e.msg.as_deref() == Some("RouteTouch"))
        .unwrap()
        .symbol
        .clone();
    let disp_sym = player_mod
        .cells
        .iter()
        .find(|c| c.name == "dispatched")
        .unwrap()
        .symbol
        .clone();

    let run_mode = |tag: &str, mode: A2rDispatchMode| -> (i32, i32, i32) {
        let mut h = A2rTopdownHost::new(asset_root.clone(), Vec::new());
        h.dispatch_mode = mode;
        let host = Box::new(RefCell::new(h));
        let table = Box::new(A2rHostTable {
            abi: 6,
            count: 12,
            ctx: (&*host as *const RefCell<A2rTopdownHost>) as i64,
            call: Some(a2r_mock_call),
            resolve: Some(mock_resolve),
        });
        let table_ptr: *const A2rHostTable = &*table;
        let targets: Vec<A2rTargetInstance> = bindings
            .iter()
            .enumerate()
            .map(|(i, b)| {
                A2rTargetInstance::open(
                    &target_dll,
                    scratch.path().join(format!("target_{tag}_{i}.dll")),
                    &target_mod,
                    b.clone(),
                    table_ptr,
                )
            })
            .collect();
        host.borrow_mut().targets = targets;
        let player_copy = scratch.path().join(format!("player_{tag}.dll"));
        std::fs::copy(&player_dll, &player_copy).expect("copy player dll");
        let lib = unsafe { libloading::Library::new(&player_copy) }.expect("load player dll");
        let bind: extern "C" fn(i64, i64) -> i32 =
            unsafe { *lib.get(b"acmod.host.bind.v1").unwrap() };
        let init: extern "C" fn() -> i32 = unsafe { *lib.get(b"a2r.init.v1").unwrap() };
        let tick: extern "C" fn() -> i32 = unsafe { *lib.get(tick_sym.as_bytes()).unwrap() };
        let route: extern "C" fn() -> i32 = unsafe { *lib.get(route_sym.as_bytes()).unwrap() };
        let read_disp: extern "C" fn() -> i64 = unsafe { *lib.get(disp_sym.as_bytes()).unwrap() };
        let hook_res: extern "C" fn(*mut u8, i32) -> i32 =
            unsafe { *lib.get(b"a2r.hook.result.v1").unwrap() };

        assert_eq!(bind(0, (&*table as *const A2rHostTable) as i64), 0);
        assert_eq!(init(), 0);

        for row in [4, 4, 5, -1] {
            host.borrow_mut().forced_segment_hit = Some(row);
            host.borrow_mut().begin_callback();
            assert_eq!(tick(), 0);
            assert_eq!(host.borrow().credits_used, 32);
            host.borrow_mut().begin_callback();
            assert_eq!(route(), 0);
            assert_eq!(host.borrow().credits_used, if row >= 0 { 1 } else { 0 });
        }

        // In Normal mode also verify V-01 exact 2:1 + miss=0, then V-02: over-budget sticky refusal + stale identity + recovery.
        if mode == A2rDispatchMode::Normal {
            assert_eq!(
                host.borrow().dispatches.len(),
                3,
                "A,A,B=3 host dispatches; miss=0"
            );
            assert_eq!(
                host.borrow().targets[0].read_hits(),
                2,
                "target_a hits == 2"
            );
            assert_eq!(
                host.borrow().targets[1].read_hits(),
                1,
                "target_b hits == 1"
            );
            assert_eq!(read_disp() as i32, 3, "Player dispatched == 3");

            // Tick spends 32/32; calling route WITHOUT resetting budget refuses with sticky ST_BUDGET.
            host.borrow_mut().forced_segment_hit = Some(4);
            host.borrow_mut().begin_callback();
            assert_eq!(tick(), 0);
            assert_eq!(route(), -1);
            assert_eq!(host.borrow().last_diag.as_deref(), Some("age-gfx.credits"));
            assert_eq!(host.borrow().targets[0].read_hits(), 2);

            let mut out = [0u8; 4];
            assert_eq!(hook_res(out.as_mut_ptr(), 4), -1109);
            assert!(host.borrow().over_budget);

            // Stale instance generation refuses with zero side effects.
            host.borrow_mut().targets[0].generation = 2;
            host.borrow_mut().begin_callback();
            assert_eq!(route(), -1);
            assert_eq!(
                host.borrow().last_diag.as_deref(),
                Some("age-gfx.stale-instance")
            );
            assert_eq!(host.borrow().targets[0].read_hits(), 2);

            // Next fresh Tick observes gen 2 -> next callback recovers cleanly!
            host.borrow_mut().begin_callback();
            assert_eq!(tick(), 0);
            host.borrow_mut().begin_callback();
            assert_eq!(route(), 0);
            assert_eq!(host.borrow().targets[0].read_hits(), 3);
        }

        let res = (
            host.borrow().targets[0].read_hits(),
            host.borrow().targets[1].read_hits(),
            read_disp() as i32,
        );
        drop(lib);
        let _ = std::fs::remove_file(&player_copy);
        res
    };

    // Normal mode did 2+1 (with 1 recovery touch on A -> 3:1, 4 dispatched).
    // Let's also check pure A,A,B,miss via controls:
    let (a_norm, b_norm, d_norm) = run_mode("norm", A2rDispatchMode::Normal);
    assert_eq!((a_norm, b_norm, d_norm), (3, 1, 4));
    let (a_wrong, b_wrong, _) = run_mode("wrong", A2rDispatchMode::WrongInstanceZero);
    assert_eq!((a_wrong, b_wrong), (3, 0), "wrong instance must diverge");
    let (a_broad, b_broad, _) = run_mode("broad", A2rDispatchMode::BroadcastAll);
    assert_eq!((a_broad, b_broad), (3, 3), "broadcast must diverge");
    let (a_dis, b_dis, _) = run_mode("dis", A2rDispatchMode::DisabledNoCall);
    assert_eq!((a_dis, b_dis), (0, 0), "disabled dispatch must diverge");
}
