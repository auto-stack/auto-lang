use ace_av::age_package::{observe_opaque_pbr, observe_scene_asset_rows, ExecLimits};
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_with_scenario, AgePackageCompilation, AgePbrMaterialBinding,
};
use ace_core::source::age_resources::{CAP_AGE3D_OPAQUE_PBR, CAP_AGE3D_SCENE_ASSET};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const RESOURCES: &str = "let room = scene3d.load(\"assets/room.gltf\")\n";
const MAIN: &str = r#"use resources: room
node PbrDemo {
    msg { Change }
    model { var level float = 0.25 }
    on { .Change -> { .level = .level + 0.5 } }
    view-3d {
        pbrMaterial white {
            base_color_linear: (1.0, 1.0, 1.0)
            metallic: .level * 0.5
            roughness: 1.0
            emissive: (0.0, .level, 0.0)
        }
        pbrMaterial silver {
            base_color_linear: (0.5, 0.5, 0.5)
            metallic: 1.0
            roughness: 0.04
            emissive: (0.0, 0.0, 0.0)
        }
        directionalLight sun {
            direction: (0.0, 0.0, 1.0)
            color: (1.0, 1.0, 1.0)
            energy: .level * 2.0
        }
        directionalSet lighting {
            ambient: (0.0, 0.0, 0.0)
            eye: (0.0, 0.0, 4.0)
            shadow_caster: 0
        }
        model3d left {
            asset: room
            instance: "left"
            pbr: white
        }
        model3d right {
            asset: room
            instance: "right"
            pbr: imported
        }
    }
}
"#;

fn compile(
    source: &str,
    grant: bool,
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let module = |id: &str, source: &str| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    };
    let mut caps = vec![PACKAGES_CAPABILITY.into(), CAP_AGE3D_SCENE_ASSET.into()];
    if grant {
        caps.push(CAP_AGE3D_OPAQUE_PBR.into());
    }
    compile_age_package_with_scenario(
        &[module("main", source), module("resources", RESOURCES)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send {
                instance: 1,
                msg: "Change".into(),
            }],
        },
    )
}

#[test]
fn authored_values_are_checked_and_execute_in_the_selected_av_instance() {
    let mut compiled = compile(MAIN, true).unwrap();
    let read = |compiled: &AgePackageCompilation, instance| {
        observe_opaque_pbr(compiled, 0, instance, &ExecLimits::default())
    };
    let initial = read(&compiled, 0).unwrap().unwrap();
    let changed = read(&compiled, 1).unwrap().unwrap();
    assert_eq!(initial.module, "app::main");
    assert_eq!(initial.shadow_caster, Some(0));
    assert_eq!(initial.lights[0].energy, 0.5);
    assert_eq!(changed.lights[0].energy, 1.5);
    assert_eq!(initial.materials["white"].metallic, 0.125);
    assert_eq!(changed.materials["white"].metallic, 0.375);
    assert_eq!(changed.materials["white"].emissive, [0.0, 0.75, 0.0]);
    assert_eq!(changed.materials["silver"], initial.materials["silver"]);
    let rows = observe_scene_asset_rows(&compiled, 0).unwrap();
    assert_eq!(
        rows[0].pbr_material,
        Some(AgePbrMaterialBinding::Named("white".into()))
    );
    assert_eq!(rows[1].pbr_material, Some(AgePbrMaterialBinding::Imported));
    let closing = ace_av::age_package::observe_age_package(&compiled, 2).unwrap();
    let component = &closing.components[0];
    assert_eq!(component.instance_scalar_states.len(), 2);
    assert_eq!(
        component.instance_scalar_states[1],
        [(
            "level".into(),
            ace_av::age_component::ComponentFieldValue::F32(0.75)
        )]
    );
    compiled.description.components[0]
        .scene_values
        .retain(|entry| entry.attr != "energy" || entry.pbr_instance != Some(1));
    let error = read(&compiled, 1).unwrap_err();
    assert!(
        error.contains("app::main") && error.contains("sun.energy"),
        "{error}"
    );
    assert!(error.contains("missing checked AV evaluator"), "{error}");
}

#[test]
fn wrong_exit_capability_tuple_and_material_links_reject_with_source_spans() {
    for (source, grant, code, spelling) in [
        (
            MAIN.to_owned(),
            false,
            "source.age.pbr-capability",
            "pbrMaterial",
        ),
        (
            MAIN.replace("view-3d", "view-2d"),
            true,
            "source.age.pbr-exit",
            "pbrMaterial",
        ),
        (
            MAIN.replace("0.0, .level, 0.0", "0.0, .level"),
            true,
            "source.age.pbr-value",
            "(0.0, .level)",
        ),
        (
            MAIN.replace("pbr: white", "pbr: sun"),
            true,
            "source.age.pbr-material",
            "sun",
        ),
        (
            MAIN.replace("pbr: white", ""),
            true,
            "source.age.pbr-material",
            "model3d",
        ),
        (
            MAIN.replace("roughness: 1.0", "roughness: true"),
            true,
            "source.type-mismatch",
            "true",
        ),
    ] {
        let errors = compile(&source, grant).unwrap_err();
        let diagnostic = errors
            .iter()
            .find(|error| error.code == code)
            .unwrap_or_else(|| panic!("{code}: {errors:?}"));
        assert!(
            source[diagnostic.span.start..diagnostic.span.end].contains(spelling),
            "{diagnostic:?}"
        );
    }
}
