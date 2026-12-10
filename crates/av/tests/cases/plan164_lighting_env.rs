use ace_av::age_package::{observe_lighting_env, ExecLimits};
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::age_resources::{CAP_AGE3D_LIGHTING_ENV, CAP_AGE3D_PROCEDURAL_INSTANCING};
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

fn compile_lighting_env(src: &str) -> ace_core::source::age_package::AgePackageCompilation {
    compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("valid lighting-env module compiles cleanly")
}

#[test]
fn plan164_av_observes_lights_sky_env_fog_camera_and_pbr_attrs() {
    let src = r#"node LitEnvDemo {
    msg { Toggle }
    model {
        var sun_y float = 0.6
        var metal float = 0.85
    }
    on {
        .Toggle -> {
            .sun_y = 0.1
            .metal = 0.25
        }
    }
    view-3d {
        camera3d cam {
            eye: (0.0, 5.0, 12.0)
            target: (0.0, 0.5, 0.0)
            fov: 50.0
        }
        hemisphereLight hemi {
            sky_color: (0.6, 0.8, 1.0)
            ground_color: (0.2, 0.15, 0.1)
            energy: 0.9
        }
        directionalLight sun {
            direction: (0.4, .sun_y, 0.7)
            color: (1.0, 0.95, 0.85)
            energy: 2.0
        }
        pointLight orb {
            position: (-2.0, 2.5, 1.0)
            color: (1.0, 0.3, 0.1)
            energy: 4.5
            distance: 10.0
            decay: 2.0
        }
        spotLight beam {
            position: (2.0, 5.0, 2.0)
            target: (0.0, 0.0, 0.0)
            color: (0.3, 0.9, 1.0)
            energy: 6.0
            distance: 14.0
            decay: 1.5
            angle: 0.45
            penumbra: 0.25
        }
        sky3d sky {
            sun_direction: (0.3, .sun_y, -0.8)
            turbidity: 4.0
            rayleigh: 2.0
            mie_coefficient: 0.005
            mie_directional_g: 0.8
            exposure: 0.55
        }
        envLight ibl {
            kind: "studio"
            intensity: 1.25
        }
        fog3d fog {
            mode: "height"
            color: (0.5, 0.65, 0.8)
            density: 0.08
            height_min: -1.0
            height_max: 3.5
        }
        primitive3d sphere_hero {
            kind: "sphere"
            radius: 1.0
            position: (0.0, 0.0, 0.0)
            color: (0.9, 0.8, 0.7)
            metallic: .metal
            roughness: 0.15
            emissive: (0.05, 0.0, 0.0)
        }
    }
}
"#;
    let compiled = compile_lighting_env(src);
    let obs = observe_lighting_env(&compiled, 0, 0, None, &ExecLimits::default())
        .unwrap()
        .expect("observed lighting-env scene");
    let cam = obs.camera.expect("camera3d");
    assert_eq!(cam.eye, [0.0, 5.0, 12.0]);
    assert_eq!(cam.fov, 50.0);
    let hemi = obs.hemisphere.expect("hemisphere");
    assert!((hemi.energy - 0.9).abs() < 0.0001);
    assert_eq!(obs.directionals.len(), 1);
    assert!((obs.directionals[0].direction[1] - 0.6).abs() < 0.0001);
    assert_eq!(obs.points.len(), 1);
    assert_eq!(obs.spots.len(), 1);
    assert!((obs.spots[0].penumbra - 0.25).abs() < 0.0001);
    let sky = obs.sky.expect("sky");
    assert!((sky.sun_direction[1] - 0.6).abs() < 0.0001);
    let env = obs.env.expect("envLight");
    assert_eq!(env.kind, "studio");
    let fog = obs.fog.expect("fog3d");
    assert_eq!(fog.mode, "height");
    let prim = &obs.procedural.expect("procedural").primitives[0];
    assert!((prim.metallic - 0.85).abs() < 0.0001);
    assert!((prim.roughness - 0.15).abs() < 0.0001);
    assert_eq!(prim.emissive, [0.05, 0.0, 0.0]);

    // Sending Toggle updates model-bound directional sun_y, sky sun_direction, and primitive metallic
    let toggled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send {
                instance: 0,
                msg: "Toggle".into(),
            }],
        },
    )
    .expect("Toggle scenario compiles");
    let obs2 = observe_lighting_env(&toggled, 0, 0, None, &ExecLimits::default())
        .unwrap()
        .unwrap();
    assert!((obs2.directionals[0].direction[1] - 0.1).abs() < 0.0001);
    assert!((obs2.sky.unwrap().sun_direction[1] - 0.1).abs() < 0.0001);
    assert!((obs2.procedural.unwrap().primitives[0].metallic - 0.25).abs() < 0.0001);
}

#[test]
fn plan164_negative_controls_capability_budgets_and_domains() {
    // 1. Lighting row without CAP_AGE3D_LIGHTING_ENV fails capability check
    let missing_cap = r#"node NoCap {
    view-3d {
        sky3d sky {
            sun_direction: (0.0, 1.0, 0.0)
        }
    }
}
"#;
    let err = compile_age_package_with_scenario(
        &[input("main", missing_cap)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE3D_PROCEDURAL_INSTANCING.into()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err.iter().any(|d| d.code == "source.age.lighting-capability"),
        "{err:?}"
    );

    // 2. metallic on primitive3d without CAP_AGE3D_LIGHTING_ENV fails capability check
    let missing_pbr_cap = r#"node NoPbrCap {
    view-3d {
        primitive3d ball {
            kind: "sphere"
            metallic: 0.9
        }
    }
}
"#;
    let err_m = compile_age_package_with_scenario(
        &[input("main", missing_pbr_cap)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE3D_PROCEDURAL_INSTANCING.into()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err_m.iter().any(|d| d.code == "source.age.lighting-capability"),
        "{err_m:?}"
    );

    // 3. Invalid fog3d.mode rejected at frontdoor
    let bad_fog = r#"node BadFog {
    view-3d {
        fog3d f {
            mode: "volumetric"
        }
    }
}
"#;
    let err_fog = compile_age_package_with_scenario(
        &[input("main", bad_fog)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err_fog.iter().any(|d| d.code == "source.age.lighting-value"),
        "{err_fog:?}"
    );

    // 4. Budget: > 8 spotLights rejected
    let mut nine_spots = String::from("node TooManySpots {\n    view-3d {\n");
    for i in 0..9 {
        nine_spots.push_str(&format!(
            "        spotLight s{i} {{\n            position: (0.0, 4.0, 0.0)\n        }}\n"
        ));
    }
    nine_spots.push_str("    }\n}\n");
    let err_spot = compile_age_package_with_scenario(
        &[input("main", &nine_spots)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err_spot.iter().any(|d| d.code == "source.age.lighting-budget"),
        "{err_spot:?}"
    );

    // 5. Runtime domain check: roughness out of [0.04, 1.0] rejected in observe_lighting_env
    let bad_rough = compile_lighting_env(
        r#"node BadRough {
    view-3d {
        primitive3d s {
            kind: "sphere"
            roughness: 0.01
        }
    }
}
"#,
    );
    let dom_err = observe_lighting_env(&bad_rough, 0, 0, None, &ExecLimits::default()).unwrap_err();
    assert!(dom_err.contains("lighting-domain"), "{dom_err}");
}
