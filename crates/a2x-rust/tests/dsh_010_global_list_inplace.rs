//! Regression tests for in-place reads/writes of module-global `List<T>` and
//! `List<dynamic>` places in `ace-a2x-rust` (avoiding `O(N^2)` list clones in
//! `place_ref`, `ListGet`, and `ListSameRef`, supporting PLAN-010 `_js_heap`).

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn compile_pkg_inspect_and_run(
    modules: &[(&str, &str)],
    entry_pkg: &str,
    entry_fn: &str,
    tag: &str,
) -> (String, String) {
    let inputs: Vec<PackageModuleInput> = modules
        .iter()
        .map(|(id, src)| PackageModuleInput {
            package: "auto".into(),
            id: (*id).into(),
            version: "0".into(),
            source: (*src).into(),
            provider: None,
        })
        .collect();
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let bound = bind_packages_auto(&inputs, entry_pkg, &caps, FrontBudget::WORK_OWNED_64MIB)
        .unwrap_or_else(|e| panic!("{tag}: bind_packages_auto: {e:?}"));
    let resolved = ace_core::source::adapter::resolve_auto_package(&bound.program, &caps)
        .unwrap_or_else(|e| panic!("{tag}: resolve_auto_package: {e:?}"));
    ace_core::source::typecheck_with(&resolved, ace_core::source::SourceProfile::Auto)
        .unwrap_or_else(|e| panic!("{tag}: typecheck_with: {e:?}"));
    let parts = ace_core::source::emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        "packages",
        ace_core::source::SourceProfile::Auto,
    )
    .unwrap_or_else(|e| panic!("{tag}: emit: {e:?}"));
    let mut checked = ace_core::verify::verify_auto_language(parts.bundle)
        .unwrap_or_else(|e| panic!("{tag}: verify: {e:?}"));
    let plan = ace_core::verify::ModuleGlobalsPlan {
        init_order: bound.init_order.clone(),
        init_fns: bound
            .module_init_order
            .iter()
            .filter_map(|k| bound.module_init_fns.get(k).cloned())
            .collect(),
        facts: bound
            .globals
            .iter()
            .map(|(sym, decl)| ace_core::verify::GlobalFact {
                symbol: sym.clone(),
                name: decl.name.clone(),
                mutable: decl.mutable,
            })
            .collect(),
    };
    checked.set_module_globals(plan);
    let checked = Box::leak(Box::new(checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog =
        lower_language_program(&view, entry_fn).unwrap_or_else(|e| panic!("{tag}: lower: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, entry_fn);
    let generated_rs = fs
        .files
        .iter()
        .find(|(n, _)| n == "generated.rs")
        .map(|(_, c)| c.clone())
        .expect("generated.rs");

    let dir = std::env::temp_dir().join(format!("dsh_010_gap_{tag}_{}", std::process::id()));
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
        .arg(dir.join("main.rs"));
    let build = ace_core::link::run_contained_output(&mut compiler).expect("invoke rustc");
    assert!(
        build.status.success(),
        "{tag}: rustc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr),
    );
    let out = Command::new(&exe).output().expect("run compiled binary");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{tag}: binary failed ({}):\nstdout:\n{}\nstderr:\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        generated_rs,
    )
}

#[test]
fn global_lists_operate_in_place_without_cloning() {
    let state_src = r#"
var g_ints List<int> = List<int>.new()
var g_dyn List<dynamic> = List<dynamic>.new()

pub fn step_push(i int) {
    g_ints.push(i)
    g_dyn.push({ v: i * 2 })
    if g_ints.len() > 256 {
        var idx = g_ints.len() - 1
        g_ints.set(0, g_ints.get(idx))
        g_ints.remove(idx)
    }
    if g_dyn.len() > 256 {
        g_dyn.set(0, g_dyn.get(g_dyn.len() - 1))
        g_dyn.remove(g_dyn.len() - 1)
    }
}

pub fn ints_len() int {
    return g_ints.len()
}

pub fn dyn_len() int {
    return g_dyn.len()
}

pub fn sum_ints() int {
    var total = 0
    for i in 0..g_ints.len() {
        total = total + g_ints.get(i)
    }
    return total
}

pub fn check_dyn_last() int {
    var box_item dynamic = g_dyn.get(0)
    var val int = box_item.v
    return val
}
"#;
    let main_src = r#"
use state.step_push
use state.ints_len
use state.dyn_len
use state.sum_ints
use state.check_dyn_last

fn main() int {
    for i in 0..5000 {
        step_push(i)
    }
    print(ints_len())
    print(dyn_len())
    print(sum_ints())
    print(check_dyn_last())
    0
}
"#;
    let (out, generated_rs) = compile_pkg_inspect_and_run(
        &[("state", state_src), ("main", main_src)],
        "auto::main",
        "main",
        "global_list_inplace",
    );
    assert!(
        !generated_rs.contains("a2x_coll_list_clone(&AGE_GLOBAL_"),
        "expected global list ops to borrow in place, generated.rs still cloned:\n{generated_rs}"
    );
    assert!(
        generated_rs.contains("&mut AGE_GLOBAL_") && generated_rs.contains("&AGE_GLOBAL_"),
        "expected &mut AGE_GLOBAL_ / &AGE_GLOBAL_ in-place borrows in generated.rs:\n{generated_rs}"
    );
    // g_ints pushed 0..5000 while capping len to 256 by replacing slot 0 with
    // the removed tail on overflow. Final slot 0 is 4999, slots 1..256 are 1..255.
    // sum = 4999 + (255 * 256 / 2) = 4999 + 32640 = 37639.
    assert_eq!(out, "256\n256\n37639\n9998\nvalue:0\n");
}
