//! PLAN-1132: AV Unicode-scalar text scan performance — the scalar reads
//! (`char_at`, `len_bytes`) and range projection (`slice`) of owned text,
//! its sub-views and constant literals.
//!
//! Correctness cases live at the top; the scale cases run under the
//! `ace-perf` fixed group (`::performance::`). Their primary oracle is the
//! deterministic seek counter (`scan_bytes_walked`): a whole-text rescan per
//! read shows as quadratic work where a per-scalar read is linear.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, TrapKind, Value};
use ace_av_core::mir::MirModule;
use ace_av_core::owned_text::{reset_scan_walked, scan_bytes_walked};
use ace_core::source::adapter::compile_language_source_with;

// ---- toolkit ---------------------------------------------------------------

fn lower(source: &str) -> MirModule {
    let caps: Vec<String> = Vec::new();
    let path = "plan1132.at";
    let checked = match compile_language_source_with(source, path, &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, path, &caps)
    }) {
        Ok(c) => c,
        Err(ds) => panic!("compile ordinary source: {ds:?}; SRC={source}"),
    };
    ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0).expect("lower to MIR")
}

fn load(mir: &MirModule) -> LoadedModule {
    ace_av_core::verify_mir(mir).expect("verify MIR");
    let abc = encode_abc(mir).expect("encode ABC");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit ABC")
}

