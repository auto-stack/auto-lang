//! PLAN-976 T-02 permanent integration tests: the emitted script runtime
//! executed by the REAL node engine (representation contracts, traps, ports,
//! budget, entry-driver observation protocol), plus provider-level identity,
//! fragment-layer, legacy-emitter-ban and manifest-tamper checks.
//!
//! Every expected value below is an INDEPENDENT Auto-semantics oracle
//! (hand-computed, never derived from the implementation): `-7 / 2 == -3`
//! truncates toward zero, `A中😀` is 3 scalars / 8 UTF-8 bytes, `2^64-1`
//! survives a u64 round trip that a JS `number` cannot carry, etc.

use std::path::PathBuf;
use std::process::Command;

use ace_a2x_core::{Family, TargetProvider};
use ace_a2x_ts::lower::mentions_legacy_emitter;
use ace_a2x_ts::{
    default_stdlib_port_catalog, runtime_body_sha256, runtime_export_names, script_runtime_body,
    verify_script_fileset_manifest, JavaScriptTargetProvider, ParamDirection, ScriptLang,
    TypeScriptTargetProvider, A2TS_RUNTIME_VERSION, BACKEND_VERSION, JS_BACKEND, JS_RECIPE,
    JS_STANDARD, TS_BACKEND, TS_PRODUCER, TS_RT_FILESET_SCHEMA, TS_SCALAR_FILESET_SCHEMA,
    TS_STANDARD,
};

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

