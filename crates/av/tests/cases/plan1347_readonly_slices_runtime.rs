//! PLAN-1347: the read-only array slice `Slice<T>` on AV — the runtime
//! half of `plan1347_readonly_slices.rs` (ace-core). A slice is an
//! (owner, start, length) alias lowered to guarded reads of the owner, so
//! these tests pin: the answer equals the hand-indexed program and the
//! slice allocates nothing; an out-of-range index or bounds trap through
//! the owner's own index channel, positioned on the source expression;
//! the ordinary package closure carries the cross-module `Slice<T>`
//! parameter.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::abc_verify::LoadedModule;
use ace_av_core::av::{CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_core::source::compile_language_source;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::PackageModuleInput;
use ace_lowering::lower_checked_auto_language;
use ace_source_query::modules::packages::compile_package_product_auto;

// ---- single-module harness ----------------------------------------------

fn lower(src: &str) -> Result<LoadedModule, String> {
    let checked = compile_language_source(src, "p1347.at", &[])
        .map_err(|ds| format!("{ds:?}"))?
        .checked;
    let mir =
        lower_checked_auto_language(&checked, "d_main", 0x1347).map_err(|ds| format!("{ds:?}"))?;
    ace_av_core::mir_verify::verify_mir(&mir).map_err(|e| format!("{e:?}"))?;
    let wire = ace_av_core::abc::encode_abc(&mir).map_err(|e| format!("{e:?}"))?;
    ace_av_core::abc_verify::verify_abc_bytes(&wire.to_flat(), &mir.owner)
        .map_err(|e| format!("{e:?}"))
}

fn allocations(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.alloc_events().len())
}

fn releases(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.free_events().len())
}

fn live(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.live())
}

/// `(outcome, arena allocations)`; every owned buffer is released and the
/// arena is empty at the end, whatever the outcome.
fn run(src: &str, tag: &str) -> (ExecOutcome, usize) {
    let module = lower(src).unwrap_or_else(|e| panic!("{tag}: admission failed: {e}"));
    let (outcome, trace) =
        ace_av_core::av::execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    assert_eq!(
        allocations(&trace),
        releases(&trace),
        "{tag}: every allocation is released"
    );
    assert_eq!(live(&trace), 0, "{tag}: the arena is empty at the end");
    (outcome, allocations(&trace))
}

fn answer(src: &str, tag: &str) -> (i32, usize) {
    let (outcome, allocs) = run(src, tag);
    let ExecOutcome::Success { value, .. } = outcome else {
        panic!("{tag}: expected success, got {outcome:?}")
    };
    let Value::I32(v) = value else {
        panic!("{tag}: expected an i32, got {value:?}")
    };
    (v, allocs)
}

/// The `ListIndex` trap and the start offset of its source span.
fn list_index_trap(src: &str, tag: &str) -> usize {
    let (outcome, _) = run(src, tag);
    let ExecOutcome::Trap { kind, span } = outcome else {
        panic!("{tag}: expected the list index trap, got {outcome:?}")
    };
    assert_eq!(format!("{kind:?}"), "ListIndex", "{tag}: {outcome:?}");
    let span = span.unwrap_or_else(|| panic!("{tag}: the trap carries no span"));
    span.start as usize
}

const OWNER: &str = "fn main() int {\n var xs []int = [10, 20, 30]\n var s = xs.slice(0, 2)\n";

// ---- V-01: reads through the slice ---------------------------------------

/// `s[i]` and `s.len()` answer the owner's elements and add no
/// allocation: the same value and arena ledger as the hand-indexed
/// program (one buffer, the owner list).
#[test]
fn plan1347_v01_reads_match_the_hand_indexed_program() {
    let slice = format!("{OWNER} return s[0] * 100 + s[1] * 10 + s.len()\n}}\n");
    let hand =
        "fn main() int {\n var xs []int = [10, 20, 30]\n return xs[0] * 100 + xs[1] * 10 + 2\n}\n";
    assert_eq!(answer(&slice, "slice"), (1202, 1));
    assert_eq!(answer(hand, "hand"), (1202, 1));
}