thread_local! {
    /// Bytes the last `run` stepped through storage cursors.
    static WALKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn last_walked() -> u64 {
    WALKED.with(std::cell::Cell::get)
}

/// One execution on this thread, with the seek counter zeroed first.
fn run(src: &str, limits: ExecLimits) -> (ExecOutcome, ExecTrace) {
    let loaded = load(&lower(src));
    let mut capture = ConsoleCapture::default();
    reset_scan_walked();
    let (outcome, trace) = execute_sched(&loaded, &limits, &CancelFlag::new(false), &mut capture);
    WALKED.with(|c| c.set(scan_bytes_walked()));
    (outcome, trace)
}

/// Every buffer the run allocated is released exactly once: the same id
/// set on both ledgers and nothing alive. Returns the allocation count.
fn assert_released(trace: ExecTrace) -> usize {
    assert_eq!(trace.frames_remaining, 0);
    let arena = trace.arena.expect("text and list arena");
    let mut allocations: Vec<_> = arena.alloc_events().into_iter().map(|e| e.id).collect();
    let mut releases: Vec<_> = arena.free_events().into_iter().map(|e| e.id).collect();
    allocations.sort_unstable();
    releases.sort_unstable();
    assert_eq!(allocations, releases, "every allocation released once");
    assert_eq!(arena.live(), 0);
    allocations.len()
}

/// A successful run: `(exit value, steps, allocations)`.
fn run_ok(src: &str, limits: ExecLimits) -> (Value, u64, usize) {
    let (outcome, trace) = run(src, limits);
    match outcome {
        ExecOutcome::Success { value, steps } => (value, steps, assert_released(trace)),
        other => panic!("expected success, got {other:?}; {src}"),
    }
}

/// The exit code of a successful run under the default budget.
fn run_code(src: &str) -> i32 {
    match run_ok(src, ExecLimits::default()).0 {
        Value::I32(code) => code,
        other => panic!("expected an int, got {other:?}"),
    }
}

/// A run whose text access leaves the domain: the `StrIndex` trap, with
/// every buffer released.
fn assert_str_index(src: &str) {
    let (outcome, trace) = run(src, ExecLimits::default());
    match outcome {
        ExecOutcome::Trap { kind, .. } => assert_eq!(kind, TrapKind::StrIndex, "{src}"),
        other => panic!("expected StrIndex, got {other:?}; {src}"),
    }
    assert_released(trace);
}

// ---- V-01: scalar rules ------------------------------------------------------

/// `A中😀e` followed by a combining accent: five scalars, eleven bytes.
const SAMPLE: &str = "A中😀e\u{301}";
/// The sample as an AV string literal.
const SAMPLE_LIT: &str = "A中😀e\u{301}";

/// `(codepoint, utf-8 length)` of every scalar of a text — the independent
/// model of scalar indexing.
fn scalars(text: &str) -> Vec<(i32, usize)> {
    text.chars().map(|c| (c as i32, c.len_utf8())).collect()
}

#[test]
fn plan1132_v01_scalar_rules_follow_on_owned_view_and_literal() {
    let s = scalars(SAMPLE);
    assert_eq!(s.len(), 5);
    assert_eq!(s.iter().map(|(_, len)| len).sum::<usize>(), 11);

    // Owned text, a nested view and a constant literal read by index; empty,
    // end and adjacent ranges projected to their exact UTF-8 bytes. Every
    // term subtracts the model's value, so the exit code is 0.
    let src = format!(
        r#"
fn main() int {{
    let text Str = "{SAMPLE_LIT}"
    var acc int = 0
    acc = acc + text.char_at(1).to_codepoint() - {c1}
    acc = acc + text.char_at(4).to_codepoint() - {c4}
    acc = acc + text.len() - 5
    acc = acc + text.len_bytes() - 11
    let part = text.slice(1, 5)
    acc = acc + part.char_at(0).to_codepoint() - {c1}
    acc = acc + part.char_at(3).to_codepoint() - {c4}
    acc = acc + part.len_bytes() - 10
    let inner = part.slice(1, 3)
    acc = acc + inner.char_at(0).to_codepoint() - {c2}
    acc = acc + inner.char_at(1).to_codepoint() - {c3}
    acc = acc + inner.len_bytes() - 5
    acc = acc + text.slice(1, 3).len_bytes() - {c2l1}
    acc = acc + text.slice(2, 2).len() + text.slice(2, 2).len_bytes()
    acc = acc + text.slice(5, 5).len() + text.slice(5, 5).len_bytes()
    acc = acc + text.slice(3, 5).len() - 2
    acc = acc + text.slice(3, 5).len_bytes() - {c3l1}
    acc = acc + "{SAMPLE_LIT}".char_at(2).to_codepoint() - {c2}
    acc = acc + "{SAMPLE_LIT}".char_at(4).to_codepoint() - {c4}
    return acc
}}
"#,
        c1 = s[1].0,
        c2 = s[2].0,
        c3 = s[3].0,
        c4 = s[4].0,
        c2l1 = s[1].1 + s[2].1,
        c3l1 = s[3].1 + s[4].1,
    );
    assert_eq!(run_code(&src), 0);

    // A nested view of a literal.
    let src = format!(
        r#"
fn main() int {{
    let part = "{SAMPLE_LIT}".slice(1, 5)
    var acc int = 0
    acc = acc + part.char_at(1).to_codepoint() - {c2}
    acc = acc + part.slice(1, 2).len_bytes() - {c2l}
    acc = acc + part.slice(2, 4).len() - 2
    acc = acc + part.slice(2, 4).len_bytes() - {c34l}
    return acc
}}
"#,
        c2 = s[2].0,
        c2l = s[2].1,
        c34l = s[3].1 + s[4].1,
    );
    assert_eq!(run_code(&src), 0);

    // Every index of the sample: in order over owned text, then in reverse
    // over its full-length view. Each read folds the scalar's codepoint.
    let ordered: String = (0..s.len())
        .map(|i| {
            format!("    acc = (acc * 100 + text.char_at({i}).to_codepoint() - 32) % 1000003\n")
        })
        .collect();
    let reversed: String = (0..s.len())
        .rev()
        .map(|i| {
            format!("    rev = (rev * 100 + part.char_at({i}).to_codepoint() - 32) % 1000003\n")
        })
        .collect();
    let src = format!(
        r#"
fn main() int {{
    let text Str = "{SAMPLE_LIT}"
    let part = text.slice(0, 5)
    var acc int = 0
    var rev int = 0
{ordered}{reversed}    return acc * 3 + rev
}}
"#
    );
    let fold = |order: Vec<usize>| {
        order
            .into_iter()
            .fold(0i32, |acc, i| (acc * 100 + s[i].0 - 32) % 1_000_003)
    };
    let mut back: Vec<usize> = (0..s.len()).collect();
    back.reverse();
    assert_eq!(
        run_code(&src),
        fold((0..s.len()).collect()) * 3 + fold(back)
    );
}

#[test]
fn plan1132_v01_out_of_domain_access_keeps_the_str_index_result() {
    // Negative and past-the-end indexes and reversed, over-long and
    // negative-shaped ranges — on owned text and on a literal.
    for text in ["text", "\"A中😀e\""] {
        let head = "    let text Str = \"A中😀e\"\n";
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.char_at(-1).to_codepoint()\n}}\n"
        ));
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.char_at(4).to_codepoint()\n}}\n"
        ));
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.slice(3, 1).len()\n}}\n"
        ));
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.slice(0, 5).len()\n}}\n"
        ));
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.slice(-1, 2).len()\n}}\n"
        ));
        assert_str_index(&format!(
            "fn main() int {{\n{head}    return {text}.slice(2, -1).len()\n}}\n"
        ));
    }
    // PLAN-1139 T-03 (SD-01): `char_at` is bounded by the VIEW, exactly like
    // `slice` and the native/mn legs. `part` covers storage scalars [1, 3)
    // (`中`, `😀`), so index 1 is its last scalar and index 2 — storage
    // scalar 3, `e` — is out of the view's domain and traps. The old rule
    // (index against the storage) is gone; see D-1132-CHARAT-VIEW-BOUND.
    let head = "    let text Str = \"A中😀e\"\n    let part = text.slice(1, 3)\n";
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.slice(0, 3).len()\n}}\n"
    ));
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.slice(1, 3).len()\n}}\n"
    ));
    let src = format!(
        "fn main() int {{\n{head}    return part.char_at(0).to_codepoint() - 20013 + part.char_at(1).to_codepoint() - 128512 + part.slice(1, 2).char_at(0).to_codepoint() - 128512\n}}\n"
    );
    assert_eq!(run_code(&src), 0);
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.char_at(2).to_codepoint()\n}}\n"
    ));
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.char_at(3).to_codepoint()\n}}\n"
    ));
    // The storage's own reads are unchanged: the original string's last
    // scalar (`e`, storage index 3) is still readable and the view boundary
    // did not narrow it.
    let src = format!("fn main() int {{\n{head}    return text.char_at(3).to_codepoint() - 101\n}}\n");
    assert_eq!(run_code(&src), 0);
}

