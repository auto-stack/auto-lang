//! PLAN-120（U06 041）V-09 的 **Node 面**：受检 TS 侧的控件内建。
//!
//! 判据（与 AV 面 `av/tests/cases/plan120_widget_host.rs` 同一组 oracle）：
//! ① `code_editor_set_text` 之后 `code_editor_text` 读到同一条宿主状态（宿主
//! 是唯一状态源）；② 全选后 `code_editor_selection_len` 等于文本长度；
//! ③ 撤销后文本回到上一版；④ 没有注入宿主时 fail-closed（具名 trap，不静默
//! 成功）；⑤ 发射面：受检包 handler 的 TS 片段里三个内建都走
//! `a2x_widget_host_call("auto.widget.editor.*")`。
//!
//! Node 用真实引擎（同 `ts_runtime_and_provider.rs` 的 `find_node`）。
use std::path::PathBuf;
use std::process::Command;

use ace_a2x_core::SemanticView;
use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn find_node() -> String {
    if let Ok(p) = std::env::var("A2TS_NODE") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["node", "node.exe"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: node not found on PATH and A2TS_NODE not set");
}

fn scratch_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/a2ts-unit")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run_node(dir: &PathBuf, name: &str, script: &str) -> (bool, String) {
    let file = dir.join(name);
    std::fs::write(&file, script).unwrap();
    let out = Command::new(find_node()).arg(&file).output().unwrap();
    (
        out.status.success(),
        format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The host stub in JS mirrors the AV test's `FakeWidgetHost`: one text, one
/// selection, an undo history. `globalThis.__a2xWidgetHost` is the injection
/// point the runtime dispatches through.
const HOST_STUB: &str = r#"
const editor = { text: '', history: [], selection: 0, folds: 0 };
editor.set_text = (key, value) => { editor.history.push(editor.text); editor.text = value; return true; };
editor.text_of = key => editor.text;
editor.select_all = key => { editor.selection = editor.text.length; return true; };
editor.selection_len = key => editor.selection;
editor.undo = key => {
  if (!editor.history.length) return false;
  editor.text = editor.history.pop();
  editor.selection = editor.text.length;
  return true;
};
editor.cursor_line = key => 1;
editor.cursor_col = key => 1;
globalThis.__a2xWidgetHost = {
  code_editor_set_text: editor.set_text,
  code_editor_text: editor.text_of,
  code_editor_select_all: editor.select_all,
  code_editor_selection_len: editor.selection_len,
  code_editor_undo: editor.undo,
  code_editor_cursor_line: editor.cursor_line,
  code_editor_cursor_col: editor.cursor_col,
};
"#;

#[test]
fn p120_checked_ts_editor_builtins_drive_one_host_editor() {
    let dir = scratch_dir("widget-host-editor");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\n{}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        HOST_STUB,
        r#"
// ① set → read: the host is the only state source.
a2x_widget_host_call('auto.widget.editor.set-text.v1', 't1', 'hello');
assert.equal(a2x_widget_host_call('auto.widget.editor.text.v1', 't1'), 'hello');
// ② select all → selection length equals the text length.
a2x_widget_host_call('auto.widget.editor.select-all.v1', 't1');
assert.equal(a2x_widget_host_call('auto.widget.editor.selection-len.v1', 't1'), 5);
// ③ undo restores the previous text.
a2x_widget_host_call('auto.widget.editor.undo.v1', 't1');
assert.equal(a2x_widget_host_call('auto.widget.editor.text.v1', 't1'), '');
console.log('ok');
"#
    );
    let (ok, out) = run_node(&dir, "editor.mjs", &script);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ok, "the checked TS editor builtins must drive one host: {out}");
}

#[test]
fn p120_checked_ts_editor_builtin_without_a_host_fails_closed() {
    let dir = scratch_dir("widget-host-missing");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        r#"
assert.throws(
  () => a2x_widget_host_call('auto.widget.editor.text.v1', 't1'),
  error => error instanceof A2xTrap && error.code === 'Internal'
    && String(error.detail).includes('provider is unavailable'),
);
console.log('ok');
"#
    );
    let (ok, out) = run_node(&dir, "missing.mjs", &script);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ok, "a missing host must fail closed: {out}");
}

