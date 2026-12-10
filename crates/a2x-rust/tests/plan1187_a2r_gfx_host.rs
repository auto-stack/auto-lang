//! PLAN-1187: A2R graphics host lane (all 15 HostAlgorithm ops + map2d/scene3d
//! HostIdentity bridges + collections lane + hook/camera/int-scene/float-seed
//! exports + named rejection of unsupported `image2d.png`).
//!
//! Daily tests verify lowering and emitted Rust source without spawning rustc.
//! The explicit `#[ignore]` CPU lane compiles and runs the generated module
//! against a mock host table for sweep, segment, input, row, and render2d ops.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_event_program_module_with_exports, lower_program, print_program,
};
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package, compile_age_package_event_program};
use ace_core::source::age_resources::{
    CAP_AGE2D_INPUT, CAP_AGE2D_QUERY, CAP_AGE2D_SCENE, CAP_AGE2D_SPRITE, CAP_AGE2D_TILEMAP,
    CAP_AGE3D_OPAQUE_PBR, CAP_AGE3D_SCENE_ASSET, CAP_AGE3D_TRANSFORM_CLIPS,
};
use ace_core::source::packages::{
    PackageModuleInput, GENERATED_WORLD_CAPABILITY, PACKAGES_CAPABILITY,
};

const ALL_15_OPS_SRC: &str = r#"pub fn probe() int {
    let seg Cast2D = query2d.segment(0, true, 1.0, 2.0, 3.0, 4.0)
    let seg_hit = seg.hit
    let seg_node = seg.node
    let sw Sweep2D = query2d.sweep(0, false, 0.5, -0.25)
    let sw_overlap = sw.start_overlap
    let sw_node = sw.node
    let sw_t = sw.t
    let sp = input.space()
    let ix = input.x()
    let iy = input.y()
    let pr = input.pressed(1)
    let dt = tick.dt()
    let r1 = row.place(0, ix, iy)
    let r2 = row.shift(0, sw_t, dt)
    let r3 = row.show(0, pr)
    let wx = row.world(0, 0)
    let ly = row.local(0, 1)
    let tok = render2d.spawn("hero", wx, ly)
    let fr = render2d.frame(tok, "atlas.png", 2, 1)
    let ds = render2d.despawn(tok)
    if seg_hit && sw_overlap {
        return seg_node + sw_node + sp + r1 + r2 + r3 + fr + ds
    }
    return seg_node + sw_node + sp + r1 + r2 + r3 + fr + ds
}

fn main() int {
    return probe()
}
"#;

const MAP_WITH_LIST_AND_HOOK_MAIN: &str = r#"use resources: grid
node MapDemo {
    model {
        var x int = 14
    }
    on Life.Tick {
        x = x + 1
    }
    view-2d {
        shape2d hero {
            kind: quad
            position: (15.5, 15.5)
            size: (0.4, 0.6)
        }
        tilemap ground {
            asset: grid
            layer: 0
            camera_x: .x
        }
        tilemap foreground {
            asset: grid
            layer: 1
            order: 4
            camera_x: .x
        }
    }
}

fn actor_tile() int {
    let choices List<int> = [2, 253]
    return choices.get(0)
}

fn graphics_tick() int {
    let wall Sweep2D = query2d.sweep(0, true, 1.0, 0.0)
    let moved = row.shift(0, wall.t, 0.0)
    let x_now = row.world(0, 0)
    let token = render2d.spawn("hero", x_now, 15.5)
    let paint = render2d.frame(token, "atlas.png", actor_tile(), 0)
    let near Cast2D = query2d.segment(0, true, 15.5, 15.5, 18.5, 15.5)
    return near.node + moved + paint
}
"#;

const MAP_RESOURCES: &str = "let grid = map2d.load(\"level.json\")\n";

const CLIP_MAIN: &str = r#"use resources: actor

node Motion {
    msg { Move; Pause; Seek }
    model {
        var selected str = "Idle"
        var speed float = 1.0
        var play bool = true
        var serial int = 0
        var phase float = 0.0
    }
    on {
        .Move -> { .selected = "Move" }
        .Pause -> { .play = false }
        .Seek -> { .serial = .serial + 1; .phase = 0.5 }
    }
    view-3d {
        model3d top {
            asset: actor
            instance: "actor"
            position: (0.0, 0.35, 0.0)
            clip: .selected
            playing: .play
            rate: .speed
            looping: true
            fade: 0.5
            seek: .phase
            seek_serial: .serial
        }
    }
}
"#;