// ---- V-02: storage sharing, input change, release, failure ------------------

/// Model of `reads` below over the scalar model of its input.
fn reads_of(text: &str) -> i64 {
    let s = scalars(text);
    let slice_bytes = |a: usize, b: usize| s[a..b].iter().map(|(_, len)| len).sum::<usize>() as i64;
    s[2].0 as i64 - 20013 + slice_bytes(0, 4) - 7 + slice_bytes(1, 3) - 4 + s[3].0 as i64 - 98
        + slice_bytes(2, 4)
        - 4
        + 1
        + 2
}

#[test]
fn plan1132_v02_shared_storage_views_survive_input_change_and_release() {
    // A parent's two sub-views share one buffer and are read interleaved;
    // equal content under two owners reads equal. The owner's slot is then
    // replaced and the same reads run over the new input, and once more
    // over the old one.
    let src = r#"
fn reads(t Str) int {
    let left = t.slice(0, 4)
    let right = t.slice(2, 4)
    var acc int = 0
    acc = acc + left.char_at(2).to_codepoint() - 20013
    acc = acc + left.len_bytes() - 7
    acc = acc + left.slice(1, 3).len_bytes() - 4
    acc = acc + right.char_at(1).to_codepoint() - 98
    acc = acc + right.len_bytes() - 4
    let p Str = "中中中"
    let q Str = "中中" + "中"
    if p.char_at(2).to_codepoint() == q.char_at(0).to_codepoint() { acc = acc + 1 }
    if p.slice(1, 3).len_bytes() == q.slice(0, 2).len_bytes() { acc = acc + 2 }
    return acc
}

fn main() int {
    var owner Str = "中a中b"
    var acc int = reads(owner.clone()) + 20000
    owner = "abcdefgh"
    acc = acc + owner.char_at(2).to_codepoint() - 99
    acc = acc + owner.len_bytes() - 8
    acc = (acc * 7 + reads(owner.clone()) + 20000) % 1000003
    acc = (acc * 7 + reads("中a中b") + 20000) % 1000003
    acc = acc * 10 + owner.slice(2, 6).char_at(1).to_codepoint() - 100
    return acc
}
"#;
    let first = reads_of("中a中b") + 20000;
    let second = (first * 7 + reads_of("abcdefgh") + 20000) % 1_000_003;
    let want = ((second * 7 + reads_of("中a中b") + 20000) % 1_000_003) * 10;
    assert_eq!(
        run_code(src),
        want as i32,
        "every read matches its own storage"
    );
    let (_, _, allocations) = run_ok(src, ExecLimits::default());
    assert!(
        allocations >= 3,
        "{allocations} buffers: three inputs and their joins"
    );
}

