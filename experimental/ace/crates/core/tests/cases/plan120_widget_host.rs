//! PLAN-120（U06 041）永久回归：受检控件内建（`widget.editor/1`、
//! `widget.host/1`）的源面准入。
//!
//! 判据：AGE 包两个编译入口接受 `code_editor_*` 与 `fs.*` / `File.*` /
//! `console_*` 等已登记内建；未登记函数仍具名拒绝（既有 `unknown function`），
//! 已登记内建的参数个数/类型不匹配给 `source.widget-host-argument`。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_widget_runtime, AgePackageCompilation};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const BODY: &str = r#"    model { var text str = "" }
    msg { Load }
    view { col { button (text: "Go") { onclick: .Load } } }
    on {
        .Load -> {
            code_editor_set_text("t1", "hello")
            .text = code_editor_text("t1")
            var lines = code_editor_cursor_line("t1") + code_editor_cursor_col("t1")
            var sel = code_editor_selection_len("t1")
            code_editor_select_all("t1")
            code_editor_undo("t1")
            code_editor_redo("t1")
            code_editor_copy("t1")
            code_editor_cut("t1")
            code_editor_paste("t1")
            code_editor_fold_toggle("t1", 2)
            var folded = code_editor_fold_hidden_count("t1")
            console_log("hello")
            .text = console_lines()
            console_clear()
            var exists = File.exists(".env")
            var body = File.read_text(".env")
            File.write_text("out.txt", body)
            var env = Env.get("AUTO_PROJECT_DIR")
            var tree = fs.tree(env, 2)
            var joined = fs.join(env, "src")
            Process.exit(0)
        }
    }
}
"#;

fn app(body: &str) -> String {
    format!("widget App {{\n{body}")
}

fn compile(src: &str) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
    )
}

fn scenario_compile(src: &str) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    ace_core::source::age_package::compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        &ComponentScenario { instances: 1, ops: Vec::new() },
    )
}

fn codes(diagnostics: &[ace_core::atom_text::Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|d| d.code.as_str()).collect()
}

#[test]
fn p120_editor_and_host_builtins_are_admitted_in_both_entries() {
    let src = app(BODY);
    compile(&src).unwrap_or_else(|ds| panic!("widget host builtins must compile: {:?}", codes(&ds)));
    scenario_compile(&src)
        .unwrap_or_else(|ds| panic!("scenario entry admits the same builtins: {:?}", codes(&ds)));
}

#[test]
fn p120_unknown_function_is_still_named_rejected() {
    let src = app(BODY).replace("code_editor_text(\"t1\")", "code_editor_bogus(\"t1\")");
    let diagnostics = compile(&src).expect_err("an unregistered function must be rejected");
    let joined = diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined.contains("code_editor_bogus"),
        "the rejection must name the function, got:\n{joined}"
    );
}

#[test]
fn p120_widget_host_arity_mismatch_is_named_rejected() {
    let src = app(BODY).replace("code_editor_text(\"t1\")", "code_editor_text()");
    let diagnostics = compile(&src).expect_err("zero-argument code_editor_text must be rejected");
    assert!(
        codes(&diagnostics).contains(&"source.widget-host-argument"),
        "expected source.widget-host-argument, got {:?}",
        codes(&diagnostics)
    );
}

#[test]
fn p120_widget_host_type_mismatch_is_named_rejected() {
    let src = app(BODY).replace("code_editor_fold_toggle(\"t1\", 2)", "code_editor_fold_toggle(2, 2)");
    let diagnostics = compile(&src).expect_err("an int editor key must be rejected");
    assert!(
        codes(&diagnostics).contains(&"source.widget-host-argument"),
        "expected source.widget-host-argument, got {:?}",
        codes(&diagnostics)
    );
}

#[test]
fn p120_a_shadowing_local_still_wins_over_the_host_catalog() {
    // 局部 `File` 遮蔽时不抢名：走普通方法解析（具名源诊断，不是宿主参数诊断）。
    let src = app(BODY).replace(
        "var exists = File.exists(\".env\")",
        "var File = 1\n            var exists = File.exists(\".env\")",
    );
    let diagnostics = compile(&src).expect_err("a shadowed receiver is not the host builtin");
    assert!(
        !codes(&diagnostics).contains(&"source.widget-host-argument"),
        "the shadowed form must fall back to ordinary resolution, got {:?}",
        codes(&diagnostics)
    );
}
