//! PLAN-1350 W2: the checked JS widget fragment of a host-resolved Web call
//! (`use.web <fn> from "<path>"`) EXECUTED by real Node, with an independent
//! host driver written here (no UI product dependency).
//!
//! The page uses the Reader consumer shapes: a three-string asynchronous
//! export, a zero-argument and a two-argument asynchronous export, a
//! synchronous pure-Auto port, synchronous boolean/integer exports, a checked
//! helper that itself waits (the suspension crosses a helper), and the
//! existing HTTP operations next to the Web calls.
//!
//! The host driver in this file is the reference for the host protocol
//! AutoUI implements: a checked function that suspends is a generator; the
//! driver sends back whatever the generator yields after `await`ing it (a
//! settled Web outcome or nothing for HTTP, which the driver answers). A
//! destroyed instance is never resumed, so its late replies change nothing.

use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use ace_a2x_core::SemanticView;
use ace_a2x_ts::{emit_widget_function_body_fragment, ts_fn_name, FragmentProgramContext};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_widget_runtime_web, AgePackageCompilation,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::web_imports::{
    AgeWebBinding, AgeWebHostFn, AgeWebImports, AgeWebResolution, AgeWebType,
};

const ENGINE_PATH: &str = "src/front/ports/engine_host.at";
const PICKER_PATH: &str = "src/front/ports/picker_mode.at";
const FILE_PATH: &str = "src/front/ports/file_host.at";

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn page() -> String {
    format!(
        "use.web mountProductEngine from \"{ENGINE_PATH}\"\n\
         use.web usesNativeFileDialog from \"{PICKER_PATH}\"\n\
         use.web pickLocalFiles, transferLocalFile from \"{FILE_PATH}\"\n\
         use.web flagEnabled, countItems from \"{FILE_PATH}\"\n\
         \n\
         fn load_with_prefix(prefix str) Str {{\n\
         \x20   let picked str = pickLocalFiles().wait\n\
         \x20   return prefix + picked\n\
         }}\n\
         \n\
         widget Page {{\n\
         \x20   msg {{ Load(str, str, str), Pick(str), Move(str), Probe(str), Flags }}\n\
         \x20   model {{\n\
         \x20       note str = \"\"\n\
         \x20       ready bool = false\n\
         \x20       files str = \"[]\"\n\
         \x20       count int = 0\n\
         \x20       remote str = \"\"\n\
         \x20   }}\n\
         \x20   on {{\n\
         \x20       .Flags -> {{\n\
         \x20           .ready = flagEnabled()\n\
         \x20           .count = countItems(\"标志\")\n\
         \x20       }}\n\
         \x20       .Load(a, b, c) -> {{\n\
         \x20           let result str = mountProductEngine(a, b, c).wait\n\
         \x20           .note = result\n\
         \x20           .ready = usesNativeFileDialog()\n\
         \x20       }}\n\
         \x20       .Pick(prefix) -> {{\n\
         \x20           .files = load_with_prefix(prefix)\n\
         \x20           .ready = flagEnabled()\n\
         \x20           .count = countItems(prefix)\n\
         \x20       }}\n\
         \x20       .Move(local_id) -> {{\n\
         \x20           .files = transferLocalFile(pickLocalFiles().wait, local_id).wait\n\
         \x20       }}\n\
         \x20       .Probe(url) -> {{\n\
         \x20           let got str = Http.get(url)\n\
         \x20           let posted str = Http.post_json(url, \"{{}}\")\n\
         \x20           .remote = got + \"|\" + posted\n\
         \x20           .note = mountProductEngine(url, \"书\", \"哈希\").wait\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   view {{\n\
         \x20       text .note {{}}\n\
         \x20   }}\n\
         }}\n"
    )
}

fn host(
    export_name: &str,
    params: &[AgeWebType],
    result: AgeWebType,
    asynchronous: bool,
) -> AgeWebHostFn {
    AgeWebHostFn {
        export_module: "src/front/hosts.ts".into(),
        export_name: export_name.into(),
        params: params
            .iter()
            .enumerate()
            .map(|(index, ty)| (format!("p{index}"), *ty))
            .collect(),
        result,
        asynchronous,
    }
}

fn binding(name: &str, path: &str, resolution: AgeWebResolution) -> AgeWebBinding {
    AgeWebBinding {
        module: "app::main".into(),
        path: path.into(),
        name: name.into(),
        resolution,
    }
}