/// Model of `third` below: the third scalar of `text` (−1 when shorter).
fn third_of(text: &str) -> i32 {
    text.chars().nth(2).map_or(-1, |c| c as i32)
}

#[test]
fn plan1132_v02_new_inputs_never_read_old_boundaries_and_scope_end_releases() {
    // One function reads texts of different content and width in turn, then
    // again in reverse and once more: each input is read from its own
    // storage, and every buffer is released when `main` returns.
    let inputs = [
        "a中😀e\u{301}",
        "中b中c中",
        "abcd",
        "😀😀😀😀😀😀",
        "",
        "ab",
    ];
    let calls: String = inputs
        .iter()
        .chain(inputs.iter().rev())
        .chain(inputs.iter())
        .enumerate()
        .map(|(k, text)| format!("    acc = (acc * 111 + third(\"{text}\") + {k}) % 1000003\n"))
        .collect();
    let src = format!(
        r#"
fn third(text Str) int {{
    if text.len() < 3 {{ return -1 }}
    let wide = text.slice(0, text.len())
    let part = wide.slice(1, wide.len())
    if part.len() < 2 {{ return -1 }}
    let window = part.slice(1, part.len())
    return window.char_at(0).to_codepoint()
}}

fn main() int {{
    var acc int = 0
{calls}    return acc
}}
"#
    );
    let want: i32 = inputs
        .iter()
        .chain(inputs.iter().rev())
        .chain(inputs.iter())
        .enumerate()
        .fold(0i64, |acc, (k, text)| {
            (acc * 111 + third_of(text) as i64 + k as i64) % 1_000_003
        }) as i32;
    let (value, _, allocations) = run_ok(&src, ExecLimits::default());
    assert_eq!(value, Value::I32(want));
    assert!(allocations >= 1);
}

