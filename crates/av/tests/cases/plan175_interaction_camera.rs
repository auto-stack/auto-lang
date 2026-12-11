use ace_av::age_package::{observe_age_package, observe_lighting_env, ExecLimits};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_PROCEDURAL_INSTANCING,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn compile(source: &str, caps: &[&str]) -> Result<AgePackageCompilation, String> {
    let inputs = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }];
    let caps: Vec<_> = std::iter::once(PACKAGES_CAPABILITY)
        .chain(caps.iter().copied())
        .map(str::to_owned)
        .collect();
    compile_age_package_with_scenario(
        &inputs,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan175_math3d_matches_unsigned_and_floating_references() {
    fn mix(x: u32) -> u32 {
        x.wrapping_mul(x.wrapping_mul(2).wrapping_add(1))
            .rotate_left(16)
            .wrapping_mul(73_244_475)
            .wrapping_add(1_442_695_041)
    }
    let hash = |seed, x, y, z| {
        let a = mix(seed).wrapping_add(x);
        let b = mix(a).wrapping_add(y);
        mix(mix(b).wrapping_add(z))
    };
    let corner = |x: i32, y: i32, z: i32| {
        f64::from(hash(23, x as u32, y as u32, z as u32) >> 8) / 16_777_216.0
    };
    let noise = |x: f64, y: f64, z: f64| {
        let smooth = |v: f64| {
            let t = v - v.floor();
            t * t * (3.0 - 2.0 * t)
        };
        let [sx, sy, sz] = [smooth(x), smooth(y), smooth(z)];
        let mut result = 0.0;
        for (dx, wx) in [(0, 1.0 - sx), (1, sx)] {
            for (dy, wy) in [(0, 1.0 - sy), (1, sy)] {
                for (dz, wz) in [(0, 1.0 - sz), (1, sz)] {
                    result += wx
                        * wy
                        * wz
                        * corner(
                            x.floor() as i32 + dx,
                            y.floor() as i32 + dy,
                            z.floor() as i32 + dz,
                        );
                }
            }
        }
        result
    };
    let expected_noise = noise(-1.25, 0.875, -3.5);
    let expected_fbm =
        (noise(-1.25, 0.875, 0.0) + noise(-2.5, 1.75, 0.0) * 0.5 + noise(-5.0, 3.5, 0.0) * 0.25)
            / 1.75;
    let expected_damp = 2.0 - (-(0.8_f64 * 0.3)).exp_m1() * 7.0;
    let expected_hash = hash(23, (-91_i32) as u32, 91, 17);
    let source = format!(
        r#"
use std.age_math3d.Vec3
use std.age_math3d.Ray3

node Probe {{
    view {{ text check() {{}} }}
}}

fn near(a float, b float) bool {{
    return a - b < 0.000002 && b - a < 0.000002
}}

fn check() str {{
    if !near(math3d.smoothstep(0.0, 1.0, 0.25), 0.15625) {{ return "step" }}
    if !near(math3d.damp(2.0, 9.0, 0.8, 0.3), {expected_damp:.9}) {{ return "damp" }}
    if math3d.damp(2.0, 9.0, 0.8, -0.1) != 2.0 {{ return "negative dt" }}
    if math3d.hash_u32(23i64, -91i64, 91i64, 17i64) != {expected_hash}i64 {{ return "hash" }}
    let r = math3d.rand01(23i64, 860i64)
    if r < 0.0 || r >= 1.0 || r != math3d.rand01(23i64, 860i64) {{ return "rand" }}
    if !near(math3d.value_noise3(-1.25, 0.875, -3.5, 23i64), {expected_noise:.9}) {{ return "noise" }}
    if !near(math3d.fbm2(-1.25, 0.875, 23i64, 3), {expected_fbm:.9}) {{ return "fbm" }}
    if math3d.fbm2(-1.25, 0.875, 23i64, 0) != math3d.value_noise2(-1.25, 0.875, 23i64) {{ return "octaves" }}
    let ray Ray3 = math3d.ray3(math3d.vec3(1.0, 2.0, 3.0), math3d.vec3(2.0, 0.0, -1.0))
    let hit Vec3 = math3d.ray3_at(ray, 2.0)
    if hit.x != 5.0 || hit.y != 2.0 || hit.z != 1.0 {{ return "ray" }}
    return "pass"
}}
"#
    );
    let checked = compile(&source, &[]).expect("compile math3d through the checked AGE frontdoor");
    let observed = observe_age_package(&checked, 1).expect("execute math3d on AV");
    assert_eq!(observed.components[0].instance_texts[0], ["pass"]);
}

#[test]
fn plan175_interaction_camera_uses_checked_values_and_capability() {
    let source = r#"node World {
    view-3d {
        primitive3d cube {
            kind: "box"
            pickable: true
        }
        cameraController3d camera {
            mode: "follow"
            target_node: "cube"
            target: (1.0, 2.0, 3.0)
            damping: 5.0
            pointer_lock: false
        }
    }
}"#;
    let caps = &[
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_INTERACTION_CAMERA,
    ];
    let checked = compile(source, caps).expect("checked interaction-camera source");
    let scene = observe_lighting_env(&checked, 0, 0, None, &ExecLimits::default())
        .unwrap()
        .unwrap();
    assert!(scene.procedural.unwrap().primitives[0].pickable);
    let camera = scene.controller.unwrap();
    assert_eq!(camera.mode, "follow");
    assert_eq!(camera.target_node.as_deref(), Some("cube"));
    assert_eq!(camera.target, [1.0, 2.0, 3.0]);
    assert_eq!(camera.damping, 5.0);
    assert!(!camera.pointer_lock);

    let diagnostic = compile(source, &[CAP_AGE3D_PROCEDURAL_INSTANCING])
        .err()
        .unwrap();
    assert!(
        diagnostic.contains("source.age.interaction-camera-capability"),
        "{diagnostic}"
    );
    let bad_mode = source.replace("follow", "invalid");
    let diagnostic = compile(&bad_mode, caps).err().unwrap();
    assert!(
        diagnostic.contains("cameraController3d.mode"),
        "{diagnostic}"
    );
    let bad_pickable = source.replace("pickable: true", "pickable: 3");
    assert!(compile(&bad_pickable, caps).is_err());

    let component_parameter = r#"node Child(pickable: bool) {
        view-2d {
            shape2d marker {
                kind: quad
                position: (0.0, 0.0)
                size: (10.0, 10.0)
            }
        }
    }
    node World {
        view-2d { Child marker { pickable: true } }
    }"#;
    compile(component_parameter, &[])
        .expect("a custom node parameter named pickable retains the prior rules");
}

