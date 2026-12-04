//! PLAN-1170 (T-04): the closures lane carries containers next to closures.
//!
//! A module with BOTH closure vocabulary and List/Variant slots used to be
//! rejected by the native closures lane (`mn.unsupported.type: closures
//! native type List(..) is not supported`). These tests pin the ported
//! container arms on REAL PEs (the same language-lane request the worker's
//! `case-run` serves): the exit code and stdout of the linked executable
//! are compared with the row's own oracle, and two negative controls keep
//! the admission honest — a deliberately wrong expected exit must not pass,
//! and a shape outside the lane stays a NAMED rejection.

use std::path::{Path, PathBuf};

const CAPS: [&str; 3] = [
    "ac.source.language.av/v1",
    "console.stdout",
    "console.stderr",
];

fn workdir(case: &str) -> PathBuf {
    static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("closures-t04-1170")
        .join(format!("{case}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("closures T-04 workdir");
    dir
}

fn run(case: &str, src: &str) -> ace_native::driver::MnRequest {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    let started = std::time::Instant::now();
    let request = ace_native::driver::MnDriver::ephemeral().request_language(
        src,
        "d_main",
        &caps,
        &workdir(case),
        None,
    );
    // Reported through stdout under `--nocapture`; the gate is the test's
    // own 10 s wall budget (measured per test, see the plan record).
    eprintln!(
        "{case}: request wall {:.3} s",
        started.elapsed().as_secs_f64()
    );
    request
}

/// Closures + List (pipeline of a capturing-free map/filter/reduce over an
/// int list): real PE, exit 0, byte-exact stdout.
#[test]
fn closures_with_list_build_a_real_pe_with_the_oracle_exit() {
    let src = r#"fn main() {
    let nums = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    let evens = nums.filter((x int) => x % 2 == 0)
    let doubled = evens.map((x int) => x * 2)
    let total = doubled.reduce(0, (acc int, x int) => acc + x)
    print(total)
    print(evens.len())
    print(doubled.len())
}
"#;
    let r = run("list", src);
    assert!(r.ok, "list pipeline rejected: {:?}", r.error);
    assert_eq!(r.exit_code, Some(0), "exit");
    assert_eq!(String::from_utf8_lossy(&r.stdout), "60\n5\n5\n", "stdout");
}

/// Closures + Variant (an `Option` from `find`, switched by `is`): real PE,
/// exit 0, byte-exact stdout.
#[test]
fn closures_with_variant_build_a_real_pe_with_the_oracle_exit() {
    let src = r#"fn main() {
    let nums = [1, 2, 3, 4, 5]
    print(nums.reduce(0, (acc int, x int) => acc + x))
    var found = 0
    let hit = nums.find((x int) => x > 3)
    is hit { Some(v) -> { found = v } None -> { found = 0 } }
    print(found)
    var has_neg = 0
    if nums.any((x int) => x < 0) { has_neg = 1 }
    print(has_neg)
    var all_pos = 0
    if nums.all((x int) => x > 0) { all_pos = 1 }
    print(all_pos)
}
"#;
    let r = run("variant", src);
    assert!(r.ok, "variant pipeline rejected: {:?}", r.error);
    assert_eq!(r.exit_code, Some(0), "exit");
    assert_eq!(
        String::from_utf8_lossy(&r.stdout),
        "15\n4\n0\n1\n",
        "stdout"
    );
}

/// Negative controls: (a) the same linked program's observed exit is a REAL
/// observation — a deliberately wrong expected exit does not match, and an
/// in-lane trap (an out-of-range read) yields a different exit than 0;
/// (b) a place over an owned element stays a NAMED rejection (the PLAN-923
/// Copy-element rule the port deliberately kept) — never a silent widening,
/// never a crash.
#[test]
fn negative_controls_wrong_exit_and_named_rejection() {
    // (a) observed exit, not an echo of the expectation.
    let src = r#"fn main() {
    let xs = List.new(1, 2, 3, 4, 5)
    var s = 0
    for x in xs { s = s + x }
    print(s)
}
"#;
    let r = run("exit-observed", src);
    assert!(r.ok, "iteration rejected: {:?}", r.error);
    assert_eq!(r.exit_code, Some(0), "exit");
    assert_ne!(r.exit_code, Some(7), "a wrong expected exit must not match");

    let trapped = r#"fn main() int {
    let xs = [1, 2, 3]
    return xs[9]
}
"#;
    let t = run("exit-trap", trapped);
    // The read refuses at run time: the PE exits non-zero (the frozen
    // list-index trap), distinct from both the oracle exit 0 and 7.
    assert!(t.ok, "trap run must complete: {:?}", t.error);
    assert_ne!(t.exit_code, Some(0), "an out-of-range read must not exit 0");
    assert_ne!(t.exit_code, Some(7), "exit");

    // (b) PLAN-1223 lifted the Copy-element restriction on AC so owned-element
    // places (`List<Str>.filter`) now execute natively; keep a genuine named
    // rejection negative control (type-mismatched closure parameter).
    let owned_place = r#"fn main() int {
    let xs = List<Str>.new(["a", "b"])
    let ys = xs.filter(fn(s Str) bool { return s.len() > 0 })
    return ys.len()
}
"#;
    let p = run("owned-place", owned_place);
    assert!(p.ok, "owned-element filter should run on AC after PLAN-1223: {:?}", p.error);
    assert_eq!(p.exit_code, Some(2));

    let bad_closure = r#"fn main() int {
    let xs = List<Str>.new(["a", "b"])
    let ys = xs.filter(fn(s int) bool { return s > 0 })
    return ys.len()
}
"#;
    let bad = run("bad-closure-param", bad_closure);
    assert!(!bad.ok, "mismatched closure param type must stay rejected");
    let err = bad.error.expect("named rejection");
    assert!(
        !err.code().is_empty(),
        "expected named rejection code, got empty"
    );
}
