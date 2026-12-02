//! PLAN-1193 (T-02 / W-TOUCH, V-01..V-03): native AC (`ac.mod/1`,
//! `ac.host.table/6`) Topdown instance touch routing (`IF-TOPDOWN-TOUCH-ROUTE`)
//! over verbatim UI058 `atlas.png` and real compiled `Player` + `Target`
//! native Windows x64 DLLs (zero AV fallback).
//!
//! Covers:
//! - V-01: checked scene-row -> component-instance mapping (`checked_scene_instances`),
//!   same-author input sequence reaching `target_a` twice and `target_b` once (A:B=2:1),
//!   miss & blocked zero-dispatch, plus single-callback <=32-credit G2 `on Life.Tick` control.
//! - V-02: frozen 32-credit per-callback budget (static 33-credit compile refusal +
//!   dynamic 33rd-credit `age-gfx.credits` / `ST_BUDGET` sticky refusal with zero side
//!   effects), dispatch ordering, non-instance / out-of-range / bad-message / stale
//!   instance generation refusals, and clean next-callback recovery.
//! - V-03: negative controls distinguishing wrong-instance routing, component-level
//!   broadcast, disabled real dispatch, and `ac.host.table/5` downgrade.
//!
//! Preparation (never inside a case): `ACE_TEXT_RUNTIME_LIB` (`cargo t ace-native`
//! prepares `text-runtime`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    checked_scene_instances, compile_age_package, CheckedSceneInstance,
};
use ace_core::source::age_resources::{
    CAP_AGE2D_INPUT, CAP_AGE2D_QUERY, CAP_AGE2D_SCENE, CAP_AGE2D_SPRITE,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_native::acmod_host::{
    self, GraphicsFrame, HostArg, HostFrame, HostTable, Image2DFrame, Shape, SERVICES,
};
use ace_native::{acmod, acmod_load, acmod_state};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const ATLAS_PNG: &[u8] = include_bytes!("fixtures/plan1189_topdown/assets/atlas.png");
const EXPECTED_ATLAS_SHA256: &str =
    "95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1";
const EXPECTED_ATLAS_LEN: i32 = 258;
const EXPECTED_ATLAS_W: i32 = 96;
const EXPECTED_ATLAS_H: i32 = 32;

const CALLBACK_CREDIT_BUDGET: u32 = 32;
const DT: f32 = 1.0 / 60.0;

/// Real Topdown author source extending the UI058 32-credit `Player` + two
/// `Target` instances with the frozen `IF-TOPDOWN-TOUCH-ROUTE` two-phase
/// contact handler (`on RouteTouch` -> `instance.dispatch(last_node, "Touch")`),
/// preserving the verbatim `let atlas = image2d.png(...)` + 32-credit
/// `on Life.Tick` chain without raising the 32-credit callback budget.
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

pub fn dispatch_oob() i32 {
    return instance.dispatch(99, "Touch")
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

/// Single-callback <=32-credit control: G2 `on Life.Tick` calls `query2d.segment`
/// (8 credits) + `instance.dispatch` (1 credit) = 9 credits directly in one Tick.
const SINGLE_CALLBACK_TOUCH_AT: &str = r#"node Target {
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
        dispatched i32 = 0
    }
    on Life.Tick {
        let px f32 = row.world(1, 0)
        let py f32 = row.world(1, 1)
        let s Cast2D = query2d.segment(1, true, px, py, px, py + 6.0)
        last_node = s.node
        if s.hit {
            let sent i32 = instance.dispatch(s.node, "Touch")
            dispatched = dispatched + sent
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

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1193-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn subdir(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).expect("create scratch subdir");
        dir
    }

    fn stage_atlas(&self) -> PathBuf {
        let root = self.0.join("project");
        let assets = root.join("assets");
        std::fs::create_dir_all(&assets).expect("create assets dir");
        std::fs::write(assets.join("atlas.png"), ATLAS_PNG).expect("write atlas.png");
        root
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn text_runtime() -> PathBuf {
    PathBuf::from(std::env::var_os("ACE_TEXT_RUNTIME_LIB").expect(
        "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)",
    ))
}

fn caps() -> Vec<String> {
    vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        PACKAGES_CAPABILITY.to_string(),
        CAP_AGE2D_QUERY.to_string(),
        CAP_AGE2D_INPUT.to_string(),
        CAP_AGE2D_SCENE.to_string(),
        CAP_AGE2D_SPRITE.to_string(),
    ]
}

fn units(source: &str) -> Vec<PackageModuleInput> {
    vec![PackageModuleInput {
        package: "plan058".to_string(),
        version: "1.0.0".to_string(),
        id: "main".to_string(),
        source: source.to_string(),
        provider: None,
    }]
}

struct TargetInstance {
    root: Vec<u64>,
    generation: u64,
    alive: bool,
    last_query_generation: Option<u64>,
    binding: CheckedSceneInstance,
}

struct TargetFleet {
    module: acmod_load::LoadedModule,
    receipt: acmod_load::Receipt,
    instances: Vec<TargetInstance>,
}

impl TargetFleet {
    fn open(
        product: &acmod::AcmodProduct,
        bindings: Vec<CheckedSceneInstance>,
        host_table: *const HostTable,
    ) -> Self {
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("target receipt");
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .expect("load target AC DLL");
        let state = receipt.state.as_ref().expect("target state root");
        let open_fn: extern "C" fn(i64) -> i32 = unsafe {
            std::mem::transmute(
                module
                    .symbol(&state.open_entry)
                    .expect("target open")
                    .address(),
            )
        };
        let bind_fn: Option<extern "C" fn(i64, i64) -> i32> =
            receipt.host.as_ref().map(|h| unsafe {
                std::mem::transmute(module.symbol(&h.bind_entry).expect("target bind").address())
            });
        let init_fn: extern "C" fn(i64) -> i32 = unsafe {
            std::mem::transmute(
                module
                    .symbol(&receipt.entry_symbols[0])
                    .expect("target init")
                    .address(),
            )
        };
        let words = (state.size as usize).div_ceil(8);
        let mut instances = Vec::with_capacity(bindings.len());
        for binding in bindings {
            let mut root = vec![0u64; words];
            assert_eq!(open_fn(root.as_mut_ptr() as i64), 0, "target open");
            if let Some(bind) = bind_fn {
                assert_eq!(
                    bind(root.as_mut_ptr() as i64, host_table as i64),
                    0,
                    "target bind"
                );
            }
            assert_eq!(init_fn(root.as_mut_ptr() as i64), 0, "target init");
            instances.push(TargetInstance {
                root,
                generation: 1,
                alive: true,
                last_query_generation: None,
                binding,
            });
        }
        Self {
            module,
            receipt,
            instances,
        }
    }

    fn dispatch_instance(&mut self, index: usize, msg: &str) -> Result<(), String> {
        let entry_idx = self
            .receipt
            .entries
            .iter()
            .position(|e| e.message.as_deref() == Some(msg))
            .ok_or_else(|| format!("target AC module has no handler for `{msg}`"))?;
        let sym = self
            .module
            .symbol(&self.receipt.entry_symbols[entry_idx])
            .map_err(|e| format!("{e:?}"))?;
        let inst = self
            .instances
            .get_mut(index)
            .ok_or_else(|| format!("target instance {index} out of range"))?;
        let status = unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(sym.address());
            f(inst.root.as_mut_ptr() as i64)
        };
        if status != 0 {
            return Err(format!("target `{msg}` handler returned {status}"));
        }
        Ok(())
    }

    fn read_hits(&self, instance_index: usize) -> i32 {
        let cell_idx = self
            .receipt
            .cells
            .iter()
            .position(|c| c.name == "hits")
            .expect("target hits cell");
        let sym = self
            .module
            .symbol(&self.receipt.cell_symbols[cell_idx])
            .expect("hits cell symbol");
        let mut buf = [0u8; 8];
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(sym.address());
            f(
                self.instances[instance_index].root.as_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0);
        assert_eq!(written, 4);
        i32::from_ne_bytes(buf[..4].try_into().unwrap())
    }
}

impl Drop for TargetFleet {
    fn drop(&mut self) {
        if let Some(state) = self.receipt.state.as_ref() {
            if let Ok(sym) = self.module.symbol(&state.release_entry) {
                let release: extern "C" fn(i64) -> i32 =
                    unsafe { std::mem::transmute(sym.address()) };
                for inst in &mut self.instances {
                    let _ = release(inst.root.as_mut_ptr() as i64);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DispatchMode {
    Normal,
    WrongInstanceAlwaysZero,
    BroadcastAllInstances,
    DisabledNoHandlerCall,
}

#[derive(Clone, Debug)]
struct SceneRow {
    world: [f32; 2],
    half: [f32; 2],
    render_only: bool,
    visible: bool,
}

struct TouchHost {
    asset_root: PathBuf,
    input: [f32; 2],
    dt: f32,
    rows: Vec<SceneRow>,
    credits_used: u32,
    over_budget: bool,
    callback_seq: u64,
    next_sprite: i32,
    digest: [u8; acmod_host::ASSET_DIGEST_BYTES as usize],
    admitted_images: Vec<(String, String, i32, i32, i32)>,
    call_log: Vec<String>,
    dispatch_events: Vec<(i32, usize, String)>,
    last_diagnostic: Option<(String, String)>,
    fleet: Option<TargetFleet>,
    dispatch_mode: DispatchMode,
    forced_segment_hit: Option<i32>,
    force_blocked: bool,
}

impl TouchHost {
    fn new(asset_root: PathBuf, rows: Vec<SceneRow>) -> Self {
        Self {
            asset_root,
            input: [0.0, 0.0],
            dt: DT,
            rows,
            credits_used: 0,
            over_budget: false,
            callback_seq: 0,
            next_sprite: 1,
            digest: [0; acmod_host::ASSET_DIGEST_BYTES as usize],
            admitted_images: Vec::new(),
            call_log: Vec::new(),
            dispatch_events: Vec::new(),
            last_diagnostic: None,
            fleet: None,
            dispatch_mode: DispatchMode::Normal,
            forced_segment_hit: None,
            force_blocked: false,
        }
    }

    fn fleet(&self) -> &TargetFleet {
        self.fleet.as_ref().expect("fleet bound")
    }

    fn fleet_mut(&mut self) -> &mut TargetFleet {
        self.fleet.as_mut().expect("fleet bound")
    }

    fn begin_callback(&mut self) {
        self.callback_seq += 1;
        self.credits_used = 0;
        self.over_budget = false;
        self.last_diagnostic = None;
    }

    fn charge(&mut self, cost: u32) -> Result<(), (&'static str, String)> {
        if self.over_budget || self.credits_used.saturating_add(cost) > CALLBACK_CREDIT_BUDGET {
            self.over_budget = true;
            return Err((
                "age-gfx.credits",
                format!(
                    "callback credit budget {CALLBACK_CREDIT_BUDGET} exceeded (used {}, next {cost})",
                    self.credits_used
                ),
            ));
        }
        self.credits_used += cost;
        Ok(())
    }

    fn admit_png(&mut self, rel: &str) -> Result<(i32, u32, u32), (&'static str, String)> {
        let rel_path = Path::new(rel);
        if rel.is_empty()
            || rel_path.is_absolute()
            || rel_path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(("age-gfx.image-path", format!("invalid path `{rel}`")));
        }
        let bytes = std::fs::read(self.asset_root.join(rel_path))
            .map_err(|e| ("age-gfx.image-missing", format!("read `{rel}`: {e}")))?;
        const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
        if bytes.len() < 24 || &bytes[0..8] != SIG || &bytes[12..16] != b"IHDR" {
            return Err(("age-gfx.image-bad-png", format!("`{rel}` is not valid PNG")));
        }
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        if width == 0 || height == 0 {
            return Err(("age-gfx.image-bad-png", format!("`{rel}` has zero IHDR")));
        }
        let byte_len = i32::try_from(bytes.len())
            .map_err(|_| ("age-gfx.image-bad-png", "PNG exceeds i32".into()))?;
        let hex = sha256_hex(&bytes);
        self.digest.copy_from_slice(hex.as_bytes());
        self.admitted_images
            .push((rel.to_string(), hex, byte_len, width as i32, height as i32));
        Ok((byte_len, width, height))
    }

    fn handle_graphics(
        &mut self,
        symbol: &str,
        frame: &mut GraphicsFrame,
    ) -> Result<(), (&'static str, String)> {
        let cost = match symbol {
            "age.query2d.segment.v1" => 8,
            "age.query2d.sweep.v1" => 16,
            _ => 1,
        };
        self.charge(cost)?;
        self.call_log.push(symbol.to_string());
        match symbol {
            "age.input.x.v1" => {
                frame.results[0] = self.input[0].to_bits();
                frame.result_count = 1;
            }
            "age.input.y.v1" => {
                frame.results[0] = self.input[1].to_bits();
                frame.result_count = 1;
            }
            "age.tick.dt.v1" => {
                frame.results[0] = self.dt.to_bits();
                frame.result_count = 1;
            }
            "age.row.world.v1" => {
                let row = frame.args[0].a as i32 as usize;
                let axis = frame.args[1].a as i32 as usize;
                frame.results[0] = self.rows[row].world[axis].to_bits();
                frame.result_count = 1;
            }
            "age.row.place.v1" => {
                let row = frame.args[0].a as i32 as usize;
                self.rows[row].world = [
                    f32::from_bits(frame.args[1].a as u32),
                    f32::from_bits(frame.args[2].a as u32),
                ];
                frame.results[0] = 1;
                frame.result_count = 1;
            }
            "age.query2d.sweep.v1" => {
                let mover = frame.args[0].a as i32 as usize;
                let origin = self.rows[mover].world;
                let (hit, node, t, overlap) = if self.force_blocked {
                    (1u32, 2i32 as u32, 0.0f32.to_bits(), 1u32)
                } else {
                    (0u32, (-1i32) as u32, 1.0f32.to_bits(), 0u32)
                };
                frame.results[0] = hit;
                frame.results[1] = node;
                frame.results[2] = t;
                frame.results[3] = origin[0].to_bits();
                frame.results[4] = origin[1].to_bits();
                frame.results[5] = 0.0f32.to_bits();
                frame.results[6] = 0.0f32.to_bits();
                frame.results[7] = overlap;
                frame.result_count = 8;
            }
            "age.query2d.segment.v1" => {
                let hit_row = if let Some(forced) = self.forced_segment_hit {
                    if forced >= 0 {
                        Some(forced)
                    } else {
                        None
                    }
                } else {
                    let mover = frame.args[0].a as i32 as usize;
                    let x0 = f32::from_bits(frame.args[2].a as u32);
                    let y0 = f32::from_bits(frame.args[3].a as u32);
                    let y1 = f32::from_bits(frame.args[5].a as u32);
                    let mut best: Option<(f32, i32)> = None;
                    for (ord, row) in self.rows.iter().enumerate() {
                        if ord == mover || row.render_only || !row.visible {
                            continue;
                        }
                        if (x0 - row.world[0]).abs() <= row.half[0] {
                            let lo_y = row.world[1] - row.half[1];
                            if lo_y >= y0 && lo_y <= y1 {
                                let t = (lo_y - y0) / (y1 - y0).max(1e-6);
                                if best.map_or(true, |(bt, _)| t < bt) {
                                    best = Some((t, ord as i32));
                                }
                            }
                        }
                    }
                    best.map(|(_, ord)| ord)
                };
                if let Some(node) = hit_row {
                    if let Some(inst) = self
                        .fleet_mut()
                        .instances
                        .iter_mut()
                        .find(|i| i.binding.row_ordinal == node)
                    {
                        inst.last_query_generation = Some(inst.generation);
                    }
                    frame.results[0] = 1;
                    frame.results[1] = node as u32;
                    frame.results[2] = 0.25f32.to_bits();
                    frame.results[3] = 4.0f32.to_bits();
                    frame.results[4] = 1.5f32.to_bits();
                    frame.results[5] = 0.0f32.to_bits();
                    frame.results[6] = (-1.0f32).to_bits();
                } else {
                    frame.results[0] = 0;
                    frame.results[1] = (-1i32) as u32;
                    frame.results[2] = 1.0f32.to_bits();
                    frame.results[3] = 0.0f32.to_bits();
                    frame.results[4] = 0.0f32.to_bits();
                    frame.results[5] = 0.0f32.to_bits();
                    frame.results[6] = 0.0f32.to_bits();
                }
                frame.result_count = 7;
            }
            "age.render2d.spawn.v1" => {
                let tok = self.next_sprite;
                self.next_sprite += 1;
                frame.results[0] = tok as u32;
                frame.result_count = 1;
            }
            "age.render2d.frame.v1" => {
                frame.results[0] = 1;
                frame.result_count = 1;
            }
            "age.instance.dispatch.v1" => {
                let row_ord = frame.args[0].a as u32 as i32;
                let msg_bytes = unsafe {
                    std::slice::from_raw_parts(
                        frame.args[1].a as *const u8,
                        frame.args[1].b as usize,
                    )
                };
                let msg = std::str::from_utf8(msg_bytes)
                    .map_err(|_| ("age-gfx.bad-args", "non-UTF8 message name".into()))?
                    .to_string();
                if row_ord < 0 || (row_ord as usize) >= self.rows.len() {
                    return Err((
                        "age-gfx.bad-instance",
                        format!("scene row {row_ord} is out of range"),
                    ));
                }
                let Some(slot_idx) = self
                    .fleet()
                    .instances
                    .iter()
                    .position(|inst| inst.binding.row_ordinal == row_ord)
                else {
                    return Err((
                        "age-gfx.not-an-instance",
                        format!("scene row {row_ord} is not a component instance"),
                    ));
                };
                {
                    let inst = &self.fleet().instances[slot_idx];
                    if !inst.alive {
                        return Err((
                            "age-gfx.stale-instance",
                            format!(
                                "instance `{}` (row {row_ord}) is no longer alive",
                                inst.binding.row_name
                            ),
                        ));
                    }
                    if let Some(observed_gen) = inst.last_query_generation {
                        if observed_gen != inst.generation {
                            return Err((
                                "age-gfx.stale-instance",
                                format!(
                                    "instance `{}` (row {row_ord}) generation {observed_gen} != live {}",
                                    inst.binding.row_name, inst.generation
                                ),
                            ));
                        }
                    }
                    if !inst
                        .binding
                        .accepted_unit_messages
                        .iter()
                        .any(|m| m == &msg)
                    {
                        return Err((
                            "age-gfx.bad-message",
                            format!(
                                "instance `{}` does not accept unit message `{msg}`",
                                inst.binding.row_name
                            ),
                        ));
                    }
                }
                match self.dispatch_mode {
                    DispatchMode::Normal => {
                        self.fleet_mut()
                            .dispatch_instance(slot_idx, &msg)
                            .map_err(|e| ("age-gfx.dispatch-fault", e))?;
                        self.dispatch_events.push((row_ord, slot_idx, msg));
                    }
                    DispatchMode::WrongInstanceAlwaysZero => {
                        self.fleet_mut()
                            .dispatch_instance(0, &msg)
                            .map_err(|e| ("age-gfx.dispatch-fault", e))?;
                        self.dispatch_events.push((row_ord, 0, msg));
                    }
                    DispatchMode::BroadcastAllInstances => {
                        let count = self.fleet().instances.len();
                        for idx in 0..count {
                            self.fleet_mut()
                                .dispatch_instance(idx, &msg)
                                .map_err(|e| ("age-gfx.dispatch-fault", e))?;
                            self.dispatch_events.push((row_ord, idx, msg.clone()));
                        }
                    }
                    DispatchMode::DisabledNoHandlerCall => {
                        // Deliberately skip executing the real AC Target handler.
                        self.dispatch_events.push((row_ord, slot_idx, msg));
                    }
                }
                frame.results[0] = 1;
                frame.result_count = 1;
            }
            other => {
                return Err(("age-gfx.unsupported", format!("unexpected op `{other}`")));
            }
        }
        Ok(())
    }
}

unsafe extern "system" fn touch_host_call(
    ctx: i64,
    service: u32,
    _seq: u32,
    frame: *mut HostFrame,
) -> i32 {
    if ctx == 0 || frame.is_null() {
        return acmod_host::ST_FRAME;
    }
    let Some(spec) = SERVICES.get(service as usize) else {
        return acmod_host::ST_UNSUPPORTED;
    };
    let host_cell = &*(ctx as *const RefCell<TouchHost>);
    let mut host = host_cell.borrow_mut();
    match spec.shape {
        Shape::Image2DIdentity => {
            let iframe = &mut *frame.cast::<Image2DFrame>();
            let arg = iframe.args[0];
            if iframe.argc != 1 || arg.kind != 1 || arg.a == 0 {
                return acmod_host::ST_FRAME;
            }
            let bytes = std::slice::from_raw_parts(arg.a as *const u8, arg.b as usize);
            let Ok(path) = std::str::from_utf8(bytes) else {
                return acmod_host::ST_FRAME;
            };
            match host.admit_png(path) {
                Ok((byte_len, w, h)) => {
                    iframe.out = HostArg {
                        kind: acmod_host::IMAGE2D_IDENTITY_RESULT,
                        a: host.digest.as_ptr() as u64,
                        b: byte_len as u64,
                    };
                    iframe.width = w;
                    iframe.height = h;
                    0
                }
                Err((code, msg)) => {
                    host.last_diagnostic = Some((code.to_string(), msg));
                    acmod_host::ST_HOST_FAILURE
                }
            }
        }
        Shape::Graphics => {
            let gframe = &mut *frame.cast::<GraphicsFrame>();
            match host.handle_graphics(spec.symbol, gframe) {
                Ok(()) => 0,
                Err((code, msg)) => {
                    let st = if code == "age-gfx.credits" {
                        acmod_host::ST_BUDGET
                    } else {
                        acmod_host::ST_HOST_FAILURE
                    };
                    host.last_diagnostic = Some((code.to_string(), msg));
                    st
                }
            }
        }
        _ => acmod_host::ST_UNSUPPORTED,
    }
}

struct PlayerSession {
    module: acmod_load::LoadedModule,
    receipt: acmod_load::Receipt,
    root: Vec<u64>,
    host: Box<RefCell<TouchHost>>,
    table: Box<HostTable>,
}

impl PlayerSession {
    fn open(
        product: &acmod::AcmodProduct,
        target_product: &acmod::AcmodProduct,
        bindings: Vec<CheckedSceneInstance>,
        host: TouchHost,
    ) -> Self {
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("player receipt");
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .expect("load player AC DLL");
        let state = receipt.state.as_ref().expect("player state root");
        let words = (state.size as usize).div_ceil(8);
        let mut root = vec![0u64; words];
        let open_sym = module.symbol(&state.open_entry).expect("player open");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(open_sym.address());
            assert_eq!(f(root.as_mut_ptr() as i64), 0, "player open");
        }
        let host = Box::new(RefCell::new(host));
        let ctx = (&*host as *const RefCell<TouchHost>) as i64;
        let table = Box::new(HostTable::with_instance_dispatch(ctx, touch_host_call));
        let table_ptr: *const HostTable = &*table;
        let fleet = TargetFleet::open(target_product, bindings, table_ptr);
        host.borrow_mut().fleet = Some(fleet);
        let bind_sym = module
            .symbol(&receipt.host.as_ref().expect("host binding").bind_entry)
            .expect("bind symbol");
        unsafe {
            let bind: extern "C" fn(i64, i64) -> i32 = std::mem::transmute(bind_sym.address());
            assert_eq!(
                bind(root.as_mut_ptr() as i64, table_ptr as i64),
                0,
                "bind ac.host.table/6"
            );
        }
        let init_sym = module
            .symbol(&receipt.entry_symbols[0])
            .expect("player init");
        unsafe {
            let init: extern "C" fn(i64) -> i32 = std::mem::transmute(init_sym.address());
            assert_eq!(init(root.as_mut_ptr() as i64), 0, "player init");
        }
        Self {
            module,
            receipt,
            root,
            host,
            table,
        }
    }

    fn call_handler(&mut self, msg: &str) -> i32 {
        let idx = self
            .receipt
            .entries
            .iter()
            .position(|e| e.message.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("missing handler `{msg}`"));
        let sym = self
            .module
            .symbol(&self.receipt.entry_symbols[idx])
            .expect("handler symbol");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(sym.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }

    fn call_graphics_hook(&mut self) -> (i32, u32) {
        let sym = self
            .module
            .symbol(acmod_state::GRAPHICS_HOOK_SYMBOL)
            .expect("graphics hook symbol");
        let mut out: u32 = 0;
        let status = unsafe {
            let f: extern "C" fn(i64, i64, i32) -> i32 = std::mem::transmute(sym.address());
            f(
                self.root.as_mut_ptr() as i64,
                (&mut out as *mut u32) as i64,
                4,
            )
        };
        (status, out)
    }

    fn read_i32(&self, name: &str) -> i32 {
        let idx = self
            .receipt
            .cells
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("missing cell `{name}`"));
        let sym = self
            .module
            .symbol(&self.receipt.cell_symbols[idx])
            .expect("cell symbol");
        let mut buf = [0u8; 8];
        let mut status = 0i32;
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(sym.address());
            f(
                self.root.as_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0);
        assert_eq!(written, 4);
        i32::from_ne_bytes(buf[..4].try_into().unwrap())
    }
}

impl Drop for PlayerSession {
    fn drop(&mut self) {
        if let Some(state) = self.receipt.state.as_ref() {
            if let Ok(sym) = self.module.symbol(&state.release_entry) {
                let release: extern "C" fn(i64) -> i32 =
                    unsafe { std::mem::transmute(sym.address()) };
                let _ = release(self.root.as_mut_ptr() as i64);
            }
        }
        let _ = &self.table;
    }
}

fn topdown_rows() -> Vec<SceneRow> {
    vec![
        SceneRow {
            world: [8.0, 0.0],
            half: [6.0, 4.0],
            render_only: true,
            visible: true,
        },
        SceneRow {
            world: [4.0, 0.0],
            half: [0.4, 0.5],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [10.0, 0.0],
            half: [1.0, 3.0],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [4.0, -2.5],
            half: [1.0, 1.0],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [4.0, 2.0],
            half: [0.5, 0.5],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [4.0, 3.25],
            half: [0.5, 0.5],
            render_only: false,
            visible: true,
        },
    ]
}

fn build_pair(
    scratch: &Scratch,
    source: &str,
    hook: Option<&str>,
) -> (
    acmod::AcmodProduct,
    acmod::AcmodProduct,
    Vec<CheckedSceneInstance>,
) {
    let inputs = units(source);
    let compiled =
        compile_age_package(&inputs, "plan058::main", LegacyWidgetAlias::Reject, &caps())
            .expect("package description compiles");
    let instances = checked_scene_instances(&compiled.description, "plan058::main", "Player")
        .expect("checked scene instances");
    let player_dir = scratch.subdir("player");
    let target_dir = scratch.subdir("target");
    let player = acmod::build_root_package_with_node(
        &inputs,
        "plan058::main",
        Some("Player"),
        LegacyWidgetAlias::Reject,
        &caps(),
        &player_dir,
        &[text_runtime()],
        hook,
    )
    .expect("build Player AC module");
    let target = acmod::build_root_package_with_node(
        &inputs,
        "plan058::main",
        Some("Target"),
        LegacyWidgetAlias::Reject,
        &caps(),
        &target_dir,
        &[text_runtime()],
        None,
    )
    .expect("build Target AC module");
    (player, target, instances)
}

/// V-01 (AC-01/02): same-author input triggers `target_a` twice and `target_b`
/// once (A:B=2:1), with miss and blocked inputs producing zero dispatches, on
/// both the full UI058 32-credit two-phase frame (with verbatim `atlas.png`)
/// and a single-callback <=32-credit G2 `on Life.Tick` control.
#[test]
fn v01_ac_touch_routing_reaches_distinct_instances_2_to_1_and_miss_zero() {
    assert_eq!(sha256_hex(ATLAS_PNG), EXPECTED_ATLAS_SHA256);
    let scratch = Scratch::new("v01");
    let asset_root = scratch.stage_atlas();
    let (player_prod, target_prod, instances) = build_pair(&scratch, TOPDOWN_TOUCH_MAIN_AT, None);

    // Checked scene-row -> instance identity table matches UI058 layout.
    assert_eq!(instances.len(), 2);
    assert_eq!(instances[0].row_ordinal, 4);
    assert_eq!(instances[0].row_name, "target_a");
    assert_eq!(instances[0].target_node, "Target");
    assert_eq!(instances[0].for_node_index, 0);
    assert_eq!(instances[0].instance_index, 0);
    assert_eq!(instances[0].accepted_unit_messages, vec!["Touch"]);
    assert_eq!(instances[1].row_ordinal, 5);
    assert_eq!(instances[1].row_name, "target_b");
    assert_eq!(instances[1].for_node_index, 0);
    assert_eq!(instances[1].instance_index, 1);

    // Receipt binds ac.host.table/6 and carries both image2d.png and instance.dispatch.
    let receipt = acmod_load::parse_receipt(&player_prod.receipt_json).expect("receipt");
    let host_binding = receipt.host.as_ref().expect("host binding");
    assert_eq!(
        host_binding.table_abi,
        acmod_host::INSTANCE_DISPATCH_TABLE_ABI_NAME
    );
    assert!(host_binding
        .services
        .iter()
        .any(|s| s.symbol == "age.image2d.png.v1"));
    assert!(host_binding
        .services
        .iter()
        .any(|s| s.symbol == "age.instance.dispatch.v1"));

    let host = TouchHost::new(asset_root.clone(), topdown_rows());
    let mut session = PlayerSession::open(&player_prod, &target_prod, instances, host);

    // Package-level `let atlas = image2d.png("assets/atlas.png")` actually admitted atlas.png
    // (2 Target instances + 1 Player instance = 3 admissions, all identical verbatim atlas.png).
    {
        let h = session.host.borrow();
        assert_eq!(h.admitted_images.len(), 3);
        for rec in &h.admitted_images {
            assert_eq!(rec.0, "assets/atlas.png");
            assert_eq!(rec.1, EXPECTED_ATLAS_SHA256);
            assert_eq!(rec.2, EXPECTED_ATLAS_LEN);
            assert_eq!(rec.3, EXPECTED_ATLAS_W);
            assert_eq!(rec.4, EXPECTED_ATLAS_H);
        }
    }

    // Contact 1: target_a (row 4).
    session.host.borrow_mut().forced_segment_hit = Some(4);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.host.borrow().credits_used, 32);
    assert_eq!(session.read_i32("last_node"), 4);

    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.host.borrow().credits_used, 1);
    assert_eq!(session.read_i32("dispatched"), 1);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 1);
    assert_eq!(session.host.borrow().fleet().read_hits(1), 0);

    // Contact 2: target_a again (row 4).
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.read_i32("dispatched"), 2);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 2);
    assert_eq!(session.host.borrow().fleet().read_hits(1), 0);

    // Contact 3: target_b (row 5).
    session.host.borrow_mut().forced_segment_hit = Some(5);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.read_i32("last_node"), 5);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.read_i32("dispatched"), 3);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 2);
    assert_eq!(session.host.borrow().fleet().read_hits(1), 1);

    // Miss input (last_node == -1): zero host dispatch, zero credits, zero handler increment.
    session.host.borrow_mut().forced_segment_hit = Some(-1);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.read_i32("last_node"), -1);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.host.borrow().credits_used, 0);
    assert_eq!(session.host.borrow().dispatch_events.len(), 3);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 2);
    assert_eq!(session.host.borrow().fleet().read_hits(1), 1);

    // Blocked input (last_node == -2): zero host dispatch.
    {
        let mut h = session.host.borrow_mut();
        h.input = [1.0, 0.0];
        h.force_blocked = true;
        h.forced_segment_hit = Some(4);
        h.begin_callback();
    }
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.read_i32("last_node"), -2);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.host.borrow().credits_used, 0);
    assert_eq!(session.host.borrow().dispatch_events.len(), 3);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 2);
    assert_eq!(session.host.borrow().fleet().read_hits(1), 1);

    // Single-callback <=32-credit control: G2 `on Life.Tick` dispatches directly (11 credits <= 32).
    let scratch_single = Scratch::new("v01-single");
    let (sp_prod, st_prod, s_instances) =
        build_pair(&scratch_single, SINGLE_CALLBACK_TOUCH_AT, None);
    assert_eq!(s_instances.len(), 2);
    assert_eq!(s_instances[0].row_ordinal, 2);
    assert_eq!(s_instances[1].row_ordinal, 3);
    let s_rows = vec![
        SceneRow {
            world: [8.0, 0.0],
            half: [6.0, 4.0],
            render_only: true,
            visible: true,
        },
        SceneRow {
            world: [4.0, 0.0],
            half: [0.4, 0.5],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [4.0, 2.0],
            half: [0.5, 0.5],
            render_only: false,
            visible: true,
        },
        SceneRow {
            world: [4.0, 3.25],
            half: [0.5, 0.5],
            render_only: false,
            visible: true,
        },
    ];
    let s_host = TouchHost::new(asset_root, s_rows);
    let mut s_sess = PlayerSession::open(&sp_prod, &st_prod, s_instances, s_host);

    // Natural geometric ray from (4,0) -> (4,6) hits target_a (row 2) twice.
    for _ in 0..2 {
        s_sess.host.borrow_mut().begin_callback();
        assert_eq!(s_sess.call_handler("Life.Tick"), 0);
        assert_eq!(s_sess.host.borrow().credits_used, 11); // world*2 + segment(8) + dispatch(1)
    }
    // Move target_a out of ray so ray hits target_b (row 3) once.
    s_sess.host.borrow_mut().rows[2].world = [99.0, 2.0];
    s_sess.host.borrow_mut().begin_callback();
    assert_eq!(s_sess.call_handler("Life.Tick"), 0);
    assert_eq!(s_sess.host.borrow().credits_used, 11);
    // Move target_b out of ray -> miss, 10 credits (no dispatch).
    s_sess.host.borrow_mut().rows[3].world = [99.0, 3.25];
    s_sess.host.borrow_mut().begin_callback();
    assert_eq!(s_sess.call_handler("Life.Tick"), 0);
    assert_eq!(s_sess.host.borrow().credits_used, 10);
    assert_eq!(s_sess.read_i32("dispatched"), 3);
    assert_eq!(s_sess.host.borrow().fleet().read_hits(0), 2);
    assert_eq!(s_sess.host.borrow().fleet().read_hits(1), 1);
}

