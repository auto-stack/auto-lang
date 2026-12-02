//! PLAN-1189 (V-01..V-03): native AC (`ac.mod/1`, `ac.host.table/5`) admission
//! of the unmodified UI058 topdown 2D Node package and `age.image2d.png.v1`
//! (`Image2D { sha256, byte_length, width, height }`) content identity.
//!
//! Fixtures (`fixtures/plan1189_topdown/main.at` and `assets/atlas.png`) are
//! verbatim copies of AutoUI `bead68c4` UI058 inputs, pinned by SHA-256 below.
//! Every test runs real Windows x64 machine code emitted by `acmod` and loaded
//! through `acmod_load::LoadedModule` — never AV interpretation.
//!
//! Preparation (never inside a case): `ACE_TEXT_RUNTIME_LIB` (`cargo t
//! ace-native` prepares `text-runtime`).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_native::acmod_host::{
    self, GraphicsFrame, HostArg, HostFrame, HostTable, Image2DFrame, Shape, SERVICES,
};
use ace_native::{acmod, acmod_load, acmod_state};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAIN_AT: &str = include_str!("fixtures/plan1189_topdown/main.at");
const ATLAS_PNG: &[u8] = include_bytes!("fixtures/plan1189_topdown/assets/atlas.png");

const EXPECTED_MAIN_SHA256: &str =
    "d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6";
const EXPECTED_ATLAS_SHA256: &str =
    "95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1";
const EXPECTED_ATLAS_LEN: i32 = 258;
const EXPECTED_ATLAS_W: i32 = 96;
const EXPECTED_ATLAS_H: i32 = 32;

/// Valid 1x1 RGBA PNG (67 bytes) for wrong-asset detection controls.
const ALT_1X1_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

const CALLBACK_CREDIT_BUDGET: u32 = 32;
const DT: f32 = 1.0 / 60.0;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("acmod-p1189-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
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
    ]
}

fn ui058_units() -> Vec<PackageModuleInput> {
    vec![PackageModuleInput {
        package: "plan058".to_string(),
        version: "1.0.0".to_string(),
        id: "main".to_string(),
        source: MAIN_AT.to_string(),
        provider: None,
    }]
}

