//! PLAN-1498 (M7 A3): Differential verification suite comparing the pure-Auto
//! native Spark ARM64 `aav` ELF executable against Rust `ace-av` over the same
//! frozen ABC wire binaries.
//!
//! Zero implicit compilation happens inside these daily tests: `aav` must be
//! prepared beforehand via `prepare_m7_aav` into `M7_AAV_BIN` or
//! `$AUTO_PLAN_ARTIFACTS/aav-bin/aav`.

#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::abc_verify::verify_abc_bytes;
use ace_av_core::av::{execute, CancelFlag, ExecLimits};
use ace_av_core::contract::{fnv1a64, ExecOutcome, ResourceKind, Value};
use ace_av_core::verify_mir;
use ace_core::source::{
    compile_aggregates_source, compile_collections_source, compile_scalar_source,
};
use ace_lowering::{lower_checked, lower_checked_closures, lower_checked_collections};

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
    let dir = base.join(format!("m7_aav_{tag}_{}_{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[derive(Debug, Clone)]
struct AavOutput {
    exit_code: Option<i32>,
    status: String,
    code: String,
    result: String,
    steps: u64,
    live_allocs: u64,
    _stderr: String,
}

fn run_aav(abc_bytes: &[u8], entry: Option<&str>, fuel: Option<u64>, tag: &str) -> AavOutput {
    let dir = scratch_dir(tag);
    let abc_path = dir.join("case.abc");
    std::fs::write(&abc_path, abc_bytes).expect("write case.abc");

    let mut cmd = Command::new(locate_aav_bin());
    cmd.arg(&abc_path);
    if let Some(e) = entry {
        cmd.arg(e);
    } else if fuel.is_some() {
        cmd.arg("-");
    }
    if let Some(f) = fuel {
        cmd.arg(f.to_string());
    }
    let out = cmd.output().expect("spawn pure-Auto aav binary");
    let _ = std::fs::remove_dir_all(&dir);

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

    AavOutput {
        exit_code: out.status.code(),
        status: kv.get("STATUS").cloned().unwrap_or_default(),
        code: kv.get("CODE").cloned().unwrap_or_default(),
        result: kv.get("RESULT").cloned().unwrap_or_default(),
        steps: kv
            .get("STEPS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(u64::MAX),
        live_allocs: kv
            .get("LIVE_ALLOCS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(u64::MAX),
        _stderr: stderr,
    }
}

#[derive(Clone, Copy)]
enum Lane {
    Scalar,
    Collections,
    Aggregates,
}

fn compile_to_abc(lane: Lane, src: &str, entry: &str) -> (Vec<u8>, ace_av_core::mir::OwnerScope) {
    let mir = match lane {
        Lane::Scalar => {
            let compiled = compile_scalar_source(src, "diff.at", &[])
                .unwrap_or_else(|ds| panic!("scalar compile failed: {ds:?}"));
            lower_checked(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("scalar lower failed: {e:?}"))
        }
        Lane::Collections => {
            let compiled = compile_collections_source(src, "diff.at", &[])
                .unwrap_or_else(|ds| panic!("collections compile failed: {ds:?}"));
            lower_checked_collections(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("collections lower failed: {e:?}"))
        }
        Lane::Aggregates => {
            let compiled = compile_aggregates_source(src, "diff.at", &[])
                .unwrap_or_else(|ds| panic!("aggregates compile failed: {ds:?}"));
            lower_checked_closures(&compiled.checked, entry, 0)
                .unwrap_or_else(|e| panic!("aggregates lower failed: {e:?}"))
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
    assert_eq!(aav.status, "OK", "case {tag}: aav status != OK: {aav:?}");
    assert_eq!(aav.code, "ok", "case {tag}: aav code != ok: {aav:?}");
    assert_eq!(
        aav.result, rust_val,
        "case {tag}: AAV vs Rust ace-av value divergence!"
    );
    assert_eq!(
        aav.live_allocs, 0,
        "case {tag}: AAV LIVE_ALLOCS != 0: {aav:?}"
    );
    assert!(aav.steps > 0, "case {tag}: AAV STEPS must be > 0");
}

fn assert_diff_trap(
    lane: Lane,
    src: &str,
    expected_rust_code: &str,
    expected_aav_code: &str,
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
        other => panic!("case {tag}: Rust ace-av expected Trap/Resource, got {other:?}"),
    };
    let rust_live = rust_trace.arena.as_ref().map(|a| a.live()).unwrap_or(0);
    assert_eq!(rust_live, 0, "case {tag}: Rust ace-av live_after != 0");
    assert_eq!(
        rust_code, expected_rust_code,
        "case {tag}: Rust trap code mismatch"
    );

    let aav = run_aav(&abc, None, fuel_override, tag);
    assert_eq!(
        aav.exit_code,
        Some(2),
        "case {tag}: aav trap exit code != 2: {aav:?}"
    );
    assert_eq!(
        aav.status, "TRAP",
        "case {tag}: aav status != TRAP: {aav:?}"
    );
    assert_eq!(
        aav.code, expected_aav_code,
        "case {tag}: AAV vs Rust trap code mismatch (rust={rust_code}, aav={})",
        aav.code
    );
    assert_eq!(
        aav.live_allocs, 0,
        "case {tag}: AAV LIVE_ALLOCS != 0 after trap: {aav:?}"
    );
}

fn recompute_trailer(buf: &mut Vec<u8>) {
    assert!(buf.len() >= 8);
    let body_len = buf.len() - 8;
    let sum = fnv1a64(&buf[..body_len]);
    buf[body_len..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn m7_aav_00_elf64_aarch64_static_and_zero_interp() {
    let bin = locate_aav_bin();
    let bytes = std::fs::read(&bin).expect("read aav binary");
    assert!(bytes.len() >= 64, "ELF too small");
    assert_eq!(&bytes[0..4], b"\x7fELF", "not ELF");
    assert_eq!(bytes[4], 2, "not ELF64");
    assert_eq!(bytes[5], 1, "not little-endian");
    assert_eq!(
        u16::from_le_bytes([bytes[18], bytes[19]]),
        183,
        "not EM_AARCH64"
    );

    let e_phoff = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
    let e_phentsize = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
    let e_phnum = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;
    assert!(e_phnum > 0 && e_phoff + e_phentsize * e_phnum <= bytes.len());
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        assert_ne!(p_type, 3, "PT_INTERP must be absent (pure static ELF64)");
        assert_ne!(p_type, 2, "PT_DYNAMIC must be absent (pure static ELF64)");
    }

    let root = repo_root();
    for rel in [
        "aav/core/abc_decode.at",
        "aav/core/value.at",
        "aav/core/exec.at",
        "aav/driver/aav_main.at",
    ] {
        assert!(
            Path::new(&root.join(rel)).is_file(),
            "missing pure-Auto AAV source: {rel}"
        );
    }
}

#[test]
fn m7_aav_01_diff_core_scalar_arithmetic_and_control_flow() {
    // Case 1: arithmetic & precedence
    assert_diff_ok(
        Lane::Scalar,
        "fn main() int { return 2 + 3 * 4 - 10 / 2 + 17 % 5 }",
        "i32:11",
        "arith_prec",
    );
    // Case 2: unary negation & signed division/remainder
    assert_diff_ok(
        Lane::Scalar,
        "fn main() int { let a = -(7 * -3); let b = -25 / 4; let c = -25 % 4; return a + b + c }",
        "i32:14",
        "neg_div_rem",
    );
    // Case 3: comparisons & boolean logic
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn main() int {
    var score = 0
    if (3 < 5 && 5 <= 5) { score = score + 1 }
    if (9 > 2 && 9 >= 9) { score = score + 2 }
    if (7 == 7 && 7 != 8) { score = score + 4 }
    if (!(3 == 4)) { score = score + 8 }
    if (3 > 5 || 2 == 2) { score = score + 16 }
    return score
}
"#,
        "i32:31",
        "cmp_bool",
    );
    // Case 4: nested conditionals
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn classify(x int) int {
    if (x < 0) { return -1 }
    else {
        if (x == 0) { return 0 }
        else {
            if (x < 10) { return 1 }
            else { return 2 }
        }
    }
}
fn main() int { return classify(-5) + classify(0) * 10 + classify(7) * 100 + classify(42) * 1000 }
"#,
        "i32:2099",
        "nested_cond",
    );
    // Case 5: loop summation 1..=100
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn main() int {
    var i = 1
    var sum = 0
    for (i <= 100) {
        sum = sum + i
        i = i + 1
    }
    return sum
}
"#,
        "i32:5050",
        "loop_sum",
    );
}

#[test]
fn m7_aav_02_diff_multi_function_calls_and_recursion() {
    // Case 6: multi-function call chain
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn add1(x int) int { return x + 1 }
fn mul3(x int) int { return x * 3 }
fn chain(x int) int { return add1(mul3(add1(x))) }
fn main() int { return chain(13) }
"#,
        "i32:43",
        "fn_chain",
    );
    // Case 7: factorial recursion
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn fact(n int) int {
    if (n <= 1) { return 1 }
    return n * fact(n - 1)
}
fn main() int { return fact(10) }
"#,
        "i32:3628800",
        "fact_rec",
    );
    // Case 8: Fibonacci tree recursion
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn fib(n int) int {
    if (n <= 1) { return n }
    return fib(n - 1) + fib(n - 2)
}
fn main() int { return fib(15) }
"#,
        "i32:610",
        "fib_rec",
    );
    // Case 9: mutual recursion
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn is_even(n int) int {
    if (n == 0) { return 1 }
    return is_odd(n - 1)
}
fn is_odd(n int) int {
    if (n == 0) { return 0 }
    return is_even(n - 1)
}
fn main() int { return is_even(24) * 10 + is_odd(25) }
"#,
        "i32:11",
        "mutual_rec",
    );
    // Case 10: Euclidean GCD
    assert_diff_ok(
        Lane::Scalar,
        r#"
fn gcd(a int, b int) int {
    if (b == 0) { return a }
    return gcd(b, a % b)
}
fn main() int { return gcd(1071, 462) }
"#,
        "i32:21",
        "gcd_rec",
    );
}