/// V-02 (AC-01/02): 32-credit ceiling (static 33-credit refusal + dynamic
/// sticky refusal with zero side effects), ordering, non-instance / bad-row /
/// bad-message / stale-instance-generation refusals, and next-callback recovery.
#[test]
fn v02_ac_budget_sticky_refusal_ordering_stale_identity_and_recovery() {
    // 1) Static compile-time refusal: adding instance.dispatch to the 32-credit
    //    `on Life.Tick` reaches 33 credits > 32 -> `lower.age-gfx-credits`.
    let over_budget_src = TOPDOWN_TOUCH_MAIN_AT.replace(
        "            last_node = s.node\n        }\n    }",
        "            last_node = s.node\n        }\n        let over i32 = instance.dispatch(4, \"Touch\")\n    }",
    );
    assert_ne!(over_budget_src, TOPDOWN_TOUCH_MAIN_AT);
    let scratch_static = Scratch::new("v02-static");
    let err = acmod::build_root_package_with_node(
        &units(&over_budget_src),
        "plan058::main",
        Some("Player"),
        LegacyWidgetAlias::Reject,
        &caps(),
        scratch_static.path(),
        &[text_runtime()],
        None,
    )
    .expect_err("33-credit Life.Tick must be refused at lowering");
    let err_text = format!("{err:?}");
    assert!(
        err_text.contains("lower.age-gfx-credits") && err_text.contains("33"),
        "expected lower.age-gfx-credits (33), got: {err_text}"
    );

    // 2) Dynamic 32-credit budget + sticky refusal + ordering + stale identity + recovery.
    let scratch = Scratch::new("v02-dyn");
    let asset_root = scratch.stage_atlas();
    let (player_prod, target_prod, instances) =
        build_pair(&scratch, TOPDOWN_TOUCH_MAIN_AT, Some("peek"));
    let host = TouchHost::new(asset_root.clone(), topdown_rows());
    let mut session = PlayerSession::open(&player_prod, &target_prod, instances, host);

    // Tick uses 32/32 credits and hits target_a (row 4).
    session.host.borrow_mut().forced_segment_hit = Some(4);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.host.borrow().credits_used, 32);

    // Calling RouteTouch in the SAME callback (no budget reset) hits credit 33:
    // refused with ST_BUDGET / `age-gfx.credits`, zero side effects on Target[0].
    let st = session.call_handler("RouteTouch");
    assert_eq!(st, acmod_host::ST_BUDGET);
    assert_eq!(
        session
            .host
            .borrow()
            .last_diagnostic
            .as_ref()
            .map(|(c, _)| c.as_str()),
        Some("age-gfx.credits")
    );
    assert_eq!(session.host.borrow().fleet().read_hits(0), 0);
    assert_eq!(session.read_i32("dispatched"), 0);

    // Sticky refusal: subsequent charged op (`peek`) in the SAME callback stays refused.
    let (hook_st, _) = session.call_graphics_hook();
    assert_eq!(hook_st, acmod_host::ST_BUDGET);
    assert!(session.host.borrow().over_budget);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 0);

    // Recovery in next callback: fresh 32-credit pool succeeds and preserves order.
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.host.borrow().credits_used, 1);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 1);
    assert_eq!(session.read_i32("dispatched"), 1);
    {
        let log = &session.host.borrow().call_log;
        let last_two = &log[log.len() - 2..];
        assert_eq!(
            last_two,
            &["age.render2d.frame.v1", "age.instance.dispatch.v1"]
        );
    }

    // Stale instance identity (despawned): refuses `age-gfx.stale-instance`, 0 side effects.
    session.host.borrow_mut().fleet_mut().instances[0].alive = false;
    session.host.borrow_mut().begin_callback();
    assert_eq!(
        session.call_handler("RouteTouch"),
        acmod_host::ST_HOST_FAILURE
    );
    assert_eq!(
        session
            .host
            .borrow()
            .last_diagnostic
            .as_ref()
            .map(|(c, _)| c.as_str()),
        Some("age-gfx.stale-instance")
    );
    assert_eq!(session.host.borrow().fleet().read_hits(0), 1);

    // Stale instance identity (respawned with new generation after prior query observed gen 1).
    {
        let mut h = session.host.borrow_mut();
        h.fleet_mut().instances[0].alive = true;
        h.fleet_mut().instances[0].generation = 2;
        assert_eq!(h.fleet().instances[0].last_query_generation, Some(1));
        h.begin_callback();
    }
    assert_eq!(
        session.call_handler("RouteTouch"),
        acmod_host::ST_HOST_FAILURE
    );
    assert_eq!(
        session
            .host
            .borrow()
            .last_diagnostic
            .as_ref()
            .map(|(c, _)| c.as_str()),
        Some("age-gfx.stale-instance")
    );
    assert_eq!(session.host.borrow().fleet().read_hits(0), 1);

    // Fresh query observes generation 2 -> next callback succeeds cleanly.
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("Life.Tick"), 0);
    session.host.borrow_mut().begin_callback();
    assert_eq!(session.call_handler("RouteTouch"), 0);
    assert_eq!(session.host.borrow().fleet().read_hits(0), 2);

    // Non-instance row, out-of-range row, and undeclared message hooks all refuse cleanly.
    for (hook_name, expected_code) in [
        ("dispatch_wall", "age-gfx.not-an-instance"),
        ("dispatch_oob", "age-gfx.bad-instance"),
        ("dispatch_bad_msg", "age-gfx.bad-message"),
    ] {
        let sub = Scratch::new(hook_name);
        let (p, t, insts) = build_pair(&sub, TOPDOWN_TOUCH_MAIN_AT, Some(hook_name));
        let mut s = PlayerSession::open(
            &p,
            &t,
            insts,
            TouchHost::new(asset_root.clone(), topdown_rows()),
        );
        s.host.borrow_mut().begin_callback();
        let (st, _) = s.call_graphics_hook();
        assert_eq!(
            st,
            acmod_host::ST_HOST_FAILURE,
            "hook {hook_name} must refuse"
        );
        assert_eq!(
            s.host
                .borrow()
                .last_diagnostic
                .as_ref()
                .map(|(c, _)| c.as_str()),
            Some(expected_code),
            "hook {hook_name} diagnostic"
        );
        assert_eq!(s.host.borrow().fleet().read_hits(0), 0);
        assert_eq!(s.host.borrow().fleet().read_hits(1), 0);
    }
}