#[test]
fn plan175_resident_pointer_events_preserve_accumulated_scene_state() {
    let source = r#"use std.age_math3d.Vec3

var next_index int = -7

fn current_index() float { return next_index.to(f32) }

fn take_index() int {
    let index = next_index
    next_index = next_index + 1
    return index
}

node World {
    msg {
        RaycastMove(bool, str, int, Vec3, Vec3, float)
        RaycastUp(bool, str, int, Vec3, Vec3, float)
    }
    model {
        var total float = 0.0
        var samples List<int> = []
    }
    on {
        .RaycastUp() -> { .total = .total + 1.0 }
        .RaycastMove(hit bool, id str, instance int, point Vec3, normal Vec3, distance float) -> {
            if hit && id == "cube" && instance == -1 && normal.z == 1.0 {
                .total = .total + point.x + distance
                .samples.push(take_index())
            }
        }
    }
    view-3d {
        primitive3d cube {
            kind: "box"
            position: (.total, .samples.len().to(f32), current_index())
            pickable: true
        }
    }
}"#;
    let caps = [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .map(str::to_owned);
    let input = PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    };
    let limits = ExecLimits::default();
    let session =
        ace_av::age_package::InteractionEventSession::open(&[input], "app::main", "World", &caps)
            .expect("compile a resident interaction root");
    assert!(matches!(
        session.read("cube", "position", Some(2), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == -7.0
    ));
    let send = || {
        session.pick(
            "RaycastMove",
            true,
            "cube",
            -1,
            [0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            1.25,
            &limits,
        )
    };
    for _ in 0..128 {
        session
            .transaction(&limits, send)
            .expect("advance the same resident model");
    }
    assert!(matches!(
        session.read("cube", "position", Some(0), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == 224.0
    ));
    assert!(session
        .transaction(&limits, || {
            send()?;
            Err::<(), _>("synthetic surface admission failure".into())
        })
        .is_err());
    assert!(matches!(
        session.read("cube", "position", Some(0), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == 224.0
    ));
    assert!(matches!(
        session.read("cube", "position", Some(1), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == 128.0
    ));
    assert!(matches!(
        session.read("cube", "position", Some(2), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == 121.0
    ));
    session
        .pick("RaycastUp", false, "", -1, [0.0; 3], [0.0; 3], 0.0, &limits)
        .expect("an explicit empty binding discards the wire payload");
    assert!(matches!(
        session.read("cube", "position", Some(0), &limits).unwrap(),
        ace_av_core::contract::Value::F32(value) if value == 225.0
    ));
}
