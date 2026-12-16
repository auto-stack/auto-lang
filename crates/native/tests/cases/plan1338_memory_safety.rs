//! PLAN-1338: ACE P0/P1 memory-safety acceptance suite (Direct AC / native leg).
//!
//! Covers V-01..V-06 and V-08 (`::performance::`) through `MnDriver::request_language*`
//! without altering language semantics, ABI, or existing test assertions.

#[path = "../common/mod.rs"]
mod common;

use ace_native::collections_lower::WrapperKnobs;
use ace_native::collections_observe::{decode, Outcome};
use ace_native::driver::{MnDriver, MnRequest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "plan1338-mn-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_lang(tag: &str, src: &str, caps: &[&str]) -> MnRequest {
    let dir = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let cap_vec: Vec<String> = caps.iter().map(|s| (*s).to_string()).collect();
    let res = driver.request_language_with(src, "mn.at", "d_main", &cap_vec, &dir, None, None);
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn run_lang_observed(tag: &str, src: &str, caps: &[&str]) -> MnRequest {
    let dir = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    driver.resource_knobs = WrapperKnobs {
        observe: true,
        ..Default::default()
    };
    let cap_vec: Vec<String> = caps.iter().map(|s| (*s).to_string()).collect();
    let res = driver.request_language_with(src, "mn.at", "d_main", &cap_vec, &dir, None, None);
    driver.resource_knobs = WrapperKnobs::default();
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn assert_clean_collections_events(stderr: &[u8], exit: Option<i32>) -> (usize, usize) {
    let obs = decode(exit, stderr)
        .unwrap_or_else(|e| panic!("strict MN-EVT decode failed: {e:?}\nstderr={}", String::from_utf8_lossy(stderr)));
    assert_eq!(obs.resources.get("live").copied(), Some(0), "live nodes must be 0");
    assert_eq!(obs.resources.get("bytes").copied(), Some(0), "live bytes must be 0");
    assert_eq!(obs.resources.get("invalid").copied(), Some(0), "invalid frees must be 0");
    assert_eq!(obs.resources.get("arena_live").copied(), Some(0), "arena live must be 0");
    assert_eq!(obs.text.get("live").copied(), Some(0), "text live must be 0");
    let enters = obs.events.iter().filter(|e| e.act == "frame-enter").count();
    let leaves = obs.events.iter().filter(|e| e.act == "frame-leave").count();
    assert_eq!(enters, leaves, "frame-enter/leave mismatch");
    let mut owns = 0usize;
    let mut frees = BTreeSet::new();
    let mut slots: BTreeMap<(u64, u32), (usize, usize)> = BTreeMap::new();
    let mut current_live = 0isize;
    let mut peak_live = 0isize;
    for ev in &obs.events {
        match ev.act.as_str() {
            "own" => {
                owns += 1;
                slots.entry((ev.frame, ev.slot)).or_default().0 += 1;
                current_live += 1;
                peak_live = peak_live.max(current_live);
            }
            "disown" => {
                slots.entry((ev.frame, ev.slot)).or_default().1 += 1;
                current_live -= 1;
            }
            "free" => {
                assert!(frees.insert(ev.id), "double free id {}", ev.id);
            }
            _ => {}
        }
    }
    assert_eq!(current_live, 0, "slot own/disown must balance to 0 at exit");
    for (slot, (o, d)) in &slots {
        assert_eq!(o, d, "slot {slot:?} own/disown mismatch");
    }
    (owns, peak_live.max(0) as usize)
}

/// V-01: D-962-C4 nested List `k.move` legal vs `k.get(0)`/`k.get(1)` rejected BEFORE PE on AC.
#[test]
fn v01_ac_nested_list_move_rejects_before_pe() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
    let legal = "fn main() int {\n    var k = [1, 2]\n    var xs = List<List<int>>.new()\n    xs.push(k.move)\n    return xs.get(0).get(0)\n}";
    let ok = run_lang("v01-ok", legal, &[]);
    assert!(ok.ok, "legal nested move failed: {:?}", ok.error);
    assert_eq!(ok.exit_code, Some(1));

    for expr in ["k.get(0)", "k.get(1)"] {
        let bad = format!(
            "fn main() int {{\n    var k = [1, 2]\n    var xs = List<List<int>>.new()\n    xs.push(k.move)\n    return {expr}\n}}"
        );
        let dir = scratch("v01-bad");
        let mut driver = MnDriver::ephemeral();
        let err = driver.request_language(&bad, "main", &[], &dir, None);
        assert!(!err.ok, "moved List read `{expr}` must fail on AC before PE");
        assert!(err.exit_code.is_none(), "static reject must not execute PE");
        assert!(
            !dir.join("output.exe").exists(),
            "rejected source must not emit an executable"
        );
        let msg = format!("{:?}", err.error);
        assert!(
            msg.contains("use-after-move"),
            "expected use-after-move diagnostic for {expr}, got: {msg}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// V-02: Two-module AC project via `MnDriver::request_language_project` (`[40, 2]` `.move` -> 42).
#[test]
fn v02_ac_cross_module_list_move_and_borrow() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
    let prod = r#"
pub fn take_sum(xs List<int>) int {
    return xs.get(0) + xs.get(1)
}
pub fn peek_len(xs List<int>) int {
    return xs.len()
}
"#
    .to_string();
    let main_move = r#"
use mn.prod.take_sum
fn main() int {
    var pair = [40, 2]
    return take_sum(pair.move)
}
"#
    .to_string();

    let mut files = BTreeMap::new();
    files.insert("mn/prod.at".to_string(), prod.clone());
    files.insert("mn/main.at".to_string(), main_move);
    let dir = scratch("v02-move");
    let mut driver = MnDriver::ephemeral();
    let caps = vec![ace_core::source::packages::PACKAGES_CAPABILITY.to_string()];
    let res = driver.request_language_project("mn/main.at", files, "main", &caps, &dir, None);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(res.ok, "two-module move failed: {:?}", res.error);
    assert_eq!(res.exit_code, Some(42));

    let main_borrow = r#"
use mn.prod.peek_len
fn main() int {
    var pair = [40, 2]
    let n = peek_len(pair)
    return pair.get(0) + n
}
"#
    .to_string();
    let mut files_b = BTreeMap::new();
    files_b.insert("mn/prod.at".to_string(), prod);
    files_b.insert("mn/main.at".to_string(), main_borrow);
    let dir_b = scratch("v02-borrow");
    let res_b = driver.request_language_project("mn/main.at", files_b, "main", &caps, &dir_b, None);
    let _ = std::fs::remove_dir_all(&dir_b);
    assert!(res_b.ok, "two-module borrow failed: {:?}", res_b.error);
    assert_eq!(res_b.exit_code, Some(42));

    // Negative controls: read/write/double-move after move.
    for bad in [
        "fn take_sum(xs List<int>) int { return xs.get(0) }\nfn main() int {\n    var p = [40, 2]\n    let s = take_sum(p.move)\n    return s + p.get(0)\n}",
        "fn take_sum(xs List<int>) int { return xs.get(0) }\nfn main() int {\n    var p = [40, 2]\n    let _s = take_sum(p.move)\n    p.push(9)\n    return 0\n}",
        "fn take_sum(xs List<int>) int { return xs.get(0) }\nfn main() int {\n    var p = [40, 2]\n    let a = take_sum(p.move)\n    let b = take_sum(p.move)\n    return a + b\n}",
    ] {
        let r = run_lang("v02-bad", bad, &[]);
        assert!(!r.ok && r.exit_code.is_none());
        let msg = format!("{:?}", r.error);
        assert!(msg.contains("use-after-move") || msg.contains("moved"), "got: {msg}");
    }
}

/// V-03: Branch/loop/catch-finally/rebind control flow merge on AC language lane.
#[test]
fn v03_ac_control_flow_move_reinit_and_catch() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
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
    let res = run_lang_observed("v03-ok", valid_merge, &[]);
    assert!(res.ok, "v03_ac valid failed: {:?}", res.error);
    assert_eq!(res.exit_code, Some(37));
    assert_clean_collections_events(&res.stderr, res.exit_code);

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
    let bad = run_lang("v03-bad", single_arm, &[]);
    assert!(!bad.ok && bad.exit_code.is_none());
    let msg = format!("{:?}", bad.error);
    assert!(msg.contains("use-after-move"), "got: {msg}");
}

/// V-04: Same-source ownership scenarios (`mut-reborrow`, `owned-transfer`, `use-after-move`, `mut-alias-rejected`) on AC.
#[test]
fn v04_ac_same_source_ownership_parity() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
    let reborrow = run_lang(
        "v04-reborrow",
        "type P {\n    n int\n}\nfn bump(mut p P) { p.n = p.n + 2 }\nfn main() int { var p = P(40); bump(p.mut); return p.n }",
        &[],
    );
    assert!(reborrow.ok && reborrow.exit_code == Some(42), "{:?}", reborrow.error);

    let transfer = run_lang_observed(
        "v04-transfer",
        "fn eat(s Str) int { return s.len() }\nfn main() int { let s = \"transfer_42\".clone(); return eat(s.move) }",
        &[],
    );
    assert!(transfer.ok && transfer.exit_code == Some(11), "{:?}", transfer.error);
    let tx_err = String::from_utf8_lossy(&transfer.stderr);
    let lit_ids: Vec<&str> = tx_err
        .lines()
        .filter_map(|l| l.strip_prefix("LIT id=").or_else(|| l.strip_prefix("CLONE id=")))
        .collect();
    let free_ids: Vec<&str> = tx_err.lines().filter_map(|l| l.strip_prefix("FREE id=")).collect();
    assert!(!lit_ids.is_empty() && lit_ids == free_ids, "generic text-runtime alloc/free mismatch: {tx_err}");

    let transfer_obs = run_lang_observed(
        "v04-transfer-obs",
        "fn eat(s Str) int { return s.len() }\nfn main() int { var _a = List<int>.new(); let s = \"transfer_42\".clone(); return eat(s.move) + _a.len() }",
        &[],
    );
    assert!(transfer_obs.ok && transfer_obs.exit_code == Some(11), "{:?}", transfer_obs.error);
    assert_clean_collections_events(&transfer_obs.stderr, transfer_obs.exit_code);

    let uam = run_lang(
        "v04-uam",
        "fn eat(s Str) int { return s.len() }\nfn main() int { let s = \"abc\".clone(); let n = eat(s.move); return n + s.len() }",
        &[],
    );
    assert!(!uam.ok && format!("{:?}", uam.error).contains("use-after-move"));

    let mut_alias = run_lang(
        "v04-mut",
        "type P {\n    n int\n}\nfn pair(mut a P, mut b P) int { return a.n + b.n }\nfn main() int { var p = P(1); return pair(p.mut, p.mut) }",
        &[],
    );
    assert!(!mut_alias.ok && format!("{:?}", mut_alias.error).contains("mut-conflict"));
}

/// V-05: Non-scheduler ordinary AC loop printing `f"a=${n}"` (0, 1, 2, 32 iterations),
/// integer & control-flow controls, verifying stdout, clean stderr (off), and O(1) bounded live cleanup (on).
#[test]
fn v05_ac_non_scheduler_loop_text_reclaim() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
    let mut peaks = Vec::new();
    for count in [0, 1, 2, 32] {
        // Include a local List anchor so the ordinary language program takes the non-scheduler
        // collections lane (which respects `WrapperKnobs { observe }` and zeroes default stderr)
        // while executing ordinary `print(f"a=${n}")` without `SCHED_*`.
        let src = format!(
            "fn main() int {{\n    var _anchor = List<int>.new()\n    var n = 0\n    while n < {count} {{\n        print(f\"a=${{n}}\")\n        n = n + 1\n    }}\n    return _anchor.len()\n}}"
        );
        let expected_out: String = (0..count).map(|i| format!("a={i}\n")).collect();

        // Off (`observe: false` on collections lane): exact stdout/exit, zero per-object `MN-EVT` lines, clean summary=0.
        let res_off = run_lang(&format!("v05-off-{count}"), &src, &["console.stdout"]);
        assert!(res_off.ok, "off count={count} err={:?}", res_off.error);
        assert_eq!(res_off.exit_code, Some(0));
        assert_eq!(String::from_utf8_lossy(&res_off.stdout), expected_out);
        let obs_off = decode(res_off.exit_code, &res_off.stderr).expect("decode off summary");
        assert!(
            obs_off.events.is_empty(),
            "observation off must emit zero MN-EVT trace lines on count={count}, got {:?}",
            obs_off.events
        );
        assert_eq!(obs_off.resources.get("live").copied(), Some(0));
        assert_eq!(obs_off.resources.get("bytes").copied(), Some(0));

        // On (`WrapperKnobs { observe: true }`): identical stdout/exit, per-iteration reclaim, live=0 at exit.
        let res_on = run_lang_observed(&format!("v05-on-{count}"), &src, &["console.stdout"]);
        assert!(res_on.ok, "on count={count} err={:?}", res_on.error);
        assert_eq!(res_on.exit_code, Some(0));
        assert_eq!(String::from_utf8_lossy(&res_on.stdout), expected_out);
        let obs = decode(res_on.exit_code, &res_on.stderr).expect("decode MN-EVT");
        assert_eq!(obs.outcome, Outcome::Return(0));
        assert_eq!(obs.resources.get("live").copied(), Some(0));
        assert_eq!(obs.resources.get("bytes").copied(), Some(0));
        assert_eq!(obs.resources.get("invalid").copied(), Some(0));
        assert_eq!(obs.resources.get("arena_live").copied(), Some(0));

        // Track live owned slots across iterations in MN-EVT stream (`own`/`disown` pairs, plus unique `free`).
        let (_owns, max_live) = assert_clean_collections_events(&res_on.stderr, res_on.exit_code);
        peaks.push((count, max_live as isize));
    }
    // Live peak at iteration boundary on count=32 must match count=2 (bounded O(1), no per-iteration leak).
    assert_eq!(peaks[2].1, peaks[3].1, "max_live grew with N=2 vs N=32: {peaks:?}");

    // Pure integer generic non-scheduler loop control: empty stderr, exact return 496.
    let res_int = run_lang(
        "v05-generic-int",
        "fn main() int {\n    var s = 0\n    var i = 0\n    while i < 32 { s = s + i; i = i + 1 }\n    return s\n}",
        &[],
    );
    assert!(res_int.ok && res_int.exit_code == Some(496));
    assert!(
        res_int.stderr.is_empty(),
        "integer generic control must produce empty stderr, got {:?}",
        String::from_utf8_lossy(&res_int.stderr)
    );

    // Also run the bare generic (non-collections, non-scheduler) FStr loop control:
    // generic `text-runtime` logs `DISPLAY id=` / `CONCAT id=` / `FREE id=` pairs (every ID freed, none leaked).
    let res_generic = run_lang(
        "v05-generic",
        "fn main() int {\n    var n = 0\n    while n < 2 {\n        print(f\"a=${n}\")\n        n = n + 1\n    }\n    return 0\n}",
        &["console.stdout"],
    );
    assert!(res_generic.ok && res_generic.exit_code == Some(0));
    assert_eq!(String::from_utf8_lossy(&res_generic.stdout), "a=0\na=1\n");
    let g_err = String::from_utf8_lossy(&res_generic.stderr);
    let g_allocs: BTreeSet<&str> = g_err
        .lines()
        .filter_map(|l| l.strip_prefix("DISPLAY id=").or_else(|| l.strip_prefix("CONCAT id=")))
        .collect();
    let g_frees: BTreeSet<&str> = g_err.lines().filter_map(|l| l.strip_prefix("FREE id=")).collect();
    assert!(!g_allocs.is_empty() && g_allocs == g_frees, "generic text alloc/free mismatch: {g_err}");

    let ctrl = run_lang_observed(
        "v05-ctrl",
        "fn main() int {\n    var _anchor = List<int>.new()\n    var i = 0\n    while i < 5 {\n        let s = f\"k=${i}\"\n        i = i + 1\n        if i == 2 { continue }\n        if i == 4 { break }\n        print(s)\n    }\n    return _anchor.len()\n}",
        &["console.stdout"],
    );
    assert!(ctrl.ok && ctrl.exit_code == Some(0));
    assert_eq!(String::from_utf8_lossy(&ctrl.stdout), "k=0\nk=2\n");
    assert_clean_collections_events(&ctrl.stderr, ctrl.exit_code);
}

