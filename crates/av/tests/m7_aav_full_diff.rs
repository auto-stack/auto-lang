//! PLAN-1502 (M7 B3): Full execution semantics, AGE multi-instance checked
//! events, and AAC CTE takeover differential verification suite for the
//! pure-Auto Spark ARM64 `aav` static ELF64 executable against Rust `ace-av`.
//!
//! Zero implicit compilation happens inside these daily tests: `aav` must be
//! prepared beforehand via `prepare_m7_aav` into `M7_AAV_BIN` or
//! `$AUTO_PLAN_ARTIFACTS/aav-bin/aav`.

#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use ace_av::component_event_sessions::{ComponentEventSessionProgram, ComponentFieldValue};
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::verify_abc_bytes;
use ace_av_core::av::{execute, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, ResourceKind, Value};
use ace_av_core::mir::{
    CalleeRef, MirBlock, MirFunction, MirHostImport, MirInstr, MirModule, MirSlot, MirType,
    OwnerScope, SlotKind, Terminator,
};
use ace_av_core::verify_mir;
use ace_core::source::age_component::compile_component_event_program;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::{
    compile_aggregates_source, compile_closures_source, compile_collections_source,
    compile_language_source, compile_scalar_source,
};
use ace_lowering::{
    lower_checked, lower_checked_auto_language, lower_checked_closures, lower_checked_collections,
    lower_checked_owned_with_init,
};

static CASE_SEQ: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn locate_aav_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("M7_AAV_BIN") {
        let path = PathBuf::from(p);
        assert!(
            path.is_file(),
            "M7_AAV_BIN does not exist: {}",
            path.display()
        );
        return path;
    }
    if let Some(art) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        let cand = PathBuf::from(art).join("aav-bin/aav");
        if cand.is_file() {
            return cand;
        }
    }
    let fallback = repo_root().join("target/m7-aav-bin/aav");
    assert!(
        fallback.is_file(),
        "prepared pure-Auto AAV binary missing (set M7_AAV_BIN or AUTO_PLAN_ARTIFACTS, or run `prepare_m7_aav`): {}",
        fallback.display()
    );
    fallback
}

