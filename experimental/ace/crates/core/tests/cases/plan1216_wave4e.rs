//! PLAN-1216 Wave 4e (`ace-core`): `VT::Dyn` coerces into scalar/text
//! (`Str`, `str`, `bool`, `int`, `float`) at `age_package` let/assign/return/arg
//! boundaries.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4e_dyn_coerces_to_scalar_and_text_in_age_package() {
    let lib_src = r#"pub fn take_text(s Str) Str {
    return s + ""
}

pub fn ret_text(raw Str) Str {
    let parsed = json.parse(raw)
    return parsed.name
}

pub fn exercise_all(raw Str) Str {
    let parsed = json.parse(raw)
    var s str = parsed.name
    var b bool = parsed.flag
    var n int = parsed.count
    s = parsed.alt
    let from_arg Str = take_text(parsed.name)
    let from_ret Str = ret_text(raw)
    if b && n > 0 {
        return s + ":" + from_arg + ":" + from_ret
    }
    return ""
}
"#;
    let app_src = r#"use libview: exercise_all

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = exercise_all("{\"name\":\"a\",\"alt\":\"b\",\"flag\":true,\"count\":2}")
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
    .expect("Dyn should coerce into Str/str/bool/int across let/assign/arg/return in age_package");
}
