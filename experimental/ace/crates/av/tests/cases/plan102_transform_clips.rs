use ace_av::age_package::{observe_age_package, observe_transform_clips, ExecLimits};
use ace_core::atom_text::Diagnostic;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{CAP_AGE3D_SCENE_ASSET, CAP_AGE3D_TRANSFORM_CLIPS};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"use resources: room
node Motion {
    msg { Move }
    model {
        var selected str = "Idle"
        var speed float = 1.0
        var serial int = 0
        var play bool = true
    }
    on { .Move -> { .selected = "Move"; .speed = 2.0; .serial = 1; .play = false } }
    view-3d {
        model3d actor {
            asset: room
            instance: "actor"
            clip: .selected
            rate: .speed * 0.5
            playing: .play
            looping: true
            fade: 0.5
            seek: 0.25
            seek_serial: .serial
        }
        model3d second {
            asset: room
            instance: "actor"
            clip: "Idle"
        }
    }
}
"#;

fn compile(source: &str, grant: bool) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    let module = |id: &str, source: &str| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    };
    let mut caps = vec![PACKAGES_CAPABILITY.into(), CAP_AGE3D_SCENE_ASSET.into()];
    if grant {
        caps.push(CAP_AGE3D_TRANSFORM_CLIPS.into());
    }
    compile_age_package_with_scenario(
        &[
            module("main", source),
            module("resources", "let room = scene3d.load(\"actor.glb\")\n"),
        ],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send {
                instance: 1,
                msg: "Move".into(),
            }],
        },
    )
}

#[test]
fn av_reads_authored_clip_controls_in_the_target_instance() {
    let mut compiled = compile(SOURCE, true).unwrap();
    let read = |compiled: &AgePackageCompilation, instance| {
        observe_transform_clips(compiled, 0, instance, &ExecLimits::default())
    };
    let start = read(&compiled, 0).unwrap();
    let changed = read(&compiled, 1).unwrap();
    assert_eq!(start["actor"].clip, "Idle");
    assert_eq!(changed["actor"].clip, "Move");
    assert_eq!(start["actor"].rate, 0.5);
    assert_eq!(changed["actor"].rate, 1.0);
    assert_eq!(start["actor"].seek, Some((0, 0.25)));
    assert_eq!(changed["actor"].seek, Some((1, 0.25)));
    assert!(start["actor"].playing);
    assert!(!changed["actor"].playing);
    assert!(changed["actor"].looping);
    assert_eq!(changed["actor"].fade, 0.5);
    assert_eq!(start["second"], changed["second"]);
    let closing = observe_age_package(&compiled, 2).unwrap();
    assert!(closing.components[0].instance_scalar_states[1].contains(&(
        "selected".into(),
        ace_av::age_component::ComponentFieldValue::Str("Move".into()),
    )));

    compiled.description.components[0]
        .scene_values
        .retain(|value| {
            !(value.row == "actor" && value.attr == "clip" && value.pbr_instance == Some(1))
        });
    let error = read(&compiled, 1).unwrap_err();
    assert!(
        error.contains("actor.clip") && error.contains("missing checked AV evaluator"),
        "{error}"
    );
    assert_eq!(read(&compiled, 0).unwrap(), start);
}

#[test]
fn clip_wrong_type_capability_and_incomplete_seek_reject() {
    for (source, grant, code, token) in [
        (SOURCE.into(), false, "source.age.clip-capability", "clip"),
        (
            SOURCE.replace("playing: .play", "playing: 3"),
            true,
            "source.type-mismatch",
            "3",
        ),
        (
            SOURCE.replace("            seek: 0.25\n", ""),
            true,
            "source.age.clip-fields",
            "model3d actor",
        ),
        (
            SOURCE.replace("view-3d", "view-2d"),
            true,
            "source.age.scene-asset-exit",
            "model3d",
        ),
    ] {
        let errors = compile(&source, grant).unwrap_err();
        let error = errors
            .iter()
            .find(|error| error.code == code)
            .unwrap_or_else(|| panic!("{errors:?}"));
        let excerpt = &source[error.span.start as usize..error.span.end as usize];
        assert!(excerpt.contains(token), "{token}: {excerpt:?}");
    }
}
