//! PLAN-1334: Regression coverage for AutoPub PLAN-006 B1, B2, and B3:
//! - B2-span: `IndexAssign` (`xs[0] = item`) shifts `ia.base.span` to the owning module and reports the enclosing function name.
//! - B2-multi-diag: `project_script::run` preserves every diagnostic in `AceRunReport.diagnostics`.
//! - B2-verify-fn: `verify` / `typecheck` diagnostics carry the enclosing helper function name.
//! - B1: `-> str` functions returning accumulated strings (`out = out + ...`, loops, chained locals, mixed borrowed/owned branches) promote cleanly on ordinary Auto packages.
//! - B3: `List` element views (`for row in rows { jstrs(row) }`) pass as read-only call arguments, while `let`/`return`/`push` escapes remain rejected.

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
        wall: Some(Duration::from_secs(10)),
        ..AceRequest::simple("")
    };
    project_script::run(modules, "app::main", &request, true, false)
}

#[test]
fn p1334_b2_index_assign_span_points_to_owning_module_and_function() {
    let mod_a = "pub fn helper_a() int {\n    return 1\n}\n";
    let mod_b = concat!(
        "pub type Item {\n",
        "    name str\n",
        "}\n",
        "pub fn patch_item() int {\n",
        "    var xs = [Item(\"a\")]\n",
        "    let item = Item(\"b\")\n",
        "    xs[0] = item\n",
        "    return 0\n",
        "}\n",
    );
    let main = "use b: patch_item\nfn main() int {\n    return patch_item()\n}\n";
    let report = run_project_script(&[spec("a", mod_a), spec("b", mod_b), spec("main", main)]);
    match &report.outcome {
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            span,
        } => {
            assert_eq!(stage, "bind");
            assert_eq!(code, "source.move-required");
            assert!(
                message.contains("app::b") && message.contains("[fn patch_item]"),
                "expected app::b and [fn patch_item], got: {message}"
            );
            let sp = span.expect("span present");
            let slice = &mod_b[sp.start as usize..sp.end as usize];
            assert_eq!(slice, "xs", "expected `xs` in mod_b, got {slice:?}");
        }
        other => panic!("expected diagnostic, got {other:?}"),
    }
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].module, "app::b");
    assert_eq!(report.diagnostics[0].function.as_deref(), Some("patch_item"));
}

#[test]
fn p1334_b2_reports_all_diagnostics_with_functions_and_verify_names() {
    let mod_a = concat!(
        "pub type Item {\n",
        "    name str\n",
        "}\n",
        "pub fn first_bad() int {\n",
        "    var xs []Item = []\n",
        "    let x = Item(\"a\")\n",
        "    xs.push(x)\n",
        "    return 0\n",
        "}\n",
        "pub fn second_bad() int {\n",
        "    var ys []Item = []\n",
        "    let y = Item(\"b\")\n",
        "    ys.push(y)\n",
        "    return 0\n",
        "}\n",
    );
    let mod_b = concat!(
        "pub type Boxed {\n",
        "    label str\n",
        "}\n",
        "pub fn third_bad() int {\n",
        "    var zs = [Boxed(\"z\")]\n",
        "    let b = Boxed(\"w\")\n",
        "    zs[0] = b\n",
        "    return 0\n",
        "}\n",
    );
    let main = concat!(
        "use a: first_bad, second_bad\n",
        "use b: third_bad\n",
        "fn main() int {\n",
        "    return first_bad() + second_bad() + third_bad()\n",
        "}\n",
    );
    let report = run_project_script(&[spec("a", mod_a), spec("b", mod_b), spec("main", main)]);
    assert!(
        report.diag_count >= 3 && report.diagnostics.len() >= 3,
        "expected >=3 diagnostics, got count={} list={:?}",
        report.diag_count,
        report.diagnostics
    );
    let summary: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.module.as_str(), d.function.as_deref(), d.code.as_str()))
        .collect();
    assert!(summary.contains(&("app::a", Some("first_bad"), "source.move-required")));
    assert!(summary.contains(&("app::a", Some("second_bad"), "source.move-required")));
    assert!(summary.contains(&("app::b", Some("third_bad"), "source.move-required")));

    // Verify-stage diagnostic also carries the enclosing function name.
    let bad_verify = concat!(
        "pub fn helper_mismatch() int {\n",
        "    return \"not-an-int\"\n",
        "}\n",
        "fn main() int {\n",
        "    return helper_mismatch()\n",
        "}\n",
    );
    let verify_report = run_project_script(&[spec("main", bad_verify)]);
    assert_eq!(verify_report.diagnostics.len(), 1);
    assert_eq!(verify_report.diagnostics[0].stage, "verify");
    assert_eq!(verify_report.diagnostics[0].module, "app::main");
    assert_eq!(
        verify_report.diagnostics[0].function.as_deref(),
        Some("helper_mismatch")
    );
}

