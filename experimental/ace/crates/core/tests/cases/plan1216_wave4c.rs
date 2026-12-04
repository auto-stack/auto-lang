//! PLAN-1216 Wave 4c: ace-core zero-grammar-hash fixes:
//! 1. A19 (`auto-blog`): flat `VT::Rec` local assigned to a field then read
//!    afterwards (`RecordClone` in `age_package` `Stmt::Assign`).
//! 2. A18 (`auto-reader`): `json.stringify(val, nil, 0)` 2/3-arg compact form.
//! 3. A05 (`auto-solitaire`): store internal `ComponentStmt::Send` (`St_*`)
//!    lowers to `STORE_CALL_MARKER` when `use_store_calls` (`> 12` handlers).
//! 4. A09 (`039-syslog`): `clipboard_set_text` registered in `WIDGET_HOST_OPS`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::widget_host_ops::WIDGET_HOST_CAPABILITY;

fn compile_pkg(units: Vec<PackageModuleInput>, caps: &[&str]) -> Result<(), String> {
    let cap_vec: Vec<String> = caps.iter().map(|s| (*s).to_string()).collect();
    compile_age_package(&units, "app::app", LegacyWidgetAlias::Accept, &cap_vec)
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

#[test]
fn plan1216_w4c_flat_record_assign_clones_in_age_package() {
    let lib_src = r#"pub type Item {
    title Str
    body Str
}

pub fn copy_and_read() Str {
    var current Item = Item { title: "", body: "" }
    var w Item = Item { title: "ok", body: "hello" }
    current = w
    return w.title + ":" + w.body + "|" + current.title
}
"#;
    let app_src = r#"use lib: copy_and_read

widget App {
    msg { Run }
    model { var out str = "" }
    view {
        col {
            text .out {}
            button "Run" (onclick: .Run) {}
        }
    }
    on {
        .Run -> {
            .out = copy_and_read()
        }
    }
}
"#;
    let units = vec![
        unit("app", "lib", lib_src),
        unit("app", "app", app_src),
    ];
    compile_pkg(units, &[PACKAGES_CAPABILITY])
        .expect("flat record assignment followed by field read should not trigger mir.use-after-move");
}

#[test]
fn plan1216_w4c_json_stringify_three_args_compiles() {
    let lib_src = r#"pub fn encode_two(s Str) Str {
    return json.stringify(s, nil)
}

pub fn encode_three(s Str) Str {
    return json.stringify(s, nil, 0)
}
"#;
    let app_src = r#"use libview: encode_two, encode_three

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = encode_two("a") + "|" + encode_three("b")
        }
    }
}
"#;
    compile_pkg(
        vec![unit("app", "libview", lib_src), unit("app", "app", app_src)],
        &[PACKAGES_CAPABILITY],
    )
    .expect("2-arg and 3-arg json.stringify(val, nil[, 0]) should compile cleanly");
}

#[test]
fn plan1216_w4c_store_internal_send_lowers_to_call_marker() {
    let mut store_msgs = Vec::new();
    let mut store_handlers = Vec::new();
    store_msgs.push("Helper(int)".to_string());
    store_handlers.push("        .Helper(v int) -> { .val = .val + v }".to_string());
    for i in 0..13 {
        store_msgs.push(format!("M{i}"));
        store_handlers.push(format!("        .M{i} -> {{ .Helper(1) }}"));
    }
    let store_src = format!(
        "store BigStore {{\n    msg {{ {} }}\n    model {{\n        var val int = 0\n    }}\n    on {{\n{}\n    }}\n}}\n",
        store_msgs.join(", "),
        store_handlers.join("\n")
    );
    let app_src = r#"use big_store: BigStore

widget App {
    msg { Trigger }
    model { var dummy int = 0 }
    view {
        col {
            text .store.val {}
            button "Go" (onclick: .Trigger) {}
        }
    }
    on {
        .Trigger -> {
            store.M0()
        }
    }
}
"#;
    let units = vec![
        unit("app", "big_store", &store_src),
        unit("app", "app", app_src),
    ];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    let product = compile_age_package(&units, "app::app", LegacyWidgetAlias::Accept, &caps)
        .expect("compile store with internal Send calls");
    let has_store_call = product
        .checked
        .bundle()
        .modules
        .iter()
        .flat_map(|m| m.bodies.iter())
        .any(|b| format!("{b:?}").contains("callee: DefId("));
    assert!(
        has_store_call,
        "expected compiled store handlers to emit a DefId Call for St_Helper when use_store_calls is active"
    );
}

#[test]
fn plan1216_w4c_clipboard_set_text_resolves_under_widget_host() {
    let app_src = r#"widget App {
    msg { Copy }
    model { var ok bool = false }
    view { col { text "hi" {} } }
    on {
        .Copy -> {
            .ok = clipboard_set_text("hello")
        }
    }
}
"#;
    compile_pkg(
        vec![unit("app", "app", app_src)],
        &[PACKAGES_CAPABILITY, WIDGET_HOST_CAPABILITY],
    )
    .expect("clipboard_set_text should resolve under widget.host/1");
}

fn compile_pkg_event(units: Vec<PackageModuleInput>, caps: &[&str]) -> Result<(), String> {
    let cap_vec: Vec<String> = caps.iter().map(|s| (*s).to_string()).collect();
    ace_core::source::age_package::compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &cap_vec,
        None,
        true,
    )
    .map(|_| ())
    .map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

#[test]
fn plan1225_try_store_call_preserves_widget_list_state_across_unwind() {
    let mut msgs = Vec::new();
    let mut handlers = Vec::new();
    for i in 0..14 {
        msgs.push(format!("M{i}"));
        handlers.push(format!("        .M{i} -> {{ .count = .count + {i} }}"));
    }
    let app_src = format!(
        r#"widget App {{
    msg {{
        Run,
        Helper,
        {msgs}
    }}
    model {{
        var count int = 0
        var photos List<Str> = []
        var err str = ""
    }}
    view {{
        col {{
            text .err {{}}
            button "Run" (onclick: .Run) {{}}
        }}
    }}
    on {{
        .Run -> {{
            try {{
                let parsed = json.parse("{{}}")
                if parsed.ok {{
                    .Helper()
                }}
            }} catch {{
                .err = "failed"
            }}
        }}
        .Helper -> {{
            .count = .count + 1
        }}
{handlers}
    }}
}}
"#,
        msgs = msgs.join(", "),
        handlers = handlers.join("\n"),
    );
    compile_pkg_event(
        vec![unit("app", "app", &app_src)],
        &[PACKAGES_CAPABILITY, "json.value/1"],
    )
    .expect("store_call inside try/catch should snapshot widget List state without mir.use-after-move");
}

#[test]
fn plan1225_user_local_moved_in_try_still_rejected() {
    let app_src = r#"type Item {
    name Str
    code int
}

widget App {
    msg { Run }
    model {
        var rows []Item = []
        var texts []Str = []
        var err str = ""
    }
    view {
        col {
            text .err {}
            button "Run" (onclick: .Run) {}
        }
    }
    on {
        .Run -> {
            try {
                .texts.push(.rows[0])
            } catch {
                .err = "failed"
            }
        }
    }
}
"#;
    let err = compile_pkg_event(
        vec![unit("app", "app", app_src)],
        &[PACKAGES_CAPABILITY],
    )
    .expect_err("implicit move of borrowed record view inside try must still be rejected");
    assert!(
        err.contains("source.move-required") || err.contains("source.view-escape"),
        "expected ownership error, got: {err}"
    );
}
