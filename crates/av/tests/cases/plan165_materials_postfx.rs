use ace_av::age_package::{observe_lighting_env, ExecLimits};
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::age_resources::{
    CAP_AGE3D_LIGHTING_ENV, CAP_AGE3D_MATERIALS_POSTFX, CAP_AGE3D_PROCEDURAL_INSTANCING,
};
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

fn compile_postfx(src: &str) -> ace_core::source::age_package::AgePackageCompilation {
    compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
            CAP_AGE3D_MATERIALS_POSTFX.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("valid materials-postfx module compiles cleanly")
}

#[test]
fn plan165_av_observes_material_maps_blending_postfx_and_reactive_updates() {
    let src = r#"node PostFxDemo {
    msg { Toggle }
    model {
        var fade float = 0.65
        var bump float = 1.4
        var glow float = 0.85
        var use_bloom bool = true
        var is_trans bool = true
    }
    on {
        .Toggle -> {
            .fade = 0.25
            .bump = 0.3
            .glow = 1.8
            .use_bloom = false
            .is_trans = false
        }
    }
    view-3d {
        postfx3d post {
            tonemapping: "aces"
            exposure: 1.25
            bloom_enabled: .use_bloom
            bloom_threshold: 0.75
            bloom_strength: .glow
            bloom_radius: 0.6
        }
        directionalLight sun {
            direction: (0.4, 0.8, 0.5)
            color: (1.0, 0.96, 0.9)
            energy: 1.8
        }
        primitive3d panel {
            kind: "plane"
            width: 2.0
            depth: 2.0
            position: (0.0, 0.0, 0.0)
            color: (0.9, 0.8, 0.7)
            metallic: 0.2
            roughness: 0.4
            opacity: .fade
            transparent: .is_trans
            blending: "normal"
            normal_scale: .bump
            albedo_map: "assets/albedo.png"
            normal_map: "assets/normal.png"
            roughness_map: "assets/rough.png"
            metallic_map: "assets/metal.png"
            emissive_map: "assets/emissive.png"
        }
    }
}
"#;
    let compiled = compile_postfx(src);
    let obs = observe_lighting_env(&compiled, 0, 0, None, &ExecLimits::default())
        .unwrap()
        .expect("observed postfx scene");
    let post = obs.postfx.expect("postfx3d");
    assert_eq!(post.tonemapping, "aces");
    assert!((post.exposure - 1.25).abs() < 0.0001);
    assert!(post.bloom_enabled);
    assert!((post.bloom_strength - 0.85).abs() < 0.0001);

    let prim = &obs.procedural.expect("procedural").primitives[0];
    assert!((prim.opacity - 0.65).abs() < 0.0001);
    assert!(prim.transparent);
    assert_eq!(prim.blending, "normal");
    assert!((prim.normal_scale - 1.4).abs() < 0.0001);
    assert_eq!(prim.albedo_map.as_deref(), Some("assets/albedo.png"));
    assert_eq!(prim.normal_map.as_deref(), Some("assets/normal.png"));
    assert_eq!(prim.roughness_map.as_deref(), Some("assets/rough.png"));
    assert_eq!(prim.metallic_map.as_deref(), Some("assets/metal.png"));
    assert_eq!(prim.emissive_map.as_deref(), Some("assets/emissive.png"));

    // Sending Toggle updates opacity, transparent, normal_scale, bloom_enabled, bloom_strength
    let toggled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
            CAP_AGE3D_MATERIALS_POSTFX.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send {
                instance: 0,
                msg: "Toggle".into(),
            }],
        },
    )
    .unwrap();
    let obs2 = observe_lighting_env(&toggled, 0, 0, None, &ExecLimits::default())
        .unwrap()
        .unwrap();
    let post2 = obs2.postfx.unwrap();
    assert!(!post2.bloom_enabled);
    assert!((post2.bloom_strength - 1.8).abs() < 0.0001);
    let prim2 = &obs2.procedural.unwrap().primitives[0];
    assert!((prim2.opacity - 0.25).abs() < 0.0001);
    assert!(!prim2.transparent);
    assert!((prim2.normal_scale - 0.3).abs() < 0.0001);
}

#[test]
fn plan165_negative_controls_capability_budget_enum_and_domains() {
    // 1. Missing capability
    let src_post = r#"node NoCap {
    view-3d {
        postfx3d p {
            tonemapping: "agx"
        }
    }
}
"#;
    let err = compile_age_package_with_scenario(
        &[input("main", src_post)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE3D_LIGHTING_ENV.into()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err.iter().any(|d| d.code == "source.age.postfx-capability"),
        "expected postfx-capability, got: {err:?}"
    );

    // 2. Two postfx3d rows -> budget exceeded
    let err_budget = compile_age_package_with_scenario(
        &[input(
            "main",
            r#"node TwoPost {
    view-3d {
        postfx3d p1 { tonemapping: "aces" }
        postfx3d p2 { tonemapping: "agx" }
    }
}
"#,
        )],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[
            PACKAGES_CAPABILITY.into(),
            CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
            CAP_AGE3D_LIGHTING_ENV.into(),
            CAP_AGE3D_MATERIALS_POSTFX.into(),
        ],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(
        err_budget.iter().any(|d| d.code == "source.age.postfx-budget"),
        "expected postfx-budget, got: {err_budget:?}"
    );

    // 3. Invalid blending / tonemapping / empty map literal
    for bad_src in [
        "node BadBlend {\n    view-3d {\n        primitive3d b {\n            kind: \"box\"\n            blending: \"subtractive\"\n        }\n    }\n}\n",
        "node BadTone {\n    view-3d {\n        postfx3d p {\n            tonemapping: \"filmic2\"\n        }\n    }\n}\n",
        "node EmptyMap {\n    view-3d {\n        primitive3d b {\n            kind: \"box\"\n            normal_map: \"  \"\n        }\n    }\n}\n",
    ] {
        let e = compile_age_package_with_scenario(
            &[input("main", bad_src)],
            "app::main",
            LegacyWidgetAlias::Reject,
            &[
                PACKAGES_CAPABILITY.into(),
                CAP_AGE3D_PROCEDURAL_INSTANCING.into(),
                CAP_AGE3D_LIGHTING_ENV.into(),
                CAP_AGE3D_MATERIALS_POSTFX.into(),
            ],
            &ComponentScenario {
                instances: 1,
                ops: Vec::new(),
            },
        )
        .unwrap_err();
        assert!(
            e.iter().any(|d| d.code == "source.age.postfx-value"),
            "expected postfx-value, got: {e:?}"
        );
    }

    // 4. AV domain bounds (opacity > 1.0, bloom_threshold < 0.0)
    for domain_src in [
        "node BadOpacity {\n    view-3d {\n        primitive3d b {\n            kind: \"box\"\n            opacity: 1.5\n        }\n    }\n}\n",
        "node BadThresh {\n    view-3d {\n        postfx3d p {\n            bloom_threshold: -0.2\n        }\n    }\n}\n",
    ] {
        let c = compile_postfx(domain_src);
        let e = observe_lighting_env(&c, 0, 0, None, &ExecLimits::default()).unwrap_err();
        assert!(e.contains("source.age.postfx-domain"), "got: {e}");
    }
}