fn scratch_dir(tag: &str) -> PathBuf {
    let seq = CASE_SEQ.fetch_add(1, Ordering::Relaxed);
    let base = std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(|p| PathBuf::from(p).join("run"))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join(format!("m7_aav_full_{tag}_{}_{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[derive(Debug, Clone)]
struct AavKvOutput {
    exit_code: Option<i32>,
    kv: BTreeMap<String, String>,
    _stdout: String,
    _stderr: String,
}

impl AavKvOutput {
    fn get(&self, k: &str) -> &str {
        self.kv.get(k).map(|s| s.as_str()).unwrap_or("")
    }
    fn u64_field(&self, k: &str) -> u64 {
        self.kv
            .get(k)
            .and_then(|s| s.parse().ok())
            .unwrap_or(u64::MAX)
    }
}

fn run_aav_raw(args: &[String], tag: &str) -> AavKvOutput {
    let out = Command::new(locate_aav_bin())
        .args(args)
        .output()
        .expect("spawn pure-Auto aav binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();

    let mut kv = BTreeMap::<String, String>::new();
    for line in stdout.lines() {
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.to_string(), v.to_string());
        }
    }

    // Verify zero native runtime leaks reported by MN-COLL stderr counters.
    for key in ["live", "bytes", "invalid", "arena_live", "arena_invalid"] {
        let prefix = format!("MN-COLL {key}=");
        if let Some(val) = stderr.lines().find_map(|l| l.strip_prefix(&prefix)) {
            assert_eq!(
                val.trim(),
                "0",
                "aav native runtime leak `{key}={val}` on case {tag}\nstdout={stdout}\nstderr={stderr}"
            );
        }
    }

    AavKvOutput {
        exit_code: out.status.code(),
        kv,
        _stdout: stdout,
        _stderr: stderr,
    }
}

fn run_aav(abc_bytes: &[u8], entry: Option<&str>, fuel: Option<u64>, tag: &str) -> AavKvOutput {
    let dir = scratch_dir(tag);
    let abc_path = dir.join("case.abc");
    std::fs::write(&abc_path, abc_bytes).expect("write case.abc");

    let mut args = vec![abc_path.to_string_lossy().to_string()];
    if let Some(e) = entry {
        args.push(e.to_string());
    } else if fuel.is_some() {
        args.push("-".to_string());
    }
    if let Some(f) = fuel {
        args.push(f.to_string());
    }
    let res = run_aav_raw(&args, tag);
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn run_aav_age(
    abc_bytes: &[u8],
    instances: usize,
    events_spec: &str,
    fuel: Option<u64>,
    tag: &str,
) -> AavKvOutput {
    let dir = scratch_dir(tag);
    let abc_path = dir.join("age.abc");
    std::fs::write(&abc_path, abc_bytes).expect("write age.abc");

    let mut args = vec![
        "age-dispatch".to_string(),
        abc_path.to_string_lossy().to_string(),
        instances.to_string(),
        events_spec.to_string(),
    ];
    if let Some(f) = fuel {
        args.push(f.to_string());
    }
    let res = run_aav_raw(&args, tag);
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn run_aav_cte(
    abc_bytes: &[u8],
    entry: &str,
    policy: &str,
    fuel: Option<u64>,
    tag: &str,
) -> AavKvOutput {
    let dir = scratch_dir(tag);
    let abc_path = dir.join("cte.abc");
    std::fs::write(&abc_path, abc_bytes).expect("write cte.abc");

    let mut args = vec![
        "cte-eval".to_string(),
        abc_path.to_string_lossy().to_string(),
        entry.to_string(),
        policy.to_string(),
    ];
    if let Some(f) = fuel {
        args.push(f.to_string());
    }
    let res = run_aav_raw(&args, tag);
    let _ = std::fs::remove_dir_all(&dir);
    res
}

#[derive(Clone, Copy)]
enum Lane {
    Scalar,
    Collections,
    Aggregates,
    Closures,
    AutoLanguage,
}

fn compile_to_abc(lane: Lane, src: &str, entry: &str) -> (Vec<u8>, OwnerScope) {
    let mir = match lane {
        Lane::Scalar => {
            let compiled = compile_scalar_source(src, "full_diff.at", &[])
                .unwrap_or_else(|ds| panic!("scalar compile failed: {ds:?}"));
            lower_checked(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("scalar lower failed: {e:?}"))
        }
        Lane::Collections => {
            let compiled = compile_collections_source(src, "full_diff.at", &[])
                .unwrap_or_else(|ds| panic!("collections compile failed: {ds:?}"));
            lower_checked_collections(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("collections lower failed: {e:?}"))
        }
        Lane::Aggregates => {
            let compiled = compile_aggregates_source(src, "full_diff.at", &[])
                .unwrap_or_else(|ds| panic!("aggregates compile failed: {ds:?}"));
            lower_checked_closures(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("aggregates lower failed: {e:?}"))
        }
        Lane::Closures => {
            let compiled = compile_closures_source(src, "full_diff.at", &[])
                .unwrap_or_else(|ds| panic!("closures compile failed: {ds:?}"));
            lower_checked_closures(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("closures lower failed: {e:?}"))
        }
        Lane::AutoLanguage => {
            let caps = ["ac.source.language.av/v1".to_string()];
            let compiled = compile_language_source(src, "full_diff.at", &caps)
                .unwrap_or_else(|ds| panic!("auto language compile failed: {ds:?}"));
            lower_checked_auto_language(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("auto language lower failed: {e:?}"))
        }
    };
    let _checked = verify_mir(&mir).unwrap_or_else(|e| panic!("verify_mir failed: {e:?}"));
    let abc = encode_abc(&mir).unwrap_or_else(|e| panic!("encode_abc failed: {e:?}"));
    (abc.to_flat(), mir.owner)
}

fn format_rust_value(v: &Value) -> String {
    match v {
        Value::I32(x) => format!("i32:{x}"),
        Value::I64(x) => format!("i64:{x}"),
        Value::U64(x) => format!("u64:{x}"),
        Value::I8(x) => format!("i8:{x}"),
        Value::U8(x) => format!("u8:{x}"),
        Value::U32(x) => format!("u32:{x}"),
        Value::F32(x) => {
            if x.is_nan() {
                "f32:nan".to_string()
            } else {
                format!("f32bits:{}", x.to_bits())
            }
        }
        Value::F64(x) => {
            if x.is_nan() {
                "f64:nan".to_string()
            } else {
                format!("f64bits:{}", x.to_bits())
            }
        }
        Value::Bool(b) => format!("bool:{b}"),
        Value::Unit => "unit".to_string(),
        Value::Char(c) => format!("char:{}", *c as u32),
        Value::Str(h) => format!("str:{}", String::from_utf8_lossy(h.bytes())),
        Value::Nil => "nil".to_string(),
        other => format!("other:{:?}", other.type_name()),
    }
}

fn assert_diff_ok(lane: Lane, src: &str, expected_result: &str, tag: &str) {
    let (abc, owner) = compile_to_abc(lane, src, "d_main");
    let loaded = verify_abc_bytes(&abc, &owner).expect("rust verify_abc_bytes");
    let (rust_out, rust_trace) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
    let rust_val = match rust_out {
        ExecOutcome::Success { value, .. } => format_rust_value(&value),
        other => panic!("case {tag}: Rust ace-av expected Success, got {other:?}"),
    };
    let rust_live = rust_trace.arena.as_ref().map(|a| a.live()).unwrap_or(0);
    assert_eq!(rust_live, 0, "case {tag}: Rust ace-av live_after != 0");
    assert_eq!(
        rust_val, expected_result,
        "case {tag}: Rust oracle mismatch"
    );

    let aav = run_aav(&abc, None, None, tag);
    assert_eq!(
        aav.exit_code,
        Some(0),
        "case {tag}: aav non-zero exit: {aav:?}"
    );
    assert_eq!(aav.get("STATUS"), "OK", "case {tag}: aav status != OK");
    assert_eq!(aav.get("CODE"), "ok", "case {tag}: aav code != ok");
    assert_eq!(
        aav.get("RESULT"),
        rust_val,
        "case {tag}: AAV vs Rust ace-av divergence!"
    );
    assert_eq!(
        aav.u64_field("LIVE_ALLOCS"),
        0,
        "case {tag}: AAV LIVE_ALLOCS != 0: {aav:?}"
    );
    assert!(aav.u64_field("STEPS") > 0, "case {tag}: AAV STEPS == 0");
}

fn assert_diff_trap(
    lane: Lane,
    src: &str,
    expected_code: &str,
    fuel_override: Option<u64>,
    tag: &str,
) {
    let (abc, owner) = compile_to_abc(lane, src, "d_main");
    let loaded = verify_abc_bytes(&abc, &owner).expect("rust verify_abc_bytes");
    let mut limits = ExecLimits::default();
    if let Some(f) = fuel_override {
        limits.max_steps = f;
    }
    let (rust_out, rust_trace) = execute(&loaded, &limits, &CancelFlag::new(false));
    let rust_code = match rust_out {
        ExecOutcome::Trap { kind, .. } => kind.code().to_string(),
        ExecOutcome::Resource { kind, .. } => kind.code().to_string(),
        ExecOutcome::Error { .. } => "av.error.lang-fail".to_string(),
        other => panic!("case {tag}: Rust ace-av expected Trap/Resource/Error, got {other:?}"),
    };
    let rust_live = rust_trace.arena.as_ref().map(|a| a.live()).unwrap_or(0);
    assert_eq!(rust_live, 0, "case {tag}: Rust ace-av live_after != 0");
    assert_eq!(rust_code, expected_code, "case {tag}: Rust code mismatch");

    let aav = run_aav(&abc, None, fuel_override, tag);
    assert_eq!(
        aav.exit_code,
        Some(2),
        "case {tag}: aav trap exit != 2: {aav:?}"
    );
    assert_eq!(aav.get("STATUS"), "TRAP", "case {tag}: aav status != TRAP");
    assert_eq!(
        aav.get("CODE"),
        expected_code,
        "case {tag}: AAV vs Rust trap code mismatch (rust={rust_code}, aav={})",
        aav.get("CODE")
    );
    assert_eq!(
        aav.u64_field("LIVE_ALLOCS"),
        0,
        "case {tag}: AAV LIVE_ALLOCS != 0 after trap: {aav:?}"
    );
}

#[test]
fn m7_aav_full_00_elf64_static_and_sources() {
    let bin = locate_aav_bin();
    let bytes = std::fs::read(&bin).expect("read aav binary");
    assert!(bytes.len() >= 64);
    assert_eq!(&bytes[0..4], b"\x7fELF");
    assert_eq!(bytes[4], 2, "ELF64 required");
    assert_eq!(bytes[5], 1, "little-endian required");
    assert_eq!(
        u16::from_le_bytes([bytes[18], bytes[19]]),
        183,
        "EM_AARCH64 required"
    );

    let e_phoff = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
    let e_phentsize = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
    let e_phnum = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        assert_ne!(p_type, 3, "PT_INTERP must be absent");
        assert_ne!(p_type, 2, "PT_DYNAMIC must be absent");
    }

    let root = repo_root();
    for rel in [
        "aav/core/abc_decode.at",
        "aav/core/num.at",
        "aav/core/value.at",
        "aav/core/exec.at",
        "aav/host/age_session.at",
        "aav/host/cte_exec.at",
        "aav/driver/aav_main.at",
    ] {
        assert!(
            Path::new(&root.join(rel)).is_file(),
            "missing pure-Auto AAV source: {rel}"
        );
    }
}

#[test]
fn m7_aav_full_01_diff_f32_f64_ieee754_and_conversions() {
    // f32 arithmetic (+, -, *, /, %, unary -) and comparisons
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let a = 9.0
    let b = 2.0
    let sum = a + b
    let dif = a - b
    let prod = a * b
    let quot = a / b
    let rem = a % b
    let neg = -b
    var score = 0
    if (sum == 11.0 && dif == 7.0 && prod == 18.0) { score = score + 1 }
    if (quot == 4.5 && rem == 1.0 && neg == -2.0) { score = score + 2 }
    if (a > b && b < a && a != b && a >= 9.0 && b <= 2.0) { score = score + 4 }
    let nz = -(0.0)
    if (nz == 0.0) { score = score + 8 }
    return score
}
"#,
        "i32:15",
        "f32_arith_cmp",
    );

    // f64 bit-exact precision: 0.1d + 0.2d != 0.3d, exact IEEE-754 bits
    let expected_01_02 = format!("f64bits:{}", (0.1f64 + 0.2f64).to_bits());
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() f64 {
    let a = 0.1d
    let b = 0.2d
    return a + b
}
"#,
        &expected_01_02,
        "f64_01_plus_02_bitexact",
    );

    // f64 NaN, Inf, signed zero, and IEEE-754 comparisons
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let z = 0.0d
    let nan = z % z
    var score = 0
    if (nan != nan) { score = score + 1 }
    if (!(nan == nan)) { score = score + 2 }
    if (!(nan < 1.0d) && !(nan > 1.0d) && !(nan <= 1.0d) && !(nan >= 1.0d)) { score = score + 4 }
    let huge = 100000000000000000000.0d
    let h2 = huge * huge
    let h4 = h2 * h2
    let h8 = h4 * h4
    let inf = h8 * h8
    let ninf = -inf
    if (ninf < inf && inf == inf && inf > 1000.0d) { score = score + 8 }
    let nz = -(0.0d)
    if (nz == 0.0d) { score = score + 16 }
    return score
}
"#,
        "i32:31",
        "f64_nan_inf_signed_zero",
    );

    // Negative zero sign bit preservation on f32 and f64
    assert_diff_ok(
        Lane::Aggregates,
        "fn main() f32 { return -(0.0) }",
        &format!("f32bits:{}", (-0.0f32).to_bits()),
        "f32_neg_zero_bits",
    );
    assert_diff_ok(
        Lane::Aggregates,
        "fn main() f64 { return -(0.0d) }",
        &format!("f64bits:{}", (-0.0f64).to_bits()),
        "f64_neg_zero_bits",
    );

    // int <-> float and f32 <-> f64 conversions
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let a = (-42).to(f32)
    let b = a.to(f64)
    let c = (b + 100.75d).to(i32)
    let d = (123456789i64).to(f64).to(i64)
    let e = (3.5d).to(f32).to(i32)
    return c + (d % 100i64).to(i32) + e
}
"#,
        "i32:150",
        "float_int_convs",
    );

    // Float traps: div by zero, NaN -> int, f64 -> f32 overflow
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() f32 { let z = 0.0; return 1.0 / z }",
        "av.trap.div-by-zero",
        None,
        "f32_div_zero_trap",
    );
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() f64 { let z = 0.0d; return 1.0d / z }",
        "av.trap.div-by-zero",
        None,
        "f64_div_zero_trap",
    );
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() int { let z = 0.0d; let nan = z % z; return nan.to(i32) }",
        "av.trap.float-to-int",
        None,
        "f64_nan_to_i32_trap",
    );
    assert_diff_trap(
        Lane::Aggregates,
        r#"
fn main() f32 {
    let a = 100000000000000000000.0d
    let b = a * a
    return b.to(f32)
}
"#,
        "av.trap.float-overflow",
        None,
        "f64_to_f32_overflow_trap",
    );
}