#[test]
fn p1334_b1_str_accumulators_promote_and_run_end_to_end() {
    let helper = concat!(
        "pub fn j3() str {\n",
        "    var out = \"\"\n",
        "    out = out + \"a\"\n",
        "    out = out + \"b\"\n",
        "    return out\n",
        "}\n",
        "pub fn join2(xs []str) str {\n",
        "    var out = \"\"\n",
        "    for s in xs {\n",
        "        out = out + s\n",
        "    }\n",
        "    return out\n",
        "}\n",
        "pub fn annotated_local(x str) str {\n",
        "    var out str = \"\"\n",
        "    out = out + x\n",
        "    return out\n",
        "}\n",
        "pub fn two_locals(x str) str {\n",
        "    var out = \"\"\n",
        "    out = out + x\n",
        "    var out2 = out\n",
        "    return out2\n",
        "}\n",
        "pub fn mixed_branch(flag bool, x str) str {\n",
        "    if flag {\n",
        "        return x\n",
        "    }\n",
        "    var out = \"\"\n",
        "    out = out + x + \"!\"\n",
        "    return out\n",
        "}\n",
        "pub fn borrow_id(x str) str {\n",
        "    var out = x\n",
        "    return out\n",
        "}\n",
    );
    let main = concat!(
        "use helper: j3, join2, annotated_local, two_locals, mixed_branch, borrow_id\n",
        "fn main() int {\n",
        "    print(j3())\n",
        "    print(join2([\"x\", \"y\"]))\n",
        "    print(annotated_local(\"k\"))\n",
        "    print(two_locals(\"q\"))\n",
        "    print(mixed_branch(true, \"m\"))\n",
        "    print(mixed_branch(false, \"m\"))\n",
        "    print(borrow_id(\"b\"))\n",
        "    return 0\n",
        "}\n",
    );
    let report = run_project_script(&[spec("helper", helper), spec("main", main)]);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected success, got {:?} ({:?})",
        report.outcome,
        report.diagnostics
    );
    let stdout = String::from_utf8_lossy(&report.console.expect("console").stdout).into_owned();
    assert_eq!(stdout, "ab\nxy\nk\nq\nm\nm!\nb\n");
}

#[test]
fn p1334_b3_list_elem_views_pass_as_args_and_reject_escapes() {
    let main_ok = concat!(
        "pub fn jstrs(xs []str) str {\n",
        "    var out = \"[\"\n",
        "    var i = 0\n",
        "    for s in xs {\n",
        "        if i > 0 {\n",
        "            out = out + \",\"\n",
        "        }\n",
        "        out = out + s\n",
        "        i = i + 1\n",
        "    }\n",
        "    return out + \"]\"\n",
        "}\n",
        "fn main() int {\n",
        "    var rows = [[\"a\", \"b\"], [\"c\"]]\n",
        "    var out = \"\"\n",
        "    for row in rows {\n",
        "        out = out + jstrs(row)\n",
        "    }\n",
        "    print(out)\n",
        "    return 0\n",
        "}\n",
    );
    let ok_report = run_project_script(&[spec("main", main_ok)]);
    assert!(
        matches!(ok_report.outcome, AceOutcome::Success { .. }),
        "expected success, got {:?} ({:?})",
        ok_report.outcome,
        ok_report.diagnostics
    );
    let stdout = String::from_utf8_lossy(&ok_report.console.expect("console").stdout).into_owned();
    assert_eq!(stdout, "[a,b][c]\n");

    // Escapes (`let`, `return`, `push`) must still be rejected with `source.view-escape`.
    let bad_let = "fn main() int {\n    var rows = [[\"a\"]]\n    for row in rows {\n        let copy_row = row\n    }\n    return 0\n}\n";
    let bad_push = "fn main() int {\n    var rows = [[\"a\"]]\n    var out = [[\"x\"]]\n    out.clear()\n    for row in rows {\n        out.push(row)\n    }\n    return 0\n}\n";
    let bad_ret = "fn take(rows List<List<str>>) List<str> {\n    for row in rows {\n        return row\n    }\n    return []\n}\nfn main() int {\n    return 0\n}\n";
    for (label, src) in [("let", bad_let), ("push", bad_push), ("return", bad_ret)] {
        let rep = run_project_script(&[spec("main", src)]);
        assert!(
            rep.diagnostics.iter().any(|d| d.code == "source.view-escape"),
            "{label}: expected source.view-escape, got {:?}",
            rep.diagnostics
        );
    }
}
