//! PLAN-1216 Wave 4g (`ace-core`): `.to_int()` in `age_package` helper modules
//! lowers to `i32` (`__std_text_to_int`) in `i32`-expecting contexts while
//! preserving `?int` (`Option<int>`) for `.unwrap_or(...)`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4g_age_package_helper_to_int_returns_i32() {
    let lib_src = r#"type ParseState { seq int }

pub fn take_int(v int) int {
    return v + 1
}

pub fn parse_opened(raw Str) int {
    let x int = raw.to_int()
    var opened int = 0
    opened = raw.to_int()
    let empty_n int = "".to_int()
    let kept int = raw.to_int().unwrap_or(0)
    let named = ParseState { seq: raw.to_int() }
    let positional = ParseState(raw.to_int())
    return take_int(opened) + x + empty_n + kept + named.seq + positional.seq
}
"#;
    let app_src = r#"use libview: parse_opened

widget App {
    msg { Run }
    model { var out int = 0 }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = parse_opened("42")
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
    .expect("age_package helper `.to_int()` should resolve to i32 in i32 contexts while keeping Option for unwrap_or");
}