#[test]
fn m7_aav_full_02_diff_u64_full_domain_above_2_63() {
    // Full-domain u64 >= 2^63: mul, add, sub, div, rem, cmp without false signed overflow!
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() u64 {
    let a = 3000000000u64
    let b = 5000000000u64
    let prod = a * b
    let sum = prod + 1234567890123456789u64
    let diff = sum - 234567890123456789u64
    return diff
}
"#,
        "u64:16000000000000000000",
        "u64_high_mul_add_sub",
    );

    // u64 >= 2^63 division, remainder, and comparisons near u64::MAX
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let big = 16000000000000000000u64
    let q = big / 5000000000u64
    let r = (big + 42u64) % 1000000007u64
    let maxv = 18446744073709551615u64
    let mq = maxv / 2u64
    let mr = maxv % 10u64
    var score = 0
    if (q == 3200000000u64) { score = score + 1 }
    if (big > 9223372036854775807u64 && maxv > big) { score = score + 2 }
    if (mq == 9223372036854775807u64 && mr == 5u64) { score = score + 4 }
    let r_mod = (r % 1000u64).to(i32)
    return score * 1000 + r_mod
}
"#,
        &format!(
            "i32:{}",
            7000 + ((16_000_000_000_000_000_042u64 % 1_000_000_007u64) % 1000)
        ),
        "u64_high_div_rem_cmp",
    );

    // u64 >= 2^63 <-> f64 conversions
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() u64 {
    let high = 12000000000000000000u64
    let as_f = high.to(f64)
    return as_f.to(u64)
}
"#,
        &format!("u64:{}", ((12_000_000_000_000_000_000u64 as f64) as u64)),
        "u64_high_float_conv",
    );

    // u64 traps: add overflow, mul overflow, div by zero, narrowing >= 2^63 to i64
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() u64 { let m = 18446744073709551615u64; return m + 1u64 }",
        "av.trap.int-overflow",
        None,
        "u64_add_ovf",
    );
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() u64 { let x = 10000000000u64; return x * x }",
        "av.trap.int-overflow",
        None,
        "u64_mul_ovf",
    );
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() u64 { let x = 16000000000000000000u64; let z = 0u64; return x / z }",
        "av.trap.div-by-zero",
        None,
        "u64_div_zero",
    );
    assert_diff_trap(
        Lane::Aggregates,
        "fn main() i64 { let x = 10000000000000000000u64; return x.to(i64) }",
        "av.trap.int-overflow",
        None,
        "u64_high_to_i64_ovf",
    );
}

#[test]
fn m7_aav_full_03_diff_variants_options_and_enums() {
    // Option (?int) construction, tag match, payload projection
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn maybe_double(x int) ?int {
    if (x < 0) { return None }
    return Some(x * 2)
}
fn main() int {
    let a = maybe_double(21)
    let b = maybe_double(-5)
    var total = 0
    is a {
        Some(n) -> { total = total + n }
        None -> { total = total + 1 }
    }
    is b {
        Some(m) -> { total = total + m }
        None -> { total = total + 100 }
    }
    return total
}
"#,
        "i32:142",
        "option_int_match",
    );

    // Owned Str payload inside Option (?Str) + zero leaks
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn make_opt(flag bool) ?Str {
    if (flag) {
        let s Str = "auto" + "-av"
        return Some(s.move)
    }
    return None
}
fn main() int {
    let a = make_opt(true)
    let b = make_opt(false)
    var total = 0
    is a {
        Some(txt) -> { total = total + txt.len() }
        None -> { total = total + 100 }
    }
    is b {
        Some(txt2) -> { total = total + txt2.len() }
        None -> { total = total + 35 }
    }
    return total
}
"#,
        "i32:42",
        "option_owned_str_match",
    );

    // User-defined enum & tagged union with payload arms (Result-like)
    assert_diff_ok(
        Lane::Aggregates,
        r#"
enum Outcome { Ok(int); Err(Str); Empty(int) }
union Val { Num(int); Flag(int) }
fn eval_div(a int, b int) Outcome {
    if (b == 0) { return Outcome.Err("div0".clone()) }
    if (a == 0) { return Outcome.Empty(1) }
    return Outcome.Ok(a / b)
}
fn score_of(o Outcome) int {
    is o {
        Outcome.Ok(v) -> { return v * 10 }
        Outcome.Err(msg) -> { return msg.len() }
        Outcome.Empty(z) -> { return z }
    }
}
fn main() int {
    let u = Val.Num(5)
    var bonus = 0
    is u {
        Val.Num(n) -> { bonus = n }
        Val.Flag(f) -> { bonus = f }
    }
    return score_of(eval_div(20, 5)) + score_of(eval_div(10, 0)) + score_of(eval_div(0, 3)) + bonus
}
"#,
        "i32:50",
        "user_enum_union_match",
    );
}

#[test]
fn m7_aav_full_04_diff_closures_and_captured_environments() {
    // Basic move capture, zero-capture, multi-arg lambda, and immediate call
    assert_diff_ok(
        Lane::Closures,
        r#"
fn main() int {
    let base int = 30
    let add_base = move (n int) => { return base + n }
    let mul_pair = (x int, y int) => x * y
    let zero_cap = () => { return 2 }
    return add_base(4) + mul_pair(2, 3) + zero_cap()
}
"#,
        "i32:42",
        "closure_basic_captures",
    );

    // Higher-order function + returning closure capturing owned Str
    assert_diff_ok(
        Lane::Closures,
        r#"
fn apply(f fn(int) -> int, value int) int {
    return f(value)
}
fn make_adder(move s Str) fn(int) -> int {
    return move (n int) => { return s.len() + n }
}
fn main() int {
    let s Str = "hello"
    let f = make_adder(s.move)
    return apply(f, 37)
}
"#,
        "i32:42",
        "closure_hof_owned_str",
    );

    // Closure .clone() deep-copies mutable captured List<int> independently!
    assert_diff_ok(
        Lane::Closures,
        r#"
fn main() int {
    let values = List<int>.new()
    let push_and_len = move (n int) => {
        values.push(n)
        return values.len()
    }
    let duplicate = push_and_len.clone()
    let a = push_and_len(10)
    let b = push_and_len(20)
    let c = duplicate(99)
    return a * 100 + b * 10 + c
}
"#,
        "i32:121",
        "closure_clone_deep_list",
    );
}

#[test]
fn m7_aav_full_05_diff_exceptions_try_catch_finally_and_unwind() {
    // Multi-frame exception unwinding across 3 nested calls with owned Str cleanup + second call
    assert_diff_ok(
        Lane::AutoLanguage,
        r#"
fn leaf(n int) int {
    let text = "leaf".clone()
    if n == 0 { fail(text) }
    return n + text.len()
}
fn middle(n int) int {
    let text = "mid".clone()
    return leaf(n) + text.len()
}
fn outer(n int) int {
    let text = "outer".clone()
    return middle(n) + text.len()
}
fn main() int {
    try { return outer(0) }
    catch e {
        if e == "leaf" { return outer(30) }
        return 0
    }
}
"#,
        "i32:42",
        "exc_multiframe_unwind",
    );

    // Cross-call try/finally with mut record writebacks reaching outer catch!
    assert_diff_ok(
        Lane::AutoLanguage,
        r#"
type Trace { n int }
fn inner(mut t Trace) int {
    try { fail("deep-boom") } finally { t.n = t.n * 10 + 1 }
    return 0
}
fn middle(mut t Trace) int {
    try { return inner(t.mut) } finally { t.n = t.n * 10 + 2 }
}
fn main() int {
    var t = Trace(0)
    try {
        let r = middle(t.mut)
        if r != 0 { return 0 }
    } catch e {
        if t.n == 12 { return 42 }
    }
    return 0
}
"#,
        "i32:42",
        "exc_cross_call_finally_mut_wb",
    );

    // Catchable runtime IndexError inside try/catch
    assert_diff_ok(
        Lane::AutoLanguage,
        r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    var flag = 0
    try {
        let bad = xs.get(99)
        flag = bad
    } catch e {
        flag = 42
    } finally {
        flag = flag + 100
    }
    return flag
}
"#,
        "i32:142",
        "exc_catch_list_index_with_finally",
    );

    // Uncaught fail(...) traps cleanly with LIVE_ALLOCS == 0
    assert_diff_trap(
        Lane::AutoLanguage,
        r#"
fn main() int {
    let msg = "uncaught-" + "err"
    fail(msg)
}
"#,
        "av.error.lang-fail",
        None,
        "exc_uncaught_fail_cleanup",
    );

    // Resource exhaustion (fuel) MUST NOT enter user catch handler!
    assert_diff_trap(
        Lane::AutoLanguage,
        r#"
fn main() int {
    try {
        var i = 0
        for (true) {
            i = (i + 1) % 100
        }
        return i
    } catch e {
        return 999
    }
}
"#,
        ResourceKind::InstrSteps.code(),
        Some(3000),
        "exc_resource_bypasses_catch",
    );
}

