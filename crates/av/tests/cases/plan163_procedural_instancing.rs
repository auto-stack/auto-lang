use ace_av::age_package::{observe_age_package, observe_procedural_instancing, ExecLimits};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::age_resources::CAP_AGE3D_PROCEDURAL_INSTANCING;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

#[test]
fn plan163_math3d_vec3_quat_mat4_and_zero_norm_match_reference() {
    // Independent f64 reference computations:
    // 1. clamp(1.5, 0.0, 1.0) == 1.0, lerp(10.0, 20.0, 0.25) == 12.5, deg_to_rad(90.0) == pi/2
    // 2. a = (1, 2, 3), b = (4, -1, 2) => dot = 8, cross = (7, 10, -9), |a|^2 = 14
    // 3. axis (0, 1, 0), angle pi/2 => rotate (1, 0, 0) -> (0, 0, -1)
    // 4. euler XYZ(0.3, -0.7, 0.5) => qx * qy * qz rotated (1.0, 2.0, -0.5)
    let rx = 0.3_f64;
    let ry = -0.7_f64;
    let rz = 0.5_f64;
    let (sx, cx) = (rx * 0.5).sin_cos();
    let (sy, cy) = (ry * 0.5).sin_cos();
    let (sz, cz) = (rz * 0.5).sin_cos();
    let qmul = |a: [f64; 4], b: [f64; 4]| -> [f64; 4] {
        [
            a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
        ]
    };
    let q_euler = qmul(qmul([sx, 0.0, 0.0, cx], [0.0, sy, 0.0, cy]), [0.0, 0.0, sz, cz]);
    let rot_v = |q: [f64; 4], v: [f64; 3]| -> [f64; 3] {
        let u = [q[0], q[1], q[2]];
        let cross = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let uv = cross(u, v);
        let uuv = cross(u, uv);
        [
            v[0] + 2.0 * (q[3] * uv[0] + uuv[0]),
            v[1] + 2.0 * (q[3] * uv[1] + uuv[1]),
            v[2] + 2.0 * (q[3] * uv[2] + uuv[2]),
        ]
    };
    let expected_euler_pt = rot_v(q_euler, [1.0, 2.0, -0.5]);

    // TRS: T=(2, -3, 5), R=quat_from_axis_angle((0,1,0), pi/2), S=(2, 3, 4), p=(1, 1, 1)
    // Scale p -> (2, 3, 4); Rotate Y(+pi/2): (x, y, z) -> (z, y, -x) => (4, 3, -2); + T -> (6, 0, 3)
    // Slerp short-arc between +q_y90 and -q_y180 at t=0.5 -> angle 135 deg around Y
    let src = format!(
        r#"use std.age_math3d.Vec3
use std.age_math3d.Quat
use std.age_math3d.Mat4

node Probe {{
    view {{ text check() {{}} }}
}}

fn near(a float, b float) bool {{
    let d float = a - b
    return d > -0.0002 && d < 0.0002
}}

fn check() str {{
    if !near(math3d.clamp(1.5, 0.0, 1.0), 1.0) {{ return "clamp" }}
    if !near(math3d.lerp(10.0, 20.0, 0.25), 12.5) {{ return "lerp" }}
    if !near(math3d.deg_to_rad(90.0), 1.5707964) {{ return "deg" }}

    let a Vec3 = math3d.vec3(1.0, 2.0, 3.0)
    let b Vec3 = math3d.vec3(4.0, -1.0, 2.0)
    let c Vec3 = math3d.vec3_cross(a, b)
    if !near(math3d.vec3_dot(a, b), 8.0) {{ return "dot" }}
    if !near(c.x, 7.0) || !near(c.y, 10.0) || !near(c.z, -9.0) {{ return "cross" }}
    if !near(math3d.vec3_length(math3d.vec3(3.0, 4.0, 0.0)), 5.0) {{ return "len" }}

    let z Vec3 = math3d.vec3_normalize_or_zero(math3d.vec3_zero())
    if z.x != 0.0 || z.y != 0.0 || z.z != 0.0 {{ return "zero_norm" }}

    let qz Quat = math3d.quat_normalize_or_zero(math3d.quat(0.0, 0.0, 0.0, 0.0))
    if qz.w != 0.0 || qz.x != 0.0 {{ return "qzero" }}

    let qy90 Quat = math3d.quat_from_axis_angle(math3d.vec3(0.0, 1.0, 0.0), 1.5707963)
    let r1 Vec3 = math3d.quat_rotate_vec3(qy90, math3d.vec3(1.0, 0.0, 0.0))
    if !near(r1.x, 0.0) || !near(r1.y, 0.0) || !near(r1.z, -1.0) {{ return "qrot" }}

    let qe Quat = math3d.quat_from_euler_xyz(0.3, -0.7, 0.5)
    let re Vec3 = math3d.quat_rotate_vec3(qe, math3d.vec3(1.0, 2.0, -0.5))
    if !near(re.x, {ex:.7}) || !near(re.y, {ey:.7}) || !near(re.z, {ez:.7}) {{ return "euler" }}

    // Short-arc slerp: negating target quaternion must still take shortest arc (45 deg around Y from 0 to 90 deg)
    let neg_qy90 Quat = math3d.quat(0.0 - qy90.x, 0.0 - qy90.y, 0.0 - qy90.z, 0.0 - qy90.w)
    let q45 Quat = math3d.quat_slerp(math3d.quat_identity(), neg_qy90, 0.5)
    let r45 Vec3 = math3d.quat_rotate_vec3(q45, math3d.vec3(1.0, 0.0, 0.0))
    if !near(r45.x, 0.7071068) || !near(r45.y, 0.0) || !near(r45.z, -0.7071068) {{ return "slerp" }}

    let m Mat4 = math3d.mat4_from_trs(
        math3d.vec3(2.0, -3.0, 5.0),
        qy90,
        math3d.vec3(2.0, 3.0, 4.0)
    )
    let tp Vec3 = math3d.mat4_transform_point(m, math3d.vec3(1.0, 1.0, 1.0))
    if !near(tp.x, 6.0) || !near(tp.y, 0.0) || !near(tp.z, 3.0) {{ return "trs" }}

    let m2 Mat4 = math3d.mat4_mul(m, math3d.mat4_identity())
    let tp2 Vec3 = math3d.mat4_transform_point(m2, math3d.vec3(1.0, 1.0, 1.0))
    if !near(tp2.x, 6.0) || !near(tp2.y, 0.0) || !near(tp2.z, 3.0) {{ return "mul" }}

    let vlerp Vec3 = math3d.vec3_lerp(math3d.vec3(0.0, 2.0, 4.0), math3d.vec3(4.0, 6.0, 8.0), 0.25)
    if !near(vlerp.x, 1.0) || !near(vlerp.y, 3.0) || !near(vlerp.z, 5.0) {{ return "vlerp" }}

    let vneg Vec3 = math3d.vec3_neg(math3d.vec3(1.0, -2.0, 3.5))
    if !near(vneg.x, -1.0) || !near(vneg.y, 2.0) || !near(vneg.z, -3.5) {{ return "vneg" }}

    let mt Mat4 = math3d.mat4_from_translation(math3d.vec3(3.0, -4.0, 5.0))
    let pt Vec3 = math3d.mat4_transform_point(mt, math3d.vec3(1.0, 2.0, 3.0))
    if !near(pt.x, 4.0) || !near(pt.y, -2.0) || !near(pt.z, 8.0) {{ return "mtrans" }}

    let ms Mat4 = math3d.mat4_from_scale(math3d.vec3(2.0, 3.0, 4.0))
    let ps Vec3 = math3d.mat4_transform_point(ms, math3d.vec3(1.5, -1.0, 0.5))
    if !near(ps.x, 3.0) || !near(ps.y, -3.0) || !near(ps.z, 2.0) {{ return "mscale" }}

    return "ok"
}}
"#,
        ex = expected_euler_pt[0],
        ey = expected_euler_pt[1],
        ez = expected_euler_pt[2],
    );

    let compiled = compile_age_package_with_scenario(
        &[input("main", &src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into()],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("math3d package compiles cleanly");
    assert!(compiled
        .description
        .modules
        .iter()
        .any(|m| m.key == "std::age_math3d"));
    let observed = observe_age_package(&compiled, 1).expect("math3d executes on AV");
    assert_eq!(observed.components[0].instance_texts, vec![vec!["ok"]]);
}

#[test]
fn plan163_math3d_inferred_type_and_local_shadowing() {
    let inferred_src = r#"use std.age_math3d.Vec3
node Probe {
    view { text run() {} }
}
fn norm_len(v Vec3) float {
    return math3d.vec3_length(v)
}
fn run() str {
    let v = math3d.vec3(3.0, 4.0, 0.0)
    let len = norm_len(v)
    if len > 4.999 && len < 5.001 {
        return "inferred"
    }
    return "bad"
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("main", inferred_src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into()],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("inferred math3d.Vec3 and fn param math3d.Vec3 compile");
    let observed = observe_age_package(&compiled, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, vec![vec!["inferred"]]);

    let shadowed = r#"
node Probe {
    view { text run() {} }
}
fn run() str {
    if math3d.lerp(0.0, 1.0, 0.5) == 42.0 { return "local" }
    return "std"
}
"#;
    let local_math3d = "pub fn lerp(a float, b float, t float) float { return 42.0 }";
    let compiled = compile_age_package_with_scenario(
        &[input("main", shadowed), input("math3d", local_math3d)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into()],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("local math3d shadows std::age_math3d");
    assert!(!compiled
        .description
        .modules
        .iter()
        .any(|m| m.key == "std::age_math3d"));
    let observed = observe_age_package(&compiled, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, vec![vec!["local"]]);
}

#[test]
fn plan163_primitive3d_and_instanced_mesh_av_observation() {
    let src = r#"use std.age_math3d.Mat4
use std.age_math3d.Vec3

fn place_cube(i int, t float) Mat4 {
    let fi = i as float
    let pos = math3d.vec3(fi * 2.0, t, 0.0)
    let rot = math3d.quat_from_axis_angle(math3d.vec3(0.0, 1.0, 0.0), 0.0)
    return math3d.mat4_from_trs(pos, rot, math3d.vec3_one())
}

fn color_cube(i int, t float) Vec3 {
    let fi = i as float
    return math3d.vec3(0.2 + fi * 0.1, 0.4 + t * 0.2, 0.8)
}

node ProceduralDemo {
    view-3d {
        primitive3d ground {
            kind: "plane"
            width: 8.0
            depth: 8.0
            double_sided: true
            position: (0.0, -1.0, 0.0)
            color: (0.2, 0.25, 0.3)
        }
        instancedMesh cubes {
            kind: "box"
            width: 0.8
            height: 0.8
            depth: 0.8
            count: 4
            time: 0.5
            transform: place_cube
            color: color_cube
        }
    }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("primitive3d + instancedMesh compiles cleanly");

    let obs0 = observe_procedural_instancing(&compiled, 0, 0, None, &ExecLimits::default())
        .expect("AV observation succeeds")
        .expect("procedural scene present");
    assert_eq!(obs0.primitives.len(), 1);
    assert_eq!(obs0.primitives[0].name, "ground");
    assert_eq!(obs0.primitives[0].spec.kind, "plane");
    assert_eq!(obs0.primitives[0].spec.width, Some(8.0));
    assert!(obs0.primitives[0].spec.double_sided);
    assert_eq!(obs0.primitives[0].position, [0.0, -1.0, 0.0]);
    assert_eq!(obs0.primitives[0].color, [0.2, 0.25, 0.3]);

    assert_eq!(obs0.instanced.len(), 1);
    assert_eq!(obs0.instanced[0].name, "cubes");
    assert_eq!(obs0.instanced[0].count, 4);
    assert_eq!(obs0.instanced[0].time, 0.5);
    // Column 3 of column-major matrix is translation: indices 12, 13, 14
    assert!((obs0.instanced[0].transforms[2][12] - 4.0).abs() < 1e-4);
    assert!((obs0.instanced[0].transforms[2][13] - 0.5).abs() < 1e-4);
    assert!((obs0.instanced[0].colors[2][0] - 0.4).abs() < 1e-4);
    assert!((obs0.instanced[0].colors[2][1] - 0.5).abs() < 1e-4);

    let obs_t2 = observe_procedural_instancing(&compiled, 0, 0, Some(2.0), &ExecLimits::default())
        .expect("time override succeeds")
        .unwrap();
    assert!((obs_t2.instanced[0].transforms[2][13] - 2.0).abs() < 1e-4);
    assert!((obs_t2.instanced[0].colors[2][1] - 0.8).abs() < 1e-4);

    // Closing gate observe_age_package succeeds with component in view-3d
    let closing = observe_age_package(&compiled, 1).expect("observe_age_package supports procedural scene");
    assert_eq!(closing.components.len(), 1);
}

#[test]
fn plan163_procedural_capability_gating_and_span_diagnostics() {
    let basic = r#"node Bad {
    view-3d {
        primitive3d p {
            kind: "box"
        }
    }
}
"#;
    let err_cap = compile_age_package_with_scenario(
        &[input("main", basic)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into()],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect_err("missing capability must fail");
    assert_eq!(err_cap[0].code, "source.age.procedural-capability");

    let bad_kind = r#"node BadKind {
    view-3d {
        primitive3d p {
            kind: "pyramid"
        }
    }
}
"#;
    let err_kind = compile_age_package_with_scenario(
        &[input("main", bad_kind)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect_err("unknown primitive kind must fail");
    assert_eq!(err_kind[0].code, "source.age.procedural-kind");
    let offset = bad_kind.find("\"pyramid\"").expect("span target present");
    assert_eq!(err_kind[0].span.start, offset);

    let make_count_src = |count: i32| {
        format!(
            r#"use std.age_math3d.Mat4
fn place(i int, t float) Mat4 {{ return math3d.mat4_identity() }}
node BadBudget {{
    view-3d {{
        instancedMesh m {{
            kind: "box"
            count: {count}
            transform: place
        }}
    }}
}}
"#
        )
    };
    for bad_count in [0, 16_385] {
        let compiled = compile_age_package_with_scenario(
            &[input("main", &make_count_src(bad_count))],
            "app::main",
            LegacyWidgetAlias::Reject,
            &[
                PACKAGES_CAPABILITY.into(),
                CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            ],
            &ComponentScenario {
                instances: 1,
                ops: vec![],
            },
        )
        .expect("compiles before AV count check");
        let err = observe_procedural_instancing(&compiled, 0, 0, None, &ExecLimits::default())
            .expect_err("invalid batch count must be rejected");
        assert!(
            err.contains("source.age.procedural-budget"),
            "unexpected error for count={bad_count}: {err}"
        );
    }

    let nan_src = r#"use std.age_math3d.Mat4
fn bad_place(i int, t float) Mat4 {
    let z = 0.0 / 0.0
    let rot = math3d.quat_identity()
    return math3d.mat4_from_trs(math3d.vec3(z, 0.0, 0.0), rot, math3d.vec3_one())
}
node BadNan {
    view-3d {
        instancedMesh m {
            kind: "box"
            count: 2
            transform: bad_place
        }
    }
}
"#;
    let compiled_nan = compile_age_package_with_scenario(
        &[input("main", nan_src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("nan source compiles");
    let err_nan = observe_procedural_instancing(&compiled_nan, 0, 0, None, &ExecLimits::default())
        .expect_err("NaN matrix must fail AV admission");
    assert!(
        err_nan.contains("procedural-nonfinite") || err_nan.contains("did not succeed"),
        "unexpected nan error: {err_nan}"
    );

    let inf_src = r#"use std.age_math3d.Mat4
fn inf_place(i int, t float) Mat4 {
    let a = 10000000000.0
    let b = a * a
    let huge = b * b
    return math3d.mat4_from_translation(math3d.vec3(huge, 0.0, 0.0))
}
node BadInf {
    view-3d {
        instancedMesh m {
            kind: "box"
            count: 2
            transform: inf_place
        }
    }
}
"#;
    let compiled_inf = compile_age_package_with_scenario(
        &[input("main", inf_src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("inf source compiles");
    let err_inf = observe_procedural_instancing(&compiled_inf, 0, 0, None, &ExecLimits::default())
        .expect_err("Inf matrix must be rejected by nonfinite guard");
    assert!(
        err_inf.contains("source.age.procedural-nonfinite"),
        "expected procedural-nonfinite, got: {err_inf}"
    );
    let err_time_nan = observe_procedural_instancing(
        &compiled_inf,
        0,
        0,
        Some(f32::NAN),
        &ExecLimits::default(),
    )
    .expect_err("NaN time_override must be rejected");
    assert!(err_time_nan.contains("source.age.procedural-nonfinite"));

    // Cumulative surface instance budget > 65536 across 5 batches fails fast before execution
    let multi_budget_src = r#"use std.age_math3d.Mat4
fn id_place(i int, t float) Mat4 { return math3d.mat4_identity() }
node OverSurface {
    view-3d {
        instancedMesh b0 {
            kind: "box"
            count: 16384
            transform: id_place
        }
        instancedMesh b1 {
            kind: "box"
            count: 16384
            transform: id_place
        }
        instancedMesh b2 {
            kind: "box"
            count: 16384
            transform: id_place
        }
        instancedMesh b3 {
            kind: "box"
            count: 16384
            transform: id_place
        }
        instancedMesh b4 {
            kind: "box"
            count: 1
            transform: id_place
        }
    }
}
"#;
    let compiled_multi = compile_age_package_with_scenario(
        &[input("main", multi_budget_src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("multi-batch module compiles");
    let err_multi =
        observe_procedural_instancing(&compiled_multi, 0, 0, None, &ExecLimits::default())
            .expect_err("cumulative > 65536 surface instances must fail fast");
    assert!(
        err_multi.contains("source.age.procedural-budget"),
        "expected procedural-budget, got: {err_multi}"
    );
}

#[test]
fn plan163_instanced_mesh_1000_batch_av_perf() {
    let src = r#"use std.age_math3d.Mat4

fn wave(i int, t float) Mat4 {
    let fi = i as float
    let angle = fi * 0.1 + t
    let x = math3d.cos(angle) * 5.0
    let y = math3d.sin(angle) * 2.0
    let q = math3d.quat_from_axis_angle(math3d.vec3(0.0, 1.0, 0.0), angle)
    return math3d.mat4_from_trs(math3d.vec3(x, y, fi * 0.01), q, math3d.vec3_one())
}

node Swarm {
    view-3d {
        instancedMesh swarm {
            kind: "box"
            count: 1000
            time: 0.25
            transform: wave
            color: (0.3, 0.7, 0.9)
        }
    }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect("1000-instance module compiles");

    let start = std::time::Instant::now();
    let observed = observe_procedural_instancing(&compiled, 0, 0, None, &ExecLimits::default())
        .expect("1000-instance AV batch executes")
        .unwrap();
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("plan163 1000-instance AV batch evaluated in {elapsed_ms:.2} ms");

    assert_eq!(observed.instanced[0].transforms.len(), 1000);
    assert_eq!(observed.instanced[0].colors.len(), 1000);
    assert_ne!(observed.instanced[0].transforms[0], observed.instanced[0].transforms[1]);
    assert!(observed.instanced[0].transforms[999].iter().all(|v| v.is_finite()));
}
