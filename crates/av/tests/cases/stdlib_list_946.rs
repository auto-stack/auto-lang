//! PLAN-946 T-02 stdlib list conformance: the frozen public slice
//! (`std.list.sum/find_first_gt/pop/total_len` from the real
//! `stdlib/ace/std/list.at` source) through the packages producer chain
//! under the AGGREGATES profile (PLAN-962 admission — List-typed public
//! parameters are the T-01-frozen home for public List algorithms),
//! observed on the AV end with independent hand-computed oracles.
//! Four-end producers, fault paths and resource ledgers are T-03/T-05
//! (T-03 wires the a2x producer ends — Rust/C exes, native mn — and the
//! fault legs; T-05 assembles the six-path coverage evidence).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::{
    compile_package_product_aggregates, stdlib_aggregates_inputs, stdlib_inputs,
};

fn app(source: &str) -> Vec<PackageModuleInput> {
    // The aggregates lane hosts aggregates-family modules: std.list only
    // (stdlib_aggregates_inputs). std.math/std.text are TextRecord-domain
    // modules and stay with the plain packages lane (pinned boundary below).
    let mut inputs = stdlib_aggregates_inputs();
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    });
    inputs
}
fn compile(
    inputs: &[PackageModuleInput],
) -> Result<
    ace_source_query::modules::packages::PackageProduct,
    Vec<ace_core::source::packages::PackageDiagnostic>,
> {
    compile_package_product_aggregates(
        inputs,
        "app::main",
        &[PACKAGES_CAPABILITY.into()],
        FrontBudget::WORK_OWNED_64MIB,
    )
}
fn run_av(tag: &str, source: &str) -> i32 {
    let product = compile(&app(source)).unwrap_or_else(|ds| {
        panic!(
            "compile {tag}: {} {} {}",
            ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
        )
    });
    let dir = std::env::temp_dir().join(format!("pkg946-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let av = PackageAvTarget::cold(&dir, &product).unwrap_or_else(|e| panic!("av {tag}: {e}"));
    let out = av.run_value().unwrap_or_else(|e| panic!("run {tag}: {e}"));
    std::fs::remove_dir_all(&dir).ok();
    match out {
        ace_av_core::contract::Value::I32(v) => v,
        other => panic!("{tag}: non-i32 entry result: {other:?}"),
    }
}

/// The reduction + query slice: sum([1..5])=15 and find_first_gt(...,3)=4
/// on the SAME list (the parameter is a borrow-shaped read — two public
/// calls over one owner), 15*100+4 = 1504.
#[test]
fn stdlib_list_946_sum_and_find_av() {
    let src = r#"
use std.list.sum
use std.list.find_first_gt
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    xs.push(4)
    xs.push(5)
    let s = sum(xs)
    let f = find_first_gt(xs, 3)
    is f {
        Some(v) -> { return s * 100 + v }
        None -> { return -1 }
    }
}
"#;
    assert_eq!(run_av("sum-find", src), 1504);
}

/// find_first_gt with no match takes the None branch (-1 oracle).
#[test]
fn stdlib_list_946_find_none_av() {
    let src = r#"
use std.list.find_first_gt
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    let f = find_first_gt(xs, 9)
    is f {
        Some(v) -> { return v }
        None -> { return -1 }
    }
}
"#;
    assert_eq!(run_av("find-none", src), -1);
}

/// Option-return/is-match isolation (same module, no stdlib call): does
/// the lane carry Some payloads at all?
#[test]
fn stdlib_list_946_option_roundtrip_local_av() {
    let src = r#"
fn mk(x int) ?int {
    if (x > 0) {
        return Some(x)
    }
    return None
}
fn main() int {
    let f = mk(5)
    is f {
        Some(v) -> { return 100 + v }
        None -> { return -1 }
    }
}
"#;
    assert_eq!(run_av("opt-local", src), 105);
}

/// Early-return-inside-for-in isolation (same module): the find shape
/// without the cross-module call.
#[test]
fn stdlib_list_946_find_shape_local_av() {
    let src = r#"
fn find_first_gt(xs List<int>, threshold int) ?int {
    for x in xs {
        if (x > threshold) {
            return Some(x)
        }
    }
    return None
}
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(4)
    let f = find_first_gt(xs, 3)
    is f {
        Some(v) -> { return 100 + v }
        None -> { return -1 }
    }
}
"#;
    assert_eq!(run_av("find-local", src), 104);
}

