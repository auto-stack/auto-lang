//! PLAN-1338: ACE P0/P1 memory-safety acceptance suite (AV leg + shared source checks).
//!
//! Covers V-01..V-08 for the ordinary AV language pipeline and host view/cancellation
//! lifecycle without relaxing any existing language or runtime assertions.

use ace_av::console_host::ConsoleCapture;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_observed, execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::host::{ConsoleHost, HostError, Stream, STDOUT};
use ace_av_core::verify_mir;
use ace_core::source::compile_language_source;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_foreign_contract::{ForeignView, ViewEvent, ViewReleaseReason};
use ace_lowering::lower_checked_auto_language;
use ace_source_query::modules::packages::compile_package_product_auto;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

fn load_lang(source: &str, caps: &[&str]) -> LoadedModule {
    let caps_vec: Vec<String> = caps.iter().map(|s| (*s).to_string()).collect();
    let checked = compile_language_source(source, "plan1338.at", &caps_vec)
        .unwrap_or_else(|ds| panic!("compile_language_source failed: {ds:?}"));
    let mir = lower_checked_auto_language(&checked.checked, "d_main", 0)
        .unwrap_or_else(|e| panic!("lower_checked_auto_language failed: {e:?}"));
    verify_mir(&mir).unwrap_or_else(|e| panic!("verify_mir failed: {e:?}"));
    let abc = encode_abc(&mir).expect("encode_abc");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("verify_abc_bytes")
}

