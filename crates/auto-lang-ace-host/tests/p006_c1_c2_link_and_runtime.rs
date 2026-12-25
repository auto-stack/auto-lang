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
    assert!(
        stdout.len() > 65_536,
        "stdout must exceed 64 KiB, got {}",
        stdout.len()
    );
    assert_eq!(stdout.trim_end_matches('\n'), expected);
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static PROJECT_BUDGET_ENV_LOCK: Mutex<()> = Mutex::new(());

struct ProjectBudgetEnvGuard(&'static str, Option<std::ffi::OsString>);

impl ProjectBudgetEnvGuard {
    fn set_var(key: &'static str, value: Option<&str>) -> Self {
        let previous = std::env::var_os(key);
        match value {
            Some(v) => std::env::set_var(key, v),
            None => std::env::remove_var(key),
        }
        Self(key, previous)
    }
    fn set(value: Option<&str>) -> Self {
        Self::set_var(project_script::PROJECT_MAX_STEPS_ENV, value)
    }
}

impl Drop for ProjectBudgetEnvGuard {
    fn drop(&mut self) {
        match self.1.take() {
            Some(v) => std::env::set_var(self.0, v),
            None => std::env::remove_var(self.0),
        }
    }
}

fn run_budget_source(source: &str, wall: Duration, cancel: Option<&AtomicBool>) -> AceRunReport {
    let request = AceRequest {
        console: true,
        wall: Some(wall),
        cancel,
        ..AceRequest::simple("")
    };
    project_script::run(&[spec("main", source)], "app::main", &request, true, false)
}

#[test]
fn project_step_budget_env_overrides_steps_and_restores_default() {
    let _lock = PROJECT_BUDGET_ENV_LOCK.lock().unwrap();
    let source = concat!(
        "pub fn main() {\n",
        "    var i = 0\n",
        "    var acc = 0\n",
        "    while i < 20000 {\n",
        "        acc = (acc + i) % 10007\n",
        "        i = i + 1\n",
        "    }\n",
        "    print(acc.to(str))\n",
        "}\n",
    );

    {
        let _env = ProjectBudgetEnvGuard::set(Some("10000"));
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(&report.outcome, AceOutcome::ResourceDenied { kind, .. } if kind == "InstrSteps"),
            "explicit 10k step budget must exhaust on this loop, got: {:?}",
            report.outcome
        );
    }
    {
        let _env = ProjectBudgetEnvGuard::set(Some("2000000"));
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(&report.outcome, AceOutcome::Success { steps, .. } if *steps > 10_000),
            "explicit 2M budget must raise the local cap and complete, got: {:?}",
            report.outcome
        );
        assert_eq!(
            std::env::var(project_script::PROJECT_MAX_STEPS_ENV)
                .ok()
                .as_deref(),
            Some("2000000"),
            "runner must not mutate the host environment"
        );
    }
    {
        let _env = ProjectBudgetEnvGuard::set(None);
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "unset budget after prior run returns to the default floor, got: {:?}",
            report.outcome
        );
    }
}

#[test]
fn project_step_budget_invalid_values_fall_back_and_keep_wall_and_cancel() {
    let _lock = PROJECT_BUDGET_ENV_LOCK.lock().unwrap();
    let finite = concat!(
        "pub fn main() {\n",
        "    var i = 0\n",
        "    while i < 2000 {\n",
        "        i = i + 1\n",
        "    }\n",
        "    print(i.to(str))\n",
        "}\n",
    );
    for raw in [
        Some(""),
        Some("-5"),
        Some("0"),
        Some("abc"),
        Some("1000000001"),
        Some("999999999999999999999999"),
    ] {
        let _env = ProjectBudgetEnvGuard::set(raw);
        let report = run_budget_source(finite, Duration::from_secs(8), None);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "invalid budget {raw:?} must fall back to the working default, got: {:?}",
            report.outcome
        );
    }

    let infinite = concat!(
        "pub fn main() {\n",
        "    var i = 0\n",
        "    while i >= 0 {\n",
        "        i = i + 1\n",
        "    }\n",
        "}\n",
    );
    {
        let _env = ProjectBudgetEnvGuard::set(Some("500000000"));
        let report = run_budget_source(infinite, Duration::from_millis(300), None);
        assert!(
            matches!(&report.outcome, AceOutcome::ResourceDenied { kind, .. } if kind.contains("Wall")),
            "raised step budget must keep the wall budget, got: {:?}",
            report.outcome
        );
    }
    {
        let _env = ProjectBudgetEnvGuard::set(Some("500000000"));
        let timer_flag = Arc::new(AtomicBool::new(false));
        let handle = std::thread::spawn({
            let f = Arc::clone(&timer_flag);
            move || {
                std::thread::sleep(Duration::from_millis(100));
                f.store(true, Ordering::SeqCst);
            }
        });
        let report = run_budget_source(infinite, Duration::from_secs(8), Some(timer_flag.as_ref()));
        handle.join().unwrap();
        assert!(
            matches!(report.outcome, AceOutcome::Cancelled),
            "cancel must stay active with raised budget: {:?}",
            report.outcome
        );
    }
}

#[test]
fn project_slot_budget_explicit_limit_still_enforces_memory_and_fallback() {
    let _lock = PROJECT_BUDGET_ENV_LOCK.lock().unwrap();
    let source = concat!(
        "pub fn main() {\n",
        "    var xs []str = []\n",
        "    var i = 0\n",
        "    while i < 3000 {\n",
        "        xs.push(\"abcdefghij0123456789\")\n",
        "        i = i + 1\n",
        "    }\n",
        "    print(xs.len().to(str))\n",
        "}\n",
    );
    {
        let _slot =
            ProjectBudgetEnvGuard::set_var(project_script::PROJECT_MAX_SLOT_BYTES_ENV, None);
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "default 8 MiB slot budget must allow 3000 strings: {:?}",
            report.outcome
        );
    }
    {
        let _slot = ProjectBudgetEnvGuard::set_var(
            project_script::PROJECT_MAX_SLOT_BYTES_ENV,
            Some("65536"),
        );
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(&report.outcome, AceOutcome::ResourceDenied { kind, .. } if kind == "SlotBytes"),
            "explicit 64 KiB slot budget must still refuse live slot growth via SlotBytes, got: {:?}",
            report.outcome
        );
    }
    for raw in ["", "-1", "0", "abc", "268435457", "18446744073709551616"] {
        let _slot =
            ProjectBudgetEnvGuard::set_var(project_script::PROJECT_MAX_SLOT_BYTES_ENV, Some(raw));
        let report = run_budget_source(source, Duration::from_secs(8), None);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "invalid slot budget {raw:?} must fall back to default 8 MiB (not relax or break), got: {:?}",
            report.outcome
        );
    }
}