/// An offset slice reads the owner's later elements; byte elements copy
/// as plain values.
#[test]
fn plan1347_v01_offset_and_byte_slices() {
    let (v, allocs) = answer(
        "fn main() int {\n var xs []int = [10, 20, 30, 40]\n var s = xs.slice(1, 3)\n return s[0] * 100 + s[1] * 10 + s.len()\n}\n",
        "offset",
    );
    // 20 * 100 + 30 * 10 + 2.
    assert_eq!((v, allocs), (2302, 1));
    let (v, allocs) = answer(
        "fn main() int {\n var b []byte = [1, 2, 3, 4]\n var s = b.slice(1, 3)\n return s[0] * 10 + s[1]\n}\n",
        "byte",
    );
    assert_eq!((v, allocs), (23, 1));
}

/// Several slices of one owner, in nested blocks, each passed on through a
/// `Slice<T>` parameter: still one buffer.
#[test]
fn plan1347_v01_slices_copy_nothing() {
    let src = "fn sum(s Slice<int>) int {\n return s[0] + s[1] + s[2]\n}\nfn main() int {\n var xs []int = [1, 2, 3, 4, 5, 6]\n var a = xs.slice(0, 3)\n var t = sum(a)\n if true {\n var b = xs.slice(3, 6)\n t = t + sum(b)\n}\n var c = xs.slice(3, 6)\n return t * 100 + sum(c) * 10 + xs.len()\n}\n";
    // (6 + 15) * 100 + (4 + 5 + 6) * 10 + 6.
    assert_eq!(answer(src, "many slices"), (2256, 1));
}

// ---- V-02: the traps ------------------------------------------------------

/// An index outside `0..s.len()` is the list index trap, positioned on the
/// index expression; the slice's length bounds it, not the owner's.
#[test]
fn plan1347_v02_index_outside_the_slice_traps() {
    let head = OWNER.len();
    let two = list_index_trap(&format!("{OWNER} return s[2]\n}}\n"), "index 2");
    let neg = list_index_trap(&format!("{OWNER} return s[-1]\n}}\n"), "index -1");
    assert_eq!(two, head + " return ".len(), "the trap sits on `s[2]`");
    assert_eq!(neg, two, "the trap sits on `s[-1]`");
    // The last element inside the slice still answers.
    let (v, _) = answer(&format!("{OWNER} return s[1]\n}}\n"), "index 1");
    assert_eq!(v, 20);
}

/// Bounds outside `0..=xs.len()`, or `lo > hi`, trap at the slice's
/// creation, on the `xs.slice(lo, hi)` expression.
#[test]
fn plan1347_v02_bad_bounds_trap_at_creation() {
    let head = "fn main() int {\n var xs []int = [10, 20, 30]\n return ".len();
    for (lo, hi) in [("5", "5"), ("-1", "2"), ("2", "1"), ("0", "4")] {
        let src = format!(
            "fn main() int {{\n var xs []int = [10, 20, 30]\n return xs.slice({lo}, {hi}).len()\n}}\n"
        );
        assert_eq!(
            list_index_trap(&src, &format!("bounds {lo}..{hi}")),
            head,
            "the trap sits on `xs.slice({lo}, {hi})`"
        );
    }
    // Both closed bounds are legal.
    let (v, _) = answer(
        "fn main() int {\n var xs []int = [10, 20, 30]\n return xs.slice(3, 3).len()\n}\n",
        "closed bounds",
    );
    assert_eq!(v, 0);
}

/// The bounds are ordinary integer expressions, evaluated once, in order,
/// before the slice exists.
#[test]
fn plan1347_v02_bounds_are_expressions() {
    let (v, allocs) = answer(
        "fn next(i int) int {\n return i + 1\n}\nfn main() int {\n var xs []int = [10, 20, 30]\n var s = xs.slice(next(0), 1 + 1)\n return s[0] * 10 + s.len()\n}\n",
        "bound expressions",
    );
    assert_eq!((v, allocs), (201, 1));
}