#[test]
fn plan1132_v02_trap_and_allocation_fault_release_and_leave_the_next_run_correct() {
    let body = r#"
    let text Str = "a中😀e"
    var acc int = 0
    var k = 0
    for k < 3 {
        acc = acc + text.char_at(k).to_codepoint() + text.slice(k, k + 2).len_bytes()
        k = k + 1
    }
"#;
    let s = scalars("a中😀e");
    let good: i32 = (0..3)
        .map(|k| s[k].0 as usize + s[k].1 + s[k + 1].1)
        .sum::<usize>() as i32;

    // A read that leaves the domain after good reads: the trap, nothing alive.
    let trapped =
        format!("fn main() int {{\n{body}    return acc + text.char_at(9).to_codepoint()\n}}\n");
    let (outcome, trace) = run(&trapped, ExecLimits::default());
    assert!(
        matches!(
            outcome,
            ExecOutcome::Trap {
                kind: TrapKind::StrIndex,
                ..
            }
        ),
        "{outcome:?}"
    );
    assert_released(trace);

    // The same reads, then more allocations: the growth joins, then a read
    // of the first text again.
    let growing = format!(
        "fn main() int {{\n{body}    var joined Str = \"x\"\n    for k < 9 {{ joined = joined + joined; k = k + 1 }}\n    return acc * 10 + joined.len() + text.char_at(2).to_codepoint()\n}}\n"
    );
    let want = good * 10 + 64 + s[2].0;
    assert_eq!(run_code(&growing), want);

    // An allocation fault at each attempt in turn: the run fails cleanly
    // with nothing alive, and the run right after it reads correctly.
    let mut faults = 0;
    for attempt in 1..=6 {
        let mut limits = ExecLimits::default();
        limits.fault_after_allocs = Some(attempt);
        let (outcome, trace) = run(&growing, limits);
        let allocations = assert_released(trace);
        match outcome {
            ExecOutcome::Success { value, .. } => assert_eq!(value, Value::I32(want)),
            ExecOutcome::Infra(message) => {
                assert!(message.contains("fault"), "attempt {attempt}: {message}");
                faults += 1;
            }
            other => panic!("attempt {attempt}: {other:?}"),
        }
        assert_eq!(
            run_code(&growing),
            want,
            "the run after the fault at attempt {attempt}"
        );
        assert_eq!(assert_released(run(&growing, limits).1), allocations);
    }
    assert!(faults > 0, "no injected fault landed");
}

// ---- V-03 / V-04: scale ------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// `t.char_at(i)` for every `i` over the owned text.
    Index,
    /// The same over the full-length view of the owned text.
    IndexView,
    /// `t.slice(i, i + 2)`: adjacent two-scalar windows.
    Slice,
}

/// The program under test: `unit` doubled to at least `n` scalars, cut to
/// exactly `n`, then scanned end to end.
fn scan_source(unit: &str, doublings: u8, n: usize, mode: Mode) -> String {
    let operand = match mode {
        Mode::IndexView => format!("    let part = t.slice(0, {n})\n"),
        _ => String::new(),
    };
    let body = match mode {
        Mode::Index => format!(
            "    var i int = 0\n    var acc int = 0\n    for i < {n} {{\n        acc = (acc + t.char_at(i).to_codepoint() * (i % 7 + 1)) % 1000003\n        i = i + 1\n    }}\n    return acc\n"
        ),
        Mode::IndexView => format!(
            "    var i int = 0\n    var acc int = 0\n    for i < {n} {{\n        acc = (acc + part.char_at(i).to_codepoint() * (i % 7 + 1)) % 1000003\n        i = i + 1\n    }}\n    return acc\n"
        ),
        Mode::Slice => format!(
            "    var i int = 0\n    var acc int = 0\n    for i < {n} - 1 {{\n        let window = t.slice(i, i + 2)\n        acc = (acc + window.len_bytes() * (i % 5 + 1)) % 1000003\n        i = i + 1\n    }}\n    return acc\n"
        ),
    };
    format!(
        "fn main() int {{\n    var text Str = \"{unit}\"\n    var k int = 0\n    for k < {doublings} {{ text = text + text; k = k + 1 }}\n    let t Str = text.slice(0, {n}).clone()\n{operand}{body}}}\n"
    )
}

/// `unit` doubled `doublings` times, first `n` scalars.
fn model_text(unit: &str, doublings: u8, n: usize) -> String {
    let mut text = unit.to_string();
    for _ in 0..doublings {
        text = format!("{text}{text}");
    }
    text.chars().take(n).collect()
}