#[test]
fn m7_aav_03_diff_wide_integers_and_bitwise_ops() {
    // Case 11: bitwise ops on i32
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let a = 0x5A
    let b = 0x3C
    let x = (a & b) + (a | b) + (a ^ b)
    return x
}
"#,
        "i32:252",
        "bitops_i32",
    );
    // Case 12: i64 wide arithmetic + bitwise + conversion to i32
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let big = 5000000000i64
    let step = (big * 3i64 - 14999999900i64) / 2i64
    let masked = (step ^ 0xFFi64) & 0xFFFFi64
    return masked.to(i32)
}
"#,
        "i32:205",
        "wide_i64",
    );
    // Case 13: narrow u8 / i8 / u32 arithmetic & conversion
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let x = 200u8
    let y = 50u8
    let z = (x - y).to(i32)
    let w = (-10i8 + 25i8).to(i32)
    return z + w
}
"#,
        "i32:165",
        "narrow_ints",
    );
}

#[test]
fn m7_aav_04_diff_records_construction_and_field_mutation() {
    // Case 14: record construction & field read
    assert_diff_ok(
        Lane::Aggregates,
        r#"
type Point {
    x int
    y int
}
fn main() int {
    let p = Point { x: 10, y: 32 }
    return p.x + p.y
}
"#,
        "i32:42",
        "rec_construct",
    );
    // Case 15: record field mutation
    assert_diff_ok(
        Lane::Aggregates,
        r#"
type Point {
    x int
    y int
}
fn main() int {
    var p = Point { x: 7, y: 11 }
    p.x = p.x + 5
    p.y = p.y * 2
    return p.x * 100 + p.y
}
"#,
        "i32:1222",
        "rec_mutate",
    );
    // Case 16: nested record construction, read & nested mutation
    assert_diff_ok(
        Lane::Aggregates,
        r#"
type Point {
    x int
    y int
}
type Rect {
    origin Point
    size Point
}
fn main() int {
    var r = Rect { origin: Point { x: 2, y: 3 }, size: Point { x: 10, y: 20 } }
    r.size.x = r.size.x + 5
    return r.origin.x + r.origin.y + r.size.x * r.size.y
}
"#,
        "i32:305",
        "rec_nested",
    );
    // Case 17: passing and returning records across calls
    assert_diff_ok(
        Lane::Aggregates,
        r#"
type Pair {
    a int
    b int
}
fn swap_add(p Pair, k int) Pair {
    return Pair { a: p.b + k, b: p.a - k }
}
fn main() int {
    let p = swap_add(Pair { a: 20, b: 5 }, 3)
    return p.a * 10 + p.b
}
"#,
        "i32:97",
        "rec_call",
    );
}

