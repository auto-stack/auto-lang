//! PLAN-1348 (Phase D): fixed-length `[N]T` on A2R — the generated Rust is
//! built by a real rustc and run.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, lower_language_program};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

struct ScratchDir(std::path::PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("p1348-a2r-{tag}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn compile_and_run(modules: &[(&str, &str)], tag: &str) -> (String, String) {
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
    let bound = bind_packages_auto(&inputs, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB)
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
    checked.set_module_globals(ace_core::verify::ModuleGlobalsPlan {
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
    });
    let checked = Box::leak(Box::new(checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").unwrap_or_else(|e| panic!("{tag}: lower: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");
    let generated_rs = fs
        .files
        .iter()
        .find(|(n, _)| n == "generated.rs")
        .map(|(_, c)| c.clone())
        .expect("generated.rs");

    let scratch = ScratchDir::new(tag);
    let sub = scratch.path();
    for (name, content) in &fs.files {
        std::fs::write(sub.join(name), content).unwrap();
    }
    let exe = sub.join("prog.exe");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(sub.join("main.rs"));
    let build = ace_core::link::run_contained_output(&mut compiler).expect("invoke rustc");
    assert!(
        build.status.success(),
        "{tag}: rustc failed:\nstderr:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let out = Command::new(&exe).output().expect("run compiled binary");
    assert!(
        out.status.success(),
        "{tag}: binary failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (String::from_utf8_lossy(&out.stdout).into_owned(), generated_rs)
}

const MAIN: &str = r#"
fn take3(x [3]int) int {
    return x[0] * 100 + x[1] * 10 + x[2]
}

fn main() int {
    var a [3]int = [1, 2, 3]
    a[1] = 9
    var z [0]int = []
    var g [2][3]int = [[1, 2, 3], [4, 5, 6]]
    let before = g[1][2]
    g[1] = [7, 8, 9]
    g[1][2] = 0
    print(a[0] + a[1] + a[2] + a.len())
    print(z.len())
    print(take3(a))
    print(before * 100 + g[1][0] * 10 + g[0][2])
    print(g[1][2])
    0
}
"#;

#[test]
fn a2r_fixed_arrays_build_with_rustc_and_run() {
    let (out, generated_rs) = compile_and_run(&[("main", MAIN)], "arrays");
    assert_eq!(out, "16\n0\n193\n673\n0\nvalue:0\n");
    assert!(generated_rs.contains("A2xArray<"), "expected A2xArray in:\n{generated_rs}");
}

const MIXED_AND_SLICE: &str = r#"
fn main() int {
    var rows [][3]int = []
    var r1 [3]int = [1, 2, 3]
    var r2 [3]int = [4, 5, 6]
    rows.push(r1.move())
    rows.push(r2.move())

    var buckets [3][]int = [[10], [20, 30], []]
    buckets[2].push(40)

    var a [4]int = [10, 20, 30, 40]
    let s = a.slice(1, 3)

    print(rows.len())
    print(rows[1][2])
    print(buckets[0][0] + buckets[1][1] + buckets[2][0])
    print(s.len())
    print(s[0] + s[1])
    0
}
"#;

#[test]
fn a2r_mixed_dimensions_and_array_slice() {
    let (out, _generated_rs) = compile_and_run(&[("main", MIXED_AND_SLICE)], "mixed_slice");
    assert_eq!(out, "2\n6\n80\n2\n50\nvalue:0\n");
}

#[test]
fn a2r_scratch_dir_is_unique_and_cleans_up() {
    let d1 = ScratchDir::new("same");
    let d2 = ScratchDir::new("same");
    assert_ne!(d1.path(), d2.path());
    let p1 = d1.path().to_path_buf();
    let p2 = d2.path().to_path_buf();
    assert!(p1.exists() && p2.exists());
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _held = d1;
        panic!("simulated failure");
    }));
    assert!(res.is_err());
    assert!(
        !p1.exists(),
        "panicking owner must clean up only its own dir"
    );
    assert!(
        p2.exists(),
        "peer concurrent dir with same tag must stay intact"
    );
    drop(d2);
    assert!(!p2.exists());
}
