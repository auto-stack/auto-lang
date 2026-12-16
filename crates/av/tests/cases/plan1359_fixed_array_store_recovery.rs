//! PLAN-1359 (T-04a, V-04): End-to-end routed Store recovery for fixed-length
//! `[N]T` model fields across independent `WidgetProgram` sessions.

use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::{
    live_session::{WidgetProgram, WidgetStoreOwner},
    ExecLimits, WidgetViewItem,
};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

#[test]
fn fixed_array_store_recovers_across_routed_sessions_and_rolls_back_on_error() {
    let page = r#"
use grid: Grid
widget Page {
    msg {
        Write(int, int)
        Sync
    }
    on {
        .Write(i int, v int) -> {
            store.Set(i, v)
        }
        .Sync -> {
            store.Observe()
        }
    }
    view { text f"${.store.obs}" {} }
}
"#;
    let store = r#"
store Grid {
    model {
        var cells [3]int = [10, 20, 30]
        var obs int = 0
    }
    msg {
        Set(int, int)
        Observe
    }
    on {
        .Set(i int, v int) -> {
            .cells[i] = v
        }
        .Observe -> {
            .obs = .cells[0] * 100000 + .cells[1] * 1000 + .cells[2] * 10 + .cells.len()
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", page), input("grid", store)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .expect("fixed-length store compiles cleanly");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let owner = WidgetStoreOwner::default();
    let open = |gen_id| {
        let session = program.link_routed(gen_id, 0, &owner, "i0").unwrap();
        session
            .start_routed(&limits, || session.view(&limits))
            .unwrap();
        session
    };
    let a = open(1);
    let b = open(2);

    // 1. Session A updates element 1 cleanly; session B installs the recovered
    // `[3]int` state and recomputes `.obs` directly from `.cells`.
    a.routed_transaction(&limits, || {
        a.dispatch(
            "Write",
            &[ComponentFieldValue::Int(1), ComponentFieldValue::Int(99)],
            &limits,
        )
    })
    .unwrap();
    b.routed_transaction(&limits, || b.dispatch("Sync", &[], &limits))
        .unwrap();
    assert_eq!(
        b.routed_transaction(&limits, || b.view(&limits)).unwrap(),
        [WidgetViewItem::Text("1099303".into())]
    );

    // 2. Out-of-bounds element write fails transaction after an earlier write
    // in the same transaction; Store keeps `[10, 99, 30]` and B stays untouched.
    let oob_err = a
        .routed_transaction(&limits, || {
            a.dispatch(
                "Write",
                &[ComponentFieldValue::Int(0), ComponentFieldValue::Int(77)],
                &limits,
            )?;
            a.dispatch(
                "Write",
                &[ComponentFieldValue::Int(9), ComponentFieldValue::Int(1)],
                &limits,
            )
        })
        .unwrap_err();
    assert!(!oob_err.is_empty());
    b.routed_transaction(&limits, || b.dispatch("Sync", &[], &limits))
        .unwrap();
    assert_eq!(
        b.routed_transaction(&limits, || b.view(&limits)).unwrap(),
        [WidgetViewItem::Text("1099303".into())]
    );

    // 3. Subsequent valid element write commits cleanly onto the preserved array.
    a.routed_transaction(&limits, || {
        a.dispatch(
            "Write",
            &[ComponentFieldValue::Int(2), ComponentFieldValue::Int(55)],
            &limits,
        )
    })
    .unwrap();
    b.routed_transaction(&limits, || b.dispatch("Sync", &[], &limits))
        .unwrap();
    assert_eq!(
        b.routed_transaction(&limits, || b.view(&limits)).unwrap(),
        [WidgetViewItem::Text("1099553".into())]
    );
}

#[test]
fn fixed_array_store_rejects_resize_methods_at_compile_time() {
    let page = r#"
use grid: Grid
widget Page {
    msg { Grow }
    on { .Grow -> { store.Bad() } }
    view { text "ok" {} }
}
"#;
    let store = r#"
store Grid {
    model { var cells [3]int = [1, 2, 3] }
    msg { Bad }
    on { .Bad -> { .cells.push(4) } }
}
"#;
    let err = compile_age_package_widget_runtime(
        &[input("app", page), input("grid", store)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .unwrap_err();
    assert_eq!(err[0].code, "source.array-size", "{err:?}");
}
