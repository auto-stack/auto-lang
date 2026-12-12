use ace_av::age_package::{project_large_scene, LargeSceneCommand, VoxelPreset};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_LARGE_SCENE_PERF, CAP_AGE3D_LIGHTING_ENV,
    CAP_AGE3D_PROCEDURAL_INSTANCING,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
node LargeScene {
    view-3d {
        cameraController3d cam {
            mode: "orbit"
            distance: 42.0
        }
        batchedMesh3d knots {
            kind: "torus"
            count: 2048
            spread: 48.0
            scale: 0.65
            lod_distances: [14.0, 32.0]
            frustum_culling: true
            use_lod: true
            use_bvh: true
            pickable: true
            seed: 187
        }
        terrain3d hills {
            width: 80.0
            depth: 80.0
            segments_x: 64
            segments_z: 64
            height_scale: 9.5
            noise_freq: 0.05
            octaves: 4
            seed: 42
            pickable: true
        }
        voxelChunk3d quarry {
            dim_x: 16
            dim_y: 12
            dim_z: 16
            voxel_size: 0.5
            position: [0.0, 2.0, 0.0]
            preset: "arch"
            greedy: true
            ao_strength: 0.4
            pickable: true
        }
        clusteredLights3d city_lights {
            count: 128
            radius: 10.0
            energy: 6.0
            decay: 2.0
            spread_x: 40.0
            spread_z: 40.0
            height_min: 1.5
            height_max: 7.5
            orbit_speed: 0.4
            seed: 99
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

fn caps(large_scene: bool) -> Vec<String> {
    [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_LIGHTING_ENV,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .into_iter()
    .chain(large_scene.then_some(CAP_AGE3D_LARGE_SCENE_PERF))
    .map(str::to_owned)
    .collect()
}

fn compile(source: &str, large_scene: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &modules(source),
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(large_scene),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan186_shared_schema_projects_all_four_large_scene_elements() {
    let compiled = compile(SOURCE, true).expect("large scene source should compile");
    let projected = project_large_scene(&compiled.description, 0)
        .expect("large scene projection should be present");
    assert_eq!(projected.batched_meshes.len(), 1);
    assert_eq!(projected.batched_meshes[0].0, "knots");
    assert_eq!(projected.batched_meshes[0].1.count, 2048);
    assert_eq!(projected.batched_meshes[0].1.lod_distances, [14.0, 32.0]);
    assert!(projected.batched_meshes[0].1.pickable);

    assert_eq!(projected.terrains.len(), 1);
    assert_eq!(projected.terrains[0].0, "hills");
    assert_eq!(projected.terrains[0].1.segments_x, 64);

    assert_eq!(projected.voxel_chunks.len(), 1);
    assert_eq!(projected.voxel_chunks[0].0, "quarry");
    assert_eq!(projected.voxel_chunks[0].1.preset, VoxelPreset::Arch);

    assert_eq!(projected.clustered_lights.len(), 1);
    assert_eq!(projected.clustered_lights[0].0, "city_lights");
    assert_eq!(projected.clustered_lights[0].1.count, 128);

    let cmd: LargeSceneCommand =
        serde_json::from_str(r#"{"command":"SetVoxel","id":"quarry","x":1,"y":2,"z":3,"block":4}"#)
            .unwrap();
    assert_eq!(
        cmd,
        LargeSceneCommand::SetVoxel {
            id: "quarry".into(),
            x: 1,
            y: 2,
            z: 3,
            block: 4
        }
    );
}

#[test]
fn plan186_rejects_missing_capability_and_budget_overflows() {
    let missing_cap = compile(SOURCE, false).unwrap_err();
    assert!(
        missing_cap.contains("source.age.large-scene-capability"),
        "unexpected diag: {missing_cap}"
    );

    let bad_lod = SOURCE.replace("lod_distances: [14.0, 32.0]", "lod_distances: [32.0, 14.0]");
    let err = compile(&bad_lod, true).unwrap_err();
    assert!(err.contains("lod_distances"), "unexpected diag: {err}");

    let over_batch = SOURCE.replace("count: 2048", "count: 40000");
    let err = compile(&over_batch, true).unwrap_err();
    assert!(err.contains("count"), "unexpected diag: {err}");

    let over_terrain = SOURCE.replace("segments_x: 64", "segments_x: 512");
    let err = compile(&over_terrain, true).unwrap_err();
    assert!(err.contains("segments_x"), "unexpected diag: {err}");

    let over_voxel = SOURCE.replace("dim_x: 16", "dim_x: 64");
    let err = compile(&over_voxel, true).unwrap_err();
    assert!(err.contains("dim_x"), "unexpected diag: {err}");

    let over_lights = SOURCE.replace("count: 128", "count: 257");
    let err = compile(&over_lights, true).unwrap_err();
    assert!(err.contains("count"), "unexpected diag: {err}");
}
