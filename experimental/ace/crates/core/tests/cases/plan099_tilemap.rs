use ace_core::atom_text::Diagnostic;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package, compile_age_package_event_program, AgePackageCompilation,
    AgeResourceTarget, AgeSceneElement, AgeTileMapCamera, AgeTileMapProjection,
};
use ace_core::source::age_resources::{CAP_AGE2D_TILEMAP, TILE_MAP_LOAD_SYMBOL, TILE_MAP_PORT};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const RESOURCE: &str = "let grid = map2d.load(\"assets/level.json\")\n";
const MAP: &str = r#"use resources: grid
node MapDemo {
    model {
        var x int = 15
    }
    on Life.Tick {
        x = x + 1
    }
    view-2d {
        tilemap ground {
            asset: grid
            layer: 0
            order: -2
            camera_x: .x
        }
        tilemap overlay {
            asset: grid
            layer: 1
            camera_x: -1
        }
    }
}
"#;

fn compile(source: &str, resource: &str) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    compile_age_package(
        &inputs(source, resource),
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE2D_TILEMAP.into()],
    )
}

fn inputs(source: &str, resource: &str) -> [PackageModuleInput; 2] {
    [("main", source), ("resources", resource)].map(|(id, source)| PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    })
}

#[test]
fn tilemap_event_program_keeps_lifecycle_and_author_message_distinct() {
    let source = MAP.replace(
        "    on Life.Tick {",
        "    msg { Life_Tick }\n    on Life_Tick {\n        x = 0\n    }\n    on Life.Tick {",
    );
    let program = compile_age_package_event_program(
        &inputs(&source, RESOURCE),
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.into(), CAP_AGE2D_TILEMAP.into()],
        None,
        true,
    )
    .expect("both handlers must bind in the event program");
    assert!(program.absent_handlers.is_empty());
    let dotted = program
        .handlers
        .iter()
        .find(|h| h.msg == "Life.Tick")
        .unwrap();
    let plain = program
        .handlers
        .iter()
        .find(|h| h.msg == "Life_Tick")
        .unwrap();
    assert!(!dotted.def_id.contains('.'));
    assert_eq!(plain.def_id, "d___age_ev_on_Life_Tick");
    assert_ne!(dotted.def_id, plain.def_id);
}

#[test]
fn checked_rows_keep_resource_origin_layer_order_and_signed_camera() {
    let out = compile(MAP, RESOURCE).expect("two tilemap layers are checked");
    let resource = &out.description.resources[0];
    assert_eq!(resource.op, TILE_MAP_LOAD_SYMBOL);
    assert_eq!(resource.port, TILE_MAP_PORT);
    assert_eq!(resource.symbol.as_deref(), Some("assets/level.json"));
    let component = &out.description.components[0];
    assert_eq!(
        component.scene[0].element,
        AgeSceneElement::TileMap(AgeTileMapProjection {
            layer: 0,
            order: -2,
            camera_x: AgeTileMapCamera::ModelField("x".into()),
        })
    );
    assert_eq!(
        component.scene[1].element,
        AgeSceneElement::TileMap(AgeTileMapProjection {
            layer: 1,
            order: 0,
            camera_x: AgeTileMapCamera::Constant(-1),
        })
    );
    assert_eq!(component.resource_refs.len(), 2);
    for entry in &component.resource_refs {
        assert_eq!(
            entry.target,
            AgeResourceTarget::Resource {
                module: "app::resources".into(),
                name: "grid".into(),
                port: TILE_MAP_PORT.into(),
            }
        );
    }
}

#[test]
fn wrong_resource_port_and_removed_binding_are_rejected() {
    let invalid = compile(MAP, "let grid = mesh2d.quad(2.0, 3.0)\n").unwrap_err();
    assert!(
        invalid
            .iter()
            .any(|d| d.code == "source.age.scene-resource-type"),
        "{invalid:?}"
    );
    let missing = MAP.replace("            asset: grid\n", "");
    let invalid = compile(&missing, RESOURCE).unwrap_err();
    assert!(
        invalid.iter().any(|d| d.code == "source.age.tilemap-attr"),
        "{invalid:?}"
    );
}

#[test]
fn layer_camera_and_exit_reject_at_the_original_source() {
    for (source, code, spelling) in [
        (
            MAP.replace("layer: 0", "layer: 2"),
            "source.age.tilemap-layer",
            "2",
        ),
        (
            MAP.replace("camera_x: .x", "camera_x: .missing"),
            "source.age.tilemap-camera",
            ".missing",
        ),
        (
            MAP.replace("view-2d", "view-3d"),
            "source.age.tilemap-exit",
            "tilemap",
        ),
    ] {
        let diagnostics = compile(&source, RESOURCE).unwrap_err();
        let d = diagnostics
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("{diagnostics:?}"));
        assert_eq!(&source[d.span.start..d.span.end], spelling);
    }
}
