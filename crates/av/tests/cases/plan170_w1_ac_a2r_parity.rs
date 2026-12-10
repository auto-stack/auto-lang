use ace_a2x_rust::assemble_event_program_module;
use ace_av::age_package::{
    observe_lighting_env, project_lighting_env, ExecLimits,
};
use ace_av_core::contract::Value;
use ace_core::source::age_component::{ComponentEventProgram, ComponentScenario};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_event_program, compile_age_package_with_scenario,
};
use ace_core::source::age_resources::{
    CAP_AGE3D_LIGHTING_ENV, CAP_AGE3D_MATERIALS_POSTFX, CAP_AGE3D_PROCEDURAL_INSTANCING,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_native::{acmod, acmod_load};

fn w1_caps() -> Vec<String> {
    vec![
        PACKAGES_CAPABILITY.into(),
        CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        CAP_AGE3D_LIGHTING_ENV.into(),
        CAP_AGE3D_MATERIALS_POSTFX.into(),
    ]
}

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

const STATELESS_W1_SRC: &str = r#"use std.age_math3d.Mat4
use std.age_math3d.Vec3

fn ring_xform(i int, t float) Mat4 {
    let fi = i as float
    let pos = math3d.vec3(fi * 2.0, t, fi * -2.0)
    let rot = math3d.quat_from_axis_angle(math3d.vec3(0.0, 1.0, 0.0), t + fi * 0.5)
    return math3d.mat4_from_trs(pos, rot, math3d.vec3_one())
}

fn ring_color(i int, t float) Vec3 {
    let g = ((i % 3) as float) * 0.25 + t * 0.1
    return math3d.vec3(0.2, g, 0.9)
}

node TunnelStateless {
    view-3d {
        camera3d cam {
            eye: (0.0, 3.0, 9.0)
            target: (0.0, 0.5, -2.0)
            fov: 55.0
        }
        pointLight orb {
            position: (1.0, 2.5, 0.0)
            color: (0.2, 0.9, 1.0)
            energy: 3.5
            distance: 18.0
            decay: 2.0
        }
        fog3d mist {
            mode: "linear"
            color: (0.03, 0.05, 0.09)
            near: 4.0
            far: 24.0
        }
        postfx3d fx {
            tonemapping: "aces"
            exposure: 1.2
            bloom_enabled: true
            bloom_threshold: 0.75
            bloom_strength: 0.9
            bloom_radius: 0.45
        }
        primitive3d floor_tile {
            kind: "box"
            width: 3.0
            height: 0.2
            depth: 8.0
            position: (0.0, -0.5, -2.0)
            color: (0.15, 0.2, 0.3)
            metallic: 0.4
            roughness: 0.3
            opacity: 0.85
            transparent: true
            blending: "normal"
            normal_scale: 1.25
        }
        instancedMesh rings {
            kind: "torus"
            radius: 1.2
            tube: 0.08
            count: 4
            time: 0.5
            transform: ring_xform
            color: ring_color
            metallic: 0.8
            roughness: 0.2
            emissive: (0.1, 0.4, 0.6)
        }
    }
}
"#;

#[test]
fn plan170_core_emits_scalar_and_batch_evaluators_for_stateless_w1_scene() {
    let caps = w1_caps();
    let checked = compile_age_package_event_program(
        &[input("main", STATELESS_W1_SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        None,
        true,
    )
    .expect("stateless W1 scene compiles for AC/A2R event program");

    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "cam" && v.attr == "fov"),
        "expected camera3d scene value"
    );
    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "orb" && v.attr == "energy"),
        "expected pointLight scene value"
    );
    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "mist" && v.attr == "far"),
        "expected fog3d scene value"
    );
    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "fx" && v.attr == "bloom_enabled"),
        "expected postfx3d scene value"
    );
    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "floor_tile" && v.attr == "transparent"),
        "expected primitive3d transparent scene value"
    );
    assert!(
        checked
            .scene_values
            .iter()
            .any(|v| v.row == "rings" && v.attr == "count"),
        "expected instancedMesh count scene value"
    );

    assert_eq!(checked.batch_values.len(), 2);
    assert_eq!(checked.batch_values[0].row, "rings");
    assert_eq!(checked.batch_values[0].attr, "transform");
    assert_eq!(checked.batch_values[0].width, 16);
    assert_eq!(checked.batch_values[1].row, "rings");
    assert_eq!(checked.batch_values[1].attr, "color");
    assert_eq!(checked.batch_values[1].width, 3);
}

