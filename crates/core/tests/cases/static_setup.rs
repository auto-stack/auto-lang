//! A package setup is part of the root initialization, not a second, host-side
//! handler. Static watch bodies use checked entries in declaration order.
use ace_core::source::{
    age_h0::LegacyWidgetAlias,
    age_package::{compile_static_age_package_events, PackageEventChecked},
    packages::{PackageModuleInput, PACKAGES_CAPABILITY},
};

fn compile(source: &str) -> Result<PackageEventChecked, String> {
    let inputs = [PackageModuleInput {
        package: "app".into(), version: "1.0.0".into(), id: "app".into(),
        source: source.into(), provider: None,
    }];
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
