//! PLAN-1103: the AGE package lane really produces resource values, scene
//! reads and host-identity bridges (no rustc; the explicit product lane runs
//! the compiled module).

use ace_a2x_rust::assemble_event_program_module;
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::age_resources::{CAP_AGE2D_RESOURCE, CAP_AGE3D_RESOURCE};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const RESOURCES_2D: &str = "let m = material2d.color(0.2, 0.3, 0.9, 0.5)\n";
const MAIN_2D: &str = r#"use resources: m
node Main {
    view-2d {
        shape2d q {
            kind: quad
            position: (0.0, 0.0)
            size: (10.0, 10.0)
            material: resources.m
        }
    }
}
"#;
const RESOURCES_3D: &str = "let model = model3d.glb(\"badge.glb\")\n";
const MAIN_3D: &str = r#"use resources: model
node Main {
    view-3d {
        model3d badge {
            model: resources.model
            position: (0.0, 0.6, 0.0)
        }
    }
}
"#;

fn units(entry_source: &str, resources: &str) -> Vec<PackageModuleInput> {
    vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: entry_source.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "resources".into(),
            source: resources.into(),
            provider: None,
        },
    ]
}

fn assemble(units: &[PackageModuleInput], caps: &[&str]) -> ComponentEventProgram {
    let caps: Vec<String> = caps.iter().map(|cap| cap.to_string()).collect();
    let checked = compile_age_package_event_program(
        units,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        None,
        true,
    )
    .expect("AGE package compiles");
    ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    }
}

#[test]
fn p1103_material_resource_lowers_to_a_record_and_exports_scene_rgba() {
    let program = assemble(
        &units(MAIN_2D, RESOURCES_2D),
        &[PACKAGES_CAPABILITY, CAP_AGE2D_RESOURCE],
    );
    let module =
        assemble_event_program_module(&program, "source", "input").expect("A2R module assembles");
    assert_eq!(module.scene_reads.len(), 4, "one scene read per RGBA axis");
    for (ordinal, read) in module.scene_reads.iter().enumerate() {
        assert_eq!(read.row, "app::resources::m");
        assert_eq!(read.attr, "material2d.rgba");
        assert_eq!(read.axis, Some(ordinal as u32));
        assert_eq!(read.kind, "f32");
        assert_eq!(read.symbol, format!("a2r.scene.{ordinal}.v1"));
    }
    assert!(module.cells.is_empty(), "a static scene has no model cells");
    assert!(
        module.lib_rs.contains("RecMaterial2D { f_r: a2x_lit_f32")
            && module.lib_rs.contains("f_g: a2x_lit_f32(1050253722)?"),
        "the authored material components are generated as a record value"
    );
    assert!(
        module.lib_rs.contains("a2r.scene.3.v1"),
        "the last RGBA axis is exported"
    );
}

#[test]
fn p1103_model_resource_uses_the_host_identity_bridge() {
    let program = assemble(
        &units(MAIN_3D, RESOURCES_3D),
        &[PACKAGES_CAPABILITY, CAP_AGE3D_RESOURCE],
    );
    let module =
        assemble_event_program_module(&program, "source", "input").expect("A2R module assembles");
    assert!(module.scene_reads.is_empty());
    assert!(
        module
            .lib_rs
            .contains("pub fn a2r_age_model3d_glb(path: &str) -> A2xResult<RecModel3D>"),
        "the module declares the typed GLB bridge for its own port record"
    );
    assert!(
        module
            .lib_rs
            .contains("a2r_host_asset_identity(\"age.model3d.glb.v1\", path)"),
        "the bridge resolves the service by symbol through the bound host table"
    );
    assert!(
        module
            .lib_rs
            .contains("RecModel3D { f_sha256, f_byte_length }"),
        "the host identity becomes the checked port record"
    );
}

const PORT_SRC: &str = "pub fn probe() int {\n    let q Sweep2D = query2d.sweep(1, true, 0.5, 0.0)\n    return q.node\n}\n\nfn main() int {\n    return probe()\n}\n";

#[test]
fn p1103_gfx_host_lane_emits_service_call_and_port_record() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_rust::{lower_program, print_program};
    use ace_core::source::age_package::compile_age_package;
    use ace_core::source::age_resources::CAP_AGE2D_QUERY;
    let caps = [PACKAGES_CAPABILITY.to_string(), CAP_AGE2D_QUERY.to_string()];
    let compiled = compile_age_package(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: PORT_SRC.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
    )
    .expect("AGE package compiles");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    let program = lower_program(&view, "main").expect("host lane lowers");
    let lib_rs = print_program(&program);
    assert!(
        lib_rs.contains("a2x_age_host_call(\"age.query2d.sweep.v1\""),
        "the host-lane service call is emitted with its stable symbol"
    );
    assert!(
        lib_rs.contains("f_node: a2x_age_host_i32"),
        "the port result is built from the host result words"
    );
}