/// V-06: Query purity & observation ON/OFF equivalence + strict decoder rejection of non-zero residue.
#[test]
fn v06_ac_query_purity_and_observation_invariance() {
    if !common::tools_available() {
        eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
        return;
    }
    let src = "fn main() int {\n    var xs = List<Str>.new()\n    var i = 0\n    while i < 4 {\n        xs.push(f\"v=${i}\")\n        i = i + 1\n    }\n    print(f\"len=${xs.len()}\")\n    return xs.len()\n}";
    let off = run_lang("v06-off", src, &["console.stdout"]);
    let on = run_lang_observed("v06-on", src, &["console.stdout"]);
    assert!(off.ok && on.ok);
    assert_eq!(off.exit_code, Some(4));
    assert_eq!(on.exit_code, off.exit_code);
    assert_eq!(on.stdout, off.stdout);
    let obs_off = decode(off.exit_code, &off.stderr).expect("decode off summary");
    assert!(obs_off.events.is_empty(), "observe=false must not emit MN-EVT trace events");
    assert_eq!(obs_off.resources.get("live").copied(), Some(0));

    let obs = decode(on.exit_code, &on.stderr).expect("decode MN-EVT");
    // Pure reads of decoded structure / resource map 100 times produce identical counts.
    let expected = (
        obs.events.len(),
        obs.resources.get("live").copied(),
        obs.resources.get("bytes").copied(),
    );
    for _ in 0..100 {
        assert_eq!(obs.events.len(), expected.0);
        assert_eq!(obs.resources.get("live").copied(), expected.1);
        assert_eq!(obs.resources.get("bytes").copied(), expected.2);
    }
    assert_eq!(expected.1, Some(0));
    assert_eq!(expected.2, Some(0));

    // Negative control: mutating `MN-COLL live=0` to `live=1` on a real stream is strictly rejected by `decode`.
    let bad_stderr = String::from_utf8_lossy(&on.stderr)
        .replace("MN-COLL live=0\n", "MN-COLL live=1\n")
        .into_bytes();
    let err_bad = decode(Some(0), &bad_stderr).unwrap_err();
    assert!(format!("{err_bad:?}").contains("collections-live"), "got: {err_bad:?}");
}