#[test]
fn m7_aav_05_diff_strings_and_lists_core_ops() {
    // Case 18: owned Str concat, len, len_bytes, char_at, UTF-8 multibyte
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    let a Str = "A中"
    let b Str = "Z!"
    let c Str = a + b
    let cp = c.char_at(1).to_codepoint()
    return c.len() * 100000 + c.len_bytes() * 1000 + (cp % 1000)
}
"#,
        "i32:406013",
        "str_utf8_concat",
    );
    // Case 19: Str slice & equality/inequality
    assert_diff_ok(
        Lane::Collections,
        r#"
fn main() int {
    let s Str = "abcdef"
    let mid Str = s.slice(1, 4).clone()
    var score = 0
    if (mid == "bcd") { score = score + 10 }
    if (mid != "xyz") { score = score + 5 }
    return score + mid.len()
}
"#,
        "i32:18",
        "str_slice_cmp",
    );
    // Case 20: List<int> new, push, len, get, set, insert, remove (AVAD v3 collections for-in)
    assert_diff_ok(
        Lane::Collections,
        r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    xs.push(30)
    xs.set(1, 25)
    xs.insert(0, 5)
    let rem = xs.remove(2)
    var total = rem
    for x in xs {
        total = total + x
    }
    return total * 10 + xs.len()
}
"#,
        "i32:703",
        "list_int_for_in",
    );
    // Case 21: List<int> indexed loop (AVAD v5 aggregates)
    assert_diff_ok(
        Lane::Aggregates,
        r#"
fn main() int {
    var xs = List<int>.new()
    var k = 1
    for (k <= 6) {
        xs.push(k * k)
        k = k + 1
    }
    var sum = 0
    var i = 0
    for (i < xs.len()) {
        sum = sum + xs.get(i)
        i = i + 1
    }
    return sum
}
"#,
        "i32:91",
        "list_int_indexed",
    );
    // Case 22: Record with owned Str field + cleanup check (LIVE_ALLOCS == 0)
    assert_diff_ok(
        Lane::Collections,
        r#"
type Named {
    tag int
    label Str
}
fn main() int {
    let n = Named { tag: 7, label: "auto" + "av" }
    return n.tag * 100 + n.label.len()
}
"#,
        "i32:706",
        "owned_rec_str",
    );
    // Case 23: Explicit entry-fn CLI override (running non-default function in multi-fn ABC)
    {
        let (abc, _) = compile_to_abc(
            Lane::Scalar,
            r#"
fn helper_entry() int { return 1234 }
fn main() int { return 9999 }
"#,
            "d_main",
        );
        let aav = run_aav(&abc, Some("d_helper_entry"), None, "cli_entry_override");
        assert_eq!(aav.exit_code, Some(0));
        assert_eq!(aav.status, "OK");
        assert_eq!(aav.result, "i32:1234");
        assert_eq!(aav.live_allocs, 0);
    }
}

