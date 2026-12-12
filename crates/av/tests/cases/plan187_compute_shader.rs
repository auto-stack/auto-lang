use ace_av::age_package::{
    project_compute_shader, ComputeParticleBlend, ComputeParticleMode, ComputeShaderCommand,
    CustomMaterialPreset,
};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_COMPUTE_CUSTOM_WGSL, CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_LIGHTING_ENV,
    CAP_AGE3D_PROCEDURAL_INSTANCING, MAX_COMPUTE_PARTICLES, MAX_CUSTOM_WGSL_BYTES,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
node ComputeShaderScene {
    view-3d {
        cameraController3d cam {
            mode: "orbit"
            distance: 24.0
        }
        computeParticles3d vortex {
            count: 131072
            mode: "points"
            position: [0.0, 2.0, 0.0]
            spread: 8.5
            particle_size: 0.07
            speed: 1.4
            curl_strength: 1.8
            color_a: [0.18, 0.78, 1.0]
            color_b: [1.0, 0.42, 0.16]
            alpha: 0.88
            blending: "additive"
            playing: true
            seed: 2026
        }
        computeParticles3d mist {
            count: 4096
            mode: "soft_quads"
            position: [0.0, 1.2, 0.0]
            spread: 5.0
            particle_size: 0.55
            soft_depth_range: 1.35
            blending: "alpha"
        }
        customMaterial3d orb {
            kind: "sphere"
            position: [0.0, 1.8, 0.0]
            scale: 1.5
            preset: "custom"
            wgsl_fragment: "let pulse = 0.5 + 0.5 * sin(time * 3.0 + in.world_pos.y * 4.0); return vec4<f32>(u0.rgb * pulse, 1.0);"
            u0: [0.2, 0.9, 1.0, 1.0]
            transparent: false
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

fn caps(compute_shader: bool) -> Vec<String> {
    [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_LIGHTING_ENV,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .into_iter()
    .chain(compute_shader.then_some(CAP_AGE3D_COMPUTE_CUSTOM_WGSL))
    .map(str::to_owned)
    .collect()
}

fn compile(source: &str, compute_shader: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &modules(source),
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(compute_shader),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan187_shared_schema_projects_compute_particles_and_custom_material() {
    let compiled = compile(SOURCE, true).expect("plan187 schema compiles");
    let projected = project_compute_shader(&compiled.description, 0)
        .expect("plan187 compute shader elements projected");

    assert_eq!(projected.compute_particles.len(), 2);
    assert_eq!(projected.compute_particles[0].0, "vortex");
    assert_eq!(projected.compute_particles[0].1.count, 131_072);
    assert_eq!(projected.compute_particles[0].1.mode, ComputeParticleMode::Points);
    assert_eq!(projected.compute_particles[0].1.blending, ComputeParticleBlend::Additive);
    assert_eq!(projected.compute_particles[1].0, "mist");
    assert_eq!(projected.compute_particles[1].1.mode, ComputeParticleMode::SoftQuads);
    assert!((projected.compute_particles[1].1.soft_depth_range - 1.35).abs() < 1e-6);

    assert_eq!(projected.custom_materials.len(), 1);
    assert_eq!(projected.custom_materials[0].0, "orb");
    assert_eq!(projected.custom_materials[0].1.preset, CustomMaterialPreset::Custom);
    assert!(projected.custom_materials[0].1.wgsl_fragment.contains("pulse"));

    let cmd: ComputeShaderCommand = serde_json::from_str(
        r#"{"command":"SetCustomWgsl","id":"orb","wgsl_fragment":"return vec4<f32>(1.0, 0.2, 0.3, 1.0);","preset":"custom"}"#,
    )
    .expect("command parses");
    assert!(matches!(cmd, ComputeShaderCommand::SetCustomWgsl { .. }));
}

#[test]
fn plan187_rejects_missing_capability_and_budget_overflows() {
    let err = compile(SOURCE, false).unwrap_err();
    assert!(
        err.contains(CAP_AGE3D_COMPUTE_CUSTOM_WGSL),
        "expected missing capability diagnostic, got {err}"
    );

    let over_count = format!(
        "node ComputeShaderScene {{\n    view-3d {{\n        computeParticles3d p {{ count: {} }}\n    }}\n}}\n",
        MAX_COMPUTE_PARTICLES + 1
    );
    let count_err = compile(&over_count, true).unwrap_err();
    assert!(
        count_err.contains("count"),
        "expected particle count budget rejection, got {count_err}"
    );

    let big_wgsl = "x".repeat(MAX_CUSTOM_WGSL_BYTES + 8);
    let over_wgsl = format!(
        "node ComputeShaderScene {{\n    view-3d {{\n        customMaterial3d m {{\n            preset: \"custom\"\n            wgsl_fragment: \"{}\"\n        }}\n    }}\n}}\n",
        big_wgsl
    );
    let wgsl_err = compile(&over_wgsl, true).unwrap_err();
    assert!(
        wgsl_err.contains("wgsl_fragment"),
        "expected wgsl byte budget rejection, got {wgsl_err}"
    );
}
