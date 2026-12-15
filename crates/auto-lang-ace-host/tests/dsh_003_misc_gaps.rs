//! Tests for compiler/runtime fixes supporting PLAN-003 (`vendor/cosmokit/src/misc.ts`):
//! - Re-entrant `FnMut` closure capture of `Object` / `Dyn` (`Rc` handle shared via `a2x_dyn_share`)
//! - Enclosing scope observes object mutations after closure returns
//! - Language-level `fail(...)` thrown inside closure aborts HOF iteration cleanly and is catchable

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, lower_language_program};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::compile_package_product_auto;
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn compile_and_run_single(src: &str, tag: &str) -> String {
    let inputs = [PackageModuleInput {
        package: "auto".into(),
        id: "main".into(),
        version: "0.1.0".into(),
        source: src.into(),
        provider: None,
    }];
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let mut product =
        compile_package_product_auto(&inputs, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB)
            .unwrap_or_else(|errs| {
                let msg = errs
                    .into_iter()
                    .map(|e| format!("{}:{}:{}", e.module, e.diagnostic.code, e.diagnostic.message))
                    .collect::<Vec<_>>()
                    .join("\n");
                panic!("{tag}: compile failed:\n{msg}");
            });
    let plan = ace_core::verify::ModuleGlobalsPlan {
        init_order: product.bound.init_order.clone(),
        init_fns: product
            .bound
            .module_init_order
            .iter()
            .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
            .collect(),
        facts: product
            .bound
            .globals
            .iter()
            .map(|(sym, decl)| ace_core::verify::GlobalFact {
                symbol: sym.clone(),
                name: decl.name.clone(),
                mutable: decl.mutable,
            })
            .collect(),
    };
    product.compiled.checked.set_module_globals(plan);
    let view = SemanticView::from_checked(&product.compiled.checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").unwrap_or_else(|e| panic!("{tag}: lower: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("dsh_003_gap_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fs.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let exe = dir.join(if cfg!(windows) { "prog.exe" } else { "prog" });
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(dir.join("main.rs"))
        .current_dir(&dir);
    let build = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        build.status.success(),
        "{tag}: rustc failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).current_dir(&dir).output().expect("run exe");
    assert!(
        run.status.success(),
        "{tag}: exe failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout).to_string();
    let _ = std::fs::remove_dir_all(&dir);
    stdout
}

#[test]
fn dsh_003_closure_object_capture_fnmut_reentrancy_and_abort() {
    let src = r#"
fn visit_entries(cb fn(Str, int) bool) int {
    var keys = List<Str>.new()
    keys.push("2")
    keys.push("10")
    keys.push("b")
    keys.push("a")
    var kept = 0
    var i = 0
    while i < 4 {
        var k = keys.get(i).clone()
        if cb(k, i + 1) {
            kept = kept + 1
        }
        i = i + 1
    }
    return kept
}

fn main() int {
    var log = { "count": 0, "last": "" }
    var kept = visit_entries((k Str, n int) => {
        var c int = log.count
        log.count = c + 1
        log.last = k.clone()
        return k != "10"
    })
    var lc int = log.count
    var ll Str = log.last

    var abort_log = { "count": 0, "stopped_at": "" }
    var caught = false
    try {
        visit_entries((k Str, n int) => {
            var c int = abort_log.count
            abort_log.count = c + 1
            abort_log.stopped_at = k.clone()
            if k == "10" {
                fail("stop-at-10")
            }
            return true
        })
    } catch _ {
        caught = true
    }
    var ac int = abort_log.count
    var as_key Str = abort_log.stopped_at
    if kept == 3 && lc == 4 && ll == "a" && caught && ac == 2 && as_key == "10" {
        print("CLOSURE_OBJ_OK")
    }
    return 0
}
"#;
    let out = compile_and_run_single(src, "closure_obj");
    assert!(out.contains("CLOSURE_OBJ_OK"), "unexpected output:\n{out}");
}

#[test]
fn dsh_003_closure_returns_record_static_and_instance_method() {
    let src = r#"
type Boxed {
    val_n int
    label Str

    static fn make(n int, s Str) Boxed {
        return Boxed { val_n: n, label: s }
    }

    fn bump(delta int, suffix Str) Boxed {
        return Boxed { val_n: .val_n + delta, label: .label + suffix }
    }
}

fn apply_boxed(src Boxed, f fn(Boxed, Str) Boxed) Boxed {
    var suffix = ":ok".clone()
    return f(src, suffix)
}

fn main() int {
    var b0 = Boxed.make(10, "base")
    var r1 = apply_boxed(b0, (b Boxed, tag Str) => {
        return Boxed.make(b.val_n + 5, b.label + tag)
    })
    var r2 = apply_boxed(r1, (b Boxed, tag Str) => {
        var next = b.bump(7, tag)
        return next
    })
    print("BOX|" + r1.label + "|" + r2.label)
    if r2.val_n == 22 && r2.label == "base:ok:ok" {
        print("CLOSURE_REC_METHOD_OK")
    }
    return 0
}
"#;
    let out = compile_and_run_single(src, "closure_rec_method");
    assert!(out.contains("CLOSURE_REC_METHOD_OK"), "unexpected output:\n{out}");
}
