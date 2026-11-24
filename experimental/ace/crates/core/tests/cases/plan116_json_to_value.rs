//! PLAN-116（U05 020 真语料）：VM 方言的 `json.to_value(x)`。
//!
//! 020 `player_store.at` 的扫描处理写的是
//!
//! ```text
//! let data = json.to_value(Http.get_json("/api/media/scan"))
//! .playlist = data.entries ?? []
//! ```
//!
//! VM 的 `Http.get_json` 给的是响应对象，要经 `json.to_value` 带进 json 值域再读
//! 成员；030 写的是 `let data = Http.get_json(…)`（受检面 117 已接通的形）。受检面
//! 的 `Http.get_json` 结果本来就在 json 值域（`VT::Dyn`），所以 `json.to_value` 在
//! 这里就是"把值带进 json 值域"——与既有 `coerce_dynamic(·, Dyn)` 同一件事，值已在
//! 域内时是恒等。不新增原语或符号。
//!
//! 边界（负控）：只收一个值实参；元数不对具名拒，未知动词仍是封闭集拒绝。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

/// 入口 live 根（1 实例、widget 运行时）——020 走的正是这条装载路径。
fn compile(source: &str) -> Result<(), String> {
    compile_age_package_widget_runtime(&[input(source)], "app::main", LegacyWidgetAlias::Accept, &caps())
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

fn widget(value_expr: &str) -> String {
    format!(
        "widget App {{\n\
        \x20   msg {{ Init }}\n\
        \x20   model {{ var count int = 0 }}\n\
        \x20   view {{ text .count {{ }} }}\n\
        \x20   on {{\n\
        \x20       .Init -> {{\n\
        \x20           try {{\n\
        \x20               let data = {value_expr}\n\
        \x20               .count = 1\n\
        \x20           }} catch {{\n\
        \x20               .count = -1\n\
        \x20           }}\n\
        \x20       }}\n\
        \x20   }}\n\
        }}\n"
    )
}

#[test]
fn p116_json_to_value_admits_a_json_domain_value() {
    // 020 的原形：`json.to_value` 包着 `Http.get_json`。
    compile(&widget("json.to_value(Http.get_json(\"http://127.0.0.1:1/api/media/scan\"))"))
        .unwrap_or_else(|e| panic!("`json.to_value(Http.get_json(…))` must compile: {e}"));
}

#[test]
fn p116_json_to_value_brings_other_values_into_the_domain() {
    // 值还不在 json 值域时走既有入域（与 stringify 实参同一条 coerce）。
    for (name, value) in [
        ("int", "json.to_value(7)"),
        ("text", "json.to_value(\"7\")"),
        ("dynamic read", "json.to_value(json.parse(\"{}\"))"),
    ] {
        compile(&widget(value)).unwrap_or_else(|e| panic!("{name}: must compile: {e}"));
    }
}

#[test]
fn p116_json_to_value_keeps_the_named_boundaries() {
    // 元数：只收一个值实参。
    for bad in ["json.to_value()", "json.to_value(1, 2)"] {
        let refused = compile(&widget(bad))
            .err()
            .unwrap_or_else(|| panic!("`{bad}` must stay refused"));
        assert!(
            refused.contains("source.json-argument"),
            "`{bad}`: expected the argument refusal, got {refused}"
        );
    }
    // 未知动词：封闭集照旧。
    let refused = compile(&widget("json.bogus(1)"))
        .err()
        .expect("an unknown json verb must stay refused");
    assert!(
        refused.contains("source.json-unsupported"),
        "expected the closed-set refusal, got {refused}"
    );
}
