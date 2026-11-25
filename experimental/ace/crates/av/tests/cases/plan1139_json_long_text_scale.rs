//! PLAN-1139 T-04 (V-04 / AC-04, spec delta SD-02): `std.json` on long text.
//!
//! Debt D-1132-JSON-LONG-TEXT-COST recorded two measured problems on the
//! AV entry: `encode` cost ~1.1·n² steps (4096 scalars ≈ 19.6 M steps) because
//! `json_escape` accumulated `out = out + s.slice(i, i + 1)` one scalar at a
//! time, and `parse_strict`'s wall clock grew faster than its (linear) step
//! count because every `StrConcat`/`StrToOwned` materialised BOTH operand
//! storages into fresh `Vec`s on the host while charging only the joined
//! width.
//!
//! Correctness lives at the top (canonical escaped documents must round-trip
//! byte-exactly); the scale cases live under `::performance::` and run only
//! through `cargo t ace-perf` (PLAN-1016). Their oracle is the step count
//! under a FIXED budget that the old encode path could never meet: 4 M steps
//! at 16,384 scalars, where the old per-scalar accumulation needs ~298 M.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::MirModule;
use ace_core::source::adapter::compile_language_source_with;

// ---- toolkit ---------------------------------------------------------------

fn lower(source: &str) -> MirModule {
    let caps: Vec<String> = Vec::new();
    let path = "plan1139_json_scale.at";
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

/// One execution with the requested limits; the value, steps, allocations and
/// wall time. Panics on any non-success outcome (with the outcome attached).
fn run_counted(src: &str, limits: ExecLimits) -> (Value, u64, usize, f64) {
    let loaded = load(&lower(src));
    let mut capture = ConsoleCapture::default();
    let began = std::time::Instant::now();
    let (outcome, trace) = execute_sched(&loaded, &limits, &CancelFlag::new(false), &mut capture);
    let secs = began.elapsed().as_secs_f64();
    let allocations = {
        let arena = trace.arena.expect("text and list arena");
        assert_eq!(arena.live(), 0, "every buffer released");
        arena.alloc_events().len()
    };
    match outcome {
        ExecOutcome::Success { value, steps } => (value, steps, allocations, secs),
        other => panic!("expected success, got {other:?}; SRC={src}"),
    }
}

// ---- correctness (daily group) ---------------------------------------------

/// `encode(parse_strict(doc))` returns the canonical document byte for byte,
/// for every escaped form `json.at` emits: quote, backslash, `\n`, `\r`,
/// `\t`, the `\u00XX` control family, three-byte CJK and a four-byte astral
/// scalar. `doc` is already canonical, so equality is the whole oracle.
#[test]
fn plan1139_v04_encode_canonical_escapes_roundtrip_byte_exactly() {
    let docs = [
        r#"\"plain\""#,
        r#"\"a\\\"b\""#,
        r#"\"a\\\\b\""#,
        r#"\"a\\nb\""#,
        r#"\"a\\rb\""#,
        r#"\"a\\tb\""#,
        r#"\"a\\u0001b\\u001fc\""#,
        r#"\"中\""#,
        r#"\"A中😀e\""#,
        r#"\"A中😀e\\n\\\"x\\\"\\t\\\\\\u0000\""#,
    ];
    for lit in docs {
        let src = format!(
            "fn main() int {{\n    let doc Str = \"{lit}\"\n    let v = parse_strict(doc)\n    let back Str = encode(v)\n    if back == doc {{ return 0 }}\n    return 1\n}}\n"
        );
        let mut limits = ExecLimits::default();
        limits.max_steps = 2_000_000;
        let (value, steps, _, secs) = run_counted(&src, limits);
        assert_eq!(value, Value::I32(0), "doc {lit:?} round-trips");
        eprintln!("PLAN1139 ROUNDTRIP doc={lit:<28} steps={steps:>8} secs={secs:.4}");
    }
}

// ---- scale (`::performance::`, `cargo t ace-perf`) --------------------------

/// The fixed budget for the scale cases: the default slot/frame limits with a
/// step allowance four times the old default, still far below the old
/// encode's per-scalar accumulation at every measured size.
fn scale_limits() -> ExecLimits {
    let mut limits = ExecLimits::default();
    limits.max_steps = 4_000_000;
    limits.wall = std::time::Duration::from_secs(120);
    limits
}

/// The many-value parse document has ~1,300 steps per 19-byte value, so the
/// 4,096-value size needs more than the encode budget; this is a measurement
/// allowance only and is not a production default.
fn parse_scale_limits() -> ExecLimits {
    let mut limits = scale_limits();
    limits.max_steps = 40_000_000;
    limits
}

/// `unit` doubled `doublings` times, cut to exactly `n` scalars.
fn cut_source(unit: &str, doublings: u8, n: usize) -> String {
    format!(
        "    var text Str = \"{unit}\"\n    for k in 0..{doublings} {{ text = text + text }}\n    let cut Str = text.slice(0, {n}).clone()\n"
    )
}

fn model_bytes(unit: &str, doublings: u8, n: usize) -> usize {
    let mut text = unit.to_string();
    for _ in 0..doublings {
        text = format!("{text}{text}");
    }
    text.chars().take(n).map(char::len_utf8).sum()
}

pub mod performance {
    use super::*;

    /// V-04 encode scale: plain ASCII and the mixed line at 4,096 / 8,192 /
    /// 16,384 scalars, all inside one fixed 4 M budget. The old accumulator
    /// path needed ~19.6 M / ~75.5 M / ~298 M steps, so this case is red on
    /// the pre-fix tree at every size; the piece/identity path stays ~linear
    /// (the doubling may not more than 2.4× the steps).
    #[test]
    fn plan1139_v04_encode_scale_inside_the_default_budget() {
        for (unit, doublings) in [("ab", 14u8), ("A中😀e", 13u8)] {
            let mut previous: Option<u64> = None;
            for n in [4096usize, 8192, 16384] {
                let src = format!(
                    "fn main() int {{\n{}    let doc Str = \"\\\"\" + cut + \"\\\"\"\n    let v = parse_strict(doc)\n    let back Str = encode(v)\n    var same int = 0\n    if back == doc {{ same = 1 }}\n    return same * 10 + back.len_bytes() - doc.len_bytes()\n}}\n",
                    cut_source(unit, doublings, n)
                );
                let (value, steps, allocations, secs) = run_counted(&src, scale_limits());
                assert_eq!(value, Value::I32(10), "{unit} n={n}: exact round trip");
                assert!(
                    steps <= 200 * n as u64,
                    "{unit} n={n}: {steps} steps > 200·n"
                );
                if let Some(was) = previous {
                    assert!(
                        steps * 2 <= was * 5,
                        "{unit} n={n}: {was} steps at previous size -> {steps}"
                    );
                }
                previous = Some(steps);
                eprintln!(
                    "PLAN1139 encode {unit:>8} n={n:>6} bytes={:>7} steps={steps:>9} allocs={allocations:>4} secs={secs:.4}",
                    model_bytes(unit, doublings, n)
                );
            }
        }
    }

    /// V-04 parse wall-clock scale: a document holding `m` separate 16-byte
    /// string values. Every parsed value used to copy BOTH operand storages
    /// per concat (`resolve_view_bytes`' `to_vec()`), so the host work grew as
    /// m·B while the steps stayed linear; the borrowed operand path makes the
    /// host work proportional to the copied width. Steps stay linear here and
    /// the printed wall time is the before/after comparison input.
    #[test]
    fn plan1139_v04_parse_many_values_scale() {
        let mut previous: Option<u64> = None;
        for m in [1024usize, 2048, 4096] {
            let mut doc = String::from("[");
            for i in 0..m {
                if i > 0 {
                    doc.push(',');
                }
                doc.push_str("\"0123456789abcdef\"");
            }
            doc.push(']');
            let bytes = doc.len();
            // The document rides an AV string literal, so its own quotes are
            // escaped once more.
            let literal = doc.replace('"', "\\\"");
            let src = format!(
                "fn main() int {{\n    let doc Str = \"{literal}\"\n    let v = parse_strict(doc)\n    return v.len() - {m}\n}}\n"
            );
            let (value, steps, allocations, secs) = run_counted(&src, parse_scale_limits());
            assert_eq!(value, Value::I32(0), "m={m}: parsed values read back");
            assert!(
                steps <= 200 * bytes as u64,
                "m={m}: {steps} steps for {bytes} bytes"
            );
            if let Some(was) = previous {
                assert!(steps * 2 <= was * 5, "m={m}: {was} steps -> {steps}");
            }
            previous = Some(steps);
            eprintln!(
                "PLAN1139 parse  m={m:>5} bytes={bytes:>7} steps={steps:>9} allocs={allocations:>5} secs={secs:.4}"
            );
        }
        // Diagnostic split (recorded by SD-02): the same array shape with
        // numeric leaves isolates the string-decode share of the parse wall,
        // and the value-count/value-length pair below separates a per-value
        // cost from a per-byte cost.
        for m in [1024usize, 2048, 4096] {
            let mut doc = String::from("[");
            for i in 0..m {
                if i > 0 {
                    doc.push(',');
                }
                doc.push_str("1234567890123456");
            }
            doc.push(']');
            let src = format!(
                "fn main() int {{\n    let doc Str = \"{doc}\"\n    let v = parse_strict(doc)\n    return v.len() - {m}\n}}\n"
            );
            let (value, steps, allocations, secs) = run_counted(&src, parse_scale_limits());
            assert_eq!(value, Value::I32(0), "m={m}: numeric document parses");
            eprintln!(
                "PLAN1139 parseNUM m={m:>5} bytes={:>7} steps={steps:>9} allocs={allocations:>5} secs={secs:.4}",
                doc.len()
            );
        }
        // (values, payload length) pairs at a similar total byte size.
        for (m, payload) in [(4096usize, 4usize), (4096, 16), (1024, 64)] {
            let value_text = "x".repeat(payload);
            let mut doc = String::from("[");
            for i in 0..m {
                if i > 0 {
                    doc.push(',');
                }
                doc.push('"');
                doc.push_str(&value_text);
                doc.push('"');
            }
            doc.push(']');
            let bytes = doc.len();
            let literal = doc.replace('"', "\\\"");
            let src = format!(
                "fn main() int {{\n    let doc Str = \"{literal}\"\n    let v = parse_strict(doc)\n    return v.len() - {m}\n}}\n"
            );
            let (value, steps, _, secs) = run_counted(&src, parse_scale_limits());
            assert_eq!(value, Value::I32(0), "m={m} payload={payload}");
            eprintln!(
                "PLAN1139 parseSHAPE m={m:>5} payload={payload:>3} bytes={bytes:>7} steps={steps:>9} secs={secs:.4}"
            );
        }
    }
}

