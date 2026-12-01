use ace_av::age_package::observe_scene_asset_rows;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package, AgePackageCompilation};
use ace_core::source::age_resources::CAP_AGE3D_SCENE_ASSET;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const RESOURCES: &str = "let room = scene3d.load(\"assets/room.gltf\")\n";
const MAIN: &str = r#"use resources: room
node AssetDemo {
    view-3d {
        model3d left {
            asset: room
            instance: "left"
        }
        model3d right {
            asset: room
            instance: "right"
            position: (2.0, -1.0, 0.5)
        }
    }
}
"#;

fn compile(
    source: &str,
    resources: &str,
    grant: bool,
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let module = |id: &str, source: &str| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    };
    let mut caps = vec![PACKAGES_CAPABILITY.into()];
    if grant {
        caps.push(CAP_AGE3D_SCENE_ASSET.into());
    }
    compile_age_package(
        &[module("main", source), module("resources", resources)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
    )
}

#[test]
fn checked_rows_keep_source_labels_and_execute_independent_av_offsets() {
    let compiled = compile(MAIN, RESOURCES, true).unwrap();
    let rows = observe_scene_asset_rows(&compiled, 0).unwrap();
    assert_eq!(rows.len(), 2);
    for (row, name, position) in [
        (&rows[0], "left", [0.0, 0.0, 0.0]),
        (&rows[1], "right", [2.0, -1.0, 0.5]),
    ] {
        assert_eq!((row.name.as_str(), row.instance.as_str()), (name, name));
        assert_eq!(row.asset_module, "app::resources");
        assert_eq!(row.asset_name, "room");
        assert_eq!(row.path, "assets/room.gltf");
        assert_eq!(
            MAIN.get(row.instance_span.start..row.instance_span.end),
            Some(format!("\"{name}\"").as_str())
        );
        assert_eq!(
            RESOURCES.get(row.path_span.start..row.path_span.end),
            Some("\"assets/room.gltf\"")
        );
        assert_eq!(row.position, position);
    }
    let moved = MAIN.replace("2.0, -1.0", "3.0, -1.0");
    let compiled = compile(&moved, RESOURCES, true).unwrap();
    let rows = observe_scene_asset_rows(&compiled, 0).unwrap();
    assert_eq!(rows[0].position, [0.0, 0.0, 0.0]);
    assert_eq!(rows[1].position, [3.0, -1.0, 0.5]);
}

#[test]
fn wrong_resource_missing_grant_or_projection_errors_do_not_produce_rows() {
    for (source, resources, code, spelling) in [
        (
            MAIN.to_owned(),
            "let room = model3d.glb(\"old.glb\")\n",
            "source.age.scene-resource-type",
            "asset: room",
        ),
        (
            MAIN.replace("view-3d", "view-2d"),
            RESOURCES,
            "source.age.scene-asset-exit",
            "model3d",
        ),
        (
            MAIN.replace("instance: \"left\"", "instance: 1"),
            RESOURCES,
            "source.age.scene-asset-instance",
            "1",
        ),
        (
            MAIN.replace("2.0, -1.0, 0.5", "2.0, -1.0"),
            RESOURCES,
            "source.age.scene-asset-position",
            "(2.0, -1.0)",
        ),
    ] {
        let errors = compile(&source, resources, true).unwrap_err();
        let diagnostic = errors
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("{errors:?}"));
        assert_eq!(
            source.get(diagnostic.span.start..diagnostic.span.end),
            Some(spelling)
        );
    }
    assert!(compile(MAIN, RESOURCES, false).is_err());
}
