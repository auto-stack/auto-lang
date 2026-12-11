//! AutoPub PLAN-006 upstream closure tests:
//! - C1: records containing owned fields (`[]str`, nested records) pass through
//!   borrowed record parameters into constructors, `.clone()`, `let`/assign,
//!   field-set, and returns without `mir.aggregate-field-type` or
//!   `lower.clone-view-field`.
//! - C2: link-stage diagnostics carry module, enclosing function, 1-based line,
//!   module-local byte span, and humanized source type names.
//! - Recursive nominal records (`type Selector { parts []Selector }`) link
//!   cleanly across units in `ProgramSnapshot::link_with_checked_globals`.
//! - Project scripts can read multi-KB Unicode environment values without
//!   tripping `SlotBytes` / `InstrSteps` and print > 64 KiB stdout payloads.

#![cfg(windows)]

use std::time::Duration;

use auto_host_runtime::{AceModuleSpec, AceOutcome, AceRequest, AceRunReport};
use auto_lang_ace_host::project_script;

fn spec<'a>(id: &'a str, source: &'a str) -> AceModuleSpec<'a> {
    AceModuleSpec {
        package: "app",
        version: "1.0.0",
        id,
        source,
    }
}

fn run_project_script(modules: &[AceModuleSpec<'_>]) -> AceRunReport {
    let request = AceRequest {
        console: true,
        wall: Some(Duration::from_secs(30)),
        ..AceRequest::simple("")
    };
    project_script::run(modules, "app::main", &request, true, false)
}

#[test]
fn c1_record_param_with_owned_list_embeds_clones_and_returns() {
    let mod_types = concat!(
        "pub type Meta {\n",
        "    title str\n",
        "    authors []str\n",
        "}\n",
        "pub type Doc {\n",
        "    tag str\n",
        "    meta Meta\n",
        "}\n",
        "pub fn wrap_direct(tag str, m Meta) Doc {\n",
        "    return Doc(tag, m)\n",
        "}\n",
        "pub fn wrap_cloned(tag str, m Meta) Doc {\n",
        "    let copy = m.clone()\n",
        "    return Doc(tag, copy)\n",
        "}\n",
        "pub fn passthrough(m Meta) Meta {\n",
        "    return m\n",
        "}\n",
    );
    let main = concat!(
        "use types: Meta, Doc, wrap_direct, wrap_cloned, passthrough\n",
        "pub fn main() {\n",
        "    let m = Meta(\"T\", [\"A\", \"B\"])\n",
        "    let d1 = wrap_direct(\"x\", m)\n",
        "    let d2 = wrap_cloned(\"y\", m)\n",
        "    let m2 = passthrough(m)\n",
        "    print(d1.meta.title + \":\" + d1.meta.authors.len().to(str) + \",\" + d2.meta.authors.len().to(str) + \",\" + m2.title)\n",
        "}\n",
    );
    let report = run_project_script(&[spec("types", mod_types), spec("main", main)]);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected success, got: {:?}",
        report.outcome
    );
    let stdout = String::from_utf8_lossy(&report.console.expect("console").stdout).into_owned();
    assert_eq!(stdout.trim(), "T:2,2,T");
}

#[test]
fn c2_link_diagnostic_reports_module_function_line_span_and_source_type() {
    let mod_types = concat!(
        "pub type Note {\n",
        "    body str\n",
        "    tags []str\n",
        "}\n",
        "pub fn bad_move(n Note) int {\n",
        "    var xs []Note = []\n",
        "    xs.push(n.move)\n",
        "    return xs.len()\n",
        "}\n",
    );
    let main = concat!(
        "use types: Note, bad_move\n",
        "pub fn main() {\n",
        "    let n = Note(\"hi\", [\"k\"])\n",
        "    print(bad_move(n).to(str))\n",
        "}\n",
    );
    let report = run_project_script(&[spec("types", mod_types), spec("main", main)]);
    match &report.outcome {
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            span,
        } => {
            assert_eq!(stage, "link");
            assert_eq!(code, "mir.move-type");
            assert!(
                message.contains("app::types")
                    && message.contains("[fn bad_move]")
                    && message.contains("(line 7)")
                    && message.contains("app::types::Note"),
                "expected module, function, line, and source type name; got: {message}"
            );
            let sp = span.expect("module-local span");
            assert_eq!(&mod_types[sp.start as usize..sp.end as usize], "n.move");
        }
        other => panic!("expected link diagnostic, got: {other:?}"),
    }
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].module, "app::types");
    assert_eq!(report.diagnostics[0].function.as_deref(), Some("bad_move"));
    assert_eq!(report.diagnostics[0].stage, "link");
}

#[test]
fn recursive_nominal_record_links_across_modules() {
    let mod_sel = concat!(
        "pub type Selector {\n",
        "    kind str\n",
        "    parts []Selector\n",
        "}\n",
        "pub fn leaf(k str) Selector {\n",
        "    return Selector(k, [])\n",
        "}\n",
        "pub fn count_nodes(s Selector) int {\n",
        "    var n = 1\n",
        "    for p in s.parts {\n",
        "        n = n + count_nodes(p.clone())\n",
        "    }\n",
        "    return n\n",
        "}\n",
    );
    let mod_use = concat!(
        "use sel: Selector, leaf, count_nodes\n",
        "pub fn build_tree() Selector {\n",
        "    var kids []Selector = []\n",
        "    kids.push(leaf(\"a\"))\n",
        "    kids.push(leaf(\"b\"))\n",
        "    return Selector(\"and\", kids)\n",
        "}\n",
        "pub fn tree_size() int {\n",
        "    let t = build_tree()\n",
        "    return count_nodes(t)\n",
        "}\n",
    );
    let main = concat!(
        "use helper: tree_size\n",
        "pub fn main() {\n",
        "    print(tree_size().to(str))\n",
        "}\n",
    );
    let report = run_project_script(&[
        spec("sel", mod_sel),
        spec("helper", mod_use),
        spec("main", main),
    ]);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected recursive record across units to link & run, got: {:?}",
        report.outcome
    );
    let stdout = String::from_utf8_lossy(&report.console.expect("console").stdout).into_owned();
    assert_eq!(stdout.trim(), "3");
}

#[test]
fn project_script_reads_large_unicode_env_and_prints_over_64kib() {
    let key = "AUTOPUB_P006_LARGE_ENV_TEST";
    let payload: String = "双语排版验证材料-abc123\t".repeat(320); // > 5 KiB UTF-8, > 2800 UTF-16 units
    std::env::set_var(key, &payload);
    let main = concat!(
        "use env: get\n",
        "pub fn main() {\n",
        "    let v = get(\"AUTOPUB_P006_LARGE_ENV_TEST\")\n",
        "    var big = \"\"\n",
        "    var i = 0\n",
        "    while i < 12 {\n",
        "        big = big + v\n",
        "        i = i + 1\n",
        "    }\n",
        "    print(big)\n",
        "}\n",
    );
    let report = run_project_script(&[spec("main", main)]);
    std::env::remove_var(key);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected large env + >64KiB stdout to succeed, got: {:?}",
        report.outcome
    );
    let stdout = String::from_utf8(report.console.expect("console").stdout).expect("utf8 stdout");
    let expected = payload.repeat(12);
    assert!(stdout.len() > 65_536, "stdout must exceed 64 KiB, got {}", stdout.len());
    assert_eq!(stdout.trim_end_matches('\n'), expected);
}