/// ⑤ 发射面：受检包 handler 的 TS 片段把三个编辑器内建都发射成
/// `a2x_widget_host_call("auto.widget.editor.…")`（不是普通函数调用）。
#[test]
fn p120_checked_package_handler_fragment_emits_widget_host_calls() {
    let source = "widget Editor {\n\
        model { var text str = \"\" }\n\
        msg { Load }\n\
        view { col { button (text: \"Go\") { onclick: .Load } } }\n\
        on {\n\
            .Load -> {\n\
                var wrote bool = code_editor_set_text(\"t1\", \"hello\")\n\
                .text = code_editor_text(\"t1\")\n\
                var selected bool = code_editor_select_all(\"t1\")\n\
                var len = code_editor_selection_len(\"t1\")\n\
                var undone bool = code_editor_undo(\"t1\")\n\
            }\n\
        }\n\
    }\n";
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: source.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .unwrap_or_else(|ds| {
        panic!(
            "the minimal editor widget must compile: {:?}",
            ds.iter().map(|d| (&d.code, &d.message)).collect::<Vec<_>>()
        )
    });
    let view = SemanticView::from_checked_age_package(&compiled.checked)
        .expect("the checked package exposes a semantic view");
    let context = FragmentProgramContext::from_view(&view);
    let handler = view
        .functions()
        .iter()
        .find(|function| function.source_name.contains("handler"))
        .expect("the widget handler is a checked function");
    let code = emit_widget_function_body_fragment(&view, handler, &context)
        .expect("the handler body lowers to a widget fragment");
    let text = code.text.join("\n");
    for symbol in [
        "auto.widget.editor.set-text.v1",
        "auto.widget.editor.text.v1",
        "auto.widget.editor.select-all.v1",
        "auto.widget.editor.selection-len.v1",
        "auto.widget.editor.undo.v1",
    ] {
        assert!(
            text.contains(&format!("a2x_widget_host_call({symbol:?}")),
            "the fragment must call the host for `{symbol}`:\n{}",
            text
        );
    }
}

#[test]
fn p154_text_scan_trim_and_object_get_without_json_cap_work_in_widget_fragments() {
    let source = r#"
widget Demo {
    msg { Run }
    model {
        rows List = [{ label: "  alpha  ", val: 10 }]
        out str = ""
    }
    on {
        .Run -> {
            for r in .rows {
                var t str = f"${r.label}"
                .out = t.trim()
            }
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: source.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("widget with ObjectCtor/ObjectGet and .trim() compiles");
    let view = SemanticView::from_checked_age_package(&compiled.checked)
        .expect("semantic view");
    let context = FragmentProgramContext::from_view(&view);
    let handler = view
        .functions()
        .iter()
        .find(|f| f.source_name.contains("handler"))
        .expect("handler function");
    let code = emit_widget_function_body_fragment(&view, handler, &context)
        .expect("widget handler lowers without json.value/1 capability");
    let text = code.text.join("\n");
    assert!(
        text.contains("a2x_str_trim("),
        "expected a2x_str_trim in lowered fragment, got:\n{text}"
    );
    assert!(
        !text.contains("a2x_mark_b("),
        ".trim() must not mislower to a2x_mark_b:\n{text}"
    );
    assert!(
        text.contains("a2x_obj_get("),
        "expected a2x_obj_get in lowered fragment, got:\n{text}"
    );
}

#[test]
fn p154_text_scan_runtime_helpers_execute_in_node() {
    let dir = scratch_dir("p154-text-scan");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        r#"
const raw = a2x_str_lit("  Hello 中  ");
const trimmed = a2x_str_trim(raw);
assert.equal(a2x_str_utf8(trimmed), "Hello 中");
assert.equal(a2x_str_trim_len(raw), 7);
const upper = a2x_str_upper(trimmed);
assert.equal(a2x_str_utf8(upper), "HELLO 中");
a2x_str_free(trimmed);
a2x_str_free(upper);
"#
    );
    let (ok, output) = run_node(&dir, "text_scan.mjs", &script);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ok, "node text scan test failed:\n{output}");
}

#[test]
fn p154_widget_http_post_lowers_cleanly() {
    let source = r#"
widget Demo {
    msg { Send }
    model {
        out str = ""
    }
    on {
        .Send -> {
            .out = Http.post("/api/v1/test", "{}")
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: source.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("widget with Http.post compiles");
    let view = SemanticView::from_checked_age_package(&compiled.checked)
        .expect("semantic view");
    let context = FragmentProgramContext::from_view(&view);
    let handler = view
        .functions()
        .iter()
        .find(|f| f.source_name.contains("handler"))
        .expect("handler function");
    let code = emit_widget_function_body_fragment(&view, handler, &context)
        .expect("Http.post lowers cleanly");
    let text = code.text.join("\n");
    assert!(
        text.contains("yield { url: a2x_str_utf8("),
        "expected suspending yield for Http.post, got:\n{text}"
    );
}