/// Argument-convention isolation (packages lane, SAME module): does a
/// same-module List param borrow like the single-module face (22)?
#[test]
fn stdlib_list_946_arg_convention_same_module_av() {
    let src = r#"
fn len_of(xs List<int>) int {
    return xs.len()
}
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    let a = len_of(xs)
    return a * 10 + xs.len()
}
"#;
    // Divergence dump for the fix record: the atom text around the call
    // in both lanes (single-module vs packages).
    let single = ace_core::source::compile_aggregates_source(src, "probe.at", &[]);
    match &single {
        Ok(cs) => {
            for line in cs.atom_text.lines() {
                if line.contains("len_of") || line.contains("main") || line.contains("list") {
                    println!("single| {line}");
                }
            }
        }
        Err(ds) => println!(
            "single compile err: {:?}",
            ds.first().map(|d| d.message.clone())
        ),
    }
    let product = compile(&app(src)).expect("packages compile");
    for line in product.compiled.atom_text.lines() {
        if line.contains("len_of") || line.contains("main") || line.contains("list") {
            println!("pkgs  | {line}");
        }
    }
    assert_eq!(run_av("arg-same-module", src), 22);
}

/// Argument-convention isolation (packages lane, CROSS module): the same
/// shape through the imported std.list function — the old 021_list_push_pop
/// public obligation (push 10/20/30, pop -> 30) on the typed ACE form:
/// left at len 2 (30*100+2 = 3002).
#[test]
fn stdlib_list_946_pop_hit_av() {
    let src = r#"
use std.list.pop
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    xs.push(30)
    let a = pop(xs)
    is a {
        Some(v) -> { return v * 100 + xs.len() }
        None -> { return 0 }
    }
}
"#;
    assert_eq!(run_av("pop-hit", src), 3002);
}

/// The ORIGINAL empty contract (old VM ListStorage::pop returned None):
/// pop on an empty list is Some/None-selectable, never a trap — -7 oracle.
#[test]
fn stdlib_list_946_pop_empty_none_av() {
    let src = r#"
use std.list.pop
fn main() int {
    var xs = List<int>.new()
    let a = pop(xs)
    is a {
        Some(v) -> { return v }
        None -> { return -7 }
    }
}
"#;
    assert_eq!(run_av("pop-empty", src), -7);
}

/// The owned-Str fold: total_len(["hello","world"]) = 10.
#[test]
fn stdlib_list_946_owned_str_total_len_av() {
    let src = r#"
use std.list.total_len
fn main() int {
    var xs = List<Str>.new()
    xs.push("hello")
    xs.push("world")
    return total_len(xs)
}
"#;
    assert_eq!(run_av("owned-str", src), 10);
}

/// Lane boundary (pinned): TextRecord-domain stdlib modules (std.text's
/// `str` family) are NOT part of the aggregates packages lane — the mixed
/// graph rejects with the named diagnostic, never silently.
/// PLAN-982（aggregates 文本入口裁定，round 198）：aggregates 面**参数位**
/// 开始收借用 `str`（受检文本入口专属），std.text 的拒因由 parse 的
/// `source.unsupported` 前移为车道门的 `source.text-entry-param`（非入口
/// fn 不得带 `str` 形参）——边界不变（具名拒、绝不静默），拒因更精确。
#[test]
fn stdlib_list_946_text_modules_not_in_aggregates_lane() {
    let mut inputs = stdlib_inputs();
    inputs.extend(stdlib_aggregates_inputs());
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: "use std.list.sum\nfn main() int { return 0 }".into(),
        provider: None,
    });
    let err = match compile(&inputs) {
        Ok(_) => panic!("mixed text+aggregates graph must reject"),
        Err(ds) => ds,
    };
    assert!(
        err.iter().any(|d| {
            d.module.contains("text")
                && matches!(
                    d.diagnostic.code.as_str(),
                    "source.unsupported" | "source.text-entry-param"
                )
                && d.diagnostic.message.contains("str")
        }),
        "expected the named str reject on std::text, got: {:?}",
        err.iter()
            .map(|d| (&d.module, d.diagnostic.code.as_str()))
            .collect::<Vec<_>>()
    );
}

