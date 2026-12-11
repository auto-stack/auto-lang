use ace_av::age_package::{
    project_physics3d, ColliderGeometry, ExecLimits, InteractionEventSession, PhysicsBodyRef,
    PhysicsCommand, PhysicsMessage, RigidBodyMode,
};
use ace_av_core::contract::Value;
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_PROCEDURAL_INSTANCING, CAP_AGE3D_RAPIER_PHYSICS, CAP_AGE3D_RESOURCE,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
node World {
    msg { TriggerEnter(str, int, str, int) }
    model { var entered float = 0.0 }
    on {
        .TriggerEnter(sensor str, sensor_index int, body str, body_index int) -> {
            if sensor == "gate" && sensor_index == -1 && body == "player" && body_index == 9 {
                .entered = .entered + 1.0
            }
        }
    }
    view-3d {
        primitive3d player_mesh {
            kind: "box"
            position: (0.0, .entered, 0.0)
        }
        primitive3d gate_mesh { kind: "box" }
        physicsWorld3d simulation {
            seed: 91
            gravity: (0.0, -8.0, 0.0)
            max_substeps: 6
        }
        rigidBody3d player {
            target_node: "player_mesh"
            body_type: "dynamic"
            ccd_enabled: true
        }
        rigidBody3d gate {
            target_node: "gate_mesh"
            body_type: "fixed"
        }
        collider3d hitbox {
            body: "player"
            shape: "box"
            half_extents: (0.2, 0.3, 0.4)
            mass: 2.0
        }
        collider3d trigger {
            body: "gate"
            shape: "trimesh"
            vertices: [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 0.0, 2.0)]
            triangles: [(0, 1, 2)]
            is_sensor: true
        }
    }
}
"#;

fn input(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }
}

fn capabilities(physics: bool) -> Vec<String> {
    [PACKAGES_CAPABILITY, CAP_AGE3D_PROCEDURAL_INSTANCING]
        .into_iter()
        .chain(physics.then_some(CAP_AGE3D_RAPIER_PHYSICS))
        .map(str::to_owned)
        .collect()
}

fn compile(source: &str, physics: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &[input(source)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &capabilities(physics),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan176_shared_schema_projects_physics_and_rejects_invalid_rows() {
    let checked = compile(SOURCE, true).unwrap();
    let scene = project_physics3d(&checked.description, 0).unwrap();
    assert_eq!(scene.world.gravity, [0.0, -8.0, 0.0]);
    assert_eq!((scene.world.seed, scene.world.max_substeps), (91, 6));
    assert_eq!(
        (scene.bodies[0].0.as_str(), scene.bodies[0].1.mode),
        ("player", RigidBodyMode::Dynamic)
    );
    assert_eq!(
        scene.colliders[0].geometry,
        ColliderGeometry::Box([0.2, 0.3, 0.4])
    );
    assert_eq!(scene.colliders[0].mass, Some(2.0));
    assert!(scene.bodies[0].1.ccd_enabled && scene.colliders[1].is_sensor);
    assert!(matches!(&scene.colliders[1].geometry,
        ColliderGeometry::TriMesh { vertices, triangles } if vertices.len() == 3 && triangles == &[[0, 1, 2]]));

    let diagnostic = compile(SOURCE, false).err().unwrap();
    assert!(
        diagnostic.contains("source.age.physics-capability"),
        "{diagnostic}"
    );
    for (from, to, error) in [
        (
            "body_type: \"dynamic\"",
            "body_type: \"ghost\"",
            "player.body_type",
        ),
        (
            "half_extents: (0.2, 0.3, 0.4)",
            "half_extents: (-0.2, 0.3, 0.4)",
            "hitbox.half_extents",
        ),
        (
            "max_substeps: 6",
            "max_substeps: 33",
            "simulation.max_substeps",
        ),
        (
            "target_node: \"player_mesh\"",
            "target_node: \"missing\"",
            "source.age.physics-target",
        ),
        (
            "triangles: [(0, 1, 2)]",
            "triangles: [(0, 1, 3)]",
            "trigger.triangles",
        ),
        (
            "TriggerEnter(str, int, str, int)",
            "TriggerEnter(str, int, str, int)\n        CollisionEnd(float, int, str, int)",
            "source.age.physics-payload",
        ),
    ] {
        let diagnostic = compile(&SOURCE.replace(from, to), true).err().unwrap();
        assert!(diagnostic.contains(error), "{diagnostic}");
    }
}

#[test]
fn plan176_typed_trigger_payload_and_resident_transaction() {
    let source = format!("use resources: model_asset\n{SOURCE}").replace(
        "primitive3d gate_mesh { kind: \"box\" }",
        "model3d gate_mesh {\n            model: model_asset\n            position: (3.0, .entered, 0.0)\n        }",
    );
    let mut assets = input("let model_asset = model3d.glb(\"scene.glb\")\n");
    assets.id = "resources".into();
    let mut capabilities = capabilities(true);
    capabilities.push(CAP_AGE3D_RESOURCE.into());
    let resident = InteractionEventSession::open(
        &[input(&source), assets],
        "app::main",
        "World",
        &capabilities,
    )
    .unwrap();
    let limits = ExecLimits::default();
    let gate = PhysicsBodyRef {
        name: "gate".into(),
        instance: None,
    };
    let player = PhysicsBodyRef {
        name: "player".into(),
        instance: Some(9),
    };
    let dispatch = || resident.physics_event(PhysicsMessage::TriggerEnter, &gate, &player, &limits);
    let read = || {
        resident
            .read("player_mesh", "position", Some(1), &limits)
            .unwrap()
    };
    assert!(matches!(read(), Value::F32(value) if value == 0.0));
    assert!(matches!(
        resident.read("gate_mesh", "position", Some(0), &limits).unwrap(),
        Value::F32(3.0)
    ));
    let rejected = resident.transaction(&limits, || {
        dispatch()?;
        Err::<(), _>("reject publication".into())
    });
    assert_eq!(rejected.unwrap_err(), "reject publication");
    assert!(matches!(read(), Value::F32(value) if value == 0.0));
    resident.transaction(&limits, dispatch).unwrap();
    assert!(matches!(read(), Value::F32(value) if value == 1.0));
    assert!(matches!(
        resident.read("gate_mesh", "position", Some(1), &limits).unwrap(),
        Value::F32(1.0)
    ));
    resident
        .physics_event(PhysicsMessage::TriggerExit, &gate, &player, &limits)
        .unwrap();
    assert!(matches!(read(), Value::F32(value) if value == 1.0));
    let command =
        r#"{"command":"ApplyImpulse","body":{"name":"player","instance":9},"impulse":[2,0,0]}"#;
    assert!(
        matches!(serde_json::from_str::<PhysicsCommand>(command).unwrap(),
        PhysicsCommand::ApplyImpulse { body, impulse } if body == player && impulse == [2.0, 0.0, 0.0])
    );
}