/// V-08: Sustained non-scheduler native AC acceptance (`::performance::` for `ace-perf`):
/// warmup 1 batch + 10 measured batches × 100 operations verifying bounded quiescent zero residue.
pub mod performance {
    use super::*;

    #[test]
    fn plan1338_v08_native_sustained_memory_bounds() {
        if !common::tools_available() {
            eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
            return;
        }
        // Part A: Reuse ONE MnDriver::ephemeral() across warmup (1 batch) + 10 measured batches
        // of 10 cached invocations × 10 interpolated text loop iterations (= 100 ops/batch, 1,100 ops total).
        let src = "fn main() int {\n    var _anchor = List<int>.new()\n    var i = 0\n    while i < 10 {\n        print(f\"b=${i}\")\n        i = i + 1\n    }\n    return _anchor.len()\n}";
        let expected_out: String = (0..10).map(|i| format!("b={i}\n")).collect();
        let dir = scratch("v08-store");
        let mut driver = MnDriver::ephemeral();
        driver.resource_knobs = WrapperKnobs {
            observe: true,
            ..Default::default()
        };
        let caps = vec!["console.stdout".to_string()];

        let mut run_batch = |tag: &str| -> (usize, usize) {
            let mut batch_events = 0usize;
            let mut batch_peak = 0usize;
            for step in 0..10 {
                let sub = dir.join(format!("{tag}-{step}"));
                std::fs::create_dir_all(&sub).unwrap();
                let res = driver.request_language_with(src, "mn.at", "d_main", &caps, &sub, None, None);
                let _ = std::fs::remove_dir_all(&sub);
                assert!(res.ok, "step {tag}-{step} failed: {:?}", res.error);
                assert_eq!(res.exit_code, Some(0));
                assert_eq!(String::from_utf8_lossy(&res.stdout), expected_out);
                let obs = decode(res.exit_code, &res.stderr).expect("decode MN-EVT");
                let (_owns, peak) = assert_clean_collections_events(&res.stderr, res.exit_code);
                batch_events += obs.events.len();
                batch_peak = batch_peak.max(peak);
            }
            (batch_events, batch_peak)
        };

        let (warm_events, warm_peak) = run_batch("v08-warm");
        let mut batch_peaks = Vec::new();
        for batch in 1..=10 {
            let (ev_cnt, peak) = run_batch(&format!("v08-b{batch}"));
            assert_eq!(ev_cnt, warm_events, "batch {batch} event bound drifted");
            assert_eq!(peak, warm_peak, "batch {batch} live peak drifted");
            batch_peaks.push((ev_cnt, peak));
        }

        // Part B1: Continuous 200-iteration in-process PE loop within bounded `MN-EVT` cap -> O(1) live slots & 0 residue.
        let cont200_src = "fn main() int {\n    var _anchor = List<int>.new()\n    var i = 0\n    while i < 200 {\n        print(f\"s=${i}\")\n        i = i + 1\n    }\n    return _anchor.len()\n}";
        let cont200_dir = dir.join("cont-200");
        std::fs::create_dir_all(&cont200_dir).unwrap();
        let cont200_res = driver.request_language_with(cont200_src, "mn.at", "d_main", &caps, &cont200_dir, None, None);
        let _ = std::fs::remove_dir_all(&cont200_dir);
        assert!(cont200_res.ok, "continuous 200-iter failed: {:?}", cont200_res.error);
        assert_eq!(cont200_res.exit_code, Some(0));
        let (_cont200_owns, cont200_peak) = assert_clean_collections_events(&cont200_res.stderr, cont200_res.exit_code);
        assert_eq!(cont200_peak, warm_peak, "200-iter continuous peak exceeded O(1) warm peak");

        // Part B2: Bounded event-log overflow contract — 1,000 continuous iterations with `observe: true`
        // refuses cleanly with `collections-observation-events` rather than silently truncating events.
        let cont1000_src = "fn main() int {\n    var _anchor = List<int>.new()\n    var i = 0\n    while i < 1000 {\n        print(f\"s=${i}\")\n        i = i + 1\n    }\n    return _anchor.len()\n}";
        let cont_ov_dir = dir.join("cont-1000-obs");
        std::fs::create_dir_all(&cont_ov_dir).unwrap();
        let cont_ov = driver.request_language_with(cont1000_src, "mn.at", "d_main", &caps, &cont_ov_dir, None, None);
        let _ = std::fs::remove_dir_all(&cont_ov_dir);
        assert!(!cont_ov.ok);
        let ov_msg = format!("{:?}", cont_ov.error);
        assert!(
            ov_msg.contains("collections-observation-events"),
            "1000-iter observed log must refuse overflow explicitly, got: {ov_msg}"
        );

        // Part B3: Continuous 1,000-iteration in-process PE loop with summary observation (`observe: false`) ->
        // O(1) bounded peak and exact zero exit residue (`live=0, bytes=0, invalid=0, arena_live=0`).
        driver.resource_knobs = WrapperKnobs::default();
        let cont200_sum_dir = dir.join("cont-200-sum");
        std::fs::create_dir_all(&cont200_sum_dir).unwrap();
        let cont200_sum = driver.request_language_with(cont200_src, "mn.at", "d_main", &caps, &cont200_sum_dir, None, None);
        let _ = std::fs::remove_dir_all(&cont200_sum_dir);
        assert!(cont200_sum.ok && cont200_sum.exit_code == Some(0), "{:?}", cont200_sum.error);
        let obs200 = decode(cont200_sum.exit_code, &cont200_sum.stderr).expect("decode 200-iter summary");

        let cont1000_dir = dir.join("cont-1000-sum");
        std::fs::create_dir_all(&cont1000_dir).unwrap();
        let cont1000 = driver.request_language_with(cont1000_src, "mn.at", "d_main", &caps, &cont1000_dir, None, None);
        let _ = std::fs::remove_dir_all(&cont1000_dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(cont1000.ok && cont1000.exit_code == Some(0), "continuous 1000-iter failed: {:?}", cont1000.error);
        let obs1000 = decode(cont1000.exit_code, &cont1000.stderr).expect("decode 1000-iter summary");
        assert_eq!(obs1000.resources.get("live").copied(), Some(0));
        assert_eq!(obs1000.resources.get("bytes").copied(), Some(0));
        assert_eq!(obs1000.resources.get("invalid").copied(), Some(0));
        assert_eq!(obs1000.resources.get("arena_live").copied(), Some(0));
        assert_eq!(obs1000.text.get("live").copied(), Some(0));
        assert_eq!(obs1000.resources.get("peak"), obs200.resources.get("peak"), "1000-iter peak bytes grew vs 200-iter baseline");

        eprintln!(
            "plan1338_v08_native_sustained_memory_bounds: warmup=({warm_events},{warm_peak}), batches={batch_peaks:?}, cont200_peak={cont200_peak}, peak_bytes_200={:?}, peak_bytes_1000={:?}",
            obs200.resources.get("peak"),
            obs1000.resources.get("peak")
        );
    }
}