fn build_ui058(scratch: &Scratch, hook: Option<&str>) -> acmod::AcmodProduct {
    acmod::build_root_package_with_node(
        &ui058_units(),
        "plan058::main",
        Some("Player"),
        LegacyWidgetAlias::Reject,
        &caps(),
        scratch.path(),
        &[text_runtime()],
        hook,
    )
    .expect("build UI058 Player native AC module")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImageDispatchRecord {
    path: String,
    sha256: String,
    byte_length: i32,
    width: i32,
    height: i32,
}

#[derive(Clone, Copy, Debug)]
enum ImageFaultMode {
    Normal,
    SwapByteLengthAndWidth,
    SwapWidthAndHeight,
    WrongKind,
    NullDigest,
    ZeroLength,
    ZeroWidth,
    ZeroHeight,
    OverflowWidth,
}

#[derive(Clone, Debug)]
struct SceneRow {
    world: [f32; 2],
    half: [f32; 2],
    render_only: bool,
    visible: bool,
}

struct TopdownHost {
    asset_root: PathBuf,
    input: [f32; 2],
    dt: f32,
    rows: Vec<SceneRow>,
    credits_used: u32,
    over_budget: bool,
    next_sprite: i32,
    live_sprites: Vec<(i32, String, [f32; 2])>,
    frames: Vec<(i32, String, i32, i32)>,
    call_log: Vec<String>,
    image_dispatches: Vec<ImageDispatchRecord>,
    digest: [u8; acmod_host::ASSET_DIGEST_BYTES as usize],
    last_diagnostic: Option<(String, String)>,
    fault_mode: ImageFaultMode,
    force_sweep_contact: bool,
    fail_sweep: bool,
}

impl TopdownHost {
    fn new(asset_root: PathBuf) -> Self {
        // Exact UI058 Player scene geometry (declaration order = ordinal 0..5).
        let rows = vec![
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
        ];
        Self {
            asset_root,
            input: [0.0, 0.0],
            dt: DT,
            rows,
            credits_used: 0,
            over_budget: false,
            next_sprite: 1,
            live_sprites: Vec::new(),
            frames: Vec::new(),
            call_log: Vec::new(),
            image_dispatches: Vec::new(),
            digest: [0; acmod_host::ASSET_DIGEST_BYTES as usize],
            last_diagnostic: None,
            fault_mode: ImageFaultMode::Normal,
            force_sweep_contact: false,
            fail_sweep: false,
        }
    }

    fn begin_tick(&mut self) {
        self.credits_used = 0;
        self.over_budget = false;
    }

    fn charge(&mut self, cost: u32) -> Result<(), (&'static str, String)> {
        if self.over_budget || self.credits_used.saturating_add(cost) > CALLBACK_CREDIT_BUDGET {
            self.over_budget = true;
            return Err((
                "age-gfx.credits",
                format!(
                    "callback credit budget {CALLBACK_CREDIT_BUDGET} exceeded (used {}, cost {cost})",
                    self.credits_used
                ),
            ));
        }
        self.credits_used += cost;
        Ok(())
    }

    fn load_png(&mut self, path: &str) -> Result<ImageDispatchRecord, (&'static str, String)> {
        self.charge(1)?;
        if path.is_empty() {
            return Err(("age-gfx.image-path", "empty image path".into()));
        }
        let rel = Path::new(path);
        for component in rel.components() {
            match component {
                Component::Normal(_) | Component::CurDir => {}
                _ => {
                    return Err((
                        "age-gfx.image-path",
                        format!("image path `{path}` must stay relative inside the asset root"),
                    ));
                }
            }
        }
        let full = self.asset_root.join(rel);
        let bytes = std::fs::read(&full).map_err(|err| {
            (
                "age-gfx.image-missing",
                format!("image `{path}`: cannot read `{}`: {err}", full.display()),
            )
        })?;
        if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
            return Err((
                "age-gfx.image-bad-png",
                format!("image `{path}` is not a readable PNG (signature/IHDR)"),
            ));
        }
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if width == 0 || height == 0 {
            return Err((
                "age-gfx.image-bad-png",
                format!("image `{path}` has an empty IHDR extent"),
            ));
        }
        let byte_length = i32::try_from(bytes.len())
            .map_err(|_| ("age-gfx.image-bad-png", "image exceeds i32 length".into()))?;
        let width = i32::try_from(width)
            .map_err(|_| ("age-gfx.image-bad-png", "PNG width exceeds i32".into()))?;
        let height = i32::try_from(height)
            .map_err(|_| ("age-gfx.image-bad-png", "PNG height exceeds i32".into()))?;
        let sha256 = sha256_hex(&bytes);
        let rec = ImageDispatchRecord {
            path: path.to_string(),
            sha256,
            byte_length,
            width,
            height,
        };
        Ok(rec)
    }

    fn dispatch_graphics(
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
                let row = frame.args[0].a as usize;
                let axis = frame.args[1].a as usize;
                let val = self.rows[row].world[axis];
                frame.results[0] = val.to_bits();
                frame.result_count = 1;
            }
            "age.row.place.v1" => {
                let row = frame.args[0].a as usize;
                let x = f32::from_bits(frame.args[1].a as u32);
                let y = f32::from_bits(frame.args[2].a as u32);
                self.rows[row].world = [x, y];
                frame.results[0] = 1;
                frame.result_count = 1;
            }
            "age.query2d.sweep.v1" => {
                if self.fail_sweep {
                    return Err(("age-gfx.sweep-fault", "injected sweep failure".into()));
                }
                let mover = frame.args[0].a as usize;
                let visible_only = frame.args[1].a != 0;
                let dx = f32::from_bits(frame.args[2].a as u32);
                let dy = f32::from_bits(frame.args[3].a as u32);
                let m = &self.rows[mover];
                let (hit, node, t, nx, ny, overlap) = if self.force_sweep_contact {
                    (true, 2i32, 0.0f32, -1.0f32, 0.0f32, false)
                } else {
                    sweep_2d(&self.rows, mover, visible_only, dx, dy)
                };
                frame.results[0] = u32::from(hit);
                frame.results[1] = node as u32;
                frame.results[2] = t.to_bits();
                frame.results[3] = m.world[0].to_bits();
                frame.results[4] = m.world[1].to_bits();
                frame.results[5] = nx.to_bits();
                frame.results[6] = ny.to_bits();
                frame.results[7] = u32::from(overlap);
                frame.result_count = 8;
            }
            "age.query2d.segment.v1" => {
                let ignore = frame.args[0].a as usize;
                let visible_only = frame.args[1].a != 0;
                let ax = f32::from_bits(frame.args[2].a as u32);
                let ay = f32::from_bits(frame.args[3].a as u32);
                let bx = f32::from_bits(frame.args[4].a as u32);
                let by = f32::from_bits(frame.args[5].a as u32);
                let (hit, node, t, px, py, nx, ny) =
                    segment_2d(&self.rows, ignore, visible_only, ax, ay, bx, by);
                frame.results[0] = u32::from(hit);
                frame.results[1] = node as u32;
                frame.results[2] = t.to_bits();
                frame.results[3] = px.to_bits();
                frame.results[4] = py.to_bits();
                frame.results[5] = nx.to_bits();
                frame.results[6] = ny.to_bits();
                frame.result_count = 7;
            }
            "age.render2d.spawn.v1" => {
                let name = unsafe { read_str_arg(frame.args[0]) }
                    .ok_or(("age-gfx.bad-args", "invalid sprite name".into()))?;
                let x = f32::from_bits(frame.args[1].a as u32);
                let y = f32::from_bits(frame.args[2].a as u32);
                let token = self.next_sprite;
                self.next_sprite += 1;
                self.live_sprites.push((token, name, [x, y]));
                frame.results[0] = token as u32;
                frame.result_count = 1;
            }
            "age.render2d.frame.v1" => {
                let token = frame.args[0].a as i32;
                let asset = unsafe { read_str_arg(frame.args[1]) }
                    .ok_or(("age-gfx.bad-args", "invalid frame asset".into()))?;
                let col = frame.args[2].a as i32;
                let row = frame.args[3].a as i32;
                self.frames.push((token, asset, col, row));
                frame.results[0] = 1;
                frame.result_count = 1;
            }
            other => {
                return Err((
                    "age-gfx.unsupported",
                    format!("unhandled graphics symbol {other}"),
                ));
            }
        }
        Ok(())
    }
}

