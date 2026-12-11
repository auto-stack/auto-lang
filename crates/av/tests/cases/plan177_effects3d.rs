use ace_av::age_package::{
    project_effects3d, project_interaction_models, EffectsCommand, ExecLimits,
    InteractionEventSession, ParticleBlending, ParticleShape,
};
use ace_av_core::contract::Value;
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_PARTICLES_SKINNING, CAP_AGE3D_PROCEDURAL_INSTANCING,
    CAP_AGE3D_RESOURCE,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
use resources: rig
node Scene {
    msg { EmitBurst(str, int) }
    model { var amount int = 0 }
    on {
        .EmitBurst(id str, count int) -> {
            if id == "sparks" { .amount = .amount + count }
        }
    }
    view-3d {
        primitive3d indicator {
            kind: "box"
            position: (.amount.to(f32), 0.0, 0.0)
        }
        particleEmitter3d sparks {
            emit_shape: "sphere"
            emit_radius: 0.25
            rate: 64.0
            burst_count: 3
            max_particles: 256
            blending: "additive"
            velocity_min: (0.0, 1.0, 0.0)
            seed: 19
        }
        model3d subject {
            model: rig
            deform: true
            clip: "Idle"
            blend_to: "Reach"
            blend_weight: 0.25
            morph_weights: [0.0, 0.75]
            time_scale: 0.5
        }
    }
}
"#;

fn modules(source: &str) -> Vec<PackageModuleInput> {
    [
        ("main", source),
        ("resources", "let rig = model3d.glb(\"rig.glb\")\n"),
    ]
    .into_iter()
    .map(|(id, source)| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    })
    .collect()
}

fn caps(effects: bool) -> Vec<String> {
    [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_RESOURCE,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .into_iter()
    .chain(effects.then_some(CAP_AGE3D_PARTICLES_SKINNING))
    .map(str::to_owned)
    .collect()
}

fn compile(source: &str, effects: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &modules(source),
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(effects),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan177_shared_effects_schema_projects_emitters_and_deformable_model() {
    let compiled = compile(SOURCE, true).unwrap();
    let projected = project_effects3d(&compiled.description, 0).unwrap();
    let emitter = &projected.emitters[0].1;
    assert_eq!(emitter.shape, ParticleShape::Sphere(0.25));
    assert_eq!(emitter.blending, ParticleBlending::Additive);
    assert_eq!(
        (emitter.capacity, emitter.burst, emitter.seed),
        (256, 3, 19)
    );
    let model = &projected.models[0].1;
    assert_eq!(model.clip.as_deref(), Some("Idle"));
    assert_eq!(model.morph_weights.as_deref(), Some([0.0, 0.75].as_slice()));
    let rows = project_interaction_models(&compiled.description, 0, |_, _, _| {
        Err("unexpected value read".into())
    })
    .unwrap();
    assert_eq!(
        (rows[0].name.as_str(), rows[0].path.as_str()),
        ("subject", "rig.glb")
    );
    assert!(compile(SOURCE, false)
        .err()
        .unwrap()
        .contains("source.age.effects-capability"));
    for (from, to, expected) in [
        (
            "max_particles: 256",
            "max_particles: 16385",
            "sparks.max_particles",
        ),
        (
            "blending: \"additive\"",
            "blending: \"scatter\"",
            "sparks.blending",
        ),
        (
            "blend_weight: 0.25",
            "blend_weight: 1.5",
            "subject.blend_weight",
        ),
        (
            "morph_weights: [0.0, 0.75]",
            "morph_weights: [0,0,0,0,0,0,0,0,0]",
            "subject.morph_weights",
        ),
    ] {
        let error = compile(&SOURCE.replace(from, to), true).err().unwrap();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn plan177_typed_burst_events_use_resident_av_and_rollback() {
    let session =
        InteractionEventSession::open(&modules(SOURCE), "app::main", "Scene", &caps(true)).unwrap();
    let limits = ExecLimits::default();
    let event = EffectsCommand::EmitBurst {
        id: "sparks".into(),
        count: 3,
    };
    let dispatch = || session.effects_event(&event, &limits);
    let read = || {
        session
            .read("indicator", "position", Some(0), &limits)
            .unwrap()
    };
    assert!(matches!(read(), Value::F32(value) if value == 0.0));
    let failed = session.transaction(&limits, || {
        dispatch()?;
        Err::<(), _>("reject frame".into())
    });
    assert_eq!(failed.unwrap_err(), "reject frame");
    assert!(matches!(read(), Value::F32(value) if value == 0.0));
    session.transaction(&limits, dispatch).unwrap();
    assert!(matches!(read(), Value::F32(value) if value == 3.0));
}