#[test]
fn scoped_widget_runtime_releases_text_without_disturbing_other_mounts() {
    let script = format!(r#"
import assert from 'node:assert/strict';
function mount() {{
{}
return {{
  text: value => a2x_str_to_owned(a2x_str_lit(value)),
  read: a2x_str_utf8,
  keep: a2x_widget_keep_models,
  snapshot: a2x_rt_snapshot,
}};
}}
const sentinel = {{}};
globalThis.__a2ts_rt = sentinel;
const first = mount(), second = mount();
assert.equal(globalThis.__a2ts_rt, sentinel);
const retained = first.text('first'), transient = first.text('transient');
const independent = second.text('second');
first.keep([{{ list: {{ items: [retained, retained] }} }}]);
assert.equal(first.snapshot().live_strs.length, 1);
assert.equal(first.snapshot().double_free_count, 0);
assert.throws(() => first.read(transient), error => error.code === 'ResourceClosed');
assert.equal(first.read(retained), 'first');
first.keep([]);
assert.equal(first.snapshot().live_strs.length, 0);
assert.equal(second.read(independent), 'second');
second.keep([]);
assert.equal(second.snapshot().live_strs.length, 0);
"#, ace_a2x_ts::script_widget_runtime_body());
    let dir = scratch_dir("widget_runtime_scope");
    let file = dir.join("widget.mjs");
    std::fs::write(&file, script).unwrap();
    let result = Command::new(find_node()).arg(&file).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn suspended_widget_step_keeps_text_across_another_frame() {
    let dir = scratch_dir("widget-http-step");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        r#"
const retained = new Set();
function* scan() {
  const text = a2x_str_to_owned(a2x_str_lit('扫描'));
  try {
    a2x_bill(11);
    const bytes = yield '/api/photos/scan';
    return a2x_str_concat(text, bytes);
  } finally {
    a2x_str_free(text);
  }
}
const source = { rows: a2x_list_new(), title: a2x_str_to_owned(a2x_str_lit('before')) };
a2x_list_push(source.rows, a2x_obj_new([['n', a2x_dyn_pack(1, 'i32')]]));
const staged = a2x_widget_copy_state(source);
a2x_obj_set(a2x_list_get(staged.rows, 0), a2x_str_lit('n'), a2x_dyn_pack(2, 'i32'));
assert.equal(a2x_dyn_take(a2x_obj_get(a2x_list_get(source.rows, 0), a2x_str_lit('n')), 'i32'), 1);
const generator = scan();
assert.deepEqual(a2x_widget_step(retained, () => generator.next()), {
  value: '/api/photos/scan', done: false,
});
assert.equal(retained.size, 1);
const budget = a2x_widget_work_budget();
a2x_widget_begin_frame();
a2x_widget_keep_models([source, staged, [...retained]]);
assert.equal(a2x_rt_snapshot().live_strs.length, 3);
a2x_widget_begin_frame(budget);
assert.equal(a2x_widget_work_budget(), budget);
const step = a2x_widget_step(retained, () => generator.next(a2x_str_lit('完成')));
assert.equal(step.done, true);
assert.equal(a2x_str_utf8(step.value), '扫描完成');
a2x_widget_keep_models([]);
assert.deepEqual(a2x_rt_snapshot().live_strs, []);
const cancelled = scan();
assert.equal(a2x_widget_step(new Set(), () => cancelled.next()).done, false);
assert.equal(cancelled.return().done, true);
assert.deepEqual(a2x_rt_snapshot().live_strs, []);
"#
    );
    std::fs::write(dir.join("driver.mjs"), script).unwrap();
    let output = Command::new(find_node())
        .arg("driver.mjs")
        .current_dir(dir)
        .output()
        .expect("run suspended widget lifetime test");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn checked_widget_json_preserves_value_types_and_rejects_bad_inputs() {
    let dir = scratch_dir("widget-json-values");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        r#"
const text = a2x_str_lit;
const parse = input => a2x_json_parse(text(input));
const get = (object, key) => a2x_obj_get(object, text(key));
const errorCode = code => error => error instanceof A2xTrap && error.code === code;
const source = parse('{"10":-2,"2":1.5,"__proto__":{"title":"图\\ud83d\\ude00"},"key":1,"key":2,"rows":[17,18],"none":null}');
assert.equal(a2x_dyn_take(get(source, 'key'), 'i32'), 1);
assert.equal(a2x_dyn_take(get(source, '2'), 'f64'), 1.5);
assert.equal(a2x_dyn_take(parse('1.0'), 'f64'), 1);
assert.throws(() => a2x_dyn_take(parse('1.0'), 'i32'), errorCode('DynTypeMismatch'));
assert.equal(a2x_str_utf8(a2x_dyn_take(get(get(source, '__proto__'), 'title'), 'Str')), '图😀');
assert.equal(a2x_dyn_is_nil(get(source, 'none')), true);
assert.equal(a2x_json_has_key(source, text('none')), true);
assert.equal(a2x_json_has_key(source, text('missing')), false);
assert.equal(a2x_json_has_key(source, text('__proto__')), true);
assert.equal(a2x_json_has_key(parse('[null]'), text('0')), false);
assert.equal(a2x_dyn_is_nil(parse('false')), false);
assert.equal(a2x_dyn_eq(parse('"图😀"'), parse('"图\\ud83d\\ude00"')), true);
assert.equal(a2x_dyn_eq(parse('"图😀"'), parse('"😀图"')), false);
assert.equal(a2x_dyn_eq(parse('7'), parse('7')), true);
assert.equal(a2x_dyn_eq(parse('7'), parse('8')), false);
assert.throws(() => a2x_dyn_eq(parse('"7"'), parse('7')), errorCode('DynTypeMismatch'));
assert.throws(() => get(source, 'missing'), errorCode('ObjectMissing'));
const rows = a2x_dyn_take(get(source, 'rows'), ['list', 'i32']);
assert.deepEqual(rows.items, [17, 18]);
a2x_list_set(rows, 0, 19);
assert.equal(a2x_dyn_take(a2x_obj_get(get(source, 'rows'), 0), 'i32'), 17);
a2x_obj_set(source, text('none'), a2x_dyn_pack(false, 'bool'));
assert.equal(a2x_str_utf8(a2x_json_stringify(source)),
  '{"10":-2,"2":1.5,"__proto__":{"title":"图😀"},"key":1,"key":2,"rows":[17,18],"none":false}');
for (const invalid of ['[1,]', '{"x":}', '{"x":null}garbage', '0x1']) {
  assert.throws(() => parse(invalid), errorCode('Fail'));
}
assert.throws(() => parse('['.repeat(257) + '0' + ']'.repeat(257)), errorCode('Budget'));
assert.throws(() => parse(' '.repeat(1 << 20) + '0'), errorCode('Budget'));
a2x_widget_keep_models([]);
assert.deepEqual(a2x_rt_snapshot().live_strs, []);
"#
    );
    std::fs::write(dir.join("driver.mjs"), script).unwrap();
    let output = Command::new(find_node())
        .arg("driver.mjs")
        .current_dir(dir)
        .output()
        .expect("run widget JSON on Node");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_uuid_uses_the_script_host_and_returns_owned_text() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};
    use ace_core::source::age_component::{state_fn_name_at, ComponentScenario, ScenarioOp};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(), version: "1.0.0".into(), id: "main".into(), provider: None,
            source: include_str!("../../av/tests/fixtures/age_widget_uuid_122.at").into(),
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Generate".into() }],
        },
    ).expect("check widget UUID for the script target");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let state = state_fn_name_at(0, 0, "token");
    let symbol = compiled.symbol_of_in("app::main", &state).unwrap();
    let function = view.functions().iter().find(|function| function.source_name == symbol).unwrap();
    let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&format!("\nfunction generate() {{\n{}\n}}\n", body.text.join("\n")));
    script.push_str(r#"
import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
globalThis.crypto ??= webcrypto;
const first = a2x_str_utf8(generate());
const second = a2x_str_utf8(generate());
assert.match(first, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
assert.notEqual(first, second);
"#);
    let dir = scratch_dir("widget-uuid");
    let entry = dir.join("uuid.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_collection_reads_keep_input_and_return_owned_text() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::seed::{decode_coll_seed, encode_coll_seed, render_coll_seed_helpers};
    use ace_a2x_ts::{emit_widget_function_body_fragment, ts_fn_name, FragmentProgramContext};
    use ace_core::source::age_component::{state_fn_name_at, ComponentScenario, ScenarioOp};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: concat!(include_str!("../../av/tests/fixtures/age_collection_values_122.at"), r#"
type StoredRow {
    title Str
}

fn own_rows() List<StoredRow> {
    var rows List<StoredRow> = []
    let original = StoredRow { title: "entry" }
    rows.push(original)
    return rows
}

fn select_text(empty bool) Str {
    let text Str = "Rust"
    let selected = if empty { "" } else { text }
    return selected
}
"#).into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Run".into() }],
        },
    ).expect("check collection value boundaries for the script target");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let seed = decode_coll_seed(&encode_coll_seed(&view).unwrap()).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&render_coll_seed_helpers(&seed, false));
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    let mut emit = |source_name: &str| {
        let symbol = compiled.symbol_of_in("app::main", source_name).unwrap();
        let function = view.functions().iter()
            .find(|function| function.source_name == symbol).unwrap();
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        let params = body.locals.iter().filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str()).collect::<Vec<_>>().join(", ");
        let name = ts_fn_name(&symbol);
        script.push_str(&format!("function {name}({params}) {{\n{}\n}}\n", body.text.join("\n")));
        name
    };
    emit("word_is");
    emit("rank");
    emit("pick");
    let owned_rows = emit("own_rows");
    let select = emit("select_text");
    let matches = emit(&state_fn_name_at(0, 0, "matches"));
    let first = emit(&state_fn_name_at(0, 0, "first"));
    let second = emit(&state_fn_name_at(0, 0, "second"));
    script.push_str(&format!(
        "assert.equal({matches}(), 2);\nassert.equal(a2x_str_utf8({first}()), '目录');\nassert.equal(a2x_str_utf8({second}()), '任务');\n\
         const rows = {owned_rows}();\nassert.deepEqual(rows.items.map(row => a2x_str_utf8(row.title)), ['entry']);\n\
         assert.equal(a2x_str_utf8({select}(false)), 'Rust');\nassert.equal(a2x_str_utf8({select}(true)), '');\n",
    ));
    let dir = scratch_dir("widget-collection-values");
    let entry = dir.join("collections.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_optional_record_members_keep_the_live_model() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::seed::{decode_coll_seed, encode_coll_seed, render_coll_seed_helpers};
    use ace_a2x_ts::{emit_widget_function_body_fragment, ts_fn_name, FragmentProgramContext};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(), version: "1.0.0".into(), id: "main".into(), provider: None,
            source: include_str!("../../av/tests/fixtures/age_option_record_121.at").into(),
        }],
        "app::main", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.to_string()],
    ).expect("check the live widget");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let runtime = &compiled.widget_runtime[0];
    let context = FragmentProgramContext::from_view(&view);
    let seed = decode_coll_seed(&encode_coll_seed(&view).unwrap()).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&render_coll_seed_helpers(&seed, false));
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    let mut emit = |export: &str, original: &str| {
        let symbol = compiled.symbol_of_in("app::main", original).unwrap_or_else(|| original.to_owned());
        let function = view.functions().iter().find(|function| function.source_name == symbol).unwrap();
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        let params = body.locals.iter().filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str()).collect::<Vec<_>>().join(", ");
        let emitted = ts_fn_name(&symbol);
        script.push_str(&format!("function {emitted}({params}) {{\n{}\n}}\nconst {export} = {emitted};\n",
            body.text.join("\n")));
    };
    emit("initial", runtime.initialize.as_deref().unwrap());
    emit("render", &runtime.view);
    emit("loadEntry", "load_entry");
    emit("splitText", "__std_text_split");
    for handler in &runtime.handlers {
        emit(&handler.message, &handler.function);
    }
    script.push_str(r#"
let model = initial();
const viewText = () => {
  a2x_widget_begin_frame();
  const cells = render(model).items.map(a2x_str_utf8);
  a2x_widget_keep_models([model]);
  return cells[cells.indexOf('text') + 1];
};
const dispatch = (handler, ...args) => {
  a2x_widget_begin_frame();
  model = handler(a2x_widget_copy_state(model), ...args);
};
dispatch(Clap, 7);
assert.equal(viewText(), 'empty');
dispatch(Load, 7);
assert.equal(viewText(), '7:2:keep');
dispatch(Clap, 8);
assert.equal(viewText(), '7:2:keep');
dispatch(Clap, 7);
assert.equal(viewText(), '7:42:keep');
assert.equal(model.seen, 42);
dispatch(Split);
assert.equal(viewText(), '7:42:keep');
assert.equal(model.seen, 3);
assert.equal(_RT.live_strs.size, 1);
dispatch(Clear);
assert.equal(viewText(), 'empty');
assert.equal(_RT.live_strs.size, 0);
"#);
    let dir = scratch_dir("widget-option-model");
    let entry = dir.join("option.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_variant_payload_transfers_preserve_owned_text() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::seed::{decode_coll_seed, encode_coll_seed, render_coll_seed_helpers};
    use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};

    let source = r#"
type Counter {
    id int
    count int
    name Str
}
fn bump(current ?Counter, id int, count int) ?Counter {
    is current {
        Some(live) -> {
            if live.id != id { return Some(live) }
            var output = live
            output.count = count
            return Some(output)
        }
        None -> { return None }
    }
}
fn observe(current ?Counter) int {
    is current {
        Some(live) -> {
            if live.id != 7 || live.name != "keep" { return -1 }
            return live.count
        }
        None -> { return 0 }
    }
}
fn main() int { return observe(bump(Some(Counter(7, 10, "keep")), 7, 31)) }
"#;
    let compiled = ace_core::source::compile_aggregates_source(source, "variant_transfer.at", &[])
        .expect("check the two ownership transfers");
    let view = SemanticView::from_checked(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let seed = decode_coll_seed(&encode_coll_seed(&view).unwrap()).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&render_coll_seed_helpers(&seed, false));
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    for function in view.functions() {
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        let params = body.locals.iter().filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str()).collect::<Vec<_>>().join(", ");
        script.push_str(&format!(
            "function {}({params}) {{\n{}\n}}\n",
            function.source_name,
            body.text.join("\n"),
        ));
    }
    script.push_str(r#"
const counter = () => new A2xVariant(0, { id: 7, count: 10, name: a2x_str_to_owned(a2x_str_lit("keep")) });
assert.equal(observe(bump(counter(), 7, 31)), 31);
assert.equal(observe(bump(counter(), 4, 31)), 10);
assert.equal(observe(bump(new A2xVariant(1), 7, 31)), 0);
"#);
    let dir = scratch_dir("widget-variant-transfer");
    let entry = dir.join("transfer.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_json_rebuilds_fields_with_a_checked_dynamic_take() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};
    use ace_core::source::age_component::ComponentScenario;
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: include_str!("../../av/tests/fixtures/age_json_rebuild_122.at").into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("check the JSON reconstruction fixture");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let symbol = compiled.symbol_of_in("app::main", "rebuild").unwrap();
    let function = view.functions().iter()
        .find(|function| function.source_name == symbol).unwrap();
    let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
    let param = body.locals.iter().find(|local| local.role == "param").unwrap();
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\nfunction rebuild({}) {{\n{}\n}}\n{}",
        ace_a2x_ts::script_widget_runtime_body(),
        param.emitted_name,
        body.text.join("\n"),
        r#"
const read = raw => {
  const value = rebuild(a2x_str_lit(raw));
  return [a2x_str_utf8(value.id), value.keywords.items.map(a2x_str_utf8), value.disabled];
};
assert.deepEqual(read('{"id":"目录","keywords":["docs","工作"],"disabled":true}'),
  ["目录", ["docs", "工作"], true]);
assert.deepEqual(read('{}'), ["", [], false]);
assert.throws(() => read('{"id":7}'), error =>
  error instanceof A2xTrap && error.code === "DynTypeMismatch");
"#,
    );
    let dir = scratch_dir("widget-json-rebuild");
    let entry = dir.join("rebuild.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_json_stringify_uses_checked_record_fields() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::seed::{decode_coll_seed, encode_coll_seed, render_coll_seed_helpers};
    use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};
    use ace_core::source::age_component::{state_fn_name_at, ComponentScenario, ScenarioOp};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let source = include_str!("../../av/tests/fixtures/age_json_records_122.at");
    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: source.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Run".into() }],
        },
    ).expect("check the AV fixture for the browser target");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let seed = decode_coll_seed(&encode_coll_seed(&view).unwrap()).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&render_coll_seed_helpers(&seed, false));
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    let row = r#"{"id":"中","meta":{"active":true},"keywords":["tag","two"]}"#;
    for (field, expected) in [("one", row.to_owned()), ("many", format!("[{row}]"))] {
        let state = state_fn_name_at(0, 0, field);
        let symbol = compiled.symbol_of_in("app::main", &state).unwrap();
        let function = view.functions().iter()
            .find(|function| function.source_name == symbol).unwrap();
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        script.push_str(&format!(
            "function {field}() {{\n{}\n}}\nassert.equal(a2x_str_utf8({field}()), JSON.stringify({expected}));\n",
            body.text.join("\n"),
        ));
    }
    let dir = scratch_dir("widget-json-records");
    let entry = dir.join("records.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_json_has_key_executes_with_the_runtime_helper() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::{emit_function_body_fragment, FragmentProgramContext};
    use ace_core::source::age_component::{state_fn_name_at, ComponentScenario, ScenarioOp};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let source = r#"
widget Sample {
    msg { Check }
    model { found bool = false }
    on {
        .Check -> {
            let obj = json.parse("{\"空\":null}")
            let key = "空"
            .found = json.has_key(obj, key) && !json.has_key(obj, "missing")
        }
    }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: source.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Check".into() }],
        },
    ).expect("checked key presence fixture");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let name = state_fn_name_at(0, 0, "found");
    let symbol = compiled.symbol_of_in("app::main", &name).unwrap();
    let function = view.functions().iter().find(|function| function.source_name == symbol).unwrap();
    let body = emit_function_body_fragment(ScriptLang::JavaScript, &view, function, &context)
        .expect("JavaScript for checked key presence");
    let script = format!(
        "import assert from 'node:assert/strict';\n{}\nfunction found() {{\n{}\n}}\nassert.equal(found(), true);\n",
        ace_a2x_ts::script_widget_runtime_body(),
        body.text.join("\n"),
    );
    let dir = scratch_dir("widget-json-has-key");
    let entry = dir.join("has-key.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_numeric_casts_truncate_before_the_range_check() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::{emit_function_body_fragment, FragmentProgramContext};
    use ace_core::atom_text::Span;
    use ace_core::source::age_component::{state_fn_name_at, ComponentScenario, InitialValue, ScenarioOp};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let source = r#"
widget Sample {
    msg { Convert(float) }
    model { result int = 0 }
    on { .Convert(x) -> { .result = x.to_int() } }
    view { text f"${.result}" {} }
}
"#;
    let values = [-3.75, -0.125, 2147483648.0];
    let ops = values.iter().enumerate().map(|(instance, value)| {
        ScenarioOp::send_args_from_values(
            instance, "Convert", &[InitialValue::Float(*value)], Span { start: 0, end: 0 },
        )
    }).collect();
    let compiled = compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(), version: "1.0.0".into(), id: "main".into(),
            source: source.into(), provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: values.len(), ops },
    ).expect("checked cast fixture");
    let view = SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let context = FragmentProgramContext::from_view(&view);
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    for (instance, expected) in [-3, 0, i32::MAX].into_iter().enumerate() {
        let name = state_fn_name_at(0, instance, "result");
        let symbol = compiled.symbol_of_in("app::main", &name).expect("projected state symbol");
        let function = view.functions().iter().find(|function| function.source_name == symbol)
            .expect("checked state function");
        let body = emit_function_body_fragment(ScriptLang::JavaScript, &view, function, &context)
            .expect("JavaScript state function");
        script.push_str(&format!(
            "function result{instance}() {{\n{}\n}}\nassert.equal(result{instance}(), {expected});\n",
            body.text.join("\n"),
        ));
    }
    let dir = scratch_dir("widget_f32_cast");
    let entry = dir.join("cast.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn checked_widget_dynamic_equality_uses_the_runtime_labels() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::{emit_widget_function_body_fragment, FragmentProgramContext};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let source = r#"
widget Compare {
    msg { Compare, Mixed, Ordered }
    model { var result int = 0 }
    on {
        .Compare -> {
            let data = json.parse("{\"a\":\"图😀\",\"b\":\"图😀\",\"c\":\"😀图\",\"n\":7}")
            if data == nil { return }
            if data.a == data.b && data.a != data.c && data.n == data.n { .result = 1 }
        }
        .Mixed -> {
            let data = json.parse("{\"a\":\"7\",\"n\":7}")
            if data.a != data.n { .result = 2 }
        }
        .Ordered -> {
            try {
                if Http.get_json("/left").label == (if true {
                    Http.get_json("/right").label
                } else {
                    Http.get_json("/unselected").label
                }) { .result = 3 }
            } catch { .result = -1 }
        }
    }
    view { text f"${.result}" {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: source.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("checked dynamic equality fixture");
    let widget = &compiled.widget_runtime[0];
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let context = FragmentProgramContext::from_view(&view);
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    for (name, checked_name) in [
        ("initialize", widget.initialize.as_ref().unwrap()),
        ("compare", &widget.handlers[0].function),
        ("mixed", &widget.handlers[1].function),
        ("ordered", &widget.handlers[2].function),
    ] {
        let symbol = compiled.symbol_of_in("app::main", checked_name).unwrap();
        let function = view.functions().iter()
            .find(|function| function.source_name == symbol)
            .unwrap();
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        let generator = if view.age_http_suspends(function.def_index) { "*" } else { "" };
        let params = body.locals.iter()
            .filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        script.push_str(&format!(
            "function{generator} {name}({params}) {{\n{}\n}}\n",
            body.text.join("\n"),
        ));
    }
    script.push_str(
        "assert.equal(compare(initialize()).result, 1);\n\
         assert.throws(() => mixed(initialize()), {code: 'DynTypeMismatch'});\n\
         const steps = ordered(initialize());\n\
         const response = a2x_str_lit('{\"label\":\"same\"}');\n\
         assert.deepEqual(steps.next(), {value: '/left', done: false});\n\
         assert.deepEqual(steps.next(response), {value: '/right', done: false});\n\
         const result = steps.next(response);\n\
         assert.equal(result.done, true);\n\
         assert.equal(result.value.result, 3);\n",
    );
    let dir = scratch_dir("widget_dynamic_eq");
    let entry = dir.join("eq.mjs");
    std::fs::write(&entry, script).unwrap();
    let output = Command::new(find_node()).arg(entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

/// The in-driver assertion core: every check is counted and any failure is
/// both printed and flips the process exit code, so the Rust side only has to
/// observe exit status + the `TSRT_OK` marker line.
const DRIVER: &str = r#"
import * as RT from "./a2x_rt.mjs";

let checks = 0;
const failures = [];
function ok(cond, label) {
  checks += 1;
  if (!cond) failures.push(label);
}
function eq(actual, expected, label) {
  checks += 1;
  const a = typeof actual === "bigint" ? `${actual}n` : JSON.stringify(actual);
  const e = typeof expected === "bigint" ? `${expected}n` : JSON.stringify(expected);
  if (a !== e) failures.push(`${label}: got ${a}, want ${e}`);
}
function trap(code, fn, label) {
  checks += 1;
  try { fn(); } catch (err) {
    if (err instanceof RT.A2xTrap && err.code === code) return;
    failures.push(`${label}: wrong trap ${err && err.code} (${err && err.message})`);
    return;
  }
  failures.push(`${label}: expected trap ${code}, none raised`);
}

// --- text: UTF-8 scalars vs bytes, combining, embedded NUL ---------------
const uni = RT.a2x_str_lit("A中😀");
eq(RT.a2x_str_len(uni), 3, "str_len(A中😀)");
eq(RT.a2x_str_len_bytes(uni), 8, "str_len_bytes(A中😀)");
eq(RT.a2x_str_len(RT.a2x_str_lit("e\u0301")), 2, "combining scalars");
const nul2 = RT.a2x_str_lit("ab\0cd");
eq(RT.a2x_str_len_bytes(nul2), 5, "NUL byte length");
eq(RT.a2x_str_utf8(nul2), "ab\0cd", "NUL round trip");
eq(RT.a2x_str_char_at(uni, 1), 0x4e2d, "char_at U+4E2D");
eq(RT.a2x_str_char_at(uni, 2), 0x1f600, "char_at astral");
trap("TextIndex", () => RT.a2x_str_char_at(uni, 3), "char_at range");
eq(RT.a2x_str_utf8(RT.a2x_str_slice(uni, 1, 3)), "中😀", "slice 1..3");
eq(RT.a2x_str_utf8(RT.a2x_str_slice(nul2, 2, 5)), "\0cd", "slice keeps NUL");
trap("TextIndex", () => RT.a2x_str_slice(uni, 2, 1), "slice inverted");
trap("InvalidScalar", () => RT.a2x_str_len(new Uint8Array([0xff])), "invalid UTF-8");
trap("InvalidScalar", () => RT.a2x_str_from_char(0xd800), "surrogate char");
eq(RT.a2x_str_utf8(RT.a2x_str_from_char(0x1f600)), "😀", "from_char astral");
trap("InvalidScalar", () => RT.a2x_char_from_codepoint(0x110000), "codepoint range");

// --- owned Str ledger ----------------------------------------------------
RT.a2x_rt_reset();
const ownedA = RT.a2x_str_concat(RT.a2x_str_lit("ab"), RT.a2x_str_lit("\0cd"));
eq(RT.a2x_str_utf8(ownedA), "ab\0cd", "concat keeps NUL");
const search = RT.a2x_str_lit("🙂树🙂树");
const tree = RT.a2x_str_lit("树");
eq(RT.a2x_str_find(search, tree, 0), 1, "find returns scalar offset");
eq(RT.a2x_str_find(search, tree, 2), 3, "find starts at scalar offset");
eq(RT.a2x_str_find(search, tree, -1), -1, "find rejects negative start");
eq(RT.a2x_str_find(search, RT.a2x_str_lit(""), 4), 4, "empty match at end");
eq(RT.a2x_str_find(search, RT.a2x_str_lit(""), 5), -1, "no match beyond end");
const ownedB = RT.a2x_str_clone(uni);
let snap = RT.a2x_rt_snapshot();
eq(snap.alloc_count, 2, "alloc_count 2");
RT.a2x_str_free(ownedA);
RT.a2x_str_free(ownedB);
snap = RT.a2x_rt_snapshot();
eq(snap.free_count, 2, "free_count 2");
eq(snap.live_strs.length, 0, "live_strs drained");
trap("DoubleClose", () => RT.a2x_str_free(ownedA), "double free");
trap("ResourceClosed", () => RT.a2x_str_len(ownedB), "use after free");

// --- i32 checked arithmetic ----------------------------------------------
eq(RT.a2x_add(1, 2), 3, "add");
eq(RT.a2x_div(-7, 2), -3, "div truncates toward zero");
eq(RT.a2x_rem(-7, 2), -1, "rem sign follows dividend");
eq(RT.a2x_div(7, -2), -3, "div 7/-2");
eq(RT.a2x_rem(7, -2), 1, "rem 7/-2");
trap("Overflow", () => RT.a2x_add(2147483647, 1), "i32 add overflow");
trap("Overflow", () => RT.a2x_mul(46341, 46341), "i32 mul overflow");
trap("Overflow", () => RT.a2x_neg(-2147483648), "neg INT_MIN");
trap("DivByZero", () => RT.a2x_div(1, 0), "div by zero");
trap("RemZero", () => RT.a2x_rem(1, 0), "rem by zero");
trap("Overflow", () => RT.a2x_div(-2147483648, -1), "INT_MIN / -1");
eq(RT.a2x_shr(-7, 1, 32), -4, "shr floors");

// --- i64/u64 bigint (> 2^53 survives; number cannot) ---------------------
const U64_MAX = 2n ** 64n - 1n;
const I64_MIN = -(2n ** 63n);
const I64_MAX = 2n ** 63n - 1n;
eq(RT.a2x_bcheck(U64_MAX, 0n, U64_MAX), U64_MAX, "u64 max round trip");
eq(RT.a2x_bcheck(I64_MIN, I64_MIN, I64_MAX), I64_MIN, "i64 min round trip");
trap("Overflow", () => RT.a2x_bcheck(U64_MAX + 1n, 0n, U64_MAX), "u64 overflow");
trap("Overflow", () => RT.a2x_bcheck(1, 0n, U64_MAX), "non-bigint rejected");
eq(RT.a2x_badd(U64_MAX - 1n, 1n, 0n, U64_MAX), U64_MAX, "u64 add max");
eq(RT.a2x_bdiv(-7n, 2n, I64_MIN, I64_MAX), -3n, "i64 div truncates");
eq(RT.a2x_brem(-7n, 2n, I64_MIN, I64_MAX), -1n, "i64 rem sign");
eq(RT.a2x_cast_big(-3.9), -3n, "cast_big truncates");
trap("Overflow", () => RT.a2x_cast_big(Number.NaN), "cast_big NaN");
trap("Overflow", () => RT.a2x_cast_num_from_big(-1n, 0n, U64_MAX), "u64 cast range");

// --- f32/f64 bit-exact ---------------------------------------------------
const nanBits = 0x7fc00001;
const nanVal = RT.a2x_f32_bits(nanBits);
eq(Number.isNaN(nanVal), true, "f32 NaN materialises");
const nanBack = new Uint32Array(new Float32Array([nanVal]).buffer)[0];
eq(nanBack, nanBits, "f32 NaN payload round trip");
eq(Object.is(RT.a2x_f32_bits(0x80000000), -0), true, "f32 -0");
const dv = new DataView(new ArrayBuffer(8));
dv.setFloat64(0, RT.a2x_f64_bits(0x7ff8000000000001n), true);
eq(dv.getBigUint64(0, true), 0x7ff8000000000001n, "f64 NaN payload round trip");
eq(RT.a2x_fdiv(1, 0), Number.POSITIVE_INFINITY, "fdiv 1/0");
eq(Number.isNaN(RT.a2x_fdiv(0, 0)), true, "fdiv 0/0 NaN");
eq(RT.a2x_cast_f32(1.1) === Math.fround(1.1), true, "f32 rounding");
const displayF32 = value => {
  const text = RT.a2x_str_display_f32(value);
  const decoded = RT.a2x_str_utf8(text);
  RT.a2x_str_free(text);
  return decoded;
};
eq(displayF32(Math.fround(1.2)), "1.2", "display omits f64 precision artifacts");
eq(displayF32(-0), "-0", "display preserves signed zero");
eq(displayF32(RT.a2x_f32_bits(1)), "0." + "0".repeat(44) + "1", "display handles subnormals");
eq(displayF32(RT.a2x_f32_bits(0x7f7fffff)), "34028235" + "0".repeat(31), "display handles large floats");
eq(displayF32(RT.a2x_f32_bits(1795162112)), "15474251" + "0".repeat(19), "display uses the shorter rounding neighbor");
eq(displayF32(nanVal), "NaN", "display canonicalises NaN");
eq(displayF32(Infinity), "inf", "display handles positive infinity");
eq(displayF32(-Infinity), "-inf", "display handles negative infinity");

// --- variants: destructive projection ------------------------------------
const v = new RT.A2xVariant(3, "payload");
eq(RT.a2x_variant_project(v, 3), "payload", "project payload");
eq(v.disc, -1, "project marks moved");
trap("Variant", () => RT.a2x_variant_project(v, 3), "re-project traps");
trap("Variant", () => RT.a2x_variant_project(new RT.A2xVariant(1, null), 2), "wrong arm");

// --- lists ---------------------------------------------------------------
const list = RT.a2x_list_new("i32");
RT.a2x_list_push(list, 10);
RT.a2x_list_push(list, 20);
RT.a2x_list_insert(list, 1, 15);
eq(RT.a2x_list_len(list), 3, "list len");
eq(RT.a2x_list_get(list, 1), 15, "list get");
RT.a2x_list_set(list, 1, 16);
eq(RT.a2x_list_get(list, 1), 16, "list set");
eq(RT.a2x_list_remove(list, 0), 10, "list remove");
trap("Index", () => RT.a2x_list_get(list, 9), "list range");

// --- ports: contract rejects + real stdlib calls --------------------------
const dep = RT.A2X_PORT_DEP;
trap("PortContract", () => RT.a2x_port_call("text.byte_length", 1, ["View"], "wrong@dep", uni), "wrong dep");
trap("PortContract", () => RT.a2x_port_call("text.byte_length", 2, ["View"], dep, uni), "semver");
trap("PortContract", () => RT.a2x_port_call("text.byte_length", 1, ["Mut"], dep, uni), "mode");
trap("PortContract", () => RT.a2x_port_call("no.such.port", 1, [], dep), "unknown op");
eq(RT.a2x_port_call("text.byte_length", 1, ["View"], dep, uni), 8, "text.byte_length");
eq(RT.a2x_port_call("math.private_square", 1, ["View"], dep, 9), 81, "math.square");
eq(RT.a2x_port_call("math.mod", 1, ["View", "View"], dep, -7, 2), -1, "math.mod");
const h = RT.a2x_port_call("io.open_buffer", 1, ["View"], dep, RT.a2x_str_lit("alpha\nbeta\r\n"));
eq(RT.a2x_str_utf8(RT.a2x_port_call("io.read_line_handle", 1, ["Mut"], dep, h)), "alpha", "line 1");
eq(RT.a2x_str_utf8(RT.a2x_port_call("io.read_line_handle", 1, ["Mut"], dep, h)), "beta", "line 2 strips CR");
eq(RT.a2x_port_call("io.read_line_handle", 1, ["Mut"], dep, h), undefined, "line 3 None");
RT.a2x_port_call("io.close_handle", 1, ["Move"], dep, h);
trap("DoubleClose", () => RT.a2x_port_call("io.close_handle", 1, ["Move"], dep, h), "double close");

// --- budget --------------------------------------------------------------
RT.a2x_rt_reset();
RT.a2x_bill(10);
eq(RT.a2x_rt_snapshot().budget_left, (1 << 24) - 10, "budget charged");
trap("Budget", () => RT.a2x_bill(1 << 24), "budget exhaustion");

// --- trace marks: snapshot + stderr observation channel -------------------
RT.a2x_rt_reset();
eq(RT.a2x_mark_a(), 1, "mark_a returns 1");
eq(RT.a2x_mark_b(), 2, "mark_b returns 2");
eq(RT.a2x_rt_snapshot().marks.join(","), "mark_a,mark_b", "snapshot marks");

// --- entry driver observation protocol ------------------------------------
const printed = [];
const origWrite = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {
  printed.push(typeof chunk === "string" ? chunk : Buffer.from(chunk).toString("utf8"));
  return true;
};
try {
  eq(RT.a2x_run_main(() => 7), 0, "run_main(7) exit");
  eq(printed.join(""), "value:7\n", "value:7 line");
  printed.length = 0;
  eq(RT.a2x_run_main(() => true), 0, "run_main(bool) exit");
  eq(printed.join(""), "value:1\n", "bool prints 1");
  printed.length = 0;
  eq(RT.a2x_run_main(() => 5n), 0, "run_main(bigint) exit");
  eq(printed.join(""), "value:5\n", "bigint decimal");
  printed.length = 0;
  eq(RT.a2x_run_main(() => RT.a2x_add(2147483647, 1)), 1, "trap exit code");
  eq(printed.join(""), "trap:Overflow\n", "trap line");
  printed.length = 0;
  // Internal (non-A2xTrap) failures surface as trap:Internal with exit 1 —
  // the error contract async/host boundaries rely on (V-08).
  eq(
    RT.a2x_run_main(() => {
      throw new TypeError("boom");
    }),
    1,
    "internal error exit code",
  );
  eq(printed.join(""), "trap:Internal\n", "internal trap line");
} finally {
  process.stdout.write = origWrite;
}

eq(RT.A2X_RUNTIME_VERSION, "a2ts-runtime/1", "runtime version tag");
eq(RT.A2X_PORT_DEP, `${RT.A2X_RUNTIME_VERSION}@${RT.A2X_RUNTIME_BODY_SHA256}`, "dep token");
ok(TARGET_LANG_EXPECTED === RT.A2X_TARGET_LANG, "injected target lang");

if (failures.length === 0) {
  console.log(`TSRT_OK checks=${checks}`);
} else {
  console.log(`TSRT_FAIL checks=${checks} failures=${failures.length}`);
  for (const f of failures) console.log(`  FAIL ${f}`);
  process.exitCode = 1;
}
"#;

#[test]
fn tsrt_01_runtime_contracts_via_real_node() {
    for lang in [ScriptLang::TypeScript, ScriptLang::JavaScript] {
        let dir = scratch_dir(&format!("tsrt01_{:?}", lang));
        // The runtime is always a plain ESM module for both legs.
        std::fs::write(dir.join("a2x_rt.mjs"), script_runtime_body(lang, &[])).unwrap();
        let driver = DRIVER.replace("TARGET_LANG_EXPECTED", &format!("\"{}\"", lang.lang_name()));
        std::fs::write(dir.join("driver.mjs"), driver).unwrap();
        let node = find_node();
        let out = Command::new(&node)
            .arg("driver.mjs")
            .current_dir(&dir)
            .env("A2TS_PROBE", "1")
            .output()
            .expect("spawn node");
        let code = out.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(
            code, 0,
            "{lang:?} driver failed; stdout:\n{stdout}\nstderr:\n{stderr}"
        );
        assert!(
            stdout.contains("TSRT_OK checks="),
            "{lang:?}: expected TSRT_OK marker, got: {stdout}"
        );
        // The mark trace observations MUST ride stderr (observation protocol).
        assert!(
            stderr.contains("mark_a\n"),
            "{lang:?}: mark_a missing on stderr"
        );
        assert!(
            stderr.contains("mark_b\n"),
            "{lang:?}: mark_b missing on stderr"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Compile one source through the real frontend into a `SemanticView`
/// (the provider's ONLY input — no parallel semantic analysis).
fn view_of(src: &str, profile: &str) -> ace_a2x_core::SemanticView<'static> {
    use ace_core::source::{compile_aggregates_source, compile_source, compile_text_record_source};
    let compiled = match profile {
        "core" => compile_source(src, "a2ts-test", &[]),
        "text-record" => compile_text_record_source(src, "a2ts-test", &[]),
        // The aggregates surface is the e2e lane for enum/variant/list cases
        // (store: `SourceProfile::Aggregates` -> Family::Collections).
        "aggregates" => compile_aggregates_source(src, "a2ts-test", &[]),
        other => unreachable!("bad profile {other}"),
    }
    .expect("frontend diagnostics");
    let checked = Box::leak(Box::new(compiled.checked));
    ace_a2x_core::SemanticView::from_checked(checked).expect("view admission")
}

fn sem_fragments<P: TargetProvider + ?Sized>(
    provider: &P,
    view: &ace_a2x_core::SemanticView<'_>,
    family: Family,
) -> (String, Vec<String>) {
    let fns: Vec<&ace_a2x_core::FnFacts<'_>> = view.functions().iter().collect();
    let texts = provider
        .produce_fragments(view, &fns, family)
        .expect("produce_fragments");
    let joined = texts.join("\n");
    (joined, texts)
}

#[test]
fn tsrt_02_provider_identity_layers_and_legacy_ban() {
    let ts = TypeScriptTargetProvider::v1();
    let js = JavaScriptTargetProvider::v1();

    // Frozen identities (T-01 §5 G: backend/recipe/standard/layer table).
    let d = ts.descriptor();
    assert_eq!(d.backend, TS_BACKEND);
    assert_eq!(d.standard, TS_STANDARD);
    assert_eq!(d.backend_version, BACKEND_VERSION);
    let d = js.descriptor();
    assert_eq!(d.backend, JS_BACKEND);
    assert_eq!(d.standard, JS_STANDARD);
    assert_eq!(JS_RECIPE, "a2js-hir-javascript-checked");

    assert_eq!(
        ts.fragment_layer_id(Family::Scalar).unwrap(),
        "AXTS1",
        "TS scalar layer"
    );
    assert_eq!(ts.fragment_layer_id(Family::RecordText).unwrap(), "AXTS2");
    assert_eq!(ts.fragment_layer_id(Family::Collections).unwrap(), "AXTS3");
    assert_eq!(js.fragment_layer_id(Family::Scalar).unwrap(), "AXJS1");
    assert_eq!(js.fragment_layer_id(Family::RecordText).unwrap(), "AXJS2");
    assert_eq!(js.fragment_layer_id(Family::Collections).unwrap(), "AXJS3");

    for provider in [&ts as &dyn TargetProvider, &js as &dyn TargetProvider] {
        let keys = provider.fragment_key_inputs("deadbeef");
        let expected = default_stdlib_port_catalog(ace_a2x_ts::runtime::RUNTIME_BODY)
            .canonical_fingerprint();
        assert!(keys.contains(&("stdlib_port_catalog".into(), expected)));
        assert!(keys.contains(&("runtime_sha256".into(), "deadbeef".into())));
        for required in [
            "target_lang",
            "runtime_version",
            "runtime_sha256",
            "print_version",
            "stdlib_port_catalog",
        ] {
            assert!(
                keys.iter().any(|(k, _)| k == required),
                "fragment key input `{required}` missing: {keys:?}"
            );
        }
    }

    // Runtime export catalogue sanity (printer + declaration consistency).
    for name in [
        "a2x_add",
        "a2x_str_len",
        "a2x_run_main",
        "a2x_port_call",
        "a2x_mark_a",
    ] {
        assert!(
            runtime_export_names().contains(&name),
            "runtime export `{name}` missing"
        );
    }
    assert_eq!(A2TS_RUNTIME_VERSION, "a2ts-runtime/1");

    // Produced fragments must never mention the legacy emitters (V-05).
    // (Control-flow coverage rides the store-lane e2e; the Core profile here
    // admits plain functions only.)
    let scalar_src = "fn square(x int) int { return x * x }\nfn main() int { return square(4) }";
    let view = view_of(scalar_src, "core");
    for provider in [&ts as &dyn TargetProvider, &js as &dyn TargetProvider] {
        let (joined, _texts) = sem_fragments(provider, &view, Family::Scalar);
        assert!(
            !mentions_legacy_emitter(&joined),
            "legacy emitter leaked into scalar fragments:\n{joined}"
        );
        assert!(joined.contains("fn_main"), "entry fn missing:\n{joined}");
    }

    let rt_src = "type Point { x int; y int }\nfn main() int {\n    let p Point = Point { x: 3, y: 4 }\n    return p.x * 10 + p.y\n}";
    let view = view_of(rt_src, "text-record");
    let (joined, texts) = sem_fragments(&ts, &view, Family::RecordText);
    assert!(!mentions_legacy_emitter(&joined));
    assert_eq!(texts.len(), 1, "one function expected");

    let coll_src = "fn main() int {\n    let a = Some(7)\n    let g = is a {\n        Some(v) -> v\n        None -> 0\n    }\n    return g\n}";
    let view = view_of(coll_src, "aggregates");
    let (joined, _texts) = sem_fragments(&js, &view, Family::Collections);
    assert!(!mentions_legacy_emitter(&joined));
}

#[test]
fn tsrt_03_fileset_manifest_accepts_real_rejects_tamper() {
    let ts = TypeScriptTargetProvider::v1();
    let src = "fn square(x int) int { return x * x }\nfn main() int { return square(8) + 1 }";
    let view = view_of(src, "core");
    let fns: Vec<&ace_a2x_core::FnFacts<'_>> = view.functions().iter().collect();
    let texts = ts
        .produce_fragments(&view, &fns, Family::Scalar)
        .expect("fragments");
    let mut sem_fps = Vec::with_capacity(fns.len());
    for f in &fns {
        sem_fps.push(ace_a2x_core::semantic_fingerprint(&view, f).expect("sem_fp"));
    }
    let frags: Vec<ace_a2x_core::FragmentText<'_>> = fns
        .iter()
        .zip(texts.iter())
        .zip(sem_fps.iter())
        .map(|((f, text), fp)| ace_a2x_core::FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: fp.as_str(),
            text: text.as_str(),
        })
        .collect();
    let runtime = ts.runtime_source(&view, Family::Scalar).unwrap();
    let fs = ts
        .assemble_fileset(ace_a2x_core::FilesetRequest {
            entry: "main",
            input_hash: "deadbeef",
            family: Family::Scalar,
            fragments: &frags,
            view: Some(&view),
            runtime: &runtime,
            prelude_seed: None,
            origins: None,
            source_sha256: Some("cafebabe"),
        })
        .expect("assemble_fileset");

    // The real manifest verifies against the real files.
    verify_script_fileset_manifest(
        &fs.manifest,
        &fs.files,
        TS_PRODUCER,
        TS_SCALAR_FILESET_SCHEMA,
    )
    .expect("valid manifest");

    // Wrong producer (legacy emitter impersonating the target) is rejected.
    assert!(verify_script_fileset_manifest(
        &fs.manifest,
        &fs.files,
        "legacy-TypeScriptTrans",
        TS_SCALAR_FILESET_SCHEMA
    )
    .is_err());
    // Wrong schema family is rejected (record-text schema vs scalar files).
    assert!(verify_script_fileset_manifest(
        &fs.manifest,
        &fs.files,
        TS_PRODUCER,
        TS_RT_FILESET_SCHEMA
    )
    .is_err());
    // Tampered file content is rejected.
    let mut tampered = fs.files.clone();
    tampered[0].1.push_str("\n// tampered\n");
    assert!(verify_script_fileset_manifest(
        &fs.manifest,
        &tampered,
        TS_PRODUCER,
        TS_SCALAR_FILESET_SCHEMA
    )
    .is_err());
    // A dropped file is rejected.
    let mut dropped = fs.files.clone();
    dropped.pop();
    assert!(verify_script_fileset_manifest(
        &fs.manifest,
        &dropped,
        TS_PRODUCER,
        TS_SCALAR_FILESET_SCHEMA
    )
    .is_err());

    // The manifest binds the runtime identity and entry the plan froze.
    assert!(fs
        .manifest
        .contains(&format!("\"runtime_version\": \"{A2TS_RUNTIME_VERSION}\"")));
    assert!(fs.manifest.contains(&format!(
        "\"runtime_sha256\": \"{}\"",
        runtime_body_sha256()
    )));
    assert!(fs.manifest.contains("\"entry\": \"main\""));

    // Port catalogue: direction-aware call verification (Move vs View). The
    // catalogue binds the sha of the runtime SOURCE it was built from (the
    // full emitted module, header included — not the bare body hash).
    let cat = default_stdlib_port_catalog(&runtime);
    let rt_hash = cat.runtime_sha256.clone();
    assert!(cat
        .verify_call("io.close_handle", 1, &[ParamDirection::Move], &rt_hash)
        .is_ok());
    assert!(cat
        .verify_call("io.close_handle", 1, &[ParamDirection::View], &rt_hash)
        .is_err());
    assert!(cat
        .verify_call("text.byte_length", 1, &[ParamDirection::View], &rt_hash)
        .is_ok());
}

/// PLAN-111（023 A2Vue 真语料）：模型里的**记录字段**在 view 里被比较/读取后
/// 必须仍然存活——view 只借用模型，不能把记录的 Str 在收尾释放掉。
/// 这条路径在 023 上先后暴露为 double free 与 use-after-free（`me == nil`）。
#[test]
fn checked_widget_record_field_nil_test_keeps_the_borrowed_record() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_ts::seed::{decode_coll_seed, encode_coll_seed, render_coll_seed_helpers};
    use ace_a2x_ts::{emit_widget_function_body_fragment, ts_fn_name, FragmentProgramContext};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    let source = r#"
type User {
    id int
    username Str
}

widget App {
    msg { SetName(str) }
    model {
        var me User = User { id: 1, username: "sarah" }
    }
    view {
        col {
            if .me == nil {
                text "none" {}
            } else {
                text .me.username {}
            }
        }
    }
    on {
        .SetName(name str) -> {
            .me.username = name
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            provider: None,
            source: source.into(),
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("check the record-field widget");
    let view = SemanticView::from_checked_age_package(&compiled.checked).unwrap();
    let runtime = &compiled.widget_runtime[0];
    let context = FragmentProgramContext::from_view(&view);
    let seed = decode_coll_seed(&encode_coll_seed(&view).unwrap()).unwrap();
    let mut script = ace_a2x_ts::script_widget_runtime_body();
    script.push_str(&render_coll_seed_helpers(&seed, false));
    script.push_str("\nimport assert from 'node:assert/strict';\n");
    for (export, original) in [
        ("initial", runtime.initialize.as_deref().unwrap()),
        ("render", runtime.view.as_str()),
    ] {
        let symbol = compiled
            .symbol_of_in("app::main", original)
            .unwrap_or_else(|| original.to_owned());
        let function = view
            .functions()
            .iter()
            .find(|function| function.source_name == symbol)
            .unwrap();
        let body = emit_widget_function_body_fragment(&view, function, &context).unwrap();
        let params = body
            .locals
            .iter()
            .filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        script.push_str(&format!(
            "function {}({params}) {{\n{}\n}}\nconst {export} = {};\n",
            ts_fn_name(&symbol),
            body.text.join("\n"),
            ts_fn_name(&symbol),
        ));
    }
    script.push_str(
        r#"
let model = initial();
assert.ok(model.me, 'model keeps the record');
a2x_widget_begin_frame();
const cells = render(model).items.map(a2x_str_utf8);
assert.ok(cells.includes('sarah'), 'view renders the record member');
assert.equal(a2x_str_utf8(model.me.username), 'sarah', 'view must only borrow the model record');
a2x_widget_keep_models([model]);
assert.equal(a2x_rt_snapshot().double_free_count, 0);
"#,
    );
    let dir = scratch_dir("widget-record-nil");
    let entry = dir.join("record_nil.mjs");
    std::fs::write(&entry, &script).unwrap();
    let output = Command::new(find_node()).arg(&entry).output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

/// PLAN-1149 (Q2=A): a dynamic value on a package face without the JSON
/// capability is a plain JS value; `a2x_dyn_display_plain` renders it by the
/// AV rules. Expected texts are the AV executor's own by hand: the f32 rule
/// (`_displayF32`) for a number that is an exact f32, the console rule for an
/// f64 (`fmt_console_f64`: within 1e-9 of an integer below 1e15 prints that
/// integer, else the shortest decimal, never exponent notation).
#[test]
fn plain_dynamic_display_follows_the_av_rules() {
    let script = format!(
        r#"
import assert from 'node:assert/strict';
function mount() {{
{}
return {{
  show: value => a2x_str_utf8(a2x_dyn_display_plain(value)),
  trap: value => a2x_dyn_display_plain(value),
  owned: value => a2x_str_to_owned(a2x_str_lit(value)),
  borrowed: a2x_str_lit,
  boxed: (type, value) => a2x_str_utf8(a2x_dyn_display(new A2xDyn(type, value))),
  boxedTrap: (type, value) => a2x_dyn_display(new A2xDyn(type, value)),
}};
}}
const m = mount();
const read = m.show;
assert.equal(read(7.5), '7.5');
assert.equal(read(13.0), '13');
assert.equal(read(true), 'true');
assert.equal(read(false), 'false');
assert.equal(read(1.5), '1.5');
assert.equal(read(3.14159), '3.14159');
// f64: near-integer collapse (1e-10 off), not an exact f32 either way.
assert.equal(read(13.0000000001), '13');
assert.equal(read(2.5), '2.5');
// f64 texts below are the AV formatter's own output for each value (produced
// by running `fmt_console_f64` on them), including the 17-significant-digit
// value below 1e-6 that a fixed-20-place expansion used to truncate.
for (const [value, expected] of [
  [1e21, '1' + '0'.repeat(21)],
  [1.5e-8, '0.000000015'],
  [13.0000000001, '13'],
  [-12.9999999999, '-13'],
  [999999999999999.9, '999999999999999.9'],
  [1e15, '1000000000000000'],
  [1.2345678901234568e20, '123456789012345680000'],
  [1.5e21, '1500000000000000000000'],
  [1e-6, '0.000001'],
  [1e-7, '0.0000001'],
  [1.234567890123e-7, '0.0000001234567890123'],
  [1.2345678901234567e-7, '0.00000012345678901234566'],
  [-1.2345678901234567e-7, '-0.00000012345678901234566'],
  [1e-27, '0'],
  [9.876543210987654e-9, '0.000000009876543210987655'],
  [123456789012345.67, '123456789012345.67'],
  [0.12345678901234566, '0.12345678901234566'],
  [5e-324, '0'],
  [NaN, 'NaN'],
]) {{
  assert.equal(read(value), expected, String(value));
}}
assert.equal(
  read(1.7976931348623157e308),
  '17976931348623157' + '0'.repeat(292),
);
// Known boundary (the spec section): an exact-f32 number takes the f32 rule,
// so an f64 that happens to be f32-exact prints as an f32 here while AV
// prints it as an f64.
assert.equal(read(Infinity), 'inf');
assert.equal(read(-Infinity), '-inf');
// 1 + 2^-23 is the first f32 above 1: here it prints by the f32 rule.
assert.equal(read(1.0000001192092896), '1.0000001');
assert.equal(read(-0), '-0');
// just below it (1 + 2^-24) is not an f32: it prints in full, as in AV.
assert.equal(read(1.0000000474974513), '1.0000000474974513');
// With the JSON capability the value carries its type tag: the boxed rule
// follows the tag, so a boxed f64 prints as an f64 and a boxed bool shows.
assert.equal(m.boxed('f64', 13.0000000001), '13');
assert.equal(m.boxed('f64', 1.2345678901234567e-7), '0.00000012345678901234566');
assert.equal(m.boxed('f64', Infinity), 'Infinity');
assert.equal(m.boxed('f32', 7.5), '7.5');
assert.equal(m.boxed('bool', true), 'true');
assert.equal(m.boxed('bool', false), 'false');
assert.equal(m.boxed('i32', 42), '42');
assert.throws(() => m.boxedTrap('list', []), error => error.code === 'DynTypeMismatch');
assert.equal(read(NaN), 'NaN');
assert.equal(read(10n), '10');
assert.equal(read(m.owned('中')), '中');
assert.equal(read(m.borrowed('ab')), 'ab');
// not displayable: a list is a named language trap
assert.throws(() => m.trap([1]), error => error.code === 'DynTypeMismatch');
"#,
        ace_a2x_ts::script_widget_runtime_body()
    );
    let dir = scratch_dir("plain_dynamic_display");
    let file = dir.join("display.mjs");
    std::fs::write(&file, script).unwrap();
    let result = Command::new(find_node()).arg(&file).output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr).to_string();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(result.status.success(), "{stderr}");
}