/// std identity negative: a tampered `std.list` module is rejected before
/// binding (ace.stdlib-reserved — no user package can shadow the frozen
/// slice).
#[test]
fn stdlib_list_946_tampered_std_list_rejected() {
    let mut inputs = stdlib_aggregates_inputs();
    for input in inputs.iter_mut() {
        input.source = "pub fn sum(xs List<int>) int { return 1 }".into();
    }
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: "use std.list.sum\nfn main() int { return 0 }".into(),
        provider: None,
    });
    let err = match compile(&inputs) {
        Ok(_) => panic!("tampered std.list must reject"),
        Err(ds) => ds,
    };
    assert!(
        err.iter()
            .any(|d| d.diagnostic.code == "ace.stdlib-reserved"),
        "expected ace.stdlib-reserved, got: {:?}",
        err.iter()
            .map(|d| d.diagnostic.code.as_str())
            .collect::<Vec<_>>()
    );
}

/// T-03 ends programs: each runs on AV (value), Rust (rustc exe stdout),
/// C (cl exe stdout) and native/mn (exit code) with ONE independent
/// oracle per program.
const END_SUM_FIND: &str = r#"
use std.list.sum
use std.list.find_first_gt
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    xs.push(4)
    xs.push(5)
    let s = sum(xs)
    let f = find_first_gt(xs, 3)
    is f {
        Some(v) -> { return s * 100 + v }
        None -> { return -1 }
    }
}
"#;
const END_POP: &str = r#"
use std.list.pop
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    xs.push(30)
    let a = pop(xs)
    is a {
        Some(v) -> { return v * 100 + xs.len() }
        None -> { return 0 }
    }
}
"#;
const END_OWNED_STR: &str = r#"
use std.list.total_len
fn main() int {
    var xs = List<Str>.new()
    xs.push("hello")
    xs.push("world")
    return total_len(xs)
}
"#;