fn sweep_2d(
    rows: &[SceneRow],
    mover: usize,
    visible_only: bool,
    dx: f32,
    dy: f32,
) -> (bool, i32, f32, f32, f32, bool) {
    let m = &rows[mover];
    let mut best_t = 2.0f32;
    let mut best_node = -1i32;
    for (idx, r) in rows.iter().enumerate() {
        if idx == mover || r.render_only || (visible_only && !r.visible) {
            continue;
        }
        let l = r.world[0] - r.half[0] - m.half[0];
        let h = r.world[0] + r.half[0] + m.half[0];
        let yl = r.world[1] - r.half[1] - m.half[1];
        let yh = r.world[1] + r.half[1] + m.half[1];
        let mut enter = 0.0f32;
        let mut leave = 1.0f32;
        if dx != 0.0 {
            let a = (l - m.world[0]) / dx;
            let b = (h - m.world[0]) / dx;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                continue;
            }
        } else if m.world[0] < l || m.world[0] > h {
            continue;
        }
        if dy != 0.0 {
            let a = (yl - m.world[1]) / dy;
            let b = (yh - m.world[1]) / dy;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                continue;
            }
        } else if m.world[1] < yl || m.world[1] > yh {
            continue;
        }
        if enter < best_t {
            best_t = enter;
            best_node = idx as i32;
        }
    }
    if best_node < 0 {
        (false, -1, 1.0, 0.0, 0.0, false)
    } else {
        (true, best_node, best_t, -1.0, 0.0, false)
    }
}

fn segment_2d(
    rows: &[SceneRow],
    ignore: usize,
    visible_only: bool,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
) -> (bool, i32, f32, f32, f32, f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let mut best_t = 2.0f32;
    let mut best_node = -1i32;
    for (idx, r) in rows.iter().enumerate() {
        if idx == ignore || r.render_only || (visible_only && !r.visible) {
            continue;
        }
        let l = r.world[0] - r.half[0];
        let h = r.world[0] + r.half[0];
        let yl = r.world[1] - r.half[1];
        let yh = r.world[1] + r.half[1];
        let mut enter = 0.0f32;
        let mut leave = 1.0f32;
        if dx != 0.0 {
            let a = (l - ax) / dx;
            let b = (h - ax) / dx;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                continue;
            }
        } else if ax < l || ax > h {
            continue;
        }
        if dy != 0.0 {
            let a = (yl - ay) / dy;
            let b = (yh - ay) / dy;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                continue;
            }
        } else if ay < yl || ay > yh {
            continue;
        }
        if enter < best_t {
            best_t = enter;
            best_node = idx as i32;
        }
    }
    if best_node < 0 {
        (false, -1, 1.0, 0.0, 0.0, 0.0, 0.0)
    } else {
        (
            true,
            best_node,
            best_t,
            ax + best_t * dx,
            ay + best_t * dy,
            0.0,
            -1.0,
        )
    }
}

unsafe fn read_str_arg(arg: HostArg) -> Option<String> {
    if arg.kind != 1 || arg.a == 0 || arg.b > 64 * 1024 {
        return None;
    }
    let bytes = std::slice::from_raw_parts(arg.a as *const u8, arg.b as usize);
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

unsafe extern "system" fn host_call(
    ctx: i64,
    service: u32,
    _seq: u32,
    frame: *mut HostFrame,
) -> i32 {
    if ctx == 0 || frame.is_null() {
        return acmod_host::ST_FRAME;
    }
    let cell = &*(ctx as *const RefCell<TopdownHost>);
    let Ok(mut host) = cell.try_borrow_mut() else {
        return acmod_host::ST_REENTRY;
    };
    let Some(spec) = SERVICES.get(service as usize) else {
        return acmod_host::ST_UNSUPPORTED;
    };
    match spec.shape {
        Shape::Graphics => {
            let gframe = &mut *frame.cast::<GraphicsFrame>();
            match host.dispatch_graphics(spec.symbol, gframe) {
                Ok(()) => 0,
                Err((code, msg)) => {
                    host.last_diagnostic = Some((code.to_string(), msg));
                    acmod_host::ST_HOST_FAILURE
                }
            }
        }
        Shape::Image2DIdentity => {
            let iframe = &mut *frame.cast::<Image2DFrame>();
            if iframe.argc != 1 {
                return acmod_host::ST_FRAME;
            }
            let Some(path) = read_str_arg(iframe.args[0]) else {
                return acmod_host::ST_FRAME;
            };
            host.call_log.push(format!("{}:{path}", spec.symbol));
            match host.load_png(&path) {
                Ok(rec) => {
                    host.digest.copy_from_slice(rec.sha256.as_bytes());
                    let digest_ptr = host.digest.as_ptr() as u64;
                    host.image_dispatches.push(rec.clone());
                    let (kind, a, b, w, h) = match host.fault_mode {
                        ImageFaultMode::Normal => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            rec.width as u32,
                            rec.height as u32,
                        ),
                        ImageFaultMode::SwapByteLengthAndWidth => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.width as u64,
                            rec.byte_length as u32,
                            rec.height as u32,
                        ),
                        ImageFaultMode::SwapWidthAndHeight => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            rec.height as u32,
                            rec.width as u32,
                        ),
                        ImageFaultMode::WrongKind => (
                            acmod_host::ASSET_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            rec.width as u32,
                            rec.height as u32,
                        ),
                        ImageFaultMode::NullDigest => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            0,
                            rec.byte_length as u64,
                            rec.width as u32,
                            rec.height as u32,
                        ),
                        ImageFaultMode::ZeroLength => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            0,
                            rec.width as u32,
                            rec.height as u32,
                        ),
                        ImageFaultMode::ZeroWidth => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            0,
                            rec.height as u32,
                        ),
                        ImageFaultMode::ZeroHeight => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            rec.width as u32,
                            0,
                        ),
                        ImageFaultMode::OverflowWidth => (
                            acmod_host::IMAGE2D_IDENTITY_RESULT,
                            digest_ptr,
                            rec.byte_length as u64,
                            (i32::MAX as u32) + 1,
                            rec.height as u32,
                        ),
                    };
                    iframe.out = HostArg { kind, a, b };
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
        _ => acmod_host::ST_UNSUPPORTED,
    }
}

struct Session {
    module: acmod_load::LoadedModule,
    receipt: acmod_load::Receipt,
    root: Vec<u64>,
    host: Box<RefCell<TopdownHost>>,
    table: Box<HostTable>,
}