#[test]
fn m7_aav_full_06_diff_globals_objects_maps_and_extended_strings() {
    // Dynamic objects / maps: literal, bracket write, dynamic key read, catchable missing key
    assert_diff_ok(
        Lane::AutoLanguage,
        r#"
fn main() int {
    var obj = { x: 100 }
    obj["y"] = 200
    let k = "z"
    obj[k] = 300
    var total = obj["x"] + obj["y"] + obj["z"]
    try {
        let miss = obj["nope"]
        total = total + miss
    } catch e {
        total = total + 42
    }
    return total
}
"#,
        "i32:642",
        "object_map_ops_and_catch",
    );

    // Uncaught missing object key traps av.dyn.object-missing
    assert_diff_trap(
        Lane::AutoLanguage,
        r#"
fn main() int {
    let obj = { a: 1 }
    return obj["missing"]
}
"#,
        "av.dyn.object-missing",
        None,
        "object_missing_trap",
    );

    // Extended strings: find, f-string TextDisplay, and List<Record> field projection & replacement
    assert_diff_ok(
        Lane::AutoLanguage,
        r#"
type Item {
    id int
    name Str
}
fn main() int {
    var xs = List<Item>.new()
    xs.push(Item { id: 10, name: "alpha" })
    xs.push(Item { id: 20, name: "beta" })
    xs[1] = Item { id: xs[1].id + 5, name: "gamma" }
    let s Str = "hello world"
    let hit = s.find("world")
    let miss = s.find("xyz")
    let rendered = f"id=${xs[1].id}"
    return xs[0].id + xs[1].id + hit + (if miss < 0 { 1 } else { 0 }) + rendered.len()
}
"#,
        "i32:47",
        "ext_str_list_field_text_display",
    );

    // StrView slice formatting verification (PLAN-1498 review item #2):
    // Returning a sliced Str directly verifies format_value respects start_cp..end_cp!
    assert_diff_ok(
        Lane::Collections,
        r#"
fn main() Str {
    let s Str = "A中BC!"
    return s.slice(1, 3).clone()
}
"#,
        "str:中B",
        "str_slice_multibyte_return",
    );

    // Module globals: OP_GLOBAL_SET + OP_GLOBAL_GET + OP_GLOBAL_TAKE with owned Str cleanup
    {
        let mut mir = MirModule::new_closures(OwnerScope {
            schema: "test".into(),
            module: "globals_test".into(),
        });
        let t_i32 = mir.intern_type(MirType::I32);
        let t_str = mir.intern_type(MirType::Str);
        let t_fn = mir.intern_type(MirType::Fn(ace_av_core::mir::FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_10 = mir.intern_const(ace_av_core::mir::MirConst::I32(10));
        let c_32 = mir.intern_const(ace_av_core::mir::MirConst::I32(32));
        let c_hi = mir.intern_const(ace_av_core::mir::MirConst::Str(
            b"global-str".to_vec().into_boxed_slice(),
        ));
        mir.globals.push(ace_av_core::mir::MirGlobal {
            name: "g_num".into(),
            ty: t_i32,
            mutable: true,
        });
        mir.globals.push(ace_av_core::mir::MirGlobal {
            name: "g_txt".into(),
            ty: t_str,
            mutable: true,
        });
        mir.funcs.push(MirFunction {
            owner: mir.owner.clone(),
            name: "d_main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                }, // 0
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                }, // 1
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                }, // 2
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                }, // 3
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                }, // 4
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                }, // 5
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_10,
                    },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 0,
                        src: 0,
                    },
                    MirInstr::Const {
                        dst: 3,
                        value: c_hi,
                    },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 1,
                        src: 3,
                    },
                    MirInstr::GlobalGet { dst: 2, global: 0 },
                    MirInstr::Const {
                        dst: 4,
                        value: c_32,
                    },
                    MirInstr::Bin {
                        op: ace_av_core::mir::BinOp::AddI32,
                        dst: 5,
                        lhs: 2,
                        rhs: 4,
                    },
                ],
                term: Terminator::Return { value: 5 },
            }],
            spans: vec![],
            source_snapshot: 0,
            env: None,
        });
        mir.entry = 0;
        let abc = encode_abc(&mir).expect("encode globals abc").to_flat();
        let aav = run_aav(&abc, None, None, "module_globals_cleanup");
        assert_eq!(aav.exit_code, Some(0));
        assert_eq!(aav.get("STATUS"), "OK");
        assert_eq!(aav.get("RESULT"), "i32:42");
        assert_eq!(
            aav.u64_field("LIVE_ALLOCS"),
            0,
            "owned Str in module global must be released at exit!"
        );
    }
}

fn compile_age_component_to_abc(
    src: &str,
    path: &str,
) -> (Vec<u8>, String, Vec<usize>, Vec<(String, String)>) {
    let caps = [
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        "av.text.scan/1".to_string(),
    ];
    let core =
        compile_component_event_program(src, path, LegacyWidgetAlias::Accept, &caps, None, false)
            .unwrap_or_else(|ds| panic!("compile_component_event_program failed: {ds:?}"));
    let init_names = [core.init_def_id.clone()];
    let mut mir = lower_checked_owned_with_init(&core.checked, &core.init_def_id, 0, &init_names)
        .unwrap_or_else(|e| panic!("lower_checked_owned_with_init failed: {e:?}"));
    if !mir
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY)
    {
        mir.capabilities
            .push(ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY.to_string());
    }
    if !mir.has_text_entry_capability() {
        mir.capabilities
            .push(ace_av_core::contract::TEXT_RUNTIME_CAPABILITY.to_string());
    }
    let cell_of_field: Vec<usize> = core
        .cell_names
        .iter()
        .map(|name| {
            mir.globals
                .iter()
                .position(|g| &g.name == name)
                .unwrap_or_else(|| panic!("missing global cell `{name}`"))
        })
        .collect();
    let handlers: Vec<(String, String)> = core
        .handlers
        .iter()
        .map(|h| (h.msg.clone(), h.def_id.clone()))
        .collect();
    let abc = encode_abc(&mir)
        .unwrap_or_else(|e| panic!("encode AGE component ABC failed: {e:?}"))
        .to_flat();
    (abc, core.init_def_id, cell_of_field, handlers)
}

