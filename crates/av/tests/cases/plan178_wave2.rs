use ace_av::age_package::{ExecLimits, InteractionEventSession};
use ace_av_core::contract::Value;
use ace_core::source::age_package::w2::{raycast_args, SceneEventArg};
use ace_core::source::age_resources::{
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_PARTICLES_SKINNING, CAP_AGE3D_PROCEDURAL_INSTANCING,
    CAP_AGE3D_RAPIER_PHYSICS,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan178_resident_projection_reads_typed_scene_events() {
    let start = std::time::Instant::now();
    let units = [PackageModuleInput {
        package: "app".into(), version: "1.0.0".into(), id: "main".into(), provider: None,
        source: r#"
use std.age_math3d.Vec3
node World {
    msg {
        RaycastDown(bool, str, int, Vec3, Vec3, float)
        TriggerEnter(str, int, str, int)
        EmitBurst(str, int)
    }
    model {
        var red float = 0.0
        var green float = 0.0
        var blue float = 0.0
    }
    on {
        .RaycastDown(hit bool, id str, index int, point Vec3, normal Vec3, distance float) -> {
            if hit && id == "光" && index == 2 && point.z > 0.49 && normal.z > 0.99 && distance > 5.49 {
                .red = math3d.smoothstep(0.0, 1.0, 0.5)
            }
        }
        .TriggerEnter(sensor str, i int, body str, j int) -> {
            if sensor == "gate" && i == -1 && body == "car" && j == 24 { .green = 0.75 }
        }
        .EmitBurst(id str, count int) -> {
            if id == "sparks" && count == 7 { .blue = 1.0 }
        }
    }
    view-3d {
        primitive3d indicator {
            kind: "box"
            pickable: true
            color: (.red, .green, .blue)
        }
    }
}
"#.into(),
    }];
    let caps = [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_INTERACTION_CAMERA,
        CAP_AGE3D_RAPIER_PHYSICS,
        CAP_AGE3D_PARTICLES_SKINNING,
    ]
    .map(str::to_owned);
    let limits = ExecLimits::default();
    let events = InteractionEventSession::open(&units, "app::main", "World", &caps).unwrap();
    use SceneEventArg::{Int, Text};
    events
        .dispatch_scene(
            "RaycastDown",
            &raycast_args(true, "光", 2, [0.0, 0.0, 0.5], [0.0, 0.0, 1.0], 5.5),
            &limits,
        )
        .unwrap();
    events
        .dispatch_scene(
            "TriggerEnter",
            &[Text("gate"), Int(-1), Text("car"), Int(24)],
            &limits,
        )
        .unwrap();
    events
        .dispatch_scene("EmitBurst", &[Text("sparks"), Int(7)], &limits)
        .unwrap();
    for (axis, expected) in [0.5, 0.75, 1.0].into_iter().enumerate() {
        let actual = events
            .read("indicator", "color", Some(axis), &limits)
            .unwrap();
        assert!(
            matches!(actual, Value::F32(value) if value == expected),
            "{actual:?}"
        );
    }
    println!(
        "AV Wave 2 typed scene reads {:.6}s",
        start.elapsed().as_secs_f64()
    );
}
