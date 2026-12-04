//! PLAN-1216 Wave 4d (`ace-core`): unannotated mutable `var entry = null`
//! widens to `VT::Dyn` in `age_package` so later dynamic reassignment and
//! field reads compile cleanly.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4d_mutable_null_local_widens_to_dyn_in_age_package() {
    let lib_src = r#"pub fn find_cover(raw Str) Str {
    let parsed = json.parse(raw)
    var books List = [parsed]
    var entry = null
    for e in books {
        if "" + e.id == "b1" {
            entry = e
        }
    }
    var cov Str = ""
    if entry != null {
        cov = "" + entry.cover
    }
    return cov
}
"#;
    let app_src = r#"use libview: find_cover

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = find_cover("{\"id\":\"b1\",\"cover\":\"c1.png\"}")
        }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "libview".into(),
            source: lib_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app_src.into(),
            provider: None,
        },
    ];
    compile_age_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("var entry = null reassigned to json element should compile in age_package");
}
