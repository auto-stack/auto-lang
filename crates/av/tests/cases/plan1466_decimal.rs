//! PLAN-1466 (Design 84): End-to-end language-level arbitrary-precision `Decimal`
//! (`BigDecimal`) tests on AV — exact literals (`m` suffix), extended operators
//! (`+ - * / % == != < <= > >=` & unary `-`), 6 rounding modes + sticky bit,
//! negative scales, and arbitrary-precision transcendental math.

use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::abc_verify::verify_abc;
use ace_av_core::av::{execute_with_arena, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::owned_text::StrArena;
use ace_core::source::compile_language_source;
use ace_lowering::lower_checked_auto_language;

fn run_av(src: &str) -> (ExecOutcome, StrArena) {
    run_av_with_steps(src, 50_000_000)
}

fn run_av_with_steps(src: &str, max_steps: u64) -> (ExecOutcome, StrArena) {
    let checked = compile_language_source(src, "p1466.at", &[])
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"))
        .checked;
    let mir = lower_checked_auto_language(&checked, "d_main", 0x1466)
        .unwrap_or_else(|e| panic!("lowering failed: {e:?}"));
    ace_av_core::mir_verify::verify_mir(&mir).unwrap_or_else(|e| panic!("mir_verify failed: {e:?}"));
    let enc = encode_abc(&mir).expect("encode_abc");
    let dec = decode_abc(&enc.to_flat()).expect("decode_abc");
    let loaded = verify_abc(dec, &mir.owner).expect("verify_abc");
    let arena = StrArena::new();
    let limits = ExecLimits {
        max_steps,
        ..ExecLimits::default()
    };
    let (out, _trace) = execute_with_arena(&loaded, &limits, &CancelFlag::new(false), arena.clone());
    (out, arena)
}

fn assert_i32(src: &str, expected: i32) {
    let (out, arena) = run_av(src);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(v), .. } if v == expected),
        "expected I32({expected}), got {out:?}"
    );
    assert_eq!(arena.live(), 0, "string/list arena leaked handles");
}

#[test]
fn p1466_exact_literals_and_operators() {
    assert_i32(
        r#"
fn main() int {
    let a = 0.1m
    let b = 0.2m
    let c = a + b
    if c != 0.3m { return 1 }
    if c.to_str() != "0.3" { return 2 }
    if 1.0m != 1.00m { return 3 }
    if !(1.5m < 2m) { return 4 }
    if !(2m >= 2.000m) { return 5 }
    let neg = -c
    if neg != -0.3m { return 6 }
    if neg.to_str() != "-0.3" { return 7 }
    let rem = 10.5m % 3m
    if rem != 1.5m { return 8 }
    let mixed = 2.5m * 4 + 1 - 3 / 1
    if mixed != 8m { return 9 }
    let underscored = 1_000_000.25m + 0.75m
    if underscored != 1000001m { return 10 }
    return 0
}
"#,
        0,
    );
}

#[test]
fn p1466_unlimited_precision_arithmetic() {
    assert_i32(
        r#"
fn main() int {
    let huge = 12345678901234567890123456789012345678901234567890m
    let sum = huge + 1m
    if sum.to_str() != "12345678901234567890123456789012345678901234567891" { return 1 }
    let prod = 999999999999999999999999999999m * 999999999999999999999999999999m
    if prod.to_str() != "999999999999999999999999999998000000000000000000000000000001" { return 2 }
    // Negative scale (1e1000) without memory blowup
    let e1000 = Decimal.from_str("1e1000")
    let e1000_2 = e1000 + e1000
    if e1000_2.to_str() != "2e+1000" { return 3 }
    let tiny = Decimal.from_str("1.5e-500")
    let tiny2 = tiny * 2
    if tiny2.to_str() != "3e-500" { return 4 }
    let sci = 1.5e20m
    if sci.to_str() != "150000000000000000000" { return 5 }
    return 0
}
"#,
        0,
    );
}

#[test]
fn p1466_six_rounding_modes_and_sticky_bit() {
    assert_i32(
        r#"
fn main() int {
    // Exact half ties: 2.5 and 3.5
    let h25 = 2.5m
    let h35 = 3.5m
    let neg25 = -2.5m
    if h25.round(0, DEC_ROUND_HALF_UP()) != 3m { return 1 }
    if h25.round(0, DEC_ROUND_HALF_EVEN()) != 2m { return 2 }
    if h35.round(0, DEC_ROUND_HALF_EVEN()) != 4m { return 3 }
    if h25.round(0, DEC_ROUND_DOWN()) != 2m { return 4 }
    if 2.1m.round(0, DEC_ROUND_UP()) != 3m { return 5 }
    if neg25.round(0, DEC_ROUND_FLOOR()) != -3m { return 6 }
    if neg25.round(0, DEC_ROUND_CEILING()) != -2m { return 7 }
    if 2.1m.round(0, DEC_ROUND_CEILING()) != 3m { return 8 }
    if 2.9m.round(0, DEC_ROUND_FLOOR()) != 2m { return 9 }

    // Sticky-bit division test:
    // 1 / 2 = 0.5 exact -> HALF_EVEN rounds to 0
    // 2000001 / 4000000 = 0.50000025 (> 0.5!) -> HALF_EVEN MUST round to 1!
    let exact_half = 1m.div_scale(2m, 0, DEC_ROUND_HALF_EVEN())
    if exact_half != 0m { return 10 }
    let over_half = 2000001m.div_scale(4000000m, 0, DEC_ROUND_HALF_EVEN())
    if over_half != 1m { return 11 }
    // Tiny positive remainder with UP / CEILING / FLOOR
    let tiny_up = 1m.div_scale(10000m, 0, DEC_ROUND_UP())
    if tiny_up != 1m { return 12 }
    let tiny_neg_floor = (-1m).div_scale(10000m, 0, DEC_ROUND_FLOOR())
    if tiny_neg_floor != -1m { return 13 }
    return 0
}
"#,
        0,
    );
}