/// The scanned value, from the scalar model of the text.
fn expected(unit: &str, doublings: u8, n: usize, mode: Mode) -> i32 {
    let s = scalars(&model_text(unit, doublings, n));
    let sum = match mode {
        Mode::Index | Mode::IndexView => s
            .iter()
            .enumerate()
            .map(|(i, (cp, _))| *cp as i64 * (i as i64 % 7 + 1))
            .sum::<i64>(),
        Mode::Slice => s
            .windows(2)
            .enumerate()
            .map(|(i, w)| w.iter().map(|(_, len)| len).sum::<usize>() as i64 * (i as i64 % 5 + 1))
            .sum::<i64>(),
    };
    (sum % 1_000_003) as i32
}

/// Seek bytes one full scan may step, for a text of `bytes` bytes: about
/// one per scalar read (a three-byte scalar steps three), plus the
/// back-step of an overlapping window. A whole-text rescan per read is
/// ~n·bytes/2 — 1.7e10 at 131,071 CJK scalars, far above the bound.
fn work_bound(bytes: usize, mode: Mode) -> u64 {
    match mode {
        Mode::Index | Mode::IndexView => 2 * bytes as u64,
        Mode::Slice => 4 * bytes as u64,
    }
}

/// ASCII, three-byte CJK, and a mixed line (one-, three- and four-byte
/// scalars plus a combining mark) at the same scalar counts.
const SIZES: [usize; 3] = [32768, 65536, 131071];

/// The scale cases' own fixed budget: the default slot/frame limits, a step
/// budget that admits the doubling and the scan, and a wall no correct run
/// approaches.
fn long_limits() -> ExecLimits {
    let mut limits = ExecLimits::default();
    limits.max_steps = 400_000_000;
    limits.wall = std::time::Duration::from_secs(120);
    limits
}

/// One unit and read mode at the three sizes: the value matches the scalar
/// model, the arena releases, and the stepped seek bytes stay within the
/// linear bound — doubling the text at most doubles the work.
fn scan_scale(unit: &str, doublings: u8, mode: Mode) {
    let mut previous: Option<(usize, u64)> = None;
    for n in SIZES {
        let src = scan_source(unit, doublings, n, mode);
        let began = std::time::Instant::now();
        let (value, steps, allocations) = run_ok(&src, long_limits());
        let secs = began.elapsed().as_secs_f64();
        let walked = last_walked();
        let want = expected(unit, doublings, n, mode);
        let bytes = model_text(unit, doublings, n).len();
        assert_eq!(value, Value::I32(want), "{unit} {mode:?} n={n}");
        // The doubling joins, the cut, and nothing while scanning.
        assert_eq!(allocations, doublings as usize + 2, "{unit} {mode:?} n={n}");
        assert!(
            walked <= work_bound(bytes, mode),
            "{unit} {mode:?} n={n}: {walked} seek bytes > {}",
            work_bound(bytes, mode)
        );
        if let Some((was_n, was_walked)) = previous {
            assert!(
                walked * was_n as u64 <= was_walked * n as u64 * 11 / 10,
                "{unit} {mode:?}: {was_walked} bytes at {was_n} -> {walked} at {n}"
            );
        }
        previous = Some((n, walked));
        eprintln!(
            "PLAN1132 {unit:>11} n={n:>6} bytes={bytes:>6} {mode:>9?} secs={secs:.4} steps={steps} seek_bytes={walked}"
        );
    }
}