#[test]
fn m7_aav_full_07_age_multi_instance_checked_events() {
    // 1. AGE Counter: Add(int) / Reset compared directly against Rust ComponentEventSession
    let counter_src = r#"node Counter {
    msg Msg { Add(int), Reset }
    model {
        count int = 0
    }
    on {
        .Add(delta) -> {
            .count = .count + delta
        }
        .Reset -> {
            .count = 0
        }
    }
    view {
        text "counter" {}
    }
}
"#;
    let (counter_abc, init_id, cells, handlers) =
        compile_age_component_to_abc(counter_src, "counter.at");
    let add_fn = handlers
        .iter()
        .find(|(m, _)| m == "Add")
        .expect("Add handler")
        .1
        .clone();
    let reset_fn = handlers
        .iter()
        .find(|(m, _)| m == "Reset")
        .expect("Reset handler")
        .1
        .clone();

    // Rust oracle
    let rust_prog =
        ComponentEventSessionProgram::compile(counter_src, "counter.at", LegacyWidgetAlias::Accept)
            .expect("rust age compile");
    let mut rust_sess = rust_prog.open_session(&[]).expect("open rust session");
    rust_sess
        .dispatch("Add", &[ComponentFieldValue::Int(7)])
        .expect("Add(7)");
    rust_sess
        .dispatch("Add", &[ComponentFieldValue::Int(5)])
        .expect("Add(5)");
    rust_sess.dispatch("Reset", &[]).expect("Reset");
    rust_sess
        .dispatch("Add", &[ComponentFieldValue::Int(3)])
        .expect("Add(3)");
    assert_eq!(
        rust_sess.read_state("count").unwrap(),
        Some(ComponentFieldValue::Int(3))
    );

    // Pure Auto AAV age-dispatch
    let spec = format!(
        "init={init_id};cells={};ev=0:{add_fn}:7;ev=0:{add_fn}:5;ev=0:{reset_fn};ev=0:{add_fn}:3",
        cells[0]
    );
    let aav = run_aav_age(&counter_abc, 1, &spec, None, "age_counter_add_reset");
    assert_eq!(aav.exit_code, Some(0), "counter age-dispatch: {aav:?}");
    assert_eq!(aav.get("STATUS"), "OK");
    assert_eq!(aav.get("DISPATCHED"), "4");
    assert_eq!(aav.get("REJECTED"), "0");
    assert_eq!(aav.get("INST_0"), "i32:3");
    assert_eq!(aav.u64_field("LIVE_ALLOCS"), 0);

    // 2. AGE Panel: 2-instance isolation + bad arg / arity / unknown handler / OOB instance / overflow atomic preservation!
    let panel_src = r#"node Panel {
    msg Msg { Bump(int) }
    model {
        count int = 0
        enabled bool = true
        label str = "init"
        ratio f32 = 0.5
    }
    on {
        .Bump(by) -> {
            .count = .count + by
        }
    }
    on Off {
        enabled = false
    }
    on SetRatio {
        ratio = ratio + 0.25
    }
    view {
        text "panel" {}
    }
}
"#;
    let (panel_abc, p_init, p_cells, p_handlers) =
        compile_age_component_to_abc(panel_src, "panel.at");
    let bump_fn = p_handlers
        .iter()
        .find(|(m, _)| m == "Bump")
        .expect("Bump")
        .1
        .clone();
    let off_fn = p_handlers
        .iter()
        .find(|(m, _)| m == "Off")
        .expect("Off")
        .1
        .clone();
    let ratio_fn = p_handlers
        .iter()
        .find(|(m, _)| m == "SetRatio")
        .expect("SetRatio")
        .1
        .clone();

    let cell_csv = p_cells
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(",");
    // Send valid events to inst 0 and inst 1, plus 5 invalid events that MUST reject & preserve prior state!
    let panel_spec = format!(
        "init={p_init};cells={cell_csv};\
         ev=0:{bump_fn}:10;ev=0:{off_fn};ev=0:{ratio_fn};\
         ev=1:{bump_fn}:2;\
         ev=0:{bump_fn}:not_a_number;\
         ev=0:{bump_fn}:1,2;\
         ev=0:d_nonexistent_handler;\
         ev=5:{bump_fn}:99;\
         ev=0:{bump_fn}:2147483647"
    );
    let paav = run_aav_age(&panel_abc, 2, &panel_spec, None, "age_panel_2inst_checked");
    assert_eq!(paav.exit_code, Some(0), "panel age-dispatch: {paav:?}");
    assert_eq!(paav.get("STATUS"), "OK");
    assert_eq!(paav.get("INSTANCES"), "2");
    assert_eq!(paav.get("DISPATCHED"), "4");
    assert_eq!(paav.get("REJECTED"), "5");
    assert_eq!(paav.get("LAST_REJECT"), "av.trap.int-overflow");
    // Verify instance 0 & instance 1 exact isolated model snapshots (and prior state preserved after all 5 rejects!)
    let expected_inst0 = format!("i32:10,bool:false,str:init,f32bits:{}", 0.75f32.to_bits());
    let expected_inst1 = format!("i32:2,bool:true,str:init,f32bits:{}", 0.5f32.to_bits());
    assert_eq!(paav.get("INST_0"), expected_inst0);
    assert_eq!(paav.get("INST_1"), expected_inst1);
    assert_eq!(paav.u64_field("LIVE_ALLOCS"), 0);
}

#[test]
fn m7_aav_full_08_aac_cte_takeover_and_strict_isolation() {
    // 1. Classic AAC CTE: 19 + 23 = 42 executed purely by pure-Auto AAV `cte-eval`
    {
        let (abc, owner) =
            compile_to_abc(Lane::Scalar, "fn main() int { return 19 + 23 }", "d_main");
        let loaded = verify_abc_bytes(&abc, &owner).expect("rust verify");
        let (rust_out, _) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
        assert!(matches!(
            rust_out,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ));

        let cte = run_aav_cte(&abc, "d_main", "strict", None, "cte_19_plus_23");
        assert_eq!(cte.exit_code, Some(0), "cte 19+23: {cte:?}");
        assert_eq!(cte.get("FORMAT"), "AR01");
        assert_eq!(cte.get("STATUS"), "OK");
        assert_eq!(cte.get("CODE"), "ok");
        assert_eq!(cte.get("RESULT"), "i32:42");
        assert_eq!(cte.get("EXTERNAL_CALLS"), "0");
        assert_eq!(cte.u64_field("LIVE_ALLOCS"), 0);
        assert!(cte.u64_field("STEPS") > 0);
    }

    // 2. Composite pure CT evaluation (records + loops + recursion + Option)
    {
        let src = r#"
type Pair { a int; b int }
fn fib(n int) int {
    if (n <= 1) { return n }
    return fib(n - 1) + fib(n - 2)
}
fn compute() int {
    var acc = Pair { a: 0, b: 1 }
    var i = 1
    for (i <= 5) {
        acc.a = acc.a + i * acc.b
        acc.b = acc.b + 1
        i = i + 1
    }
    let opt ?int = Some(fib(10))
    is opt {
        Some(v) -> { return acc.a + v }
        None -> { return -1 }
    }
}
fn main() int { return compute() }
"#;
        let (abc, owner) = compile_to_abc(Lane::Aggregates, src, "d_main");
        let loaded = verify_abc_bytes(&abc, &owner).expect("rust verify");
        let (rust_out, _) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
        let rust_val = match rust_out {
            ExecOutcome::Success { value, .. } => format_rust_value(&value),
            other => panic!("expected Success, got {other:?}"),
        };
        assert_eq!(rust_val, "i32:110");

        let cte = run_aav_cte(&abc, "d_main", "aq01-strict", None, "cte_composite");
        assert_eq!(cte.exit_code, Some(0), "cte composite: {cte:?}");
        assert_eq!(cte.get("FORMAT"), "AR01");
        assert_eq!(cte.get("STATUS"), "OK");
        assert_eq!(cte.get("RESULT"), rust_val);
        assert_eq!(cte.get("EXTERNAL_CALLS"), "0");
        assert_eq!(cte.u64_field("LIVE_ALLOCS"), 0);
    }

    // 3. Strict CT Isolation Negative Control A: unauthorized OP_HOST_CALL rejected BEFORE execution (EXTERNAL_CALLS=0)
    {
        let mut mir = MirModule::new_closures(OwnerScope {
            schema: "test".into(),
            module: "cte_host_reject".into(),
        });
        let t_i32 = mir.intern_type(MirType::I32);
        let t_str = mir.intern_type(MirType::Str);
        let t_unit = mir.intern_type(MirType::Unit);
        let t_fn = mir.intern_type(MirType::Fn(ace_av_core::mir::FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_host_sig = mir.intern_type(MirType::Fn(ace_av_core::mir::FnSig {
            params: vec![t_str],
            result: t_unit,
        }));
        mir.host_imports.push(MirHostImport {
            category: "console".into(),
            symbol: "print".into(),
            sig: t_host_sig,
            capability: "auto.console.stdout".into(),
            max_call_bytes: 1024,
        });
        let c_msg = mir.intern_const(ace_av_core::mir::MirConst::Str(
            b"forbidden-io".to_vec().into_boxed_slice(),
        ));
        let c_42 = mir.intern_const(ace_av_core::mir::MirConst::I32(42));
        mir.funcs.push(MirFunction {
            owner: mir.owner.clone(),
            name: "d_main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_msg,
                    },
                    MirInstr::HostCall { host: 0, arg: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_42,
                    },
                ],
                term: Terminator::Return { value: 1 },
            }],
            spans: vec![],
            source_snapshot: 0,
            env: None,
        });
        mir.entry = 0;
        let abc = encode_abc(&mir).expect("encode host call abc").to_flat();
        let cte = run_aav_cte(&abc, "d_main", "strict", None, "cte_reject_host_call");
        assert_eq!(cte.exit_code, Some(3), "cte host call must reject: {cte:?}");
        assert_eq!(cte.get("FORMAT"), "AR01");
        assert_eq!(cte.get("STATUS"), "REJECT");
        assert_eq!(cte.get("CODE"), "cte.foreign-forbidden");
        assert_eq!(cte.get("EXTERNAL_CALLS"), "0");
        assert_eq!(cte.u64_field("LIVE_ALLOCS"), 0);
    }

    // 4. Strict CT Isolation Negative Control B: unauthorized import OP_CALL rejected BEFORE execution (EXTERNAL_CALLS=0)
    {
        let mut mir = MirModule::new(OwnerScope {
            schema: "test".into(),
            module: "cte_import_reject".into(),
        });
        let t_i32 = mir.intern_type(MirType::I32);
        let t_fn = mir.intern_type(MirType::Fn(ace_av_core::mir::FnSig {
            params: vec![],
            result: t_i32,
        }));
        mir.imports.push(ace_av_core::mir::MirImport {
            symbol: "ext_side_effect".into(),
            effect: ace_av_core::mir::Effect::Pure,
            sig: t_fn,
            env: None,
        });
        mir.funcs.push(MirFunction {
            owner: mir.owner.clone(),
            name: "d_main".into(),
            sig: t_fn,
            slots: vec![MirSlot {
                kind: SlotKind::Local,
                ty: t_i32,
                name: None,
            }],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Call {
                    callee: CalleeRef::Import(0),
                    dst: 0,
                    args: vec![],
                }],
                term: Terminator::Return { value: 0 },
            }],
            spans: vec![],
            source_snapshot: 0,
            env: None,
        });
        mir.entry = 0;
        let abc = encode_abc(&mir).expect("encode import call abc").to_flat();
        let cte = run_aav_cte(&abc, "d_main", "strict", None, "cte_reject_import_call");
        assert_eq!(
            cte.exit_code,
            Some(3),
            "cte import call must reject: {cte:?}"
        );
        assert_eq!(cte.get("FORMAT"), "AR01");
        assert_eq!(cte.get("STATUS"), "REJECT");
        assert_eq!(cte.get("CODE"), "cte.foreign-forbidden");
        assert_eq!(cte.get("EXTERNAL_CALLS"), "0");
        assert_eq!(cte.u64_field("LIVE_ALLOCS"), 0);
    }

    // 5. CT Fuel Cap Enforcement Negative Control
    {
        let (abc, _) = compile_to_abc(
            Lane::Scalar,
            "fn main() int { var x = 0; for (true) { x = (x + 1) % 13 }; return x }",
            "d_main",
        );
        let cte = run_aav_cte(&abc, "d_main", "strict", Some(2000), "cte_fuel_cap");
        assert_eq!(cte.exit_code, Some(2), "cte fuel cap must trap: {cte:?}");
        assert_eq!(cte.get("FORMAT"), "AR01");
        assert_eq!(cte.get("STATUS"), "TRAP");
        assert_eq!(cte.get("CODE"), "av.resource.instr-steps");
        assert_eq!(cte.get("EXTERNAL_CALLS"), "0");
        assert_eq!(cte.u64_field("LIVE_ALLOCS"), 0);
    }
}