#[test]
fn m7_aav_06_diff_arithmetic_and_bounds_traps() {
    // Case 24: signed i32 add overflow
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let x = 2147483647; return x + 1 }",
        "av.trap.int-overflow",
        "av.trap.int-overflow",
        None,
        "trap_add_ovf",
    );
    // Case 25: signed i32 mul overflow
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let x = 100000; return x * x }",
        "av.trap.int-overflow",
        "av.trap.int-overflow",
        None,
        "trap_mul_ovf",
    );
    // Case 26: division by zero
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let z = 0; return 42 / z }",
        "av.trap.div-by-zero",
        "av.trap.div-by-zero",
        None,
        "trap_div_zero",
    );
    // Case 27: modulo by zero
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let z = 0; return 42 % z }",
        "av.trap.div-by-zero",
        "av.trap.div-by-zero",
        None,
        "trap_rem_zero",
    );
    // Case 28: i32::MIN / -1
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let m = -2147483647 - 1; let neg = -1; return m / neg }",
        "av.trap.div-overflow",
        "av.trap.div-overflow",
        None,
        "trap_div_ovf",
    );
    // Case 29: i32::MIN % -1
    assert_diff_trap(
        Lane::Scalar,
        "fn main() int { let m = -2147483647 - 1; let neg = -1; return m % neg }",
        "av.trap.rem-overflow",
        "av.trap.rem-overflow",
        None,
        "trap_rem_ovf",
    );
    // Case 30: List out-of-bounds index trap
    assert_diff_trap(
        Lane::Collections,
        r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    return xs.get(5)
}
"#,
        "av.trap.list-index",
        "av.trap.list-index",
        None,
        "trap_list_oob",
    );
    // Case 31: Str out-of-bounds char_at trap
    assert_diff_trap(
        Lane::Aggregates,
        r#"
fn main() int {
    let s Str = "hi"
    return s.char_at(10).to_codepoint()
}
"#,
        "av.trap.str-index",
        "av.trap.str-index",
        None,
        "trap_str_oob",
    );
}

#[test]
fn m7_aav_07_diff_call_depth_and_fuel_exhaustion() {
    // Case 32: infinite recursion -> call depth limit (1024 frames)
    assert_diff_trap(
        Lane::Scalar,
        r#"
fn inf(n int) int {
    return inf(n + 1)
}
fn main() int {
    return inf(0)
}
"#,
        ResourceKind::Frames.code(),
        "av.resource.frames",
        None,
        "trap_call_depth",
    );
    // Case 33: infinite loop -> deterministic fuel exhaustion
    assert_diff_trap(
        Lane::Scalar,
        r#"
fn main() int {
    var x = 0
    for (true) {
        x = (x + 1) % 97
    }
    return x
}
"#,
        ResourceKind::InstrSteps.code(),
        "av.resource.instr-steps",
        Some(5000),
        "trap_fuel_loop",
    );
}

