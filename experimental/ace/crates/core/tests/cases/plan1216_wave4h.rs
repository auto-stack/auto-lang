//! PLAN-1216 Wave 4h (`ace-core`): `Time.now_ms()` resolves as a checked
//! widget host builtin returning `i32`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4h_time_now_ms_compiles_in_age_package() {
    let app_src = r#"widget App {
    msg { Tick }
    model {
        var now int = 0
        var active bool = false
    }
    view {
        col {
            text .now {}
        }
    }
    on {
        .Tick -> {
            .now = Time.now_ms()
            if .now > 0 {
                .active = true
            }
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: app_src.into(),
        provider: None,
    }];
    compile_age_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("Time.now_ms() should resolve in age_package");
}