impl Session {
    fn load(product: &acmod::AcmodProduct, asset_root: PathBuf) -> Self {
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("parse receipt");
        let module =
            acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("load module");
        let state = receipt.state.as_ref().expect("state-root receipt");
        let root = vec![0u64; (state.size as usize).div_ceil(8)];
        let host = Box::new(RefCell::new(TopdownHost::new(asset_root)));
        let ctx = (&*host as *const RefCell<TopdownHost>) as i64;
        let table = Box::new(HostTable::with_image_assets(ctx, host_call));
        Self {
            module,
            receipt,
            root,
            host,
            table,
        }
    }

    fn open(&mut self) -> i32 {
        let state = self.receipt.state.as_ref().expect("state");
        let sym = self.module.symbol(&state.open_entry).expect("open_entry");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(sym.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }

    fn bind_table(&mut self, table: &HostTable) -> i32 {
        let bind_entry = self
            .receipt
            .host
            .as_ref()
            .expect("host binding")
            .bind_entry
            .clone();
        let sym = self.module.symbol(&bind_entry).expect("bind_entry");
        unsafe {
            let f: extern "C" fn(i64, i64) -> i32 = std::mem::transmute(sym.address());
            f(
                self.root.as_mut_ptr() as i64,
                (table as *const HostTable) as i64,
            )
        }
    }

    fn bind(&mut self) -> i32 {
        let bind_entry = self
            .receipt
            .host
            .as_ref()
            .expect("host binding")
            .bind_entry
            .clone();
        let sym = self.module.symbol(&bind_entry).expect("bind_entry");
        unsafe {
            let f: extern "C" fn(i64, i64) -> i32 = std::mem::transmute(sym.address());
            f(
                self.root.as_mut_ptr() as i64,
                (&*self.table as *const HostTable) as i64,
            )
        }
    }

    fn call_init(&mut self) -> i32 {
        let init = self
            .receipt
            .entries
            .iter()
            .find(|e| e.kind == acmod::AcmodEntryKind::Init)
            .expect("init entry")
            .symbol
            .clone();
        let sym = self.module.symbol(&init).expect("init symbol");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(sym.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }

    fn call_handler(&mut self, msg: &str) -> i32 {
        let entry = self
            .receipt
            .entries
            .iter()
            .find(|e| e.message.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("missing handler `{msg}`"))
            .symbol
            .clone();
        let sym = self.module.symbol(&entry).expect("handler symbol");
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
        let mut out: u32 = 0xDEAD_BEEF;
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

    fn read_cell_bytes(&self, name: &str) -> Vec<u8> {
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
        let mut buf = vec![0u8; 128];
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(sym.address());
            f(
                self.root.as_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "field `{name}` read status");
        assert!(written >= 0, "field `{name}` written {written}");
        buf.truncate(written as usize);
        buf
    }

    fn read_i32(&self, name: &str) -> i32 {
        let bytes = self.read_cell_bytes(name);
        i32::from_ne_bytes(bytes[..4].try_into().expect("4 bytes"))
    }

    fn read_f32(&self, name: &str) -> f32 {
        let bytes = self.read_cell_bytes(name);
        f32::from_bits(u32::from_ne_bytes(bytes[..4].try_into().expect("4 bytes")))
    }

    fn read_str(&self, name: &str) -> String {
        String::from_utf8(self.read_cell_bytes(name)).expect("UTF-8 cell")
    }

    fn release(&mut self) -> i32 {
        let state = self.receipt.state.as_ref().expect("state");
        let sym = self
            .module
            .symbol(&state.release_entry)
            .expect("release_entry");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(sym.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

/// V-01 (AC-01): unmodified UI058 `main.at` + `atlas.png` build, load, bind
/// `ac.host.table/5`, select `Player`, execute package init + first real
/// machine `Life.Tick`, and enforce receipt/ABI/tamper controls.
#[test]
fn v01_ui058_same_source_native_build_load_and_first_machine_tick() {
    // Pin verbatim UI058 source & atlas identities and package-level declarations.
    assert_eq!(sha256_hex(MAIN_AT.as_bytes()), EXPECTED_MAIN_SHA256);
    assert_eq!(sha256_hex(ATLAS_PNG), EXPECTED_ATLAS_SHA256);
    assert_eq!(ATLAS_PNG.len() as i32, EXPECTED_ATLAS_LEN);
    assert!(MAIN_AT.contains("let atlas = image2d.png(\"assets/atlas.png\")"));
    assert!(MAIN_AT.contains("let frame0 = frame2d.at(atlas, 0, 0, 32, 32)"));

    // Multi-component entry module without `entry_node` refuses explicitly.
    let unnamed = ace_core::source::age_package::compile_age_package_event_program_with_node(
        &ui058_units(),
        "plan058::main",
        LegacyWidgetAlias::Reject,
        &caps(),
        None,
        true,
        None,
    )
    .err()
    .expect("unnamed multi-component must refuse");
    assert_eq!(unnamed[0].code, "source.age.component-shape");
    assert!(unnamed[0].message.contains("Target"));
    assert!(unnamed[0].message.contains("Player"));

    let scratch = Scratch::new("v01");
    let asset_root = scratch.stage_atlas();
    let product = build_ui058(&scratch, None);
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");

    // Verify published artifact identity & Player selection.
    assert_eq!(receipt.state_mode, acmod_load::STATE_MODE_ROOT);
    assert!(product
        .receipt_json
        .contains(&format!("\"source_sha256\": \"{EXPECTED_MAIN_SHA256}\"")));
    let dll_bytes = std::fs::read(&product.module_path).expect("read dll");
    assert_eq!(sha256_hex(&dll_bytes), receipt.module_sha256);
    let cell_names: Vec<&str> = receipt.cells.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(cell_names, vec!["last_node", "vx", "vy", "speed"]);
    assert!(receipt
        .entries
        .iter()
        .any(|e| e.message.as_deref() == Some("Life.Tick")));

    let host_binding = receipt.host.as_ref().expect("host binding");
    assert_eq!(host_binding.table_abi, acmod_host::IMAGE_TABLE_ABI_NAME);
    assert!(host_binding.bind_before_init());
    let img_svc = host_binding
        .services
        .iter()
        .find(|s| s.symbol == "age.image2d.png.v1")
        .expect("age.image2d.png.v1 in host_services");
    assert_eq!(img_svc.sig, "(str)->Image2D");
    assert_eq!(img_svc.capability, "age2d.sprite");
    assert!(!img_svc.suspend);

    // Receipt ABI downgrade control: claiming table/4 for an image2d.png receipt refuses.
    let downgraded = product.receipt_json.replace(
        acmod_host::IMAGE_TABLE_ABI_NAME,
        acmod_host::MODEL_TABLE_ABI_NAME,
    );
    let err = acmod_load::parse_receipt(&downgraded)
        .expect_err("downgraded table_abi in receipt must be rejected");
    assert!(format!("{err:?}").contains(acmod_host::IMAGE_TABLE_ABI_NAME));

    // Tamper negative control: flipping 1 byte of the DLL refuses before load.
    let mut tampered = dll_bytes.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0xFF;
    let err = acmod_load::verify(&receipt, &tampered)
        .expect_err("tampered DLL must fail receipt verification");
    assert!(format!("{err:?}").contains("acmod.module.mismatch"));

    let mut session = Session::load(&product, asset_root);
    assert_eq!(session.open(), 0);

    // Unbound and legacy-ABI bind controls.
    assert_eq!(session.call_init(), acmod_host::ST_UNBOUND);
    let ctx = (&*session.host as *const RefCell<TopdownHost>) as i64;
    assert_eq!(
        session.bind_table(&HostTable::with_graphics(ctx, host_call)),
        acmod_host::ST_FRAME,
        "table/3 must be refused by a table/5 module"
    );
    assert_eq!(
        session.bind_table(&HostTable::with_model_assets(ctx, host_call)),
        acmod_host::ST_FRAME,
        "table/4 must be refused by a table/5 module"
    );
    assert_eq!(session.bind(), 0);
    assert_eq!(session.bind(), acmod_host::ST_ALREADY_BOUND);

    // Package init: runs top-level `let atlas = image2d.png("assets/atlas.png")`
    // + `frame2d.at` + Player model defaults.
    session.host.borrow_mut().begin_tick();
    assert_eq!(session.call_init(), 0);
    {
        let h = session.host.borrow();
        assert_eq!(h.image_dispatches.len(), 1);
        assert_eq!(h.image_dispatches[0].path, "assets/atlas.png");
        assert_eq!(h.image_dispatches[0].sha256, EXPECTED_ATLAS_SHA256);
        assert_eq!(h.image_dispatches[0].byte_length, EXPECTED_ATLAS_LEN);
        assert_eq!(h.image_dispatches[0].width, EXPECTED_ATLAS_W);
        assert_eq!(h.image_dispatches[0].height, EXPECTED_ATLAS_H);
    }
    assert_eq!(session.read_i32("last_node"), -1);
    assert_eq!(session.read_f32("vx"), 0.0);
    assert_eq!(session.read_f32("vy"), 0.0);
    assert_eq!(session.read_f32("speed"), 8.0);

    // First real machine `Life.Tick` (moving +X at speed 8.0, dt = 1/60).
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.call_log.clear();
        h.input = [1.0, 0.0];
        h.dt = DT;
    }
    assert_eq!(session.call_handler("Life.Tick"), 0);
    let expected_dx = 8.0f32 * DT;
    let expected_nx = 4.0f32 + expected_dx;
    assert_eq!(
        session.read_i32("last_node"),
        4,
        "upward segment from moved Player hits Target target_a (ordinal 4)"
    );
    assert!((session.read_f32("vx") - (expected_nx - 4.0)).abs() <= 1e-6);
    assert_eq!(session.read_f32("vy"), 0.0);
    {
        let h = session.host.borrow();
        assert_eq!(h.credits_used, 32, "UI058 Tick uses exact 32-credit budget");
        assert_eq!(
            h.call_log,
            vec![
                "age.input.x.v1",
                "age.input.y.v1",
                "age.tick.dt.v1",
                "age.row.world.v1",
                "age.row.world.v1",
                "age.query2d.sweep.v1",
                "age.row.place.v1",
                "age.query2d.segment.v1",
                "age.render2d.spawn.v1",
                "age.render2d.frame.v1",
            ]
        );
        assert!((h.rows[1].world[0] - expected_nx).abs() <= 1e-6);
        assert_eq!(h.frames.len(), 1);
        assert_eq!(h.frames[0].1, "assets/atlas.png");
    }

    // Distinguishing machine-dispatch controls:
    // 1) Host failure mid-Tick rolls back Player state cells.
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.fail_sweep = true;
    }
    assert_eq!(
        session.call_handler("Life.Tick"),
        acmod_host::ST_HOST_FAILURE
    );
    assert_eq!(session.read_i32("last_node"), 4, "failed Tick rolls back");

    // 2) Full contact (`q.t == 0.0`) sets `last_node = -2` and `vx = 0.0`.
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.fail_sweep = false;
        h.force_sweep_contact = true;
    }
    assert_eq!(session.call_handler("Life.Tick"), 0);
    assert_eq!(session.read_i32("last_node"), -2);
    assert_eq!(session.read_f32("vx"), 0.0);

    // Idempotent release.
    assert_eq!(session.release(), 0);
    assert_eq!(session.release(), 0);
}

/// V-02 (AC-02): `load_atlas` on the unmodified UI058 package returns the real
/// atlas byte length via a separate author-call dispatch, detects wrong assets
/// and swapped fields; a 4-field `Image2D` + `Frame2D` probe verifies all four
/// `AGE_PORT_FIELDS` fields in exact order and rejects malformed frames, path
/// escapes, and over-budget calls.
#[test]
fn v02_image2d_identity_author_call_field_order_and_boundary_controls() {
    let scratch = Scratch::new("v02");
    let asset_root = scratch.stage_atlas();
    let product = build_ui058(&scratch, Some("load_atlas"));
    let mut session = Session::load(&product, asset_root.clone());
    assert_eq!(session.open(), 0);
    assert_eq!(session.bind(), 0);

    // Package-level `let atlas = image2d.png(...)` dispatches during init.
    session.host.borrow_mut().begin_tick();
    assert_eq!(session.call_init(), 0);
    assert_eq!(session.host.borrow().image_dispatches.len(), 1);

    // Separate author call `load_atlas()` dispatches again and reads the real PNG.
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.image_dispatches.clear();
    }
    let (status, out_len) = session.call_graphics_hook();
    assert_eq!(status, 4, "graphics hook copies 4-byte i32");
    assert_eq!(out_len as i32, EXPECTED_ATLAS_LEN);
    {
        let h = session.host.borrow();
        assert_eq!(h.image_dispatches.len(), 1);
        assert_eq!(h.image_dispatches[0].path, "assets/atlas.png");
        assert_eq!(h.image_dispatches[0].sha256, EXPECTED_ATLAS_SHA256);
        assert_eq!(h.image_dispatches[0].byte_length, EXPECTED_ATLAS_LEN);
        assert_eq!(h.image_dispatches[0].width, EXPECTED_ATLAS_W);
        assert_eq!(h.image_dispatches[0].height, EXPECTED_ATLAS_H);
    }

    // Wrong-asset control: swapping atlas.png on disk to 1x1 (67 bytes) changes
    // the observed return value from 258 to 67 (no hardcoded success).
    std::fs::write(asset_root.join("assets/atlas.png"), ALT_1X1_PNG).expect("write alt png");
    session.host.borrow_mut().begin_tick();
    let (status, out_alt) = session.call_graphics_hook();
    assert_eq!(status, 4);
    assert_eq!(out_alt as i32, ALT_1X1_PNG.len() as i32);
    assert_ne!(out_alt as i32, EXPECTED_ATLAS_LEN);

    // Restore original atlas, verify swap(byte_length, width) is detected.
    std::fs::write(asset_root.join("assets/atlas.png"), ATLAS_PNG).expect("restore atlas");
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.fault_mode = ImageFaultMode::SwapByteLengthAndWidth;
    }
    let (status, swapped) = session.call_graphics_hook();
    assert_eq!(status, 4);
    assert_eq!(
        swapped as i32, EXPECTED_ATLAS_W,
        "swapping byte_length and width changes load_atlas return from 258 to 96"
    );

    // Budget control: exhausted 32-credit callback refuses image2d.png (cost 1).
    {
        let mut h = session.host.borrow_mut();
        h.begin_tick();
        h.fault_mode = ImageFaultMode::Normal;
        h.credits_used = CALLBACK_CREDIT_BUDGET;
        h.last_diagnostic = None;
    }
    let (status, sentinel) = session.call_graphics_hook();
    assert_eq!(status, acmod_host::ST_HOST_FAILURE);
    assert_eq!(sentinel, 0xDEAD_BEEF, "failed call must not write out");
    assert_eq!(
        session
            .host
            .borrow()
            .last_diagnostic
            .as_ref()
            .map(|(c, _)| c.as_str()),
        Some("age-gfx.credits")
    );
    drop(session);

    // Full 4-field guest read-back probe (`AGE_PORT_FIELDS`: sha256, byte_length,
    // width, height) plus `Frame2D` nested `Image2D` and boundary fault checks.
    const FOUR_FIELD_SRC: &str = r#"
node ImageInspector {
    model {
        var sha str = ""
        var len i32 = 0
        var w i32 = 0
        var h i32 = 0
        var fw i32 = 0
        var fsha str = ""
    }
    msg {
        LoadAtlas
        LoadFrame
        LoadEscape
        LoadAbsolute
        LoadEmpty
    }
    on {
        .LoadAtlas -> {
            let img Image2D = image2d.png("assets/atlas.png")
            .len = img.byte_length
            .w = img.width
            .h = img.height
            .sha = img.sha256
        }
        .LoadFrame -> {
            let img Image2D = image2d.png("assets/atlas.png")
            let fr Frame2D = frame2d.at(img, 0, 0, 32, 32)
            .fw = fr.w
            .w = fr.image.width
            .h = fr.image.height
            .fsha = fr.image.sha256
        }
        .LoadEscape -> {
            let img Image2D = image2d.png("../atlas.png")
            .len = img.byte_length
        }
        .LoadAbsolute -> {
            let img Image2D = image2d.png("/assets/atlas.png")
            .len = img.byte_length
        }
        .LoadEmpty -> {
            let img Image2D = image2d.png("")
            .len = img.byte_length
        }
    }
    view-2d {
        shape2d box {
            kind: quad
            position: (0.0, 0.0)
            size: (1.0, 1.0)
        }
    }
}
"#;
    let inspector_scratch = Scratch::new("v02-inspector");
    let inspector_assets = inspector_scratch.stage_atlas();
    let inspector_units = vec![PackageModuleInput {
        package: "plan1189".to_string(),
        version: "1.0.0".to_string(),
        id: "inspector".to_string(),
        source: FOUR_FIELD_SRC.to_string(),
        provider: None,
    }];
    let inspector_prod = acmod::build_root_package_with_node(
        &inspector_units,
        "plan1189::inspector",
        Some("ImageInspector"),
        LegacyWidgetAlias::Reject,
        &caps(),
        inspector_scratch.path(),
        &[text_runtime()],
        None,
    )
    .expect("build 4-field inspector");
    let mut insp = Session::load(&inspector_prod, inspector_assets);
    assert_eq!(insp.open(), 0);
    assert_eq!(insp.bind(), 0);
    assert_eq!(insp.call_init(), 0);

    // Positive 4-field + Frame2D read-back.
    insp.host.borrow_mut().begin_tick();
    assert_eq!(insp.call_handler("LoadAtlas"), 0);
    assert_eq!(insp.read_str("sha"), EXPECTED_ATLAS_SHA256);
    assert_eq!(insp.read_i32("len"), EXPECTED_ATLAS_LEN);
    assert_eq!(insp.read_i32("w"), EXPECTED_ATLAS_W);
    assert_eq!(insp.read_i32("h"), EXPECTED_ATLAS_H);

    insp.host.borrow_mut().begin_tick();
    assert_eq!(insp.call_handler("LoadFrame"), 0);
    assert_eq!(insp.read_i32("fw"), 32);
    assert_eq!(insp.read_i32("w"), EXPECTED_ATLAS_W);
    assert_eq!(insp.read_i32("h"), EXPECTED_ATLAS_H);
    assert_eq!(insp.read_str("fsha"), EXPECTED_ATLAS_SHA256);

    // Swapped width/height control: guest observes swapped values.
    {
        let mut h = insp.host.borrow_mut();
        h.begin_tick();
        h.fault_mode = ImageFaultMode::SwapWidthAndHeight;
    }
    assert_eq!(insp.call_handler("LoadAtlas"), 0);
    assert_eq!(insp.read_i32("w"), EXPECTED_ATLAS_H);
    assert_eq!(insp.read_i32("h"), EXPECTED_ATLAS_W);

    // Reset to valid state before testing guest-side frame rejections.
    {
        let mut h = insp.host.borrow_mut();
        h.begin_tick();
        h.fault_mode = ImageFaultMode::Normal;
    }
    assert_eq!(insp.call_handler("LoadAtlas"), 0);
    assert_eq!(insp.read_i32("w"), EXPECTED_ATLAS_W);

    // Malformed `Image2DFrame` controls must fail at guest boundary with ST_FRAME
    // and roll back without altering previously committed state.
    for mode in [
        ImageFaultMode::WrongKind,
        ImageFaultMode::NullDigest,
        ImageFaultMode::ZeroLength,
        ImageFaultMode::ZeroWidth,
        ImageFaultMode::ZeroHeight,
        ImageFaultMode::OverflowWidth,
    ] {
        {
            let mut h = insp.host.borrow_mut();
            h.begin_tick();
            h.fault_mode = mode;
        }
        assert_eq!(
            insp.call_handler("LoadAtlas"),
            acmod_host::ST_FRAME,
            "malformed frame {mode:?} must reject with ST_FRAME"
        );
        assert_eq!(insp.read_str("sha"), EXPECTED_ATLAS_SHA256);
        assert_eq!(insp.read_i32("len"), EXPECTED_ATLAS_LEN);
        assert_eq!(insp.read_i32("w"), EXPECTED_ATLAS_W);
        assert_eq!(insp.read_i32("h"), EXPECTED_ATLAS_H);
    }

    // Relative-path confinement controls: `..`, absolute path, empty path.
    insp.host.borrow_mut().fault_mode = ImageFaultMode::Normal;
    for msg in ["LoadEscape", "LoadAbsolute", "LoadEmpty"] {
        {
            let mut h = insp.host.borrow_mut();
            h.begin_tick();
            h.last_diagnostic = None;
        }
        assert_eq!(
            insp.call_handler(msg),
            acmod_host::ST_HOST_FAILURE,
            "{msg} must be refused"
        );
        assert_eq!(
            insp.host
                .borrow()
                .last_diagnostic
                .as_ref()
                .map(|(c, _)| c.as_str()),
            Some("age-gfx.image-path"),
            "{msg} diagnostic code"
        );
        assert_eq!(insp.read_i32("len"), EXPECTED_ATLAS_LEN);
    }
}

/// V-03 (AC-02): missing PNG (`load_missing` and removed `assets/atlas.png`),
/// corrupt PNG (invalid signature and zero-extent IHDR), named diagnostics,
/// zero valid identity published on failure, and same-entry recovery after
/// restoring the original PNG.
#[test]
fn v03_missing_and_corrupt_png_refuse_and_recover_through_same_entry() {
    // Part A: `load_missing` on unmodified UI058 `main.at`.
    {
        let scratch = Scratch::new("v03-missing");
        let asset_root = scratch.stage_atlas();
        let product = build_ui058(&scratch, Some("load_missing"));
        let mut session = Session::load(&product, asset_root.clone());
        assert_eq!(session.open(), 0);
        assert_eq!(session.bind(), 0);
        session.host.borrow_mut().begin_tick();
        assert_eq!(session.call_init(), 0);

        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.image_dispatches.clear();
            h.last_diagnostic = None;
        }
        let (status, out) = session.call_graphics_hook();
        assert_eq!(status, acmod_host::ST_HOST_FAILURE);
        assert_eq!(out, 0xDEAD_BEEF, "failed load_missing must not write out");
        {
            let h = session.host.borrow();
            assert!(
                h.image_dispatches.is_empty(),
                "zero valid identity published"
            );
            assert_eq!(
                h.last_diagnostic.as_ref().map(|(c, _)| c.as_str()),
                Some("age-gfx.image-missing")
            );
        }

        // Supply the missing asset and rerun through the exact same entry.
        std::fs::write(asset_root.join("assets/missing-atlas.png"), ATLAS_PNG)
            .expect("supply missing-atlas.png");
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.last_diagnostic = None;
        }
        let (status, out) = session.call_graphics_hook();
        assert_eq!(status, 4);
        assert_eq!(out as i32, EXPECTED_ATLAS_LEN);
        assert_eq!(session.host.borrow().image_dispatches.len(), 1);
        assert_eq!(
            session.host.borrow().image_dispatches[0].sha256,
            EXPECTED_ATLAS_SHA256
        );
    }

    // Part B: removing and corrupting `assets/atlas.png` on unmodified UI058
    // `main.at` (`hook = Some("load_atlas")`) — both at `init` and at `load_atlas`,
    // then recovering through the exact same public entries.
    {
        let scratch = Scratch::new("v03-corrupt-recover");
        let asset_root = scratch.stage_atlas();
        let atlas_path = asset_root.join("assets/atlas.png");
        let product = build_ui058(&scratch, Some("load_atlas"));
        let mut session = Session::load(&product, asset_root.clone());
        assert_eq!(session.open(), 0);
        assert_eq!(session.bind(), 0);

        // 1) Missing target PNG at `init` refuses with zero published identity.
        std::fs::remove_file(&atlas_path).expect("remove atlas");
        session.host.borrow_mut().begin_tick();
        assert_eq!(session.call_init(), acmod_host::ST_HOST_FAILURE);
        assert!(session.host.borrow().image_dispatches.is_empty());
        assert_eq!(
            session
                .host
                .borrow()
                .last_diagnostic
                .as_ref()
                .map(|(c, _)| c.as_str()),
            Some("age-gfx.image-missing")
        );

        // 2) Corrupt bytes at `init` refuse with `age-gfx.image-bad-png`.
        std::fs::write(&atlas_path, b"not a valid png payload").expect("write bad png");
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.last_diagnostic = None;
        }
        assert_eq!(session.call_init(), acmod_host::ST_HOST_FAILURE);
        assert!(session.host.borrow().image_dispatches.is_empty());
        assert_eq!(
            session
                .host
                .borrow()
                .last_diagnostic
                .as_ref()
                .map(|(c, _)| c.as_str()),
            Some("age-gfx.image-bad-png")
        );

        // 3) Restore original PNG: same `init` entry now succeeds!
        std::fs::write(&atlas_path, ATLAS_PNG).expect("restore atlas");
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.last_diagnostic = None;
        }
        assert_eq!(session.call_init(), 0);
        assert_eq!(session.host.borrow().image_dispatches.len(), 1);

        // 4) Remove PNG before author `load_atlas` call -> named missing refusal.
        std::fs::remove_file(&atlas_path).expect("remove atlas");
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.image_dispatches.clear();
            h.last_diagnostic = None;
        }
        let (status, out) = session.call_graphics_hook();
        assert_eq!(status, acmod_host::ST_HOST_FAILURE);
        assert_eq!(out, 0xDEAD_BEEF);
        assert!(session.host.borrow().image_dispatches.is_empty());
        assert_eq!(
            session
                .host
                .borrow()
                .last_diagnostic
                .as_ref()
                .map(|(c, _)| c.as_str()),
            Some("age-gfx.image-missing")
        );

        // 5) Corrupt signature + zero-extent IHDR before `load_atlas` -> named bad-png refusal.
        let zero_ihdr = {
            let mut bad = ATLAS_PNG.to_vec();
            bad[16..20].copy_from_slice(&0u32.to_be_bytes());
            bad
        };
        for payload in [b"corrupt-png-bytes".as_slice(), zero_ihdr.as_slice()] {
            std::fs::write(&atlas_path, payload).expect("write corrupt png");
            {
                let mut h = session.host.borrow_mut();
                h.begin_tick();
                h.image_dispatches.clear();
                h.last_diagnostic = None;
            }
            let (status, out) = session.call_graphics_hook();
            assert_eq!(status, acmod_host::ST_HOST_FAILURE);
            assert_eq!(out, 0xDEAD_BEEF);
            assert!(session.host.borrow().image_dispatches.is_empty());
            assert_eq!(
                session
                    .host
                    .borrow()
                    .last_diagnostic
                    .as_ref()
                    .map(|(c, _)| c.as_str()),
                Some("age-gfx.image-bad-png")
            );
        }

        // 6) Restore original PNG and rerun `load_atlas` + `Life.Tick` through the same entries.
        std::fs::write(&atlas_path, ATLAS_PNG).expect("restore atlas");
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.image_dispatches.clear();
            h.last_diagnostic = None;
        }
        let (status, out) = session.call_graphics_hook();
        assert_eq!(status, 4);
        assert_eq!(out as i32, EXPECTED_ATLAS_LEN);
        assert_eq!(session.host.borrow().image_dispatches.len(), 1);
        assert_eq!(
            session.host.borrow().image_dispatches[0].sha256,
            EXPECTED_ATLAS_SHA256
        );
        {
            let mut h = session.host.borrow_mut();
            h.begin_tick();
            h.input = [1.0, 0.0];
        }
        assert_eq!(session.call_handler("Life.Tick"), 0);
        assert_eq!(session.read_i32("last_node"), 4);
    }
}