/// T-03 Rust end: real rustc compile + exe run per program, the stdout
/// oracle `value:<n>` (the wrapper prints the entry's i32 result).
fn rust_end(tag: &str, src: &str, want: i32) {
    let product = compile(&app(src)).expect("aggregates product");
    let store = std::env::temp_dir().join(format!("pkg946-rs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let mut rust = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946rs",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &product,
    )
    .unwrap_or_else(|e| panic!("rust a2x target: {e}"));
    let dir = store.join("build");
    std::fs::create_dir_all(&dir).unwrap();
    for (path, content) in &rust.current.files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    let exe = dir.join("pkg.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&dir);
    let built = auto_tool_execution::run_command_output(cmd).expect("rustc run");
    assert!(
        built.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = std::process::Command::new(&exe)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let out = String::from_utf8_lossy(&run.stdout).trim().to_string();
    std::fs::remove_dir_all(&store).ok();
    assert_eq!(
        out,
        format!("value:{want}"),
        "rust exe stdout oracle ({tag})"
    );
}

#[test]
fn stdlib_list_946_rust_end_sum_find() {
    rust_end("rs-sf", END_SUM_FIND, 1504);
}

#[test]
fn stdlib_list_946_rust_end_pop() {
    rust_end("rs-pop", END_POP, 3002);
}

#[test]
fn stdlib_list_946_rust_end_owned_str() {
    rust_end("rs-str", END_OWNED_STR, 10);
}

/// T-03 C end: real cl compile + exe run per program.
fn c_end(tag: &str, src: &str, want: i32) {
    let product = compile(&app(src)).expect("aggregates product");
    let store = std::env::temp_dir().join(format!("pkg946-c-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let mut c = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946c",
        "app",
        16 << 20,
        CTargetProvider::v1(),
        &product,
    )
    .unwrap_or_else(|e| panic!("c a2x target: {e}"));
    let dir = store.join("build");
    std::fs::create_dir_all(&dir).unwrap();
    for (path, content) in &c.current.files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    std::fs::write(dir.join("manifest.json"), &c.current.manifest).unwrap();
    let exe = dir.join("pkg_c.exe");
    ace_a2x_worker::crun::compile_c_fileset(&dir, &exe)
        .unwrap_or_else(|e| panic!("cl failed: {e}"));
    let run = std::process::Command::new(&exe)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let out = String::from_utf8_lossy(&run.stdout).trim().to_string();
    std::fs::remove_dir_all(&store).ok();
    assert_eq!(out, format!("value:{want}"), "c exe stdout oracle ({tag})");
}

#[test]
fn stdlib_list_946_c_end_sum_find() {
    c_end("c-sf", END_SUM_FIND, 1504);
}

#[test]
fn stdlib_list_946_c_end_pop() {
    c_end("c-pop", END_POP, 3002);
}

#[test]
fn stdlib_list_946_c_end_owned_str() {
    c_end("c-str", END_OWNED_STR, 10);
}

/// T-03 native/mn end: the collections lane bridge — real machine-code
/// build + exe run per program; the exit code carries the oracle.
fn native_end(tag: &str, src: &str, want: i32) {
    let product = compile(&app(src)).expect("aggregates product");
    let dir = std::env::temp_dir().join(format!("pkg946-mn-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    let built = driver
        .build_collections_checked(
            &product.compiled.checked,
            "d_main",
            &dir,
            &product.bound.input_hash,
            946,
        )
        .unwrap_or_else(|e| panic!("mn build: {e:?}"));
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&dir)
        .output()
        .expect("run mn exe");
    // the exit code IS the entry's i32 result (the collections wrapper
    // contract) — no success() gate; a trap would print MN-COLL-TRAP and
    // miss the oracle below.
    let code = run.status.code().unwrap_or(-1);
    if code != want {
        println!(
            "mn exe stderr tail ({tag}): {:?}",
            String::from_utf8_lossy(&run.stderr)
                .lines()
                .rev()
                .take(6)
                .collect::<Vec<_>>()
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(code, want, "native mn exit-code oracle ({tag})");
}

#[test]
fn stdlib_list_946_native_end_sum_find() {
    native_end("mn-sf", END_SUM_FIND, 1504);
}

#[test]
fn stdlib_list_946_native_end_pop() {
    native_end("mn-pop", END_POP, 3002);
}

#[test]
fn stdlib_list_946_native_end_owned_str() {
    native_end("mn-str", END_OWNED_STR, 10);
}

/// Native bisect: the same computation WITHOUT any cross-function call
/// (everything inline in main) — isolates the container emission from the
/// cross-unit call convention.
#[test]
fn stdlib_list_946_native_no_call_inline() {
    let src = r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    xs.push(4)
    xs.push(5)
    var total = 0
    for x in xs {
        total = total + x
    }
    var found = 0
    for x in xs {
        if (x > 3) {
            if (found == 0) {
                found = x
            }
        }
    }
    return total * 100 + found
}
"#;
    let product = compile(&app(src)).expect("aggregates product");
    let dir = std::env::temp_dir().join(format!("pkg946-mnnc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    let built = driver
        .build_collections_checked(
            &product.compiled.checked,
            "d_main",
            &dir,
            &product.bound.input_hash,
            946,
        )
        .unwrap_or_else(|e| panic!("mn build: {e:?}"));
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&dir)
        .output()
        .expect("run mn exe");
    println!(
        "mn-nc exe: code={:?} stderr-tail: {:?}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
            .lines()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
    );
    let code = run.status.code().unwrap_or(-1);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(code, 1504, "native inline oracle");
}

/// T-08 / V-08: a REAL cross-module public List call returning OWNED text
/// — the app's `strings` module takes the caller's list, moves the first
/// element out, and returns the owned Str; the caller RELEASES the list
/// (drop) and the surviving owned text still reads (5 for "hello").
#[test]
fn stdlib_list_946_cross_module_owned_text_survives_release_av() {
    let mut inputs = stdlib_aggregates_inputs();
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "strings".into(),
        source: "pub fn take_first(xs List<Str>) Str {
    return xs.remove(0)
}"
        .into(),
        provider: None,
    });
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: r#"
use app.strings.take_first
fn main() int {
    var xs = List<Str>.new()
    xs.push("hello")
    xs.push("world")
    let first Str = take_first(xs)
    xs.clear()
    return first.len()
}
"#
        .into(),
        provider: None,
    });
    let product = compile(&inputs).expect("cross-module owned-text product");
    let dir = std::env::temp_dir().join(format!("pkg946-xmod-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let av = PackageAvTarget::cold(&dir, &product).unwrap_or_else(|e| panic!("av: {e}"));
    let out = av.run_value().unwrap_or_else(|e| panic!("run: {e}"));
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(out, ace_av_core::contract::Value::I32(5));
}

/// T-08 / V-08 negative: a public function trying to RETURN a borrowed
/// element view rejects BEFORE any backend (`source.view-escape` — the
/// 962 frozen materialization rule).
#[test]
fn stdlib_list_946_cross_module_view_escape_rejected() {
    let mut inputs = stdlib_aggregates_inputs();
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "strings".into(),
        source: "pub fn peek(xs List<Str>) Str {
    return xs.get(0)
}"
        .into(),
        provider: None,
    });
    inputs.push(PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: "use app.strings.peek
fn main() int { return 0 }"
            .into(),
        provider: None,
    });
    let err = match compile(&inputs) {
        Ok(_) => panic!("view-escaping public return must reject"),
        Err(ds) => ds,
    };
    assert!(
        err.iter()
            .any(|d| d.diagnostic.code.contains("view-escape")),
        "expected the view-escape rejection, got: {:?}",
        err.iter()
            .map(|d| (d.module.as_str(), d.diagnostic.code.as_str()))
            .collect::<Vec<_>>()
    );
}