/// V-03 (AC-01/02): negative controls proving the AC oracle catches wrong-instance
/// routing, component-level broadcast, disabled real dispatch, and `table/5` downgrade.
#[test]
fn v03_ac_wrong_instance_and_disabled_dispatch_controls_fail() {
    let scratch = Scratch::new("v03");
    let asset_root = scratch.stage_atlas();
    let (player_prod, target_prod, instances) = build_pair(&scratch, TOPDOWN_TOUCH_MAIN_AT, None);

    // 1) Receipt ABI downgrade control: claiming `ac.host.table/5` for a module
    //    using `age.instance.dispatch.v1` must be rejected by `acmod_load::parse_receipt`.
    let downgraded = player_prod.receipt_json.replace(
        acmod_host::INSTANCE_DISPATCH_TABLE_ABI_NAME,
        acmod_host::IMAGE_TABLE_ABI_NAME,
    );
    assert_ne!(downgraded, player_prod.receipt_json);
    let err = acmod_load::parse_receipt(&downgraded)
        .expect_err("table/5 downgrade must be refused for instance.dispatch receipt");
    assert!(
        format!("{err:?}").contains(acmod_host::INSTANCE_DISPATCH_TABLE_ABI_NAME),
        "expected table/6 requirement in error: {err:?}"
    );

    // 2) Run the exact A, A, B sequence under each faulted dispatch mode and verify
    //    every faulty mode is cleanly distinguishable from the true (2, 1) oracle.
    let run_mode = |mode: DispatchMode| -> (i32, i32) {
        let mut host = TouchHost::new(asset_root.clone(), topdown_rows());
        host.dispatch_mode = mode;
        let mut session = PlayerSession::open(&player_prod, &target_prod, instances.clone(), host);
        for row in [4, 4, 5] {
            session.host.borrow_mut().forced_segment_hit = Some(row);
            session.host.borrow_mut().begin_callback();
            assert_eq!(session.call_handler("Life.Tick"), 0);
            session.host.borrow_mut().begin_callback();
            assert_eq!(session.call_handler("RouteTouch"), 0);
        }
        let h = session.host.borrow();
        (h.fleet().read_hits(0), h.fleet().read_hits(1))
    };

    assert_eq!(run_mode(DispatchMode::Normal), (2, 1));
    assert_eq!(
        run_mode(DispatchMode::WrongInstanceAlwaysZero),
        (3, 0),
        "wrong-instance routing must diverge from (2, 1)"
    );
    assert_eq!(
        run_mode(DispatchMode::BroadcastAllInstances),
        (3, 3),
        "component-level broadcast must diverge from (2, 1)"
    );
    assert_eq!(
        run_mode(DispatchMode::DisabledNoHandlerCall),
        (0, 0),
        "disabled real dispatch must diverge from (2, 1)"
    );
}