fn bindings() -> AgeWebImports {
    let export = |name: &str, params: &[AgeWebType], result, asynchronous| {
        AgeWebResolution::Host(host(name, params, result, asynchronous))
    };
    let strings = |count: usize| vec![AgeWebType::Str; count];
    AgeWebImports {
        bindings: vec![
            binding(
                "mountProductEngine",
                ENGINE_PATH,
                export("mountProductEngine", &strings(3), AgeWebType::Str, true),
            ),
            binding(
                "usesNativeFileDialog",
                PICKER_PATH,
                AgeWebResolution::Local {
                    module: "picker_mode".into(),
                },
            ),
            binding(
                "pickLocalFiles",
                FILE_PATH,
                export("pickLocalFiles", &[], AgeWebType::Str, true),
            ),
            binding(
                "transferLocalFile",
                FILE_PATH,
                export("transferLocalFile", &strings(2), AgeWebType::Str, true),
            ),
            binding(
                "flagEnabled",
                FILE_PATH,
                export("flagEnabled", &[], AgeWebType::Bool, false),
            ),
            binding(
                "countItems",
                FILE_PATH,
                export("countItems", &strings(1), AgeWebType::Int, false),
            ),
        ],
    }
}

fn compiled_page() -> AgePackageCompilation {
    compile_age_package_widget_runtime_web(
        &[
            unit("main", &page()),
            unit(
                "picker_mode",
                "pub fn usesNativeFileDialog() bool { return false }\n",
            ),
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[
            PACKAGES_CAPABILITY.to_string(),
            ace_core::source::http_ops::HTTP_CAPABILITY.to_string(),
        ],
        &bindings(),
    )
    .unwrap_or_else(|ds| {
        panic!(
            "the Web page must compile: {:?}",
            ds.iter().map(|d| (&d.code, &d.message)).collect::<Vec<_>>()
        )
    })
}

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

/// The checked module as one script: the widget runtime, every checked
/// function (suspending ones as generators), and the caller's `tail`.
fn script_of(compiled: &AgePackageCompilation, tail: &str) -> String {
    let view = SemanticView::from_checked_age_package(&compiled.checked)
        .expect("the checked package exposes a semantic view");
    let context = FragmentProgramContext::from_view(&view);
    let mut script = String::from("import assert from 'node:assert/strict';\n");
    script.push_str(&ace_a2x_ts::script_widget_runtime_body());
    script.push('\n');
    for function in view.functions() {
        let fragment = emit_widget_function_body_fragment(&view, function, &context)
            .unwrap_or_else(|e| panic!("{}: {} {}", function.source_name, e.code, e.detail));
        let params = fragment
            .locals
            .iter()
            .filter(|local| local.role == "param")
            .map(|local| local.emitted_name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let kind = if view.age_http_suspends(function.def_index) {
            "function*"
        } else {
            "function"
        };
        script.push_str(&format!(
            "{kind} {}({params}) {{\n{}\n}}\n",
            ts_fn_name(&function.source_name),
            fragment.text.join("\n")
        ));
    }
    script.push_str(tail);
    script
}

fn run_node(name: &str, script: &str) -> (bool, String) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/a2ts-unit")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("host.mjs");
    std::fs::write(&file, script).unwrap();
    let out = Command::new(find_node())
        .arg(&file)
        .output()
        .expect("spawn node");
    let _ = std::fs::remove_dir_all(&dir);
    (
        out.status.success(),
        format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The independent host: an import table keyed by call symbol, a call log,
/// and the reference suspending driver.
const HOST: &str = r#"
// String arguments of a checked handler are owned by the callee.
const owned = (text) => a2x_str_to_owned(a2x_str_lit(text));
const log = [];
const pending = [];
const SYM = Object.fromEntries(__WEB_CALLS__.map(([local, symbol]) => [local, symbol]));
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));
globalThis.__a2xWebImports = {
  [SYM.mountProductEngine]: async (session, book, hash) => {
    log.push(['mount', session, book, hash]);
    await tick();
    return `ok:${session}|${book}|${hash}`;
  },
  [SYM.pickLocalFiles]: async () => {
    log.push(['pick']);
    await tick();
    return '[{"name":"笔记 一.pdf"}]';
  },
  [SYM.transferLocalFile]: async (picked, kind) => {
    log.push(['transfer', picked, kind]);
    await tick();
    return `moved:${picked}:${kind}`;
  },
  [SYM.flagEnabled]: () => { log.push(['flag']); return true; },
  [SYM.countItems]: (text) => { log.push(['count', text]); return text.length; },
};
// The browser HTTP lane: the driver answers what the fragment yields.
function httpReply(request) {
  if (typeof request === 'string') { log.push(['http-get-json', request]); return '{"items":[]}'; }
  if (request && request.method === 'GET') { log.push(['http-get', request.url]); return `GET ${request.url}`; }
  if (request && request.json !== undefined) { log.push(['http-post', request.url, request.json]); return `POST ${request.url} ${request.json}`; }
  throw new Error('unexpected suspension ' + JSON.stringify(request));
}
// The reference suspending host driver. A destroyed instance is never
// resumed: the pending export is still awaited (so its rejection is not
// unhandled), but its reply is dropped before it can reach the generator.
async function drive(instance, make) {
  const generator = make();
  let input;
  for (;;) {
    const step = generator.next(input);
    if (step.done) return step.value;
    const request = step.value;
    input = typeof request.then === 'function' ? await request : httpReply(request);
    if (instance.destroyed) {
      instance.late += 1;
      return undefined;
    }
  }
}
"#;

fn tail_with_symbols(compiled: &AgePackageCompilation, body: &str) -> String {
    let symbols = compiled
        .web_calls
        .iter()
        .map(|call| format!("[{:?}, {:?}]", call.local, call.symbol))
        .collect::<Vec<_>>()
        .join(", ");
    format!("const __WEB_CALLS__ = [{symbols}];\n{HOST}\n{body}")
}

fn fn_of_symbol<'v>(
    compiled: &AgePackageCompilation,
    view: &'v SemanticView<'_>,
    symbol: &str,
) -> &'v ace_a2x_core::FnFacts<'v> {
    // The widget runtime names a function by its module source name; the
    // binder's public map gives the package-lane symbol, which is the
    // checked function's name in the view.
    let mangled = compiled.symbol_of_in("app::main", symbol);
    view.functions()
        .iter()
        .find(|function| {
            Some(function.source_name) == mangled.as_deref()
                || function.source_name.ends_with(symbol)
        })
        .unwrap_or_else(|| panic!("checked function `{symbol}` is in the view"))
}