/// T-04 / V-04: a public algorithm's BODY change causes precise
/// dependency invalidation (only the edited module's segment identity
/// moves; std.list stays byte-stable), the FIRST run after the edit
/// yields the new value through the SAME incremental store (no stale
/// reuse, no cold-rebuild pretense), the a2x restore of an unchanged
/// product re-emits nothing, and a STALE receipt (pre-edit) is rejected
/// before use.
#[test]
fn stdlib_list_946_body_edit_invalidation_and_recovery() {
    let alg_src = |ret: &str| {
        format!(
            "pub fn total(xs List<int>) int {{
    var t = 0
    for x in xs {{
        t = t + x
    }}
    return t {ret}
}}"
        )
    };
    let main_src = r#"
use app.alg.total
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    xs.push(4)
    xs.push(5)
    return total(xs)
}
"#;
    let inputs = |alg: String| {
        let mut v = stdlib_aggregates_inputs();
        v.push(PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "alg".into(),
            source: alg,
            provider: None,
        });
        v.push(PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: main_src.into(),
            provider: None,
        });
        v
    };
    let p1 = compile(&inputs(alg_src(""))).expect("v1 product");
    let p2 = compile(&inputs(alg_src("+ 100"))).expect("v2 product (body edit)");
    // precise invalidation: only the edited module's segment moves
    let seg = |p: &ace_source_query::modules::packages::PackageProduct, m: &str| {
        p.bound
            .segments
            .iter()
            .find(|s| s.module == m)
            .map(|s| ace_core::runtime_contract::sha256_hex(s.source.as_bytes()))
            .unwrap()
    };
    assert_ne!(seg(&p1, "alg"), seg(&p2, "alg"), "body edit must move alg");
    assert_eq!(seg(&p1, "main"), seg(&p2, "main"), "main unchanged");
    assert_eq!(seg(&p1, "list"), seg(&p2, "list"), "std.list byte-stable");

    // first run after the edit, on the SAME store dir: the NEW value (115)
    let dir = std::env::temp_dir().join(format!("pkg946-t04-av-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let av1 = PackageAvTarget::cold(&dir, &p1).unwrap();
    assert_eq!(av1.run_value(), Ok(ace_av_core::contract::Value::I32(15)));
    let av2 = PackageAvTarget::cold(&dir, &p2).unwrap();
    assert_eq!(
        av2.run_value(),
        Ok(ace_av_core::contract::Value::I32(115)),
        "first run after the body edit must give the new value"
    );

    // a2x: unchanged product restores with zero re-emission
    let store = std::env::temp_dir().join(format!("pkg946-t04-rs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let mut rust = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946t4",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &p2,
    )
    .unwrap();
    let receipt = rust.receipt().unwrap();
    let restored = PackageA2xTarget::restore(
        &store,
        "pkg946t4",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &receipt,
        &p2,
    )
    .unwrap();
    assert_eq!(restored.stats().lower, 0, "restore re-lowers nothing");
    assert_eq!(restored.stats().print, 0, "restore re-prints nothing");
    assert_eq!(restored.current.files, rust.current.files);
    assert_eq!(restored.current.manifest, rust.current.manifest);
    let reopened = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946t4",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &p2,
    )
    .unwrap();
    assert_eq!(reopened.stats().lower, 0);
    assert_eq!(reopened.current.files, rust.current.files);
    assert_eq!(reopened.current.manifest, rust.current.manifest);
    drop(reopened);
    // stale receipt (pre-edit product) is rejected BEFORE use
    let mut stale = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946t4",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &p1,
    )
    .unwrap();
    let stale_receipt = stale.receipt().unwrap();
    match PackageA2xTarget::restore(
        &store,
        "pkg946t4",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &stale_receipt,
        &p2,
    ) {
        Ok(_) => panic!("a pre-edit receipt must not restore the edited product"),
        Err(e) => assert!(
            e.contains("mismatch") || e.contains("root"),
            "named stale reject, got: {e}"
        ),
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&store).ok();
}

