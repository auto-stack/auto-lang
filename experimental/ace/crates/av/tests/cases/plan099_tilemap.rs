use ace_av::age_package::{observe_tilemap_rows, ExecLimits};
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::age_resources::CAP_AGE2D_TILEMAP;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE: &str = r#"use resources: grid
node MapDemo {
    model {
        var x int = 14
    }
    on Life.Tick {
        x = x + 1
    }
    view-2d {
        tilemap ground {
            asset: grid
            layer: 0
            camera_x: .x
        }
        tilemap foreground {
            asset: grid
            layer: 1
            order: 4
            camera_x: .x
        }
    }
}
"#;

#[test]
fn tilemap_camera_is_read_from_the_scheduled_av_instance() {
    let input = |id: &str, source: &str| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    };
    let compiled = compile_age_package_with_scenario(
        &[
            input("main", SOURCE),
            input(
                "resources",
                "let grid = map2d.load(\"assets/level.json\")\n",
            ),
        ],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE2D_TILEMAP.into()],
        &ComponentScenario {
            instances: 2,
            ops: vec![
                ScenarioOp::Tick { instance: 0 },
                ScenarioOp::Tick { instance: 1 },
                ScenarioOp::Tick { instance: 0 },
            ],
        },
    )
    .expect("checked source");
    let limits = ExecLimits::default();
    let first = observe_tilemap_rows(&compiled, 0, 0, &limits).expect("instance zero");
    let second = observe_tilemap_rows(&compiled, 0, 1, &limits).expect("instance one");
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
    assert_eq!(
        first.iter().map(|row| row.camera_x).collect::<Vec<_>>(),
        [16, 16]
    );
    assert_eq!(
        second.iter().map(|row| row.camera_x).collect::<Vec<_>>(),
        [15, 15]
    );
    assert_eq!((first[1].layer, first[1].order), (1, 4));
    assert_eq!(first[0].asset_module, "app::resources");
    assert_eq!(first[0].asset_name, "grid");
    assert_eq!(first[0].path, "assets/level.json");
}