/// The emitted name of the checked function a widget-runtime symbol names.
fn emitted(compiled: &AgePackageCompilation, symbol: &str) -> String {
    let view = SemanticView::from_checked_age_package(&compiled.checked).expect("view");
    ts_fn_name(&fn_of_symbol(compiled, &view, symbol).source_name)
}

/// The emitted name of a runtime handler of the first component, by message.
fn handler_symbol(compiled: &AgePackageCompilation, message: &str) -> String {
    let handler = compiled.widget_runtime[0]
        .handlers
        .iter()
        .find(|handler| handler.message == message)
        .unwrap_or_else(|| panic!("handler `{message}` is part of the widget runtime"));
    let view = SemanticView::from_checked_age_package(&compiled.checked).expect("view");
    let function = fn_of_symbol(compiled, &view, &handler.function);
    ts_fn_name(&function.source_name)
}

#[test]
fn w2_web_calls_execute_with_the_declared_shapes_in_order() {
    let started = Instant::now();
    let compiled = compiled_page();
    let compile_ms = started.elapsed().as_millis();
    let load = handler_symbol(&compiled, "Load");
    let pick = handler_symbol(&compiled, "Pick");
    let probe = handler_symbol(&compiled, "Probe");
    let script = script_of(
        &compiled,
        &tail_with_symbols(
            &compiled,
            &format!(
                r#"
const instance = {{ destroyed: false, late: 0 }};
const initial = {init}();
const loaded = await drive(instance, () => {load}(initial, owned('sid-会话'), owned('书-42'), owned('哈希✓')));
assert.equal(a2x_str_utf8(loaded.note), 'ok:sid-会话|书-42|哈希✓');
assert.equal(loaded.ready, false);
assert.deepEqual(log.splice(0), [['mount', 'sid-会话', '书-42', '哈希✓']]);
// The wait crosses a checked helper; synchronous exports return directly.
const picked = await drive(instance, () => {pick}(loaded, owned('前缀-')));
assert.equal(a2x_str_utf8(picked.files), '前缀-[{{"name":"笔记 一.pdf"}}]');
assert.equal(picked.ready, true);
assert.equal(picked.count, '前缀-'.length);
assert.equal(a2x_str_utf8(picked.note), 'ok:sid-会话|书-42|哈希✓');
assert.deepEqual(log.splice(0), [['pick'], ['flag'], ['count', '前缀-']]);
// HTTP GET/POST keep working next to an asynchronous Web call.
const probed = await drive(instance, () => {probe}(picked, owned('/api/v1/books?x=中')));
assert.equal(a2x_str_utf8(probed.remote), 'GET /api/v1/books?x=中|POST /api/v1/books?x=中 {{}}');
assert.equal(a2x_str_utf8(probed.note), 'ok:/api/v1/books?x=中|书|哈希');
assert.equal(probed.count, '前缀-'.length);
assert.deepEqual(log.splice(0), [
  ['http-get', '/api/v1/books?x=中'],
  ['http-post', '/api/v1/books?x=中', '{{}}'],
  ['mount', '/api/v1/books?x=中', '书', '哈希'],
]);
assert.equal(instance.late, 0);
console.log('W2_SHAPES_OK');
"#,
                init = emitted(
                    &compiled,
                    compiled.widget_runtime[0]
                        .initialize
                        .as_ref()
                        .expect("initializer")
                ),
            ),
        ),
    );
    let (ok, output) = run_node("web-calls-shapes", &script);
    assert!(ok && output.contains("W2_SHAPES_OK"), "{output}");
    eprintln!(
        "PLAN-1350 W2 timing: w2_web_calls_execute_with_the_declared_shapes_in_order compile={}ms total={}ms",
        compile_ms,
        started.elapsed().as_millis()
    );
}