/// T-04 / V-04: ELEMENT-TYPE and OPERATION-contract changes on the public
/// algorithm make the unchanged consumer reject with named diagnostics
/// BEFORE any backend (no silent cross-descriptor reuse).
#[test]
fn stdlib_list_946_element_type_and_arity_change_reject() {
    let main_src = r#"
use app.alg.total
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    return total(xs)
}
"#;
    let inputs = |alg: &str| {
        let mut v = stdlib_aggregates_inputs();
        v.push(PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "alg".into(),
            source: alg.into(),
            provider: None,
        });
        v.push(PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: main_src.into(),
            provider: None,
        });
        v
    };
    // element-type change: total now takes List<Str> — the int call site
    // must reject before any backend
    let elem_changed = compile(&inputs(
        "pub fn total(xs List<Str>) int {
    return xs.len()
}",
    ));
    match elem_changed {
        Ok(_) => panic!("element-type change must invalidate the consumer"),
        Err(ds) => {
            let codes: Vec<&str> = ds.iter().map(|d| d.diagnostic.code.as_str()).collect();
            println!("element-type change reject codes: {codes:?}");
            assert!(
                ds.iter()
                    .any(|d| d.diagnostic.code == "source.type-mismatch"),
                "element-type change rejects with source.type-mismatch, got {codes:?}"
            );
        }
    }
    // operation-contract change: arity (extra required param)
    let arity_changed = compile(&inputs(
        "pub fn total(xs List<int>, base int) int {
    return base
}",
    ));
    match arity_changed {
        Ok(_) => panic!("arity change must invalidate the consumer"),
        Err(ds) => {
            println!(
                "arity change reject codes: {:?}",
                ds.iter()
                    .map(|d| d.diagnostic.code.as_str())
                    .collect::<Vec<_>>()
            );
            assert!(
                ds.iter().any(|d| d.diagnostic.code == "source.argument"),
                "arity change rejects with source.argument, got {:?}",
                ds.iter()
                    .map(|d| d.diagnostic.code.as_str())
                    .collect::<Vec<_>>()
            );
        }
    }
}

/// T-05 / V-03+V-07 on the SOURCE lane: every owned-allocation attempt of
/// the sum program sweeps through the arena fault seam — each fault point
/// aborts typed (fault-injected Infra, never a language trap, never a
/// wrong success) leaving ZERO live buffers; clean control = 15.
#[test]
fn stdlib_list_946_fault_sweep_sum_program() {
    let src = END_SUM_FIND;
    let product = compile(&app(src)).expect("product");
    let bound = &product.bound;
    let init_names: Vec<String> = bound
        .module_init_order
        .iter()
        .filter_map(|k| bound.module_init_fns.get(k).map(|s| format!("d_{s}")))
        .collect();
    let mir = ace_lowering::lower_checked_closures_with_init(
        &product.compiled.checked,
        "d_main",
        0,
        &init_names,
    )
    .map_err(|e| format!("{e:?}"))
    .unwrap();
    let checked = ace_av_core::verify_mir(&mir)
        .map_err(|e| format!("{e:?}"))
        .unwrap();
    let wire = ace_av_core::abc::encode_abc(checked.module()).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_bytes(&wire.to_flat(), &checked.module().owner)
            .unwrap();
    let cancel = ace_av_core::CancelFlag::new(false);

    let clean = ace_av_core::owned_text::StrArena::new();
    let (out, _) = ace_av_core::av::execute_with_arena(
        &loaded,
        &ace_av_core::ExecLimits::default(),
        &cancel,
        clean.clone(),
    );
    assert!(
        matches!(
            out,
            ace_av_core::contract::ExecOutcome::Success {
                value: ace_av_core::contract::Value::I32(1504),
                ..
            }
        ),
        "{out:?}"
    );
    let attempts = clean.attempts();
    assert!(attempts >= 1, "the loop must own at least the list buffer");
    assert_eq!(clean.live(), 0);
    for k in 1..=attempts {
        let arena = ace_av_core::owned_text::StrArena::new();
        arena.set_fault_at(k);
        let (out, trace) = ace_av_core::av::execute_with_arena(
            &loaded,
            &ace_av_core::ExecLimits::default(),
            &cancel,
            arena,
        );
        assert!(
            !matches!(out, ace_av_core::contract::ExecOutcome::Success { .. }),
            "fault #{k} must not succeed: {out:?}"
        );
        let live = trace.arena.as_ref().map(|a| a.live()).unwrap_or(0);
        assert_eq!(live, 0, "fault #{k} leaked live owned buffers");
    }
}

