//! PLAN-1216 Wave 4f (`ace-core`): direct `str.find(sub)` in `i32` comparisons
//! and `i32` assignments lowers to `__ace_text_find` returning `i32`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4f_direct_text_find_in_i32_comparison_and_assign() {
    let lib_src = r#"pub fn probe_find(s Str, sub Str) int {
    var idx int = -1
    idx = s.find(sub)
    if s.find(sub) >= 0 && s.find("missing") < 0 {
        return idx
    }
    return -1
}
"#;
    let app_src = r#"use libview: probe_find

widget App {
    msg { Run }
    model { var out int = -1 }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = probe_find("hello world", "world")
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
    .expect("direct str.find(sub) should lower to i32 in comparisons and i32 assignments");
}
