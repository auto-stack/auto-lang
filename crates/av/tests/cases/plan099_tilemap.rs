use ace_av::age_package::{observe_tilemap_rows, project_tilemap_rows, ExecLimits};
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

    let projected = project_tilemap_rows(&compiled.description, 0, |field| {
        assert_eq!(field, "x");
        Ok(-17)
    })
    .expect("read camera through the supplied instance");
    assert_eq!(
        projected,
        first
            .into_iter()
            .map(|row| ace_av::age_package::ObservedTileMapRow {
                camera_x: -17,
                ..row
            })
            .collect::<Vec<_>>()
    );
    assert!(project_tilemap_rows(&compiled.description, 0, |_| Err(
        "guest camera unavailable".into()
    ))
    .unwrap_err()
    .contains("source.age.tilemap-binding @"));
}

#[test]
fn tile_index_arrays_keep_255_256_and_257_elements_in_av() {
    let source = |len: usize, entry: &str| {
        let cells = std::iter::once("11")
            .chain(std::iter::repeat_n("0", len - 2))
            .chain(std::iter::once("203"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "fn {entry}() int {{\n    let cells List<int> = [{cells}]\n    return cells.len() * 100000 + cells.get(0) * 1000 + cells.get(cells.len() - 1)\n}}\n"
        )
    };
    let entries = [(255, "tile_short"), (256, "tile_exact"), (257, "tile_long")];
    let mut main = SOURCE.to_owned();
    for (len, entry) in entries {
        main.push_str(&source(len, entry));
    }
    let input = |id: &str, source: &str| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    };
    let compiled = compile_age_package_with_scenario(
        &[
            input("main", &main),
            input(
                "resources",
                "let grid = map2d.load(\"assets/level.json\")\n",
            ),
        ],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE2D_TILEMAP.into()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("checked map and arrays");
    let limits = ExecLimits::default();
    let rows = observe_tilemap_rows(&compiled, 0, 0, &limits).expect("map still works with arrays");
    assert_eq!(rows[0].camera_x, 14);
    for (len, entry) in entries {
        let symbol = compiled
            .symbol_of_in("app::main", entry)
            .expect("checked array export");
        let lowered = ace_lowering::lower_checked_age_package(
            &compiled.checked,
            &format!("d_{symbol}"),
            0x981,
        )
        .expect("lower the checked array in its AGE package");
        ace_av_core::mir_verify::verify_mir(&lowered).expect("verified MIR");
        let bytes = ace_av_core::abc::encode_abc(&lowered)
            .expect("ABI encode")
            .to_flat();
        let decoded = ace_av_core::abc::decode_abc(&bytes).expect("ABI decode");
        let admitted =
            ace_av_core::abc_verify::verify_abc(decoded, &lowered.owner).expect("AV admission");
        let (outcome, _) =
            ace_av_core::av::execute(&admitted, &limits, &ace_av_core::av::CancelFlag::new(false));
        let ace_av_core::contract::ExecOutcome::Success { value, .. } = outcome else {
            panic!("array read failed: {outcome:?}");
        };
        assert_eq!(
            value,
            ace_av_core::contract::Value::I32(len as i32 * 100_000 + 11_203)
        );
    }
}