/// T-05 / V-03: an out-of-bounds positional read on the SOURCE lane traps
/// `list-index` (the frozen OOB contract; the empty-remove trap was pinned
/// in p946_t01_probe).
#[test]
fn stdlib_list_946_oob_get_traps_list_index() {
    let src = r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    return xs.get(5)
}
"#;
    let product = compile(&app(src)).expect("product");
    let dir = std::env::temp_dir().join(format!("pkg946-oob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let av = PackageAvTarget::cold(&dir, &product).unwrap();
    let out = av.run_value();
    std::fs::remove_dir_all(&dir).ok();
    match out {
        Err(e) => assert!(
            e.contains("ListIndex") || e.contains("list-index"),
            "OOB must trap the list-index trap kind: {e}"
        ),
        Ok(v) => panic!("OOB read must trap, got {v:?}"),
    }
}

/// T-05: wrong element type on the SOURCE lane rejects before any backend
/// (the packages-lane mirror of the probe's single-module negative).
#[test]
fn stdlib_list_946_wrong_element_rejects_in_lane() {
    let src = r#"
fn main() int {
    var xs = List<int>.new()
    xs.push("not an int")
    return 0
}
"#;
    match compile(&app(src)) {
        Ok(_) => panic!("wrong element type must reject"),
        Err(ds) => assert!(
            ds.iter().any(|d| d.diagnostic.code != "source.infra"),
            "named source diagnostic, got {:?}",
            ds.iter()
                .map(|d| d.diagnostic.code.as_str())
                .collect::<Vec<_>>()
        ),
    }
}

/// T-05 / V-COVERAGE — the A2PY path: the same std.list program through
/// the Python provider (AXPY3 collections fileset) and the OS Python
/// runner, with the same independent oracle.
#[test]
fn stdlib_list_946_a2py_end_sum_find() {
    let product = compile(&app(END_SUM_FIND)).expect("aggregates product");
    let store = std::env::temp_dir().join(format!("pkg946-py-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let rt_hash = String::new();
    let py = ace_a2x_worker::pyrun::resolve_python(&rt_hash)
        .expect("OS Python interpreter required (missing Python cannot PASS)");
    let mut tgt = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946py",
        "app",
        16 << 20,
        ace_a2x_python::PythonTargetProvider::default(),
        &product,
    )
    .unwrap_or_else(|e| panic!("python a2x target: {e}"));
    let dir = store.join("build");
    std::fs::create_dir_all(&dir).unwrap();
    for (path, content) in &tgt.current.files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    let run = ace_a2x_worker::pyrun::run_py_fileset(&py, &dir, &[]).expect("run python fileset");
    let out = String::from_utf8_lossy(&run.stdout).trim().to_string();
    std::fs::remove_dir_all(&store).ok();
    assert_eq!(out, format!("value:{}", 1504), "python stdout oracle");
}

/// T-05 resource boundary on the a2x runtimes: the allocation-fault
/// environment knob (A2X_RT_FAULT_ALLOC) makes the FIRST list allocation
/// fail — the exe reports the typed trap (never a wrong success, never a
/// crash), mirroring 945's clone-fault leg for the collections channel.
#[test]
fn stdlib_list_946_rust_end_fault_env_traps_typed() {
    let product = compile(&app(END_SUM_FIND)).expect("aggregates product");
    let store = std::env::temp_dir().join(format!("pkg946-fault-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let mut rust = PackageA2xTarget::cold_aggregates(
        &store,
        "pkg946fl",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &product,
    )
    .unwrap();
    let dir = store.join("build");
    std::fs::create_dir_all(&dir).unwrap();
    for (path, content) in &rust.current.files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    let exe = dir.join("pkg.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&dir);
    let built = auto_tool_execution::run_command_output(cmd).expect("rustc run");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let mut run = std::process::Command::new(&exe);
    run.current_dir(&dir).env("A2X_RT_FAULT_ALLOC", "1");
    let out = run.output().expect("run rust exe");
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    std::fs::remove_dir_all(&store).ok();
    assert!(
        stdout.starts_with("trap:"),
        "the faulted run must report the typed trap, got: {stdout}"
    );
}

/// Grammar face (packages-aggregates): the admitted constructs parse —
/// List<int>/List<Str> params, for-in bodies, `?int` returns, the pop
/// body, if-inside-for with a PARENTHESIZED comparison — and the whole
/// frozen list.at parses. Since PLAN-1064 (T-MODULE-I / SD-MODULE),
/// `packages-modules` (`parse_package_source`) closes the unparenthesized
/// `if a > t {` condition-expr gap so canonical module sources parse,
/// while `packages-aggregates-ct` keeps rejecting the unparenthesized
/// var-RHS + same-line brace ambiguity unless parenthesized.
#[test]
fn stdlib_list_946_grammar_face() {
    let admitted = [
        "pub fn f() int {\n    return 0\n}",
        "pub fn f(xs int) int {\n    return 0\n}",
        "pub fn f(xs List<int>) int {\n    return 0\n}",
        "pub fn f(xs List<Str>) int {\n    var t = 0\n    for x in xs {\n        t = t + 1\n    }\n    return t\n}",
        "pub fn find_first_gt(xs List<int>, threshold int) ?int {\n    for x in xs {\n        if (x > threshold) {\n            return Some(x)\n        }\n    }\n    return None\n}",
        "pub fn pop(xs List<int>) ?int {\n    if xs.len() == 0 {\n        return None\n    }\n    return Some(xs.remove(xs.len() - 1))\n}",
        "pub fn f(a int, t int) int {\n    if (a > t) {\n        return 1\n    }\n    return 0\n}",
    ];
    for src in admitted {
        ace_core::source::packages::parse_package_source_aggregates(
            src,
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap_or_else(|ds| panic!("must parse under packages-aggregates: {ds:?} — {src}"));
    }
    let ambiguous = "pub fn f(a int, t int) int {\n    if a > t {\n    }\n    return 0\n}";
    assert!(
        ace_core::source::packages::parse_package_source(
            ambiguous,
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .is_ok(),
        "packages-modules closed the condition-expr gap for unparenthesized `if a > t {{` (PLAN-1064)"
    );
    assert!(
        ace_core::source::packages::parse_package_source_aggregates(
            ambiguous,
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .is_err(),
        "unparenthesized var-RHS condition must reject under the aggregates face"
    );
    // and the plain face still rejects for-in (collections-family stmt).
    assert!(
        ace_core::source::packages::parse_package_source(
            "pub fn f(xs List<int>) int {\n    for x in xs {\n    }\n    return 0\n}",
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .is_err(),
        "plain packages face must keep rejecting for-in"
    );
}

/// The frozen base face stays intact: a List-typed public function in an
/// app module still rejects under the plain (text-record) packages path —
/// the aggregates lane is the only public home for List parameters
/// (T-01 freeze). App-only inputs: std.list itself does not parse under
/// the plain grammar (for-in is collections-family).
#[test]
fn stdlib_list_946_base_packages_path_still_rejects_list_params() {
    let inputs = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: "fn id(xs List<int>) int { return 0 }\nfn main() int { return 0 }".into(),
        provider: None,
    }];
    let err = match ace_source_query::modules::packages::compile_package_product(
        &inputs,
        "app::main",
        &[PACKAGES_CAPABILITY.into()],
        FrontBudget::WORK_OWNED_64MIB,
    ) {
        Ok(_) => panic!("base packages path must keep rejecting List parameters"),
        Err(ds) => ds,
    };
    // The plain packages face never admitted parameterized types: the
    // binder rejects `List` as an unknown module type (source.module-
    // symbol) BEFORE resolve's list-value-context could fire — the
    // single-module collections face's own freeze is pinned separately
    // in p946_t01_probe.
    assert!(
        err.iter()
            .any(|d| d.diagnostic.code == "source.module-symbol"),
        "expected the binder's unknown-type reject, got: {:?}",
        err.iter()
            .map(|d| d.diagnostic.code.as_str())
            .collect::<Vec<_>>()
    );
}
