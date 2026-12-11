use ace_a2x_rust::{assemble_event_program_module, assemble_wave2_event_program_module};
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program_with_node;
use ace_core::source::age_package::w2::{raycast_args, with_event_words};
use ace_core::source::age_resources::{
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_PARTICLES_SKINNING, CAP_AGE3D_PROCEDURAL_INSTANCING,
    CAP_AGE3D_RAPIER_PHYSICS,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan178_wave2_packs_checked_raycast_types_without_changing_legacy_frames() {
    let start = std::time::Instant::now();
    let source = r#"
use std.age_math3d.Vec3
node Probe {
    msg {
        RaycastDown(bool, str, int, Vec3, Vec3, float)
        Pulse
    }
    model { var value float = 0.0 }
    on {
        .RaycastDown(hit bool, id str, index int, point Vec3, normal Vec3, distance float) -> {
            if hit && id == "target" && index == 0 && point.z > 0.49 && normal.z > 0.99 && distance > 5.49 {
                .value = math3d.smoothstep(0.0, 1.0, 0.5)
            }
        }
        .Pulse -> { .value = 1.0 }
    }
    view-3d {
        primitive3d indicator {
            kind: "box"
            pickable: true
            color: (.value, 0.5, 0.5)
        }
    }
}
"#;
    let caps = [
        PACKAGES_CAPABILITY,
        "ac.runtime.text.v1",
        CAP_AGE3D_INTERACTION_CAMERA,
        CAP_AGE3D_PARTICLES_SKINNING,
        CAP_AGE3D_RAPIER_PHYSICS,
        CAP_AGE3D_PROCEDURAL_INSTANCING,
    ]
    .map(str::to_owned);
    let sources = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }];
    let mut checked = compile_age_package_event_program_with_node(
        &sources,
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps,
        None,
        true,
        Some("Probe"),
    )
    .unwrap();
    let mut globals = checked
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked.cell_names.iter().enumerate() {
        if !globals.facts.iter().any(|fact| &fact.symbol == symbol) {
            globals.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked.fields[index].0.clone(),
                mutable: true,
            });
        }
    }
    checked.checked.set_module_globals(globals);
    let program = ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".into(),
        seed_def_id: "d___age_ev_seed".into(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    };
    let output = assemble_wave2_event_program_module(&program, "source", "input").unwrap();
    let pick = output
        .entries
        .iter()
        .find(|entry| entry.msg.as_deref() == Some("RaycastDown"))
        .unwrap_or_else(|| panic!("missing typed RaycastDown: {:?}", program.absent_handlers));
    assert_eq!(pick.symbol, format!("a2r.w2.call.{}.v1", pick.ordinal));
    assert_eq!(pick.params, ["i64", "i32"]);
    assert_eq!(
        pick.payload,
        ["bool", "str", "int", "float", "float", "float", "float", "float", "float", "float"]
    );
    assert!(output.lib_rs.contains("count != 11"));
    let unit = output
        .entries
        .iter()
        .find(|entry| entry.msg.as_deref() == Some("Pulse"))
        .unwrap();
    assert_eq!(unit.symbol, format!("a2r.call.{}.v1", unit.ordinal));
    assert!(unit.params.is_empty());
    assert!(assemble_event_program_module(&program, "source", "input").is_err());

    let name = "光";
    let args = raycast_args(true, name, -1, [-0.5, 1.0, 2.0], [0.0, 0.0, 1.0], 6.0);
    let frame = with_event_words("RaycastDown", &args, |words| words.to_vec()).unwrap();
    assert_eq!(
        frame,
        [
            1,
            name.as_ptr() as i64,
            3,
            -1,
            i64::from((-0.5f32).to_bits()),
            i64::from(1.0f32.to_bits()),
            i64::from(2.0f32.to_bits()),
            0,
            0,
            i64::from(1.0f32.to_bits()),
            i64::from(6.0f32.to_bits()),
        ]
    );
    assert!(with_event_words("RaycastDown", &args[..9], |_| ()).is_err());
    assert!(with_event_words("EmitBurst", &args[..2], |_| ()).is_err());
    println!("A2R Wave 2 frame {:.6}s", start.elapsed().as_secs_f64());
}