fn check_lang_err(source: &str) -> Result<(), String> {
    let checked = compile_language_source(source, "plan1338.at", &[])
        .map_err(|ds| format!("frontend:{}:{}", ds[0].code, ds[0].message))?;
    let mir = lower_checked_auto_language(&checked.checked, "d_main", 0)
        .map_err(|e| format!("lower:{e:?}"))?;
    verify_mir(&mir).map_err(|e| format!("verify:{e:?}"))?;
    let abc = encode_abc(&mir).map_err(|e| format!("encode:{e:?}"))?;
    let loaded = verify_abc_bytes(&abc.to_flat(), &mir.owner).map_err(|e| format!("abc:{e:?}"))?;
    let (outcome, trace) = execute_observed(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
    assert_zero_residue(&trace);
    match outcome {
        ExecOutcome::Success { .. } => Ok(()),
        other => Err(format!("exec:{other:?}")),
    }
}

fn assert_zero_residue(trace: &ExecTrace) -> (usize, usize) {
    assert_eq!(trace.frames_remaining, 0, "frames must drain cleanly at exit");
    let arena = trace.arena.as_ref().expect("observed execution attaches arena");
    let alloc_ids: BTreeSet<u64> = arena.alloc_events().iter().map(|e| e.id).collect();
    let free_ids: BTreeSet<u64> = arena.free_events().iter().map(|e| e.id).collect();
    assert_eq!(
        alloc_ids.len(),
        arena.alloc_events().len(),
        "duplicate alloc IDs detected"
    );
    assert_eq!(
        free_ids.len(),
        arena.free_events().len(),
        "double-free ID detected"
    );
    assert_eq!(alloc_ids, free_ids, "alloc IDs and free IDs must match 1-to-1");
    assert_eq!(arena.live(), 0, "arena live count must reach zero");
    (alloc_ids.len(), free_ids.len())
}

fn run_av_value(source: &str) -> (Value, ExecTrace) {
    let module = load_lang(source, &[]);
    let (outcome, trace) = execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    match outcome {
        ExecOutcome::Success { value, .. } => (value, trace),
        other => panic!("expected ExecOutcome::Success, got {other:?}"),
    }
}

fn run_av_pkg(tag: &str, modules: &[(&str, &str)]) -> (Value, usize, usize) {
    let inputs: Vec<PackageModuleInput> = modules
        .iter()
        .map(|(id, src)| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: (*id).into(),
            source: (*src).into(),
            provider: None,
        })
        .collect();
    let caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string(),
    ];
    let product = compile_package_product_auto(&inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
        .unwrap_or_else(|ds| panic!("package compile failed: {ds:?}"));
    let dir = std::env::temp_dir().join(format!("plan1338-av-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (outcome, trace) = {
        let target = PackageAvTarget::cold(&dir, &product).expect("PackageAvTarget::cold");
        ace_av_core::execute_program(&target.current, &ExecLimits::default(), &CancelFlag::new(false))
    };
    let _ = std::fs::remove_dir_all(&dir);
    let (allocs, frees) = assert_zero_residue(&trace);
    match outcome {
        ExecOutcome::Success { value, .. } => (value, allocs, frees),
        other => panic!("expected package success, got {other:?}"),
    }
}

/// V-01: D-962-C4 frozen aggregates source (`k.get(0)` and `k.get(1)`) vs legal consumer
/// (`xs.get(0).get(0) == 1`) and narrow collections boundary (`source.list-value-context`).
#[test]
fn v01_d962_c4_nested_list_move_and_narrow_collections_boundary() {
    let legal = "fn main() int {\n    var k = [1, 2]\n    var xs = List<List<int>>.new()\n    xs.push(k.move)\n    return xs.get(0).get(0)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(legal, "d_main")
        .expect("legal nested move in aggregates executes");
    assert_eq!(run.value, 1);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    // Both `k.get(0)` (audit replay) and `k.get(1)` (debt wording) must fail specifically at MIR ownership.
    for expr in ["k.get(0)", "k.get(1)"] {
        let bad = format!(
            "fn main() int {{\n    var k = [1, 2]\n    var xs = List<List<int>>.new()\n    xs.push(k.move)\n    return {expr}\n}}"
        );
        let agg_err = ace_av::collections_864_support::compile_and_execute_aggregates(&bad, "d_main")
            .err()
            .expect("reading moved List k must reject on aggregates");
        assert!(
            agg_err.contains("mir.use-after-move"),
            "expected mir.use-after-move for {expr}, got: {agg_err}"
        );

        let ord_err = check_lang_err(&bad).expect_err("ordinary AV must also reject moved nested List");
        assert!(
            ord_err.contains("use-after-move"),
            "ordinary AV expected use-after-move for {expr}, got: {ord_err}"
        );
    }

    // Contrast: narrow collections profile rejects nested List type/value before ownership checks.
    let narrow_src = "fn main() int {\n    var xs = List<List<int>>.new()\n    return 0\n}\n";
    let narrow_err = ace_core::source::compile_collections_source(narrow_src, "narrow.at", &[])
        .err()
        .expect("narrow collections rejects nested List");
    assert!(
        narrow_err.iter().any(|d| d.code == "source.list-value-context"),
        "expected source.list-value-context boundary, got: {narrow_err:?}"
    );
}

/// V-02: Two-module AV project with explicit `.move` List and Record parameters vs borrow contrast
/// and post-move read/write/double-move rejections.
#[test]
fn v02_cross_module_explicit_list_move_and_borrow() {
    let prod = r#"
pub fn take_sum(xs List<int>) int {
    return xs.get(0) + xs.get(1)
}
pub fn peek_len(xs List<int>) int {
    return xs.len()
}
"#;
    let main_move = r#"
use app.prod.take_sum
fn main() int {
    var pair = [40, 2]
    return take_sum(pair.move)
}
"#;
    let (v, allocs, frees) = run_av_pkg("v02_move", &[("prod", prod), ("main", main_move)]);
    assert_eq!(v, Value::I32(42));
    assert!(allocs > 0 && allocs == frees);

    let main_borrow = r#"
use app.prod.peek_len
fn main() int {
    var pair = [40, 2]
    let n = peek_len(pair)
    return pair.get(0) + n
}
"#;
    let (vb, allocs_b, frees_b) = run_av_pkg("v02_borrow", &[("prod", prod), ("main", main_borrow)]);
    assert_eq!(vb, Value::I32(42));
    assert!(allocs_b > 0 && allocs_b == frees_b);

    // Negative controls on single/two-module move misuse: read after move, write after move, double move.
    let err_read = check_lang_err(
        "fn take_sum(xs List<int>) int { return xs.get(0) + xs.get(1) }\nfn main() int {\n    var p = [40, 2]\n    let s = take_sum(p.move)\n    return s + p.get(0)\n}",
    )
    .unwrap_err();
    assert!(err_read.contains("use-after-move"), "got: {err_read}");

    let err_write = check_lang_err(
        "fn take_sum(xs List<int>) int { return xs.get(0) }\nfn main() int {\n    var p = [40, 2]\n    let _s = take_sum(p.move)\n    p.push(9)\n    return 0\n}",
    )
    .unwrap_err();
    assert!(
        err_write.contains("use-after-move") || err_write.contains("moved"),
        "got: {err_write}"
    );

    let err_double = check_lang_err(
        "fn take_sum(xs List<int>) int { return xs.get(0) }\nfn main() int {\n    var p = [40, 2]\n    let a = take_sum(p.move)\n    let b = take_sum(p.move)\n    return a + b\n}",
    )
    .unwrap_err();
    assert!(err_double.contains("use-after-move"), "got: {err_double}");
}

/// V-03: Branches, loops (0/N iterations), call success vs error exit, try/catch/finally, and rebinding.
#[test]
fn v03_control_flow_move_reinit_and_error_merge() {
    let valid_merge = r#"
fn consume(s Str) int { return s.len() }
fn main() int {
    var msg = "alpha".clone()
    let flag = true
    var acc = 0
    if flag {
        acc = consume(msg.move)
    } else {
        acc = consume(msg.move)
    }
    msg = "beta_ok".clone()
    acc = acc + msg.len()
    var i = 0
    while i < 3 {
        let tmp = "loop".clone() + "!"
        acc = acc + tmp.len()
        i = i + 1
    }
    try {
        let g = "err_src".clone()
        if acc > 0 { fail("handled") }
        acc = acc + g.len()
    } catch e {
        acc = acc + e.len()
    } finally {
        let tail = "fin".clone()
        acc = acc + tail.len()
    }
    return acc
}
"#;
    let (v, trace) = run_av_value(valid_merge);
    // alpha(5) + beta_ok(7) + 3*(5) + handled(7) + fin(3) = 37
    assert_eq!(v, Value::I32(37));
    let (allocs, frees) = assert_zero_residue(&trace);
    assert!(allocs >= 6 && allocs == frees);

    // Negative control: single-arm move without reinit makes reading `msg` after `if` illegal.
    let single_arm = r#"
fn consume(s Str) int { return s.len() }
fn main() int {
    var msg = "alpha".clone()
    let flag = false
    if flag {
        let _x = consume(msg.move)
    }
    return msg.len()
}
"#;
    let err = check_lang_err(single_arm).unwrap_err();
    assert!(err.contains("use-after-move"), "expected use-after-move, got: {err}");
}

/// V-04: Same-source ownership scenarios (mut-reborrow, owned-transfer, use-after-move, mut-alias-rejected)
/// with per-ID alloc/free verification on AV ordinary lane.
#[test]
fn v04_same_source_ownership_and_per_id_events() {
    let reborrow = r#"
type P {
    n int
}
fn bump(mut p P) {
    p.n = p.n + 2
}
fn main() int {
    var p = P(40)
    bump(p.mut)
    return p.n
}
"#;
    let (v, trace) = run_av_value(reborrow);
    assert_eq!(v, Value::I32(42));
    assert_zero_residue(&trace);

    let transfer = r#"
fn eat(s Str) int { return s.len() }
fn main() int {
    let s = "transfer_42".clone()
    return eat(s.move)
}
"#;
    let (vt, trace_t) = run_av_value(transfer);
    assert_eq!(vt, Value::I32(11));
    let (at, ft) = assert_zero_residue(&trace_t);
    assert!(at >= 1 && at == ft);

    let uam = check_lang_err(
        "fn eat(s Str) int { return s.len() }\nfn main() int {\n    let s = \"abc\".clone()\n    let n = eat(s.move)\n    return n + s.len()\n}",
    )
    .unwrap_err();
    assert!(uam.contains("use-after-move"), "got: {uam}");

    let mut_alias = check_lang_err(
        "type P {\n    n int\n}\nfn pair(mut a P, mut b P) int { return a.n + b.n }\nfn main() int {\n    var p = P(1)\n    return pair(p.mut, p.mut)\n}",
    )
    .unwrap_err();
    assert!(mut_alias.contains("mut-conflict"), "got: {mut_alias}");
}

/// V-05: Interpolated text loop for 0, 1, 2, 32 iterations + integer & exit-branch controls on AV.
#[test]
fn v05_av_loop_interpolated_text_bounded_live() {
    for count in [0, 1, 2, 32] {
        let src = format!(
            "fn main() int {{\n    var n = 0\n    while n < {count} {{\n        print(f\"a=${{n}}\")\n        n = n + 1\n    }}\n    return 0\n}}"
        );
        let module = load_lang(&src, &[STDOUT]);
        let mut host = ConsoleCapture::default();
        let (outcome, trace) = execute_sched(
            &module,
            &ExecLimits::default(),
            &CancelFlag::new(false),
            &mut host,
        );
        assert!(matches!(outcome, ExecOutcome::Success { value: Value::I32(0), .. }), "{outcome:?}");
        assert!(host.stderr.is_empty(), "unexpected stderr on count={count}");
        let expected_out: String = (0..count).map(|i| format!("a={i}\n")).collect();
        assert_eq!(String::from_utf8_lossy(&host.stdout), expected_out);
        let (allocs, frees) = assert_zero_residue(&trace);
        if count > 0 {
            assert!(allocs >= count && allocs == frees);
        } else {
            assert_eq!(allocs, 0);
        }
    }

    // Integer control (zero allocations) and continue/break/return control.
    let (v_int, t_int) = run_av_value("fn main() int {\n    var s = 0\n    var i = 0\n    while i < 32 { s = s + i; i = i + 1 }\n    return s\n}");
    assert_eq!(v_int, Value::I32(496));
    assert_eq!(assert_zero_residue(&t_int), (0, 0));

    let ctrl_src = r#"
fn main() int {
    var i = 0
    while i < 5 {
        let s = f"k=${i}"
        i = i + 1
        if i == 2 { continue }
        if i == 4 { break }
        print(s)
    }
    return 0
}
"#;
    let m_ctrl = load_lang(ctrl_src, &[STDOUT]);
    let mut h_ctrl = ConsoleCapture::default();
    let (o_ctrl, t_ctrl) = execute_sched(&m_ctrl, &ExecLimits::default(), &CancelFlag::new(false), &mut h_ctrl);
    assert!(matches!(o_ctrl, ExecOutcome::Success { value: Value::I32(0), .. }));
    assert_eq!(String::from_utf8_lossy(&h_ctrl.stdout), "k=0\nk=2\n");
    assert_zero_residue(&t_ctrl);
}

/// V-06: Repeated read-only queries (0, 1, 100 times) and observation ON/OFF equivalence on AV.
#[test]
fn v06_av_query_purity_and_observation_invariance() {
    let src = r#"
fn main() int {
    var acc = 0
    var i = 0
    while i < 3 {
        let s = f"v=${i}"
        acc = acc + s.len()
        i = i + 1
    }
    return acc
}
"#;
    let module = load_lang(src, &[]);
    // Off (no trace/capture) vs On (`execute_observed` + repeated queries 0, 1, 100 times).
    let arena_plain = ace_av_core::owned_text::StrArena::new();
    let (out_plain, _) = ace_av_core::av::execute_with_arena(
        &module,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        arena_plain.clone(),
    );
    let val_plain = match out_plain {
        ExecOutcome::Success { value: Value::I32(v), .. } => v,
        other => panic!("{other:?}"),
    };
    // Query 0, 1, 100 times on arena_plain without changing state.
    let snap = (arena_plain.live(), arena_plain.alloc_events().len(), arena_plain.free_events().len());
    for _ in 0..100 {
        assert_eq!(arena_plain.live(), snap.0);
        assert_eq!(arena_plain.alloc_events().len(), snap.1);
        assert_eq!(arena_plain.free_events().len(), snap.2);
    }

    let (val_obs, trace_obs) = run_av_value(src);
    assert_eq!(val_obs, Value::I32(val_plain));
    let arena_obs = trace_obs.arena.as_ref().unwrap();
    let a_len = arena_obs.alloc_events().len();
    let f_len = arena_obs.free_events().len();
    for _ in 0..100 {
        assert_eq!(arena_obs.live(), 0);
        assert_eq!(arena_obs.alloc_events().len(), a_len);
        assert_eq!(arena_obs.free_events().len(), f_len);
    }
}

struct CancelConsole {
    calls: u32,
}

impl ConsoleHost for CancelConsole {
    fn retained_bytes(&self) -> usize {
        0
    }
    fn write(&mut self, _stream: Stream, _bytes: &[u8], cancel: &CancelFlag) -> Result<(), HostError> {
        self.calls += 1;
        cancel.store(true, Ordering::Relaxed);
        Err(HostError::Cancelled)
    }
}

/// V-07: Host view session generation switch, cancellation, late callback ignored,
/// shared view released exactly once on last holder close, and subsequent legal run.
#[test]
fn v07_av_host_session_generation_cancel_and_reopen() {
    static RELEASE_COUNTS: Mutex<Option<BTreeMap<u64, u32>>> = Mutex::new(None);
    static NEXT_OWNER: AtomicU64 = AtomicU64::new(100);
    unsafe extern "C" fn release_owner(owner: u64) {
        let mut guard = RELEASE_COUNTS.lock().unwrap();
        let map = guard.get_or_insert_with(BTreeMap::new);
        *map.entry(owner).or_insert(0) += 1;
    }
    fn rel_count(owner: u64) -> u32 {
        RELEASE_COUNTS.lock().unwrap().as_ref().and_then(|m| m.get(&owner).copied()).unwrap_or(0)
    }

    let mut table = ace_av_core::foreign_exec::ForeignStubTable::new(1);
    let views = table.views();
    views.enable_observation();

    // Session gen=1 registers owner A and cancels/bumps generation to gen=2.
    let owner_a = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let buf_a = Box::into_raw(vec![1u8; 64].into_boxed_slice()) as *const u8;
    let vid_a = views
        .register(ForeignView { ptr: buf_a, len: 64, owner: owner_a, generation: 1 }, release_owner)
        .expect("register gen 1 view A");
    let shared_a = views.share(vid_a).expect("share A");
    views.close(vid_a).expect("close primary A while shared_a stays alive");
    assert_eq!(rel_count(owner_a), 0, "owner A must remain live while shared handle held");

    // Cancel / generation bump from A(1) -> B(2) releases remaining handle once and rejects late A accesses.
    table.bump_generation();
    assert_eq!(rel_count(owner_a), 1, "owner A released exactly once on generation switch");
    assert_eq!(views.at(shared_a, 0).unwrap_err().code, "view.stale-generation");

    // Late registration claiming old generation=1 is rejected and freed once immediately.
    let owner_late = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let buf_late = Box::into_raw(vec![2u8; 32].into_boxed_slice()) as *const u8;
    let err_late = views
        .register(ForeignView { ptr: buf_late, len: 32, owner: owner_late, generation: 1 }, release_owner)
        .unwrap_err();
    assert_eq!(err_late.code, "view.stale-generation");
    assert_eq!(rel_count(owner_late), 1);

    // Session B (generation=2) proceeds normally and frees cleanly on close.
    let owner_b = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let buf_b = Box::into_raw(vec![3u8; 16].into_boxed_slice()) as *const u8;
    let vid_b = views
        .register(ForeignView { ptr: buf_b, len: 16, owner: owner_b, generation: 2 }, release_owner)
        .expect("register gen 2 view B");
    views.close(vid_b).expect("close B");
    assert_eq!(rel_count(owner_b), 1);
    assert_eq!(views.live_view_count(), 0);
    assert!(views.events().iter().any(|e| matches!(
        e,
        ViewEvent::OwnerReleased { owner, reason: ViewReleaseReason::LastHolderClosed } if *owner == owner_b
    )));

    // Also confirm AV runtime cancellation releases all live owned text before subsequent run.
    let cancel_mod = load_lang("fn main() int { let s = \"cancel\".clone(); print(s); return 1 }", &[STDOUT]);
    let mut host = CancelConsole { calls: 0 };
    let (co, ct) = execute_sched(&cancel_mod, &ExecLimits::default(), &CancelFlag::new(false), &mut host);
    assert!(matches!(co, ExecOutcome::Cancelled));
    assert_eq!(host.calls, 1);
    assert_zero_residue(&ct);

    let (ok_val, ok_trace) = run_av_value("fn main() int { let s = \"after_cancel\".clone(); return s.len() }");
    assert_eq!(ok_val, Value::I32(12));
    assert_zero_residue(&ok_trace);

    // Reclaim raw boxed buffers manually since release_owner only counted events.
    unsafe {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(buf_a as *mut u8, 64)));
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(buf_late as *mut u8, 32)));
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(buf_b as *mut u8, 16)));
    }
    let _ = AtomicU32::new(0);
}

