//! Tests for the compiler/runtime fixes supporting PLAN-001 (`Deque<T>`):
//! - Multi-module generic record + generic enum + `List<?T>.new()` in generic methods
//! - `Deque<int>`, `Deque<dynamic>`, `Deque<?int>` instantiation
//! - `dynamic == dynamic` / `!=` identity (`Rc::ptr_eq` for Objects)
//! - `List<?dynamic>.push(None)` / `.set(i, None)` option element rebinding
//! - `List<T>.same_ref(other)` backing-storage identity check

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, lower_language_program};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::compile_package_product_auto;
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn compile_and_run_multi_module(modules: &[(&str, &str)], tag: &str) -> String {
    let inputs: Vec<PackageModuleInput> = modules
        .iter()
        .map(|(id, src)| PackageModuleInput {
            package: "auto".into(),
            id: (*id).into(),
            version: "0.1.0".into(),
            source: (*src).into(),
            provider: None,
        })
        .collect();
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let mut product =
        compile_package_product_auto(&inputs, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB)
            .unwrap_or_else(|e| panic!("{tag}: compile_package_product_auto failed: {e:?}"));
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

    let dir = std::env::temp_dir().join(format!("dsh_001_gap_{tag}_{}", std::process::id()));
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
fn dsh_001_multi_module_generic_deque_dynamic_eq_option_and_same_ref() {
    let deque_mod = r#"
pub const MIN_CAPACITY int = 16

pub enum SlotTag<T> {
    Empty
    Filled(T)
}

pub type Deque<T> {
    buffer List<?T>
    head int
    count int

    static fn new() Deque<T> {
        var buf = List<?T>.new()
        var i = 0
        while i < MIN_CAPACITY {
            buf.push(None)
            i = i + 1
        }
        return Deque {
            buffer: buf,
            head: 0,
            count: 0,
        }
    }

    mut fn push_back(v T) {
        .buffer.set(.head + .count, Some(v))
        .count = .count + 1
    }

    mut fn pop_front() ?T {
        if .count == 0 {
            return None
        }
        var idx = .head
        var out = .buffer.get(idx).clone()
        .buffer.set(idx, None)
        .head = idx + 1
        .count = .count - 1
        return out
    }

    mut fn clear() {
        var next = List<?T>.new()
        var i = 0
        while i < MIN_CAPACITY {
            next.push(None)
            i = i + 1
        }
        .buffer = next
        .head = 0
        .count = 0
    }
}
"#;

    let main_mod = r#"
use deque.Deque
use deque.SlotTag
use deque.MIN_CAPACITY

fn main() int {
    // 1) Multi-module generic enum + const
    var tag = SlotTag<int>.Filled(MIN_CAPACITY)
    is tag {
        SlotTag.Empty -> { return 101 }
        SlotTag.Filled(n) -> {
            if n != 16 { return 102 }
        }
    }

    // 2) Deque<int>
    var di = Deque<int>.new()
    di.push_back(42)
    var p1 = di.pop_front()
    is p1 {
        None -> { return 103 }
        Some(v) -> {
            if v != 42 { return 104 }
        }
    }

    // 3) Deque<dynamic> + dynamic object identity (`Rc::ptr_eq`)
    var obj_a dynamic = { "tag": 1 }
    var obj_b dynamic = { "tag": 1 }
    if !(obj_a == obj_a) { return 105 }
    if obj_a == obj_b { return 106 }
    if !(obj_a != obj_b) { return 107 }

    var dd = Deque<dynamic>.new()
    dd.push_back(obj_a)
    dd.push_back(obj_b)
    var p2 = dd.pop_front()
    is p2 {
        None -> { return 108 }
        Some(got) -> {
            if !(got == obj_a) { return 109 }
            if got == obj_b { return 110 }
        }
    }

    // 4) Deque<?int> + List<?dynamic>.push(None) / .set(0, None)
    var opt_list = List<?dynamic>.new()
    opt_list.push(None)
    opt_list.push(Some(obj_a))
    opt_list.set(1, None)

    var dq_opt = Deque<?int>.new()
    dq_opt.push_back(None)
    dq_opt.push_back(Some(7))
    var p3 = dq_opt.pop_front()
    is p3 {
        None -> { return 111 }
        Some(inner) -> {
            is inner {
                None -> {}
                Some(x) -> { return 112 }
            }
        }
    }

    // 5) List<T>.same_ref(other) across clear()
    var before = dd.buffer
    var same_buf = dd.buffer
    if !before.same_ref(same_buf) { return 113 }
    dd.clear()
    if before.same_ref(dd.buffer) { return 114 }

    print("DSH_001_GAPS_OK")
    return 0
}
"#;

    let out = compile_and_run_multi_module(
        &[("deque", deque_mod), ("main", main_mod)],
        "deque_gaps",
    );
    assert!(out.contains("DSH_001_GAPS_OK"), "stdout={out}");
}