/// The SDK integration lane supplies actual AAC bytes. The fixed group
/// lowers the same source in-process when run without a prepared SDK.
fn m9_wait_program() -> (Vec<u8>, OwnerScope) {
    if let Some(path) = std::env::var_os("M9_1537_ABC") {
        let exact = std::fs::read(path).expect("read prepared AAC 460 ABC");
        return (
            exact,
            OwnerScope {
                schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.into(),
                module: "aac1053.gen1.worker".into(),
            },
        );
    }
    let cases = include_str!("../../auto-lang/test/cases/language/17_async/tasks-actors.case.ad");
    let (_, case) = cases
        .split_once("## Case: 460-async-borrow-consumed-before-wait")
        .unwrap();
    let (_, code) = case.split_once("```auto\n").unwrap();
    let (source, _) = code.split_once("```").unwrap();
    compile_to_abc(Lane::AutoLanguage, source, "d_main")
}

#[test]
fn m9_1537_consumed_borrow_wait_matches_scheduled_av() {
    use ace_av::console_host::ConsoleCapture;
    use ace_av_core::av::execute_sched;
    let (bytes, owner) = m9_wait_program();
    let checked = verify_abc_bytes(&bytes, &owner).expect("admit original 460");
    let mut host = ConsoleCapture::default();
    let (result, trace) = execute_sched(
        &checked,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut host,
    );
    assert!(
        matches!(
            result,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "{result:?}"
    );
    let facts = trace.scheduler.expect("expected a real scheduler");
    assert_eq!((facts.parked_awaits, facts.woken_awaits), (1, 1));
    assert_eq!(facts.live_text_after_cleanup, 0);
    assert_eq!(host.dispatches, 0);
    let aav = run_aav(&bytes, None, Some(1_000_000), "m9_wait");
    assert_eq!(aav.exit_code, Some(0), "{aav:?}");
    assert_eq!(aav.get("STATUS"), "OK");
    assert_eq!(aav.get("RESULT"), "i32:42");
    assert_eq!(aav.u64_field("LIVE_ALLOCS"), 0);
    assert!(aav._stderr.lines().any(|l| l == "MN-COLL live=0"));
    assert!(
        !aav._stdout.contains("SCHED="),
        "trace leaked into ordinary output"
    );
    let ct = run_aav_cte(&bytes, "-", "strict", Some(1_000_000), "m9_ct");
    assert_eq!(ct.exit_code, Some(3), "{ct:?}");
    assert_eq!(ct.get("STATUS"), "REJECT");
    assert_eq!(ct.get("CODE"), "abc.decode.opcode");
    assert_eq!(ct.get("EXTERNAL_CALLS"), "0");
    assert_eq!(ct.get("STEPS"), "0");
}

#[test]
fn m9_1537_invalid_future_operands_fail_before_execution() {
    let (bytes, owner) = m9_wait_program();
    let module = verify_abc_bytes(&bytes, &owner).expect("admit unmodified 460");
    for (wrong_kind, expected) in [
        (true, "abc.verify.scheduler-operand"),
        (false, "abc.verify.slot-bounds"),
    ] {
        let mut bad = module.module().clone();
        let mut changed = 0;
        for op in bad
            .funcs
            .iter_mut()
            .flat_map(|f| &mut f.blocks)
            .flat_map(|b| &mut b.instrs)
        {
            if let MirInstr::SchedFuture { closure, dst } = op {
                // The destination is an i32 port, never a closure.
                *closure = if wrong_kind { *dst } else { 65536 };
                changed += 1;
            }
        }
        assert_eq!(changed, 1);
        let encoded = encode_abc(&bad)
            .expect("encode malformed operand")
            .to_flat();
        ace_av_core::decode_abc(&encoded).expect("malformed MIR, valid envelope");
        assert!(verify_abc_bytes(&encoded, &owner).is_err());
        let reject = run_aav(&encoded, None, Some(1_000_000), "m9_bad_future");
        assert_eq!(reject.exit_code, Some(3), "{reject:?}");
        assert_eq!(reject.get("STATUS"), "REJECT");
        assert_eq!(reject.get("CODE"), expected, "{reject:?}");
        assert_eq!(reject.get("STEPS"), "0");
        assert_eq!(reject.get("LIVE_ALLOCS"), "0");
    }
}

#[test]
fn m9_1569_scheduler_borrow_and_platform_call_bypasses_rejected() {
    use ace_av_core::mir::{FnSig, MirConst, MirFieldDef, RecordTypeRef};

    let make_sched_base = |name: &str| {
        let mut m = MirModule::new_closures(OwnerScope {
            schema: "test".into(),
            module: name.into(),
        });
        m.capabilities.push("ac.sched.v1".into());
        m
    };

    // Helper: assert BOTH Rust av-core verifier AND pure-Auto AAV reject with 0 steps & 0 leaks.
    let assert_rejected = |tag: &str, m: &MirModule, expected_code: &str| {
        let encoded = encode_abc(m).expect("encode crafted abc").to_flat();
        ace_av_core::decode_abc(&encoded).expect("valid abc envelope");
        assert!(
            verify_abc_bytes(&encoded, &m.owner).is_err(),
            "{tag}: rust av-core unexpectedly admitted crafted abc"
        );
        let aav = run_aav(&encoded, None, Some(1_000_000), tag);
        assert_eq!(aav.exit_code, Some(3), "{tag}: {aav:?}");
        assert_eq!(aav.get("STATUS"), "REJECT", "{tag}: {aav:?}");
        assert_eq!(aav.get("CODE"), expected_code, "{tag}: {aav:?}");
        assert_eq!(aav.get("STEPS"), "0", "{tag}: {aav:?}");
        assert_eq!(aav.u64_field("LIVE_ALLOCS"), 0, "{tag}: {aav:?}");
    };

    // 1. StrView reborrow bypass: View(View(s)) -> BorrowEnd(v1) -> Drop(s) -> StrLen(v2)
    {
        let mut m = make_sched_base("f01_sv_reborrow");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::View { dst: 2, src: 1 },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::BorrowEnd { token: 2 },
                    MirInstr::Drop { slot: 1 },
                    MirInstr::StrLen { dst: 4, view: 3 },
                ],
                term: Terminator::Return { value: 4 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_sv_reborrow", &m, "abc.verify.scheduler-operand");
    }

    // 2. Dangling StrView return via View(View(local_s))
    {
        let mut m = make_sched_base("f01_sv_return");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_leak = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_sv,
        }));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 1,
                        args: vec![],
                    },
                    MirInstr::StrLen { dst: 2, view: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "leak".into(),
            sig: t_leak,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_hi,
                    },
                    MirInstr::View { dst: 1, src: 0 },
                    MirInstr::View { dst: 2, src: 1 },
                    MirInstr::BorrowEnd { token: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_sv_return", &m, "abc.verify.scheduler-operand");
    }

    // 3. PlatformCall type confusion & borrow-row clobber on live StrView slot
    {
        let mut m = make_sched_base("f01_platform_tc");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        m.host_imports.push(MirHostImport {
            category: "platform".into(),
            symbol: "auto.platform.io.stdout.v1".into(),
            sig: t_fn,
            capability: "platform.io.stdout".into(),
            max_call_bytes: 0,
        });
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::View { dst: 2, src: 1 },
                    MirInstr::PlatformCall {
                        dst: 2,
                        host: 0,
                        args: vec![],
                    },
                    MirInstr::Drop { slot: 1 },
                ],
                term: Terminator::Return { value: 0 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_platform_tc", &m, "abc.verify.scheduler-operand");
    }

    // 4. RecordView UAD: Aggregate Record{s:"hello"} -> View(rec) -> Drop(rec) -> FieldGet -> StrLen
    {
        let mut m = make_sched_base("f01_rv_uad");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let rec_ref = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "BoxStr".into(),
            fields: vec![MirFieldDef {
                name: "s".into(),
                ty: t_str,
            }],
        };
        let t_rec = m.intern_type(MirType::Record(rec_ref.clone()));
        let t_rv = m.intern_type(MirType::RecordView(rec_ref));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rec,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_rec,
                        operands: vec![1],
                    },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::Drop { slot: 2 },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 5, view: 4 },
                ],
                term: Terminator::Return { value: 5 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_rv_uad", &m, "abc.verify.scheduler-borrow");
    }

    // 5. Multi-hop FieldGet StrView UAD: Record -> RecordView -> FieldGet(StrView) -> BorrowEnd(rv) -> Drop(rec) -> StrLen
    {
        let mut m = make_sched_base("f01_rv_field_uad");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let rec_ref = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "BoxStr".into(),
            fields: vec![MirFieldDef {
                name: "s".into(),
                ty: t_str,
            }],
        };
        let t_rec = m.intern_type(MirType::Record(rec_ref.clone()));
        let t_rv = m.intern_type(MirType::RecordView(rec_ref));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rec,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_rec,
                        operands: vec![1],
                    },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                    MirInstr::BorrowEnd { token: 3 },
                    MirInstr::Drop { slot: 2 },
                    MirInstr::StrLen { dst: 5, view: 4 },
                ],
                term: Terminator::Return { value: 5 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_rv_field_uad", &m, "abc.verify.scheduler-borrow");
    }

    // 6. Dangling RecordView return from local Record
    {
        let mut m = make_sched_base("f01_rv_return");
        let t_i32 = m.intern_type(MirType::I32);
        let rec_ref = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Wrap".into(),
            fields: vec![MirFieldDef {
                name: "n".into(),
                ty: t_i32,
            }],
        };
        let t_rec = m.intern_type(MirType::Record(rec_ref.clone()));
        let t_rv = m.intern_type(MirType::RecordView(rec_ref));
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_leak = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_rv,
        }));
        let c_42 = m.intern_const(MirConst::I32(42));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 1,
                        args: vec![],
                    },
                    MirInstr::FieldGet {
                        dst: 2,
                        base: 1,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "leak_rv".into(),
            sig: t_leak,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rec,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_42,
                    },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: t_rec,
                        operands: vec![0],
                    },
                    MirInstr::View { dst: 2, src: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f01_rv_return", &m, "abc.verify.scheduler-borrow");
    }
}