/// V-08: Sustained memory-safety acceptance under `ace-perf` (`::performance::`):
/// warmup 1 batch + 10 measured batches × 100 iterations combining text loop & cancel/reopen,
/// enforcing zero live residue at every quiescent checkpoint and constant bounded allocs/batch.
pub mod performance {
    use super::*;

    #[test]
    fn plan1338_v08_av_sustained_memory_bounds() {
        let loop_mod = load_lang(
            "fn main() int {\n    var i = 0\n    while i < 8 {\n        let s = f\"b=${i}\"\n        print(s)\n        i = i + 1\n    }\n    return 0\n}",
            &[STDOUT],
        );
        let cancel_mod = load_lang("fn main() int { let s = \"x\".clone(); print(s); return 0 }", &[STDOUT]);

        let run_batch = |ops: usize| -> (usize, usize) {
            let mut total_allocs = 0usize;
            let mut max_per_op = 0usize;
            for step in 0..ops {
                if step % 10 == 9 {
                    let mut h = CancelConsole { calls: 0 };
                    let (co, ct) = execute_sched(
                        &cancel_mod,
                        &ExecLimits::default(),
                        &CancelFlag::new(false),
                        &mut h,
                    );
                    assert!(matches!(co, ExecOutcome::Cancelled));
                    let (a, f) = assert_zero_residue(&ct);
                    assert_eq!(a, f);
                    total_allocs += a;
                    max_per_op = max_per_op.max(a);
                } else {
                    let mut h = ConsoleCapture::default();
                    let (lo, lt) = execute_sched(
                        &loop_mod,
                        &ExecLimits::default(),
                        &CancelFlag::new(false),
                        &mut h,
                    );
                    assert!(matches!(lo, ExecOutcome::Success { value: Value::I32(0), .. }));
                    let (a, f) = assert_zero_residue(&lt);
                    assert_eq!(a, f);
                    total_allocs += a;
                    max_per_op = max_per_op.max(a);
                }
            }
            (total_allocs, max_per_op)
        };

        let (warm_allocs, warm_max) = run_batch(100);
        let mut batch_allocs = Vec::new();
        for batch in 1..=10 {
            let (allocs, max_op) = run_batch(100);
            assert_eq!(allocs, warm_allocs, "batch {batch} alloc count drifted");
            assert!(max_op <= warm_max, "batch {batch} max_op exceeded bound");
            batch_allocs.push(allocs);
        }
        eprintln!(
            "plan1338_v08_av_sustained_memory_bounds: warmup_allocs={warm_allocs}, max_op={warm_max}, batches={batch_allocs:?}"
        );
    }
}