#[test]
fn w2_each_call_evaluates_once_and_a_rejection_is_a_named_trap() {
    let started = Instant::now();
    let compiled = compiled_page();
    let load = handler_symbol(&compiled, "Load");
    let move_handler = handler_symbol(&compiled, "Move");
    let script = script_of(
        &compiled,
        &tail_with_symbols(
            &compiled,
            &format!(
                r#"
const instance = {{ destroyed: false, late: 0 }};
const initial = {init}();
// A Web call in argument position: the inner pick runs once and its value
// reaches the two-argument transfer, each export called exactly once.
const moved = await drive(instance, () => {move_handler}(initial, owned('书籍')));
assert.equal(a2x_str_utf8(moved.files), 'moved:[{{"name":"笔记 一.pdf"}}]:书籍');
assert.deepEqual(log.splice(0), [['pick'], ['transfer', '[{{"name":"笔记 一.pdf"}}]', '书籍']]);
// A rejected export is a named trap, not a value and not a language error.
globalThis.__a2xWebImports[SYM.mountProductEngine] = async () => {{ log.push(['mount']); throw new Error('引擎会话已过期'); }};
await assert.rejects(
  () => drive(instance, () => {load}(initial, owned('a'), owned('b'), owned('c'))),
  (error) => error instanceof A2xTrap && error.code === 'Internal'
    && String(error.detail).includes('web call rejected: 引擎会话已过期'),
);
assert.deepEqual(log.splice(0), [['mount']]);
// A rejected export in argument position stops the outer call.
globalThis.__a2xWebImports[SYM.pickLocalFiles] = async () => {{ log.push(['pick']); throw new Error('选择已取消'); }};
await assert.rejects(
  () => drive(instance, () => {move_handler}(initial, owned('封面'))),
  (error) => error instanceof A2xTrap && String(error.detail).includes('选择已取消'),
);
assert.deepEqual(log.splice(0), [['pick']]);
console.log('W2_REJECT_OK');
"#,
                init = emitted(
                    &compiled,
                    compiled.widget_runtime[0]
                        .initialize
                        .as_ref()
                        .expect("initializer")
                ),
            ),
        ),
    );
    let (ok, output) = run_node("web-calls-reject", &script);
    assert!(ok && output.contains("W2_REJECT_OK"), "{output}");
    eprintln!(
        "PLAN-1350 W2 timing: w2_each_call_evaluates_once_and_a_rejection_is_a_named_trap total={}ms",
        started.elapsed().as_millis()
    );
}

