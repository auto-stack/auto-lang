use ace_av::age_package::{project_gaussian_splat, SplatCommand, SplatPreset, SplatSortMode};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_GAUSSIAN_SPLAT, CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_LIGHTING_ENV,
    CAP_AGE3D_PROCEDURAL_INSTANCING, MAX_SPLAT_COUNT,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
node GaussianSplatScene {
    view-3d {
        cameraController3d cam {
            mode: "orbit"
            distance: 12.0
        }
        splat3d sculpture {
            preset: "bonsai"
            count: 32768
            position: [0.0, 1.0, 0.0]
            splat_scale: 1.15
            opacity_scale: 0.95
            sort_mode: "gpu_radix"
            depth_test: true
            seed: 43
        }
    }
}
"#;

fn modules(source: &str) -> Vec<PackageModuleInput> {
    vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }]
}

fn caps(splat: bool) -> Vec<String> {
    [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_LIGHTING_ENV,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .into_iter()
    .chain(splat.then_some(CAP_AGE3D_GAUSSIAN_SPLAT))
    .map(str::to_owned)
    .collect()
}

fn compile(source: &str, splat: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &modules(source),
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(splat),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan189_shared_schema_projects_splat3d() {
    let compiled = compile(SOURCE, true).expect("plan189 compiles");
    let projected = project_gaussian_splat(&compiled.description, 0).expect("splat projected");
    assert_eq!(projected.splats.len(), 1);
    let (id, cfg) = &projected.splats[0];
    assert_eq!(id, "sculpture");
    assert_eq!(cfg.preset, SplatPreset::Bonsai);
    assert_eq!(cfg.count, 32_768);
    assert_eq!(cfg.sort_mode, SplatSortMode::GpuRadix);
    assert!(cfg.depth_test);

    let cmd: SplatCommand = serde_json::from_str(
        r#"{"command":"SetSplatParams","id":"sculpture","splat_scale":1.0,"opacity_scale":0.9,"sort_mode":"none","depth_test":false}"#,
    )
    .expect("command parses");
    assert!(matches!(cmd, SplatCommand::SetSplatParams { .. }));
}

#[test]
fn plan189_rejects_missing_capability_and_budget_overflows() {
    let err = compile(SOURCE, false).unwrap_err();
    assert!(err.contains(CAP_AGE3D_GAUSSIAN_SPLAT), "got {err}");

    let over_count = format!(
        "node GaussianSplatScene {{\n    view-3d {{\n        splat3d s {{ count: {} }}\n    }}\n}}\n",
        MAX_SPLAT_COUNT + 1
    );
    let count_err = compile(&over_count, true).unwrap_err();
    assert!(count_err.contains("count"), "got {count_err}");
}