#[test]
fn m7_aav_08_negative_bad_abc_pre_execution_reject() {
    let (valid_abc, owner) = compile_to_abc(
        Lane::Scalar,
        "fn main() int { var s = 0; var i = 0; for (i < 3) { s = s + i; i = i + 1 }; return s }",
        "d_main",
    );

    // Case 34: Corrupted magic bytes (with valid recomputed FNV-1a trailer)
    {
        let mut bad = valid_abc.clone();
        bad[0] = b'X';
        bad[1] = b'Y';
        recompute_trailer(&mut bad);
        let rerr = decode_abc(&bad).expect_err("rust must reject bad magic");
        assert_eq!(rerr.code(), "abc.decode.magic");
        let aav = run_aav(&bad, None, None, "bad_magic");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.decode.magic");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }

    // Case 35: Unsupported wire version (with valid recomputed FNV-1a trailer)
    {
        let mut bad = valid_abc.clone();
        bad[4] = 99;
        bad[5] = 0;
        recompute_trailer(&mut bad);
        let rerr = decode_abc(&bad).expect_err("rust must reject bad version");
        assert_eq!(rerr.code(), "abc.decode.version");
        let aav = run_aav(&bad, None, None, "bad_version");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.decode.version");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }

    // Case 36: Truncated bytecode stream (shorter than fixed header)
    {
        let trunc = valid_abc[..20].to_vec();
        let rerr = decode_abc(&trunc).expect_err("rust must reject truncated header");
        assert_eq!(rerr.code(), "abc.decode.truncated");
        let aav = run_aav(&trunc, None, None, "bad_trunc_hdr");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.decode.truncated");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }

    // Case 37: Corrupted trailer checksum (bitflip without recomputing FNV-1a)
    {
        let mut bad = valid_abc.clone();
        let last = bad.len() - 1;
        bad[last] ^= 0xFF;
        let rerr = decode_abc(&bad).expect_err("rust must reject checksum mismatch");
        assert_eq!(rerr.code(), "abc.decode.checksum");
        let aav = run_aav(&bad, None, None, "bad_checksum");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.decode.checksum");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }

    // Case 38: Out-of-bounds jump/block target (valid wire decode, rejected before execution)
    {
        let mut dec = decode_abc(&valid_abc).expect("decode valid");
        let target_blk = dec.module.funcs[0].blocks.len() as u32 + 42;
        dec.module.funcs[0].blocks[0].term =
            ace_av_core::mir::Terminator::Jump { target: target_blk };
        let bad = encode_abc(&dec.module)
            .expect("re-encode oob jump")
            .to_flat();
        assert!(
            verify_abc_bytes(&bad, &owner).is_err(),
            "rust verify_abc_bytes must reject out-of-bounds jump target"
        );
        let aav = run_aav(&bad, None, None, "bad_jump_target");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.verify.block-bounds");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }

    // Case 39: Unknown opcode byte (0xFE) with valid recomputed FNV-1a checksum
    {
        // Build a minimal valid AVAB module with 1 instruction (OP_CONST) so we
        // know its exact opcode offset right before TERM_RETURN + 4-byte slot + 8-byte trailer.
        let (mini, _) = compile_to_abc(Lane::Scalar, "fn main() int { return 7 }", "d_main");
        let mut bad = mini.clone();
        // Locate OP_CONST (0x01) followed by dst(4B) + const_idx(4B) + TERM_RETURN(0x12).
        let body_len = bad.len() - 8;
        let mut patched = false;
        for i in 32..body_len.saturating_sub(10) {
            if bad[i] == 0x01 && bad[i + 9] == 0x12 {
                bad[i] = 0xFE;
                patched = true;
                break;
            }
        }
        assert!(patched, "failed to locate OP_CONST in minimal AVAB stream");
        recompute_trailer(&mut bad);
        let rerr = decode_abc(&bad).expect_err("rust must reject unknown opcode");
        assert_eq!(rerr.code(), "abc.decode.opcode");
        let aav = run_aav(&bad, None, None, "bad_opcode");
        assert_eq!(aav.exit_code, Some(3));
        assert_eq!(aav.status, "REJECT");
        assert_eq!(aav.code, "abc.decode.opcode");
        assert_eq!(aav.steps, 0);
        assert_eq!(aav.live_allocs, 0);
    }
}