#[test]
fn m9_1569_f04_scheduler_record_type_confusion_and_text_display_rejected() {
    use ace_av_core::mir::{FnSig, MirConst, MirFieldDef, RecordTypeRef};

    let make_sched_base = |name: &str| {
        let mut m = MirModule::new_closures(OwnerScope {
            schema: "test".into(),
            module: name.into(),
        });
        m.capabilities.push("ac.sched.v1".into());
        m
    };

    let assert_rejected = |tag: &str, m: &MirModule| {
        let encoded = encode_abc(m).expect("encode crafted abc").to_flat();
        ace_av_core::decode_abc(&encoded).expect("valid abc envelope");
        assert!(
            verify_abc_bytes(&encoded, &m.owner).is_err(),
            "{tag}: rust av-core unexpectedly admitted crafted abc"
        );
        let aav = run_aav(&encoded, None, Some(1_000_000), tag);
        assert_eq!(aav.exit_code, Some(3), "{tag}: {aav:?}");
        assert_eq!(aav.get("STATUS"), "REJECT", "{tag}: {aav:?}");
        assert_eq!(
            aav.get("CODE"),
            "abc.verify.scheduler-operand",
            "{tag}: {aav:?}"
        );
        assert_eq!(aav.get("STEPS"), "0", "{tag}: {aav:?}");
        assert_eq!(aav.u64_field("LIVE_ALLOCS"), 0, "{tag}: {aav:?}");
    };

    // 1. DEEP_A2: View Record A{b:bool} as RecordView B{x:i32}
    {
        let mut m = make_sched_base("f04_view_bool_as_i32");
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_rv_b = m.intern_type(MirType::RecordView(rec_b));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_a,
                        operands: vec![1],
                    },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 4 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_view_bool_as_i32", &m);
    }

    // 2. DEEP_A: View Record A{x:i32} as RecordView B{s:Str}
    {
        let mut m = make_sched_base("f04_view_i32_as_str");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "s".into(),
                ty: t_str,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_rv_b = m.intern_type(MirType::RecordView(rec_b));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: t_a,
                        operands: vec![0],
                    },
                    MirInstr::View { dst: 2, src: 1 },
                    MirInstr::FieldGet {
                        dst: 3,
                        base: 2,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 4, view: 3 },
                ],
                term: Terminator::Return { value: 4 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_view_i32_as_str", &m);
    }

    // 3 & 4. DEEP_B2 (Copy) and DEEP_G (Move) Record A{b:bool} -> B{x:i32}
    for (tag, is_move) in [
        ("f04_copy_bool_as_i32", false),
        ("f04_move_bool_as_i32", true),
    ] {
        let mut m = make_sched_base(tag);
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_b = m.intern_type(MirType::Record(rec_b));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        let xfer = if is_move {
            MirInstr::Move { dst: 3, src: 2 }
        } else {
            MirInstr::Copy { dst: 3, src: 2 }
        };
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_a,
                        operands: vec![1],
                    },
                    xfer,
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 4 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected(tag, &m);
    }

    // 5. DEEP_C2: Call helper(RV B{x:i32}) passing A{b:bool}
    {
        let mut m = make_sched_base("f04_call_arg_bool_as_i32");
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_rv_b = m.intern_type(MirType::RecordView(rec_b));
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_helper = m.intern_type(MirType::Fn(FnSig {
            params: vec![t_rv_b],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_a,
                        operands: vec![1],
                    },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 3,
                        args: vec![2],
                    },
                ],
                term: Terminator::Return { value: 3 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "helper".into(),
            sig: t_helper,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Param,
                    ty: t_rv_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::FieldGet {
                    dst: 1,
                    base: 0,
                    path: vec![0],
                }],
                term: Terminator::Return { value: 1 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_call_arg_bool_as_i32", &m);
    }

    // 6. DEEP_F: Call make_a() -> A{b:bool} written into dst B{x:i32}
    {
        let mut m = make_sched_base("f04_call_ret_record_tc");
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_b = m.intern_type(MirType::Record(rec_b));
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_make = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_a,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 1,
                        args: vec![],
                    },
                    MirInstr::FieldGet {
                        dst: 2,
                        base: 1,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "make_a".into(),
            sig: t_make,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: t_a,
                        operands: vec![0],
                    },
                ],
                term: Terminator::Return { value: 1 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_call_ret_record_tc", &m);
    }

    // 7. DEEP_E: FieldGet nested Outer{a: A{b:bool}} -> RV(B{x:i32})
    {
        let mut m = make_sched_base("f04_fieldget_nested_tc");
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let rec_outer = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Outer".into(),
            fields: vec![MirFieldDef {
                name: "a".into(),
                ty: t_a,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_outer = m.intern_type(MirType::Record(rec_outer));
        let t_rv_b = m.intern_type(MirType::RecordView(rec_b));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_outer,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_a,
                        operands: vec![1],
                    },
                    MirInstr::Aggregate {
                        dst: 3,
                        record_ty: t_outer,
                        operands: vec![2],
                    },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                    MirInstr::FieldGet {
                        dst: 5,
                        base: 4,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 5 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_fieldget_nested_tc", &m);
    }

    // 8. DEEP_H: term_return returning A{b:bool} from fn() -> B{x:i32}
    {
        let mut m = make_sched_base("f04_term_return_record_tc");
        let t_i32 = m.intern_type(MirType::I32);
        let t_bool = m.intern_type(MirType::Bool);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "b".into(),
                ty: t_bool,
            }],
        };
        let rec_b = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_b = m.intern_type(MirType::Record(rec_b));
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_make_b = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_b,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_true = m.intern_const(MirConst::Bool(true));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 1,
                        args: vec![],
                    },
                    MirInstr::FieldGet {
                        dst: 2,
                        base: 1,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "make_b".into(),
            sig: t_make_b,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bool,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_true,
                    },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: t_a,
                        operands: vec![0],
                    },
                ],
                term: Terminator::Return { value: 1 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_term_return_record_tc", &m);
    }

    // 9. DEEP_I: TextDisplay(Record{x:0}) -> Str
    {
        let mut m = make_sched_base("f04_text_display_record");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let rec_a = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        };
        let t_a = m.intern_type(MirType::Record(rec_a));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: t_a,
                        operands: vec![0],
                    },
                    MirInstr::TextDisplay { dst: 2, src: 1 },
                ],
                term: Terminator::Return { value: 0 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f04_text_display_record", &m);
    }
}