#[test]
fn plan170_a2r_emits_batch_exports_and_matches_av_projection_contract() {
    let caps = w1_caps();
    let checked = compile_age_package_event_program(
        &[input("main", STATELESS_W1_SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        None,
        true,
    )
    .expect("stateless W1 scene compiles");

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

    let assembled = assemble_event_program_module(&program, "p170_w1", "p170_w1")
        .expect("A2R assembly succeeds for W1 scene with batch_values");
    assert_eq!(assembled.batch_reads.len(), 2);
    assert_eq!(assembled.batch_reads[0].symbol, "a2r.batch.0.v1");
    assert_eq!(assembled.batch_reads[0].width, 16);
    assert_eq!(assembled.batch_reads[1].symbol, "a2r.batch.1.v1");
    assert_eq!(assembled.batch_reads[1].width, 3);
    assert!(assembled.lib_rs.contains("pub extern \"C\" fn a2r_batch_0"));
    assert!(assembled.lib_rs.contains("pub extern \"C\" fn a2r_batch_1"));
}

#[cfg(windows)]
#[test]
fn plan170_ac_native_evaluates_batch_and_matches_av_observation() {
    let caps = w1_caps();
    let units = vec![input("main", STATELESS_W1_SRC)];
    let compiled = compile_age_package_with_scenario(
        &units,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("AV compiles");
    let av_obs = observe_lighting_env(&compiled, 0, 0, Some(0.5), &ExecLimits::default())
        .expect("AV observes W1 lighting+procedural scene")
        .expect("scene present");

    let out_dir = std::env::temp_dir().join(format!("plan170-ac-w1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let product = acmod::build_root_package(
        &units,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        &out_dir,
        &[],
    )
    .expect("AC root package builds for W1 scene");
    let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt parses");
    assert_eq!(receipt.batch_reads.len(), 2);

    let module =
        acmod_load::LoadedModule::load(&product.module_path, &receipt).expect("AC module loads");
    let state_meta = receipt.state.as_ref().expect("root state");
    let mut state = vec![0u64; (state_meta.size as usize).div_ceil(8).max(1)];
    let init_fn: extern "C" fn(i64) -> i32 = unsafe {
        std::mem::transmute(
            module
                .symbol(&receipt.entry_symbols[0])
                .expect("init symbol")
                .address(),
        )
    };
    let status = init_fn(state.as_mut_ptr() as i64);
    assert_eq!(status, 0, "AC init failed with status {status}");

    let root_ptr = state.as_mut_ptr() as i64;
    let ac_proj = project_lighting_env(
        &compiled.description,
        0,
        Some(0.5),
        |row, attr, axis| {
            let read = receipt
                .scene_reads
                .iter()
                .find(|r| (r.row.as_str(), r.attr.as_str(), r.axis) == (row, attr, axis))
                .ok_or_else(|| format!("missing AC scene_read {row}.{attr}[{axis:?}]"))?;
            let call: extern "C" fn(i64, i64, i32) -> i32 = unsafe {
                std::mem::transmute(
                    module
                        .symbol(&read.symbol)
                        .map_err(|e| e.to_string())?
                        .address(),
                )
            };
            let mut buf = [0u8; 64];
            let n = call(root_ptr, buf.as_mut_ptr() as i64, buf.len() as i32);
            if n != 4 {
                return Err(format!("unexpected scalar byte len {n}"));
            }
            let word = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
            Ok(match read.kind {
                acmod_load::SceneReadKind::Int => Value::I32(word),
                acmod_load::SceneReadKind::Float => Value::F32(f32::from_bits(word as u32)),
                acmod_load::SceneReadKind::Bool => Value::Bool(word != 0),
                acmod_load::SceneReadKind::Text => return Err("unexpected text read".into()),
            })
        },
        |row, attr, count, t, width| {
            let batch = receipt
                .batch_reads
                .iter()
                .find(|b| b.row == row && b.attr == attr && b.width == width)
                .ok_or_else(|| format!("missing AC batch_read {row}.{attr}"))?;
            let call: extern "C" fn(i64, i32, i32, i64, i32) -> i32 = unsafe {
                std::mem::transmute(
                    module
                        .symbol(&batch.symbol)
                        .map_err(|e| e.to_string())?
                        .address(),
                )
            };
            let mut rows = Vec::with_capacity(count);
            let mut buf = vec![0u8; width * 4];
            for i in 0..count {
                let n = call(
                    root_ptr,
                    i as i32,
                    t.to_bits() as i32,
                    buf.as_mut_ptr() as i64,
                    buf.len() as i32,
                );
                if n != (width * 4) as i32 {
                    return Err(format!("batch {row}.{attr}[{i}] returned {n}"));
                }
                let row_vals = buf
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                rows.push(row_vals);
            }
            Ok(rows)
        },
    )
    .expect("AC projection succeeds")
    .expect("AC lighting scene present");

    assert_eq!(av_obs, ac_proj, "AV and AC must produce identical ObservedLightingEnvScene");
    drop(module);
    let _ = std::fs::remove_dir_all(&out_dir);
}
