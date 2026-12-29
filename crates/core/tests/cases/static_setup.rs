//! A package setup is part of the root initialization, not a second, host-side
//! handler. Static watch bodies use checked entries in declaration order.
use ace_core::source::{
    age_h0::LegacyWidgetAlias,
    age_package::{compile_static_age_package_events, PackageEventChecked},
    packages::{PackageModuleInput, PACKAGES_CAPABILITY},
};

fn compile(source: &str) -> Result<PackageEventChecked, String> {
    compile_units(&[("app", source)])
}

fn compile_units(units: &[(&str, &str)]) -> Result<PackageEventChecked, String> {
    let inputs = units.iter().map(|&(id, source)| PackageModuleInput {
        package: "app".into(), version: "1.0.0".into(), id: id.into(),
        source: source.into(), provider: None,
    }).collect::<Vec<_>>();
    compile_static_age_package_events(
        &inputs, "app::app", LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()], Some("App"),
    )
    .map(|(root, _)| root)
    .map_err(|diagnostics| diagnostics.into_iter().map(|d| {
        format!("{} {}", d.code, d.message)
    }).collect::<Vec<_>>().join("\n"))
}

const APP: &str = r#"widget App {
    model {
        var count int = 0
        var copied int = 0
    }
    setup {
        let seed = 5
        .count = seed + 1
    }
    msg Msg { Increment }
    on {
        .Increment -> { .count = .count + 1 }
    }
    watch {
        .count.immediate -> { .copied = .count + 1 }
        .copied -> { .copied = .copied }
    }
    view { text "native" }
}
"#;

#[test]
fn static_setup_and_watch_entries_keep_user_init_unique() {
    for source in [APP.to_owned(), APP.replace(
        "    on {", "    on {\n        .Init -> { .count = .count + 10 }"
    )] {
        let package = compile(&source).expect("valid native setup");
        let names: Vec<_> = package.handlers.iter().map(|h| h.msg.as_str()).collect();
        assert_eq!(names.iter().filter(|&&n| n == "Init").count(), 1);
        assert!(names.contains(&"Increment"));
        assert!(names.ends_with(&["AcWatch0", "AcWatch1"]));
    }
}

#[test]
fn static_setup_rejects_duplicate_and_ill_typed_bodies() {
    let duplicate = APP.replace("    setup {", "    setup { .count = 4 }\n    setup {");
    assert!(compile(&duplicate).err().unwrap().contains("source.age.setup-duplicate"));
    for invalid in [
        APP.replace("seed + 1", "true"),
        APP.replace(".copied = .count + 1", ".copied = true"),
    ] {
        assert!(compile(&invalid).is_err());
    }
}

#[test]
fn static_watch_cannot_shadow_an_authored_message() {
    let collision = APP.replace("msg Msg { Increment }", "msg Msg {\n Increment\n AcWatch0\n }");
    assert!(compile(&collision).err().unwrap().contains("AcWatch0"));
}

#[test]
fn static_watch_checks_qualified_store_calls_before_binding_finishes() {
    let store = r#"store Notes {
        msg { Set(int) }
        model { var value int = 0 }
        on { .Set(v int) -> { .value = v } }
    }
    "#;
    let app = format!("use notes: Notes\n{APP}")
        .replace(".count = seed + 1", ".count = seed + 1\n        Notes.Set(15)")
        .replace(".copied = .count + 1", "Notes.Set(.count)");
    let check = |source: &str| compile_units(&[("app", source), ("notes", store)]);
    let package = check(&app).expect("Store call from setup and watch");
    assert!(package.handlers.iter().any(|h| h.msg == "AcWatch0"));
    let indirect = app.replace("Notes.Set(.count)", ".Mirror()")
        .replace("msg Msg { Increment }", "msg Msg {\n Increment\n Mirror\n }")
        .replace("    on {", "    on {\n        .Mirror -> { Notes.Set(.count) }");
    check(&indirect).expect("a watch can call a same-widget handler using a Store");
    let bad = app.replace("Notes.Set(.count)", "Notes.Set()");
    assert!(check(&bad).err().unwrap().contains("passes 0 arg(s)"));
}

const OBSERVATION: &str = r#"
type Profile {
    name Str
    years int
}
widget App {
    msg { Rename, Change(Profile) }
    model {
        var user Profile = Profile { name: "Auto", years: 0 }
        var count int = 0
    }
    view { text "profile" }
    on {
        .Rename -> { .user = Profile { name: "Solarized", years: 3 } }
        .Change(p) -> { .user = p }
    }
}
"#;

fn observation_copies(source: &str) -> usize {
    let checked = compile(source).expect("valid record initialization and replacement");
    assert!(checked.handlers.iter().any(|handler| handler.msg == "Change"));
    checked.checked.bundle().modules.iter().map(|module| {
        module.bodies.iter()
            .filter(|body| module.defs[body.owner.0 as usize].id_text.ends_with("__age_state_0_user"))
            .flat_map(|body| &body.exprs)
            .filter(|expr| matches!(expr.kind, ace_core::hir::ExprKind::RecordClone { .. }))
            .count()
    }).sum()
}

#[test]
fn static_observation_materializes_only_resource_records() {
    assert_eq!(observation_copies(OBSERVATION), 1);
    let nested = OBSERVATION
        .replace("type Profile", "type Inner { text Str }\ntype Profile")
        .replace("name Str", "name Inner")
        .replace("name: \"Auto\"", "name: Inner { text: \"Auto\" }")
        .replace("name: \"Solarized\"", "name: Inner { text: \"Solarized\" }");
    // Only the observation is synthesized here. An authored assignment of
    // a nested resource record still needs the normal explicit transfer.
    let error = compile(&nested).err().expect("implicit nested assignment");
    assert!(error.contains("verify.resource-assign"), "{error}");
    assert_eq!(observation_copies(&nested.replace(".user = p }", ".user = p.clone() }")), 1);
    let plain = OBSERVATION
        .replace("name Str", "name int")
        .replace("\"Auto\"", "1")
        .replace("\"Solarized\"", "2");
    assert_eq!(observation_copies(&plain), 0);
    let reordered = OBSERVATION
        .replace("        var count int = 0\n", "")
        .replace("var user", "var count int = 0\n        var user");
    compile(&reordered).expect("a preceding scalar cannot affect record initialization");
}

#[test]
fn authored_returns_cannot_claim_synthetic_observation_ownership() {
    for name in ["user_return", "__age_state_0_fake"] {
        let source = format!("{OBSERVATION}\nfn {name}(value Profile) Profile {{ return value }}\n");
        let error = compile(&source).err().expect("implicit transfer must be rejected");
        assert!(error.contains("verify.ownership-required"), "{error}");
    }
    let error = compile(&OBSERVATION.replace("name Str", "name str")).err().unwrap();
    assert!(error.contains("verify.field-borrow"), "{error}");
}