const CLIP_RESOURCES: &str = "let actor = scene3d.load(\"actor.gltf\")\n";

fn unit(id: &str, src: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: src.into(),
        provider: None,
    }
}

fn event_program(units: &[PackageModuleInput], caps: &[&str]) -> ComponentEventProgram {
    let caps: Vec<String> = caps.iter().map(|c| c.to_string()).collect();
    let mut checked = compile_age_package_event_program(
        units,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        None,
        true,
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
    ComponentEventProgram {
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
    }
}

#[test]
fn p1187_all_15_host_algorithm_ops_lower_with_typed_args_and_str_channel() {
    let caps: Vec<String> = [
        PACKAGES_CAPABILITY,
        CAP_AGE2D_QUERY,
        CAP_AGE2D_INPUT,
        CAP_AGE2D_SCENE,
        CAP_AGE2D_SPRITE,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let compiled = compile_age_package(
        &[unit("main", ALL_15_OPS_SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
    )
    .expect("all 15 ops compile");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    let program = lower_program(&view, "main").expect("all 15 ops lower");
    let lib_rs = print_program(&program);

    for sym in [
        "age.query2d.segment.v1",
        "age.query2d.sweep.v1",
        "age.input.space.v1",
        "age.input.x.v1",
        "age.input.y.v1",
        "age.input.pressed.v1",
        "age.tick.dt.v1",
        "age.row.place.v1",
        "age.row.shift.v1",
        "age.row.show.v1",
        "age.row.world.v1",
        "age.row.local.v1",
        "age.render2d.spawn.v1",
        "age.render2d.frame.v1",
        "age.render2d.despawn.v1",
    ] {
        assert!(
            lib_rs.contains(&format!("a2x_age_host_call(\"{sym}\"")),
            "missing host call for `{sym}`"
        );
    }
    assert!(
        lib_rs.contains("a2x_age_arg_str(\"hero\")")
            && lib_rs.contains("a2x_age_arg_str(\"atlas.png\")"),
        "render2d string parameters use the str host-arg constructor"
    );
    assert!(
        lib_rs.contains("RecCast2D") && lib_rs.contains("RecSweep2D"),
        "both query port records are constructed from host results"
    );
}

#[test]
fn p1187_image2d_png_lowers_to_a2r_host_bridge_since_plan1193() {
    let src = "pub fn probe() int {\n    let img Image2D = image2d.png(\"a.png\")\n    return img.width\n}\n\nfn main() int { return probe() }\n";
    let caps = [
        PACKAGES_CAPABILITY.to_string(),
        CAP_AGE2D_SPRITE.to_string(),
    ];
    let compiled = compile_age_package(
        &[unit("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
    )
    .expect("image2d.png compiles");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    let lowered = lower_program(&view, "main")
        .expect("PLAN-1193: image2d.png now lowers through the A2R host-identity bridge");
    let text = print_program(&lowered);
    assert!(
        text.contains("a2r_age_image2d_png(\"a.png\")"),
        "expected A2R image2d.png host bridge call: {text}"
    );
}

#[test]
fn p1187_tilemap_with_list_hook_and_camera_exports_assembles() {
    let program = event_program(
        &[
            unit("main", MAP_WITH_LIST_AND_HOOK_MAIN),
            unit("resources", MAP_RESOURCES),
        ],
        &[
            PACKAGES_CAPABILITY,
            "ac.runtime.text.v1",
            CAP_AGE2D_TILEMAP,
            CAP_AGE2D_QUERY,
            CAP_AGE2D_INPUT,
            CAP_AGE2D_SCENE,
            CAP_AGE2D_SPRITE,
            GENERATED_WORLD_CAPABILITY,
        ],
    );
    let module = assemble_event_program_module_with_exports(
        &program,
        "source",
        "input",
        Some("graphics_tick"),
        &["x"],
    )
    .expect("tilemap + list + hook + camera assembles");
    assert_eq!(module.graphics_hook.as_deref(), Some("graphics_tick"));
    assert_eq!(module.cameras.len(), 1);
    assert_eq!(module.cameras[0].name, "x");
    assert_eq!(module.cameras[0].symbol, "a2r.camera.x.v1");
    assert!(module.lib_rs.contains("#[export_name = \"a2r.hook.v1\"]"));
    assert!(module.lib_rs.contains("#[export_name = \"a2r.camera.x.v1\"]"));
    assert!(module
        .lib_rs
        .contains("pub fn a2r_age_map2d_load(path: &str) -> A2xResult<RecTileMapAsset>"));
    assert!(module.lib_rs.contains("a2x_age_host_call(\"age.query2d.sweep.v1\""));
    assert!(module.lib_rs.contains("a2x_age_host_call(\"age.render2d.spawn.v1\""));
    assert!(module.lib_rs.contains("a2x_age_host_call(\"age.render2d.frame.v1\""));

    let bad_cam = assemble_event_program_module_with_exports(
        &program,
        "source",
        "input",
        None,
        &["missing_cam"],
    )
    .expect_err("unknown camera field is refused");
    assert!(format!("{bad_cam:?}").contains("a2r.camera"));

    let bad_hook = assemble_event_program_module_with_exports(
        &program,
        "source",
        "input",
        Some("no_such_hook"),
        &[],
    )
    .expect_err("unknown hook is refused");
    assert!(format!("{bad_hook:?}").contains("a2r.hook"));
}

#[test]
fn p1187_clip_module_assembles_float_seed_int_scene_and_scene3d_bridge() {
    let program = event_program(
        &[unit("main", CLIP_MAIN), unit("resources", CLIP_RESOURCES)],
        &[
            PACKAGES_CAPABILITY,
            "ac.runtime.text.v1",
            CAP_AGE3D_SCENE_ASSET,
            CAP_AGE3D_OPAQUE_PBR,
            CAP_AGE3D_TRANSFORM_CLIPS,
            GENERATED_WORLD_CAPABILITY,
        ],
    );
    let module = assemble_event_program_module_with_exports(&program, "source", "input", None, &[])
        .expect("clip module assembles");
    assert!(
        module
            .lib_rs
            .contains("pub fn a2r_age_scene3d_load(path: &str) -> A2xResult<RecSceneAsset>"),
        "scene3d.load host-identity bridge is emitted"
    );
    assert!(
        module
            .scene_reads
            .iter()
            .any(|read| read.attr == "seek_serial" && read.kind == "i32"),
        "int scene read `seek_serial` is exported as i32: {:?}",
        module.scene_reads
    );
    assert!(
        module
            .scene_reads
            .iter()
            .any(|read| read.attr == "clip" && read.kind == "str"),
        "string scene read `clip` is exported as str"
    );
    assert!(
        module.lib_rs.contains("f32::from_bits("),
        "float model fields ride f32 bits in a2r.seed.v1"
    );
}

#[test]
#[ignore = "explicit rustc CPU lane for all 15 HostAlgorithm ops (Plan 1187 T-01)"]
fn p1187_gfx_host_lane_cpu_all_15_ops() {
    use ace_a2x_rust::rt::age_host_runtime_source;
    use ace_a2x_rust::record_text_runtime_source;

    let caps: Vec<String> = [
        PACKAGES_CAPABILITY,
        CAP_AGE2D_QUERY,
        CAP_AGE2D_INPUT,
        CAP_AGE2D_SCENE,
        CAP_AGE2D_SPRITE,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let compiled = compile_age_package(
        &[unit("main", ALL_15_OPS_SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
    )
    .expect("compiles");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    let program = lower_program(&view, "main").expect("lowers");
    let entry = program.entry.clone();
    let mut source = String::from("#![allow(dead_code, unused_variables, unused_mut)]\n");
    source.push_str(&record_text_runtime_source(&program.marks));
    source.push_str(&age_host_runtime_source());
    source.push_str(&print_program(&program));
    source.push_str(&format!(
        r##"
static mut SEEN_HERO: bool = false;
static mut SEEN_ATLAS: bool = false;
static mut CALL_COUNT: u32 = 0;

fn main() {{
    let table = A2rHostTable {{
        abi: 3,
        count: 15,
        ctx: 0,
        call: Some(mock_call),
        resolve: Some(mock_resolve),
    }};
    a2r_host_bind(0, (&table as *const A2rHostTable) as i64);
    match {entry}() {{
        Ok(value) => unsafe {{
            println!("value={{value}} calls={{CALL_COUNT}} hero={{SEEN_HERO}} atlas={{SEEN_ATLAS}}");
        }},
        Err(error) => println!("ERR {{error:?}}"),
    }}
}}

unsafe extern "system" fn mock_resolve(name: *const u8, len: i32) -> i32 {{
    let s = std::str::from_utf8(std::slice::from_raw_parts(name, len as usize)).unwrap_or("");
    match s {{
        "age.query2d.segment.v1" => 1,
        "age.query2d.sweep.v1" => 2,
        "age.input.space.v1" => 3,
        "age.input.x.v1" => 4,
        "age.input.y.v1" => 5,
        "age.input.pressed.v1" => 6,
        "age.tick.dt.v1" => 7,
        "age.row.place.v1" => 8,
        "age.row.shift.v1" => 9,
        "age.row.show.v1" => 10,
        "age.row.world.v1" => 11,
        "age.row.local.v1" => 12,
        "age.render2d.spawn.v1" => 13,
        "age.render2d.frame.v1" => 14,
        "age.render2d.despawn.v1" => 15,
        _ => -1,
    }}
}}

unsafe extern "system" fn mock_call(_ctx: i64, service: u32, _seq: u32, frame: *mut A2rHostFrame) -> i32 {{
    CALL_COUNT += 1;
    let f = &mut *frame;
    match service {{
        1 => {{
            // segment: (i32, bool, f32, f32, f32, f32)
            if f.argc != 6 || f.args[0].kind != 2 || f.args[1].kind != 2 || f.args[2].kind != 6 {{ return -1108; }}
            f.results[0] = 1; // hit
            f.results[1] = 10; // node
            f.results[2] = 0.25f32.to_bits();
            f.results[3] = 1.5f32.to_bits();
            f.results[4] = 2.5f32.to_bits();
            f.results[5] = (-1.0f32).to_bits();
            f.results[6] = 0.0f32.to_bits();
            f.result_count = 7;
        }}
        2 => {{
            // sweep: (i32, bool, f32, f32)
            if f.argc != 4 || f.args[2].kind != 6 || f.args[3].kind != 6 {{ return -1108; }}
            f.results[0] = 1; // hit
            f.results[1] = 20; // node
            f.results[2] = 0.3f32.to_bits();
            f.results[3] = 0.0f32.to_bits();
            f.results[4] = 0.0f32.to_bits();
            f.results[5] = 0.0f32.to_bits();
            f.results[6] = 1.0f32.to_bits();
            f.results[7] = 1; // start_overlap
            f.result_count = 8;
        }}
        3 => {{ f.results[0] = 2; f.result_count = 1; }}
        4 => {{ f.results[0] = 1.0f32.to_bits(); f.result_count = 1; }}
        5 => {{ f.results[0] = (-1.0f32).to_bits(); f.result_count = 1; }}
        6 => {{ f.results[0] = 1; f.result_count = 1; }}
        7 => {{ f.results[0] = 0.016f32.to_bits(); f.result_count = 1; }}
        8 | 9 | 10 => {{ f.results[0] = 1; f.result_count = 1; }}
        11 => {{ f.results[0] = 15.8f32.to_bits(); f.result_count = 1; }}
        12 => {{ f.results[0] = 15.5f32.to_bits(); f.result_count = 1; }}
        13 => {{
            // render2d.spawn(str, f32, f32)
            if f.argc != 3 || f.args[0].kind != 1 || f.args[1].kind != 6 {{ return -1108; }}
            let s = std::str::from_utf8(std::slice::from_raw_parts(f.args[0].a as *const u8, f.args[0].b as usize)).unwrap_or("");
            if s == "hero" {{ SEEN_HERO = true; }}
            f.results[0] = 77;
            f.result_count = 1;
        }}
        14 => {{
            // render2d.frame(i32, str, i32, i32)
            if f.argc != 4 || f.args[0].a != 77 || f.args[1].kind != 1 {{ return -1108; }}
            let s = std::str::from_utf8(std::slice::from_raw_parts(f.args[1].a as *const u8, f.args[1].b as usize)).unwrap_or("");
            if s == "atlas.png" {{ SEEN_ATLAS = true; }}
            f.results[0] = 3;
            f.result_count = 1;
        }}
        15 => {{
            // render2d.despawn(i32)
            if f.argc != 1 || f.args[0].a != 77 {{ return -1108; }}
            f.results[0] = 4;
            f.result_count = 1;
        }}
        _ => return -1102,
    }}
    0
}}
"##
    ));

    let dir = std::env::temp_dir().join(format!("plan1187-gfx-cpu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rs = dir.join("probe.rs");
    std::fs::write(&rs, source).unwrap();
    let exe = dir.join("probe.exe");
    let output = std::process::Command::new("rustc")
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg(&rs)
        .output()
        .expect("rustc");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = std::process::Command::new(&exe).output().expect("run");
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&dir);
    // 10 + 20 + 2 + 1 + 1 + 1 + 3 + 4 = 42
    assert_eq!(stdout, "value=42 calls=15 hero=true atlas=true");
}