#[test]
fn p1531_decimal_division_retains_low_digits_and_charges_execution() {
    let src = r#"
fn main() int {
    if 99999999m.div_scale(9999m, 0, DEC_ROUND_DOWN()) != 10001m { return 1 }
    if 99999999m.div_scale(10000m, 0, DEC_ROUND_DOWN()) != 9999m { return 2 }
    if 2.00001m.div_scale(4m, 0, DEC_ROUND_HALF_EVEN()) != 1m { return 3 }
    if 1.99999m.div_scale(4m, 0, DEC_ROUND_HALF_EVEN()) != 0m { return 4 }
    if 2.00000m.div_scale(4m, 0, DEC_ROUND_HALF_EVEN()) != 0m { return 5 }
    if (-0.00001m).div_scale(3m, 0, DEC_ROUND_FLOOR()) != -1m { return 6 }
    if (-0.00001m).div_scale(3m, 0, DEC_ROUND_CEILING()) != 0m { return 7 }
    if 0m.div_scale(9999m, 2, DEC_ROUND_UP()) != 0m { return 8 }
    return 0
}
"#;
    assert_i32(src, 0);
    let (out, arena) = run_av_with_steps(src, 100);
    assert!(
        matches!(out, ExecOutcome::Resource {
            kind: ace_av_core::contract::ResourceKind::InstrSteps, ..
        }),
        "unexpected resource result: {out:?}"
    );
    assert_eq!(arena.live(), 0);
}

#[test]
fn p1466_high_precision_transcendentals() {
    assert_i32(
        r#"
fn main() int {
    // sqrt(2) to 30 digits: 1.41421356237309504880168872421
    let s2 = 2m.sqrt(30)
    if s2.to_fixed(20) != "1.41421356237309504880" { return 1 }
    // sqrt(2)^2 == 2 to 28+ digits
    let sq = (s2 * s2).round(25, DEC_ROUND_HALF_EVEN())
    if sq != 2m { return 2 }

    // pi to 30 digits: 3.14159265358979323846264338328
    let pi = Decimal.pi(30)
    if pi.to_fixed(20) != "3.14159265358979323846" { return 3 }

    // e to 25 digits: 2.718281828459045235360287
    let e = Decimal.e(25)
    if e.to_fixed(20) != "2.71828182845904523536" { return 4 }

    // ln(2) to 20 digits: 0.69314718055994530942
    let ln2 = 2m.ln(25)
    if ln2.to_fixed(18) != "0.693147180559945309" { return 5 }

    // exp(ln(2)) == 2
    let back = ln2.exp(25).round(20, DEC_ROUND_HALF_EVEN())
    if back != 2m { return 6 }

    // sin(pi/6) == 0.5, cos(pi/3) == 0.5
    let pi6 = pi.div_prec(Decimal.from_int(6), 28, DEC_ROUND_HALF_EVEN())
    let s30 = pi6.sin(25).round(18, DEC_ROUND_HALF_EVEN())
    if s30 != 0.5m { return 7 }
    let pi3 = pi.div_prec(Decimal.from_int(3), 28, DEC_ROUND_HALF_EVEN())
    let c60 = pi3.cos(25).round(18, DEC_ROUND_HALF_EVEN())
    if c60 != 0.5m { return 8 }

    // pow_int with negative exponent: 2^(-4) == 0.0625
    let pneg = 2m.pow_int(-4, 20)
    if pneg != 0.0625m { return 9 }

    // 60-digit pi check (demonstrating beyond decimal128 / 34-digit precision!)
    let pi60 = Decimal.pi(60)
    if pi60.to_fixed(50) != "3.14159265358979323846264338327950288419716939937511" { return 10 }

    // Sub-unit rounding edge cases (drop == total and drop > total)
    if 0.5m.round(0, DEC_ROUND_HALF_UP()) != 1m { return 11 }
    if 0.5m.round(0, DEC_ROUND_HALF_EVEN()) != 0m { return 12 }
    if 0.5001m.round(0, DEC_ROUND_HALF_EVEN()) != 1m { return 13 }
    if 0.05m.round(0, DEC_ROUND_UP()) != 1m { return 14 }
    return 0
}
"#,
        0,
    );
}

#[test]
fn p1466_custom_record_extended_operators_without_decimal() {
    // Verifies `%`, comparison operators, and unary `-` work for any user record
    // without triggering Decimal grafting.
    assert_i32(
        r#"
type ModInt { v int }
ext ModInt {
    fn `-`() ModInt { return ModInt { v: -.v } }
    fn `%`(rhs ModInt) ModInt { return ModInt { v: .v % rhs.v } }
    fn `==`(rhs ModInt) bool { return .v == rhs.v }
    fn `!=`(rhs ModInt) bool { return .v != rhs.v }
    fn `<`(rhs ModInt) bool { return .v < rhs.v }
    fn `<=`(rhs ModInt) bool { return .v <= rhs.v }
    fn `>`(rhs ModInt) bool { return .v > rhs.v }
    fn `>=`(rhs ModInt) bool { return .v >= rhs.v }
}
fn main() int {
    let a = ModInt { v: 17 }
    let b = ModInt { v: 5 }
    let r = a % b
    let n = -r
    if !(r == ModInt { v: 2 }) { return 1 }
    if !(n == ModInt { v: -2 }) { return 2 }
    if !(n < r) { return 3 }
    if !(a > b) { return 4 }
    if !(a >= a) { return 5 }
    if !(b <= a) { return 6 }
    if !(a != b) { return 7 }
    return 0
}
"#,
        0,
    );
}