#[test]
fn w2_two_instances_interleave_and_a_late_reply_never_applies() {
    let started = Instant::now();
    let compiled = compiled_page();
    let load = handler_symbol(&compiled, "Load");
    let script = script_of(
        &compiled,
        &tail_with_symbols(
            &compiled,
            &format!(
                r#"
// Two instances of one page share the import table. Each export parks on
// its own deferred promise so the test decides the reply order.
const parked = new Map();
const replies = [];
for (const name of ['first', 'second']) {{
  let resolve;
  let reject;
  const promise = new Promise((ok, bad) => {{ resolve = ok; reject = bad; }});
  parked.set(name, {{ promise, resolve, reject }});
}}
globalThis.__a2xWebImports[SYM.mountProductEngine] = (session) => {{
  log.push(['mount', session]);
  return parked.get(session).promise;
}};
const first = {{ destroyed: false, late: 0 }};
const second = {{ destroyed: false, late: 0 }};
// Each instance owns its model: the callee consumes the model and strings
// it is handed, so two instances never share one.
const start = (instance, session) =>
  drive(instance, () => {load}({init}(), owned(session), owned('书'), owned('哈')));
const firstRun = start(first, 'first');
const secondRun = start(second, 'second');
await tick();
assert.deepEqual(log, [['mount', 'first'], ['mount', 'second']]);
// The first instance leaves while its export is pending.
first.destroyed = true;
// The NEW instance's reply arrives after the old one's.
parked.get('first').resolve('late:first');
parked.get('second').resolve('ok:second');
const firstModel = await firstRun;
const secondModel = await secondRun;
assert.equal(firstModel, undefined);
assert.equal(first.late, 1);
assert.equal(second.late, 0);
assert.equal(a2x_str_utf8(secondModel.note), 'ok:second');
// A late rejection of the destroyed instance is not an unhandled error
// either: it settles inside the runtime's outcome wrapper.
const third = {{ destroyed: false, late: 0 }};
parked.set('third', (() => {{ let resolve; let reject; const promise = new Promise((ok, bad) => {{ resolve = ok; reject = bad; }}); return {{ promise, resolve, reject }}; }})());
const thirdRun = start(third, 'third');
await tick();
third.destroyed = true;
parked.get('third').reject(new Error('迟到拒绝'));
assert.equal(await thirdRun, undefined);
assert.equal(third.late, 1);
await tick();
console.log('W2_INTERLEAVE_OK');
"#,
                init = emitted(
                    &compiled,
                    compiled.widget_runtime[0]
                        .initialize
                        .as_ref()
                        .expect("initializer")
                ),
            ),
        ),
    );
    let (ok, output) = run_node("web-calls-interleave", &script);
    assert!(ok && output.contains("W2_INTERLEAVE_OK"), "{output}");
    eprintln!(
        "PLAN-1350 W2 timing: w2_two_instances_interleave_and_a_late_reply_never_applies total={}ms",
        started.elapsed().as_millis()
    );
}

#[test]
fn w2_an_unbound_import_fails_closed_and_other_lanes_reject() {
    let started = Instant::now();
    let compiled = compiled_page();
    let flags = handler_symbol(&compiled, "Flags");
    let script = script_of(
        &compiled,
        &tail_with_symbols(
            &compiled,
            &format!(
                r#"
// No host import table: a synchronous Web call is a named trap, never a
// silent success.
delete globalThis.__a2xWebImports;
const initial = {init}();
assert.throws(
  () => {flags}(initial),
  (error) => error instanceof A2xTrap && error.code === 'Internal'
    && String(error.detail).includes(SYM.flagEnabled) && String(error.detail).includes('not bound'),
);
// An asynchronous one without the table is the same trap at the yield.
globalThis.__a2xWebImports = {{}};
assert.throws(
  () => {flags}(initial),
  (error) => error instanceof A2xTrap && String(error.detail).includes(SYM.flagEnabled),
);
const instance = {{ destroyed: false, late: 0 }};
await assert.rejects(
  () => drive(instance, () => {flags}(initial)),
  (error) => error instanceof A2xTrap && String(error.detail).includes(SYM.flagEnabled),
);
console.log('W2_UNBOUND_OK');
"#,
                init = emitted(
                    &compiled,
                    compiled.widget_runtime[0]
                        .initialize
                        .as_ref()
                        .expect("initializer")
                ),
            ),
        ),
    );
    let (ok, output) = run_node("web-calls-unbound", &script);
    assert!(ok && output.contains("W2_UNBOUND_OK"), "{output}");

    // The other emission lanes reject a package that calls a Web export by
    // name instead of emitting a broken call.
    let view = SemanticView::from_checked_age_package(&compiled.checked).expect("view");
    let context = FragmentProgramContext::from_view(&view);
    let suspending = view
        .functions()
        .iter()
        .find(|function| view.age_http_suspends(function.def_index))
        .expect("a suspending function");
    for lang in [
        ace_a2x_ts::ScriptLang::JavaScript,
        ace_a2x_ts::ScriptLang::TypeScript,
    ] {
        let error = ace_a2x_ts::emit_function_body_fragment(lang, &view, suspending, &context)
            .expect_err("a Web call needs the suspending widget host");
        assert!(
            error.detail.contains("Web call") || error.detail.contains("Web calls"),
            "{}: {}",
            error.code,
            error.detail
        );
    }
    eprintln!(
        "PLAN-1350 W2 timing: w2_an_unbound_import_fails_closed_and_other_lanes_reject total={}ms",
        started.elapsed().as_millis()
    );
}