#[test]
fn m9_1569_f05_record_borrow_field_and_nominal_view_rejected() {
    use ace_av_core::mir::{FnSig, MirConst, MirFieldDef, RecordTypeRef};

    let make_sched_base = |name: &str| {
        let mut m = MirModule::new_closures(OwnerScope {
            schema: "test".into(),
            module: name.into(),
        });
        m.capabilities.push("ac.sched.v1".into());
        m
    };

    let assert_rejected = |tag: &str, m: &MirModule| {
        let encoded = encode_abc(m).expect("encode crafted abc").to_flat();
        ace_av_core::decode_abc(&encoded).expect("valid abc envelope");
        assert!(
            verify_abc_bytes(&encoded, &m.owner).is_err(),
            "{tag}: rust av-core unexpectedly admitted crafted abc"
        );
        let aav = run_aav(&encoded, None, Some(1_000_000), tag);
        assert_eq!(aav.exit_code, Some(3), "{tag}: {aav:?}");
        assert_eq!(aav.get("STATUS"), "REJECT", "{tag}: {aav:?}");
        assert_eq!(aav.get("STEPS"), "0", "{tag}: {aav:?}");
        assert_eq!(aav.u64_field("LIVE_ALLOCS"), 0, "{tag}: {aav:?}");
    };

    // 1. R3_16: Aggregate Record{v: StrView} -> BorrowEnd -> Drop(root) -> FieldGet -> StrLen
    {
        let mut m = make_sched_base("f05_aggregate_strview_uad");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let t_bad = m.intern_type(MirType::Record(RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Bad".into(),
            fields: vec![MirFieldDef {
                name: "v".into(),
                ty: t_sv,
            }],
        }));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bad,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::View { dst: 2, src: 1 },
                    MirInstr::Aggregate {
                        dst: 3,
                        record_ty: t_bad,
                        operands: vec![2],
                    },
                    MirInstr::BorrowEnd { token: 2 },
                    MirInstr::Drop { slot: 1 },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 5, view: 4 },
                ],
                term: Terminator::Return { value: 5 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f05_aggregate_strview_uad", &m);
    }

    // 2. R3_16b: fn leak() -> Bad{v: StrView} escaping local Str across return
    {
        let mut m = make_sched_base("f05_aggregate_strview_ret_esc");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let t_bad = m.intern_type(MirType::Record(RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Bad".into(),
            fields: vec![MirFieldDef {
                name: "v".into(),
                ty: t_sv,
            }],
        }));
        let t_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_leak = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_bad,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_main,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bad,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Call {
                        callee: CalleeRef::Func(1),
                        dst: 1,
                        args: vec![],
                    },
                    MirInstr::FieldGet {
                        dst: 2,
                        base: 1,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 3, view: 2 },
                ],
                term: Terminator::Return { value: 3 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "leak".into(),
            sig: t_leak,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_bad,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_hi,
                    },
                    MirInstr::View { dst: 1, src: 0 },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_bad,
                        operands: vec![1],
                    },
                    MirInstr::BorrowEnd { token: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f05_aggregate_strview_ret_esc", &m);
    }

    // 3. R3_17: Aggregate Wrap{v: RecordView(Inner)} -> BorrowEnd -> Drop(inner) -> FieldGet -> StrLen
    {
        let mut m = make_sched_base("f05_aggregate_rv_uad");
        let t_i32 = m.intern_type(MirType::I32);
        let t_str = m.intern_type(MirType::Str);
        let t_sv = m.intern_type(MirType::StrView);
        let inner = RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Inner".into(),
            fields: vec![MirFieldDef {
                name: "s".into(),
                ty: t_str,
            }],
        };
        let t_inner = m.intern_type(MirType::Record(inner.clone()));
        let t_rv_inner = m.intern_type(MirType::RecordView(inner));
        let t_wrap = m.intern_type(MirType::Record(RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "Wrap".into(),
            fields: vec![MirFieldDef {
                name: "v".into(),
                ty: t_rv_inner,
            }],
        }));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_hi = m.intern_const(MirConst::Str(b"hello".to_vec().into_boxed_slice()));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_str,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_inner,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_inner,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_wrap,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_inner,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_sv,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_hi,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_inner,
                        operands: vec![1],
                    },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::Aggregate {
                        dst: 4,
                        record_ty: t_wrap,
                        operands: vec![3],
                    },
                    MirInstr::BorrowEnd { token: 3 },
                    MirInstr::Drop { slot: 2 },
                    MirInstr::FieldGet {
                        dst: 5,
                        base: 4,
                        path: vec![0],
                    },
                    MirInstr::FieldGet {
                        dst: 6,
                        base: 5,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 7, view: 6 },
                ],
                term: Terminator::Return { value: 7 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f05_aggregate_rv_uad", &m);
    }

    // 4. NB-04 / R3_20: Record A{x:i32} viewed as nominally distinct RecordView B{y:i32}
    {
        let mut m = make_sched_base("f05_nb04_nominal_view_mismatch");
        let t_i32 = m.intern_type(MirType::I32);
        let t_a = m.intern_type(MirType::Record(RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "A".into(),
            fields: vec![MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        }));
        let t_rv_b = m.intern_type(MirType::RecordView(RecordTypeRef {
            owner_module: m.owner.module.clone(),
            name: "B".into(),
            fields: vec![MirFieldDef {
                name: "y".into(),
                ty: t_i32,
            }],
        }));
        let t_fn = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c_0 = m.intern_const(MirConst::I32(0));
        let c_42 = m.intern_const(MirConst::I32(42));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "main".into(),
            sig: t_fn,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_a,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_rv_b,
                    name: None,
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: t_i32,
                    name: None,
                },
            ],
            entry: 0,
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c_0 },
                    MirInstr::SchedSleep { ms: 0 },
                    MirInstr::Const {
                        dst: 1,
                        value: c_42,
                    },
                    MirInstr::Aggregate {
                        dst: 2,
                        record_ty: t_a,
                        operands: vec![1],
                    },
                    MirInstr::View { dst: 3, src: 2 },
                    MirInstr::FieldGet {
                        dst: 4,
                        base: 3,
                        path: vec![0],
                    },
                ],
                term: Terminator::Return { value: 4 },
            }],
            spans: vec![],
            env: None,
            source_snapshot: 0,
        });
        assert_rejected("f05_nb04_nominal_view_mismatch", &m);
    }
}