// ---- V-04 / V-05: the cross-module parameter -----------------------------

fn module(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(
    inputs: &[PackageModuleInput],
) -> Result<
    ace_source_query::modules::packages::PackageProduct,
    Vec<ace_core::source::packages::PackageDiagnostic>,
> {
    let caps = vec![
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
        ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string(),
    ];
    compile_package_product_auto(inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
}

/// `"Ok"` or `stage:code` of the first package diagnostic.
fn first_code(inputs: &[PackageModuleInput]) -> String {
    match compile(inputs) {
        Ok(_) => "Ok".to_string(),
        Err(ds) => format!("{:?}:{}", ds[0].diagnostic.stage, ds[0].diagnostic.code),
    }
}

fn run_package(tag: &str, inputs: &[PackageModuleInput]) -> (Value, usize, usize, usize) {
    let product = compile(inputs).unwrap_or_else(|ds| {
        panic!(
            "package compile failed: {}",
            ds.iter()
                .take(4)
                .map(|d| format!(
                    "{}:{:?}:{}: {}",
                    d.module, d.diagnostic.stage, d.diagnostic.code, d.diagnostic.message
                ))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    });
    // The store must close before its directory goes (Windows keeps open
    // handles): the target is dropped, then the directory is removed.
    let dir = std::env::temp_dir().join(format!("plan1347-pkg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let run = {
        let target = PackageAvTarget::cold(&dir, &product).expect("PackageAvTarget::cold");
        ace_av_core::execute_program(
            &target.current,
            &ExecLimits::default(),
            &CancelFlag::new(false),
        )
    };
    let _ = std::fs::remove_dir_all(&dir);
    let (outcome, trace) = run;
    let value = match outcome {
        ExecOutcome::Success { value, .. } => value,
        other => panic!("{tag}: expected package success, got {other:?}"),
    };
    (value, allocations(&trace), releases(&trace), live(&trace))
}

const LIB: &str = "pub fn pair(s Slice<int>) int {\n    return s[0] * 10 + s[1]\n}\n";

/// A `Slice<T>` parameter binds across modules for a slice binding and a
/// fresh slice: 45 + 5600, one buffer, the arena empty.
///
/// One slice function per closure: a callee unit exposing two list-taking
/// functions of different element types does not link, and a `[]byte`
/// owner is an `int` list while `List<byte>` is not (D-1347-01, both
/// pre-existing package limits independent of slices).
#[test]
fn plan1347_v04_v05_cross_module_slice_parameter() {
    let inputs = [module("main", "use app.lib.pair\nfn main() int {\n    var xs []int = [4, 5, 6]\n    var s = xs.slice(0, 2)\n    return pair(s) + pair(xs.slice(1, 3)) * 100\n}\n"), module("lib", LIB)];
    assert_eq!(first_code(&inputs), "Ok");
    let (value, a, r, l) = run_package("slice-param", &inputs);
    assert_eq!(value, Value::I32(5645));
    assert_eq!((a, l), (r, 0));
}

/// The owner list is not a slice argument, and the element type must
/// agree with the parameter's.
#[test]
fn plan1347_v04_v05_cross_module_slice_argument_mismatches_reject() {
    for (app, lib, code) in [
        ("use app.lib.pair\nfn main() int {\n    var xs []int = [4, 5, 6]\n    return pair(xs)\n}\n", LIB, "Bind:source.slice-argument"),
        ("use app.lib.count\nfn main() int {\n    var xs []int = [4, 5, 6]\n    return count(xs.slice(0, 2))\n}\n", "pub fn count(s Slice<byte>) int {\n    return s.len()\n}\n", "Verify:source.type-mismatch"),
    ] {
        let inputs = [module("main", app), module("lib", lib)];
        assert_eq!(first_code(&inputs), code, "{app}");
    }
}