macro_rules! scale_case {
    ($(#[$meta:meta])* $name:ident, $unit:expr, $doublings:expr, $mode:expr) => {
        $(#[$meta])*
        #[test]
        fn $name() {
            scan_scale($unit, $doublings, $mode);
        }
    };
}

pub mod performance {
    use super::*;

    /// V-03: 32,768 / 65,536 / 131,071 scalars, read by index (owned text).
    scale_case!(
        /// ASCII.
        plan1132_v03_ascii_index_scale, "ab", 16, Mode::Index
    );
    scale_case!(
        /// Three-byte CJK.
        plan1132_v03_cjk_index_scale, "中文字节", 16, Mode::Index
    );
    scale_case!(
        /// Mixed one-, three- and four-byte scalars plus a combining mark.
        plan1132_v03_mixed_index_scale, "A中😀e\u{301}", 15, Mode::Index
    );
    scale_case!(
        /// The same mixed line through its full-length view.
        plan1132_v03_mixed_index_view_scale, "A中😀e\u{301}", 15, Mode::IndexView
    );
    scale_case!(
        /// V-03, adjacent two-scalar windows.
        plan1132_v03_ascii_window_scale, "ab", 16, Mode::Slice
    );
    scale_case!(
        /// V-03, adjacent two-scalar windows.
        plan1132_v03_cjk_window_scale, "中文字节", 16, Mode::Slice
    );
    scale_case!(
        /// V-03, adjacent two-scalar windows.
        plan1132_v03_mixed_window_scale, "A中😀e\u{301}", 15, Mode::Slice
    );

    /// The mixed line as an AV literal and its doubling count.
    const MIXED_LINE: &str = "A中😀e\u{301}";
    const MIXED_DOUBLINGS: u8 = 15;

    /// V-04: the JSON entries on a long text. `parse_strict` reads the text
    /// once and the parsed string scans by index like any owned text; the
    /// seek bytes stay linear. The sizes stop at 16,384 and `encode` is only
    /// checked at 4,096: both JSON entries grow faster than linear in
    /// `std.json` itself (encoding about 1.1·n² steps), outside the text
    /// scan path, so larger inputs leave any fixed budget.
    #[test]
    fn plan1132_v04_json_long_text_parse_encode_and_scan() {
        for n in [4096usize, 8192, 16384] {
            let src = format!(
                r#"fn main() int {{
    var text Str = "{mixed}"
    var k int = 0
    for k < 15 {{ text = text + text; k = k + 1 }}
    let cut Str = text.slice(0, {n}).clone()
    let doc Str = "\"" + cut + "\""
    let value = parse_strict(doc)
    let parsed Str = value.as_str()
    var i int = 0
    var acc int = 0
    for i < {n} {{
        acc = (acc + parsed.char_at(i).to_codepoint() * (i % 7 + 1)) % 1000003
        i = i + 1
    }}
    var same int = 0
    if parsed.len_bytes() == cut.len_bytes() {{ same = 1 }}
    return acc * 10 + same
}}
"#,
                mixed = MIXED_LINE
            );
            let began = std::time::Instant::now();
            let (value, steps, allocations) = run_ok(&src, long_limits());
            let secs = began.elapsed().as_secs_f64();
            let want = expected(MIXED_LINE, MIXED_DOUBLINGS, n, Mode::Index);
            assert_eq!(value, Value::I32(want * 10 + 1), "json n={n}");
            // The JSON module's own text reads step the same storage a
            // bounded number of times per byte.
            let bytes = model_text(MIXED_LINE, MIXED_DOUBLINGS, n).len();
            assert!(
                last_walked() <= 16 * bytes as u64,
                "json n={n}: {} seek bytes",
                last_walked()
            );
            eprintln!(
                "PLAN1132       mixed n={n:>6}      json-parse-scan secs={secs:.4} steps={steps} allocs={allocations} seek_bytes={}",
                last_walked()
            );
        }
        // `encode` reproduces the document.
        let src = format!(
            r#"fn main() int {{
    var text Str = "{mixed}"
    var k int = 0
    for k < 12 {{ text = text + text; k = k + 1 }}
    let cut Str = text.slice(0, 4096).clone()
    let doc Str = "\"" + cut + "\""
    let value = parse_strict(doc)
    let back Str = encode(value)
    var same int = 0
    if back == doc {{ same = 1 }}
    return same * 10 + back.len_bytes() - doc.len_bytes()
}}
"#,
            mixed = MIXED_LINE
        );
        let began = std::time::Instant::now();
        let (value, steps, _) = run_ok(&src, long_limits());
        assert_eq!(value, Value::I32(10), "encode reproduces the document");
        eprintln!(
            "PLAN1132       mixed n=  4096      json-encode secs={:.4} steps={steps}",
            began.elapsed().as_secs_f64()
        );
    }
}
