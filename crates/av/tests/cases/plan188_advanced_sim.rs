use ace_av::age_package::{
    project_advanced_sim, AdvancedSimCommand, IkSolverKind, KeyframePreset, NavMeshPreset,
};
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::age_resources::{
    CAP_AGE3D_ADVANCED_SIM_RENDER, CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_LIGHTING_ENV,
    CAP_AGE3D_MATERIALS_POSTFX, CAP_AGE3D_PROCEDURAL_INSTANCING, MAX_IK_JOINTS,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"
node AdvancedSimScene {
    view-3d {
        cameraController3d cam {
            mode: "orbit"
            distance: 18.0
        }
        navMesh3d arena_nav {
            width: 24.0
            depth: 24.0
            cell_size: 0.5
            agent_radius: 0.4
            preset: "maze"
        }
        navAgent3d runner {
            navmesh: "arena_nav"
            start: [-8.0, 0.0, -8.0]
            goal: [8.0, 0.0, 8.0]
            speed: 4.5
        }
        ikChain3d arm {
            solver: "ccd"
            root: [0.0, 1.0, 0.0]
            target: [2.2, 1.5, 0.8]
            lengths: [1.1, 0.9, 0.8, 0.6]
            max_iterations: 20
            tolerance: 0.004
        }
        keyframeRig3d diorama {
            preset: "diorama"
            position: [0.0, 0.0, 0.0]
            scale: 1.2
            morph_weight: 0.4
        }
        transmissionMaterial3d crystal {
            kind: "sphere"
            position: [0.0, 2.0, 0.0]
            ior: 1.52
            transmission: 0.94
            thickness: 1.4
            roughness: 0.06
            dispersion: 0.45
        }
        postfxAdvanced3d fx {
            ssao_enabled: true
            ssao_radius: 0.8
            ssao_intensity: 1.3
            dof_enabled: true
            dof_focus_distance: 14.0
            dof_focus_range: 5.0
            dof_bokeh_radius: 2.2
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

fn caps(advanced: bool) -> Vec<String> {
    [
        PACKAGES_CAPABILITY,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
        CAP_AGE3D_LIGHTING_ENV,
        CAP_AGE3D_MATERIALS_POSTFX,
        CAP_AGE3D_INTERACTION_CAMERA,
    ]
    .into_iter()
    .chain(advanced.then_some(CAP_AGE3D_ADVANCED_SIM_RENDER))
    .map(str::to_owned)
    .collect()
}

fn compile(source: &str, advanced: bool) -> Result<AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &modules(source),
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(advanced),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

#[test]
fn plan188_shared_schema_projects_all_advanced_sim_elements() {
    let compiled = compile(SOURCE, true).expect("plan188 schema compiles");
    let projected = project_advanced_sim(&compiled.description, 0)
        .expect("plan188 elements projected");

    assert_eq!(projected.navmeshes.len(), 1);
    assert_eq!(projected.navmeshes[0].1.preset, NavMeshPreset::Maze);
    assert_eq!(projected.nav_agents.len(), 1);
    assert_eq!(projected.nav_agents[0].1.navmesh, "arena_nav");
    assert_eq!(projected.ik_chains.len(), 1);
    assert_eq!(projected.ik_chains[0].1.solver, IkSolverKind::Ccd);
    assert_eq!(projected.ik_chains[0].1.lengths.len(), 4);
    assert_eq!(projected.keyframe_rigs[0].1.preset, KeyframePreset::Diorama);
    assert!((projected.transmissions[0].1.ior - 1.52).abs() < 1e-6);
    assert!(projected.postfx_advanced[0].1.ssao_enabled);
    assert!(projected.postfx_advanced[0].1.dof_enabled);

    let cmd: AdvancedSimCommand = serde_json::from_str(
        r#"{"command":"SetTransmissionParams","id":"crystal","ior":1.65,"transmission":0.9,"thickness":1.8,"roughness":0.1,"dispersion":0.6}"#,
    )
    .expect("command parses");
    assert!(matches!(cmd, AdvancedSimCommand::SetTransmissionParams { .. }));
}

#[test]
fn plan188_rejects_missing_capability_and_budget_overflows() {
    let err = compile(SOURCE, false).unwrap_err();
    assert!(
        err.contains(CAP_AGE3D_ADVANCED_SIM_RENDER),
        "expected capability diagnostic, got {err}"
    );

    let bad_joints = vec!["1.0"; MAX_IK_JOINTS + 1].join(", ");
    let over_ik = format!(
        "node AdvancedSimScene {{\n    view-3d {{\n        ikChain3d arm {{\n            solver: \"ccd\"\n            lengths: [{bad_joints}]\n        }}\n    }}\n}}\n"
    );
    let ik_err = compile(&over_ik, true).unwrap_err();
    assert!(
        ik_err.contains("lengths"),
        "expected IK joint budget rejection, got {ik_err}"
    );

    let over_nav = r#"
node AdvancedSimScene {
    view-3d {
        navMesh3d big {
            width: 200.0
            depth: 200.0
            cell_size: 0.2
        }
    }
}
"#;
    let nav_err = compile(over_nav, true).unwrap_err();
    assert!(
        nav_err.contains("cell_size"),
        "expected navmesh cell budget rejection, got {nav_err}"
    );
}
