//! PLAN-1170 T-05: console float text and Unicode uppercase, pinned against
//! their references.
//!
//! What is pinned WHERE:
//! * the two pure halves of the text runtime (`float_digits.rs`,
//!   `case_table.rs`) are included verbatim, so the assertions run the exact
//!   code the PE links (the staticlib itself carries a `no_std` panic handler
//!   and cannot be linked into a std test binary);
//! * the float printer is compared with Rust's own `format!("{v}")` and the
//!   console rule with AV's float-arithmetic rule (`av-core/src/av.rs`
//!   `fmt_console_f64` / the inline F32 console arm), which is restated here
//!   as the oracle;
//! * the uppercase mapping is compared with `char::to_uppercase` — the AV
//!   interpreter's reference — over EVERY Unicode scalar;
//! * the real-PE evidence for the lowering arms is the worker probe (the
//!   in-test PE harness only speaks the collections source profile, which
//!   has no float literal, no `print` and no `trim`/`to_upper`).

#[path = "../../text-runtime/src/case_table.rs"]
#[allow(dead_code)]
mod case_table;
#[path = "../../text-runtime/src/float_digits.rs"]
#[allow(dead_code)]
mod float_digits;

use float_digits::{console_into, rust_display_into};

fn text(is_f32: bool, bits: u64, f: impl Fn(bool, u64, &mut [u8]) -> Option<usize>) -> String {
    let mut out = [0u8; 400];
    let n = f(is_f32, bits, &mut out).expect("a total formatter answers Some");
    String::from_utf8(out[..n].to_vec()).expect("ASCII text")
}

/// AV's rule for `f64` (`av-core/src/av.rs` `fmt_console_f64`, verbatim).
fn av_console_f64(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let rounded = f.round();
    if (f - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
        return format!("{}", rounded as i64);
    }
    format!("{f}")
}

/// AV's rule for `f32` (the inline F32 arm of the console print, verbatim).
fn av_console_f32(v: f32) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else {
        let rounded = v.round();
        if (v - rounded).abs() < 1e-9f32 && rounded.abs() < 1e15f32 {
            format!("{}", rounded as i64)
        } else {
            format!("{v}")
        }
    }
}

/// Hand-picked values: the named spread plus every neighbour (previous and
/// next float) of each, since boundaries are where printers disagree.
fn spread_f64() -> Vec<f64> {
    let named = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        1.5,
        -1.5,
        0.1,
        0.2,
        0.3,
        0.1 + 0.2,
        1.0 / 3.0,
        2.0 / 3.0,
        42.0,
        -42.0,
        1e15,
        999999999999999.0,
        1e15 + 2.0,
        1e16,
        1e-7,
        1e-9,
        5e-324,
        -5e-324,
        2.5,
        0.5,
        1.5e-9,
        1.0000000001,
        2.0000000005,
        123456.789,
        9007199254740993.0,
        f64::MIN_POSITIVE,
        f64::MAX,
        -f64::MAX,
        1e21,
        1e22,
        1e23,
        9.999999999999999e22,
        3.4028234663852886e38,
        1.0e100,
        1.0e300,
        123456789012345.6,
        0.000001,
        0.0000001,
    ];
    let mut all: Vec<f64> = Vec::new();
    for v in named {
        all.push(v);
        if v.is_finite() {
            all.push(next_down(v));
            all.push(next_up(v));
        }
    }
    all
}

fn spread_f32() -> Vec<f32> {
    let named = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.0,
        -0.0,
        1.5,
        -1.5,
        0.1,
        0.2,
        0.3,
        0.1 + 0.2,
        1.0 / 3.0,
        42.0,
        1e15,
        1e15_f32.next_up(),
        1e16,
        1e-7,
        1e-9,
        5e-324,
        1.4e-45,
        f32::MIN_POSITIVE,
        f32::MAX,
        -f32::MAX,
        1e21,
        1e22,
        1e23,
        123456.78,
        1.0000001,
        2.5,
    ];
    let mut all: Vec<f32> = Vec::new();
    for v in named {
        all.push(v);
        if v.is_finite() {
            all.push(v.next_down());
            all.push(v.next_up());
        }
    }
    all
}

/// The next float towards +∞ (magnitude grows; `-0.0` steps to the least
/// negative subnormal, `0.0` to the least positive one).
fn next_up(v: f64) -> f64 {
    const NEG_ZERO: u64 = 1 << 63;
    let bits = v.to_bits();
    f64::from_bits(match bits {
        0 => 1,
        NEG_ZERO => NEG_ZERO | 1,
        _ if bits >> 63 == 0 => bits + 1,
        _ => bits - 1,
    })
}

fn next_down(v: f64) -> f64 {
    -next_up(-v)
}

/// A deterministic pseudo-random bit pattern stream (xorshift64*).
struct Bits(u64);

impl Bits {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[test]
fn t05_float_rust_display_matches_std() {
    let started = std::time::Instant::now();
    let mut checked = 0usize;
    let mut check = |is_f32: bool, bits: u64, want: &str, label: &str| {
        let got = text(is_f32, bits, rust_display_into);
        assert_eq!(got, want, "rust Display {label}: bits {bits:#x}");
        checked += 1;
    };
    for v in spread_f64() {
        check(false, v.to_bits(), &format!("{v}"), "f64 spread");
    }
    for v in spread_f32() {
        check(true, v.to_bits() as u64, &format!("{v}"), "f32 spread");
    }
    // Random bit patterns over the WHOLE domain, plus a realistic exponent
    // band (2^-30..2^30) and small integers with a fractional part.
    let mut rng = Bits(0x1170_0511_7005_1170);
    for _ in 0..30_000 {
        let bits = rng.next();
        check(
            false,
            bits,
            &format!("{}", f64::from_bits(bits)),
            "f64 random",
        );
        check(
            true,
            bits & 0xFFFF_FFFF,
            &format!("{}", f32::from_bits(bits as u32)),
            "f32 random",
        );
    }
    for _ in 0..30_000 {
        let exponent = (rng.next() % 61) as i64 - 30;
        let fraction = (rng.next() >> 11) as f64 / (1u64 << 53) as f64;
        let v = (1.0 + fraction)
            * 2f64.powi(exponent as i32)
            * if rng.next() & 1 == 1 { 1.0 } else { -1.0 };
        check(false, v.to_bits(), &format!("{v}"), "f64 band");
        let w = v as f32;
        check(true, w.to_bits() as u64, &format!("{w}"), "f32 band");
    }
    for n in -5000i64..5000 {
        for d in [0.0, 0.5, 0.25, 0.1, 0.125, 0.3] {
            let v = n as f64 + d;
            check(false, v.to_bits(), &format!("{v}"), "f64 small");
        }
    }
    eprintln!(
        "t05 display: {checked} values in {:.2}s",
        started.elapsed().as_secs_f64()
    );
}

#[test]
fn t05_float_console_matches_av_rule() {
    let started = std::time::Instant::now();
    let mut checked = 0usize;
    let mut check = |is_f32: bool, bits: u64, want: &str, label: &str| {
        let got = text(is_f32, bits, console_into);
        assert_eq!(got, want, "console rule {label}: bits {bits:#x}");
        checked += 1;
    };
    for v in spread_f64() {
        check(false, v.to_bits(), &av_console_f64(v), "f64 spread");
    }
    for v in spread_f32() {
        check(true, v.to_bits() as u64, &av_console_f32(v), "f32 spread");
    }
    let mut rng = Bits(0x0511_7005_1170_0511);
    for _ in 0..40_000 {
        let bits = rng.next();
        check(
            false,
            bits,
            &av_console_f64(f64::from_bits(bits)),
            "f64 random",
        );
        check(
            true,
            bits & 0xFFFF_FFFF,
            &av_console_f32(f32::from_bits(bits as u32)),
            "f32 random",
        );
    }
    // Around both thresholds of the rule (1e-9 and 1e15), where the integer
    // branch switches: step through representable neighbours.
    let mut v = 1e-9f64;
    for _ in 0..400 {
        check(false, v.to_bits(), &av_console_f64(v), "f64 near 1e-9");
        v = next_up(v);
    }
    let mut v = 1e15f64;
    for _ in 0..400 {
        check(false, v.to_bits(), &av_console_f64(v), "f64 near 1e15");
        v = next_down(v);
    }
    let mut v = 1e-9f32;
    for _ in 0..400 {
        check(
            true,
            v.to_bits() as u64,
            &av_console_f32(v),
            "f32 near 1e-9",
        );
        v += f32::EPSILON * v;
    }
    // Named expectations stated by hand (the task's spread), independent of
    // the oracle restatement above.
    let c64 = |v: f64| text(false, v.to_bits(), console_into);
    assert_eq!(c64(f64::NAN), "NaN");
    assert_eq!(c64(f64::INFINITY), "Infinity");
    assert_eq!(c64(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(c64(1.5), "1.5");
    assert_eq!(c64(1.0 / 3.0), "0.3333333333333333");
    assert_eq!(c64(42.0), "42");
    assert_eq!(c64(-42.5), "-42.5");
    assert_eq!(c64(1e15), "1000000000000000");
    assert_eq!(c64(1e-7), "0.0000001");
    assert_eq!(c64(-0.0), "0");
    assert_eq!(c64(0.1 + 0.2), "0.30000000000000004");
    assert_eq!(c64(1e-10), "0");
    let c32 = |v: f32| text(true, v.to_bits() as u64, console_into);
    assert_eq!(c32(f32::NAN), "NaN");
    assert_eq!(c32(f32::NEG_INFINITY), "-Infinity");
    assert_eq!(c32(1.5), "1.5");
    assert_eq!(c32(1.0 / 3.0), "0.33333334");
    assert_eq!(c32(42.0), "42");
    // The limit itself is NOT below the limit on either type, so 1e15 takes
    // the `{}` branch there: f64 gives the exact integer, f32 the shortest
    // round-trip form of its 1e15 (999999986991104 rounds back to it).
    assert_eq!(c64(999999999999999.0), "999999999999999");
    // One f32 step below the limit IS below it: the exact integer prints.
    let under = 1e15f32.next_down();
    assert_eq!(c32(under), "999999919882240");
    assert_eq!(under as i64, 999999919882240);
    assert_eq!(c32(1e15), "1000000000000000");
    assert_eq!(c32(1e-7), "0.0000001");
    assert_eq!(c32(12.56), "12.56");
    // The rule's constants keep the value's own type (they are NOT the f64
    // values): pinned against the float expressions.
    assert_eq!(float_digits::T_F32, 1e-9f32.to_bits() as u64);
    assert_eq!(float_digits::T_F64, 1e-9f64.to_bits());
    assert_eq!(float_digits::LIMIT_F32, 1e15f32 as u64);
    assert_eq!(float_digits::LIMIT_F64, 1e15f64 as u64);
    assert_ne!(float_digits::T_F32, float_digits::T_F64 & 0xFFFF_FFFF);
    assert_ne!(float_digits::LIMIT_F32, float_digits::LIMIT_F64);
    eprintln!(
        "t05 console: {checked} oracle values in {:.2}s",
        started.elapsed().as_secs_f64()
    );
}

/// A WRONG expectation must fail: the same comparison the two tests above
/// perform rejects near-miss text (fixed precision, the other float type's
/// digits, the other branch's spelling).
#[test]
fn t05_float_negative_control() {
    let same = |a: &str, b: &str| a == b;
    let c64 = |v: f64| text(false, v.to_bits(), console_into);
    let d64 = |v: f64| text(false, v.to_bits(), rust_display_into);
    assert!(!same(&c64(1.5), "1.500000"));
    assert!(!same(&c64(42.0), "42.0"));
    assert!(!same(&d64(1.0 / 3.0), &format!("{}", 1.0f32 / 3.0)));
    assert!(!same(&c64(f64::INFINITY), "inf"));
    assert!(!same(&c64(1e15), "1e15"));
    assert!(!same(&d64(5e-324), "0"));
    assert!(!same(&c64(1e-10), "1e-10"));
    assert!(!same(&c64(0.1 + 0.2), "0.3"));
    assert!(!same(&d64(-0.0), "0"));
    // And the comparator really is the one the positive tests use.
    assert!(same(&c64(1.5), "1.5"));
}

fn upper(text: &str) -> String {
    let mut out = vec![0u8; text.len() * 3 + 4];
    let n = case_table::upper_into(text.as_bytes(), &mut out).expect("valid UTF-8");
    String::from_utf8(out[..n].to_vec()).expect("valid UTF-8 out")
}

#[test]
fn t05_uppercase_full_unicode_sweep() {
    let started = std::time::Instant::now();
    // Every scalar of a 4-byte text: the mapping against the reference.
    let mut mapped = 0usize;
    let mut multi = 0usize;
    let mut scratch = [0u8; 4];
    for cp in 0..=0x10FFFFu32 {
        if (0xD800..=0xDFFF).contains(&cp) {
            continue;
        }
        let c = char::from_u32(cp).unwrap();
        let want: String = c.to_uppercase().collect();
        let got = case_table::uppercase(cp, &mut scratch);
        assert_eq!(std::str::from_utf8(got).unwrap(), want, "scalar U+{cp:04X}");
        if want != c.to_string() {
            mapped += 1;
        }
        if want.chars().count() > 1 {
            multi += 1;
        }
    }
    // Whole strings, including the corpus row's own text.
    let samples = [
        "xStraße café ωﬃy",
        "Straße café ωﬃ",
        "hello, World!",
        "éàüöß ÄÖÜ ǅ ǈ ǋ",
        "ŉ ǰ ΐ ΰ ẖ",
        "ᾀ ᾲ ῼ",
        "abc DEF 123 _-.",
        "日本語テキスト ἑλληνικὴ 日本",
        "ꭰꭵᏣᎳᏰ ꭺꮎ𐐷𐒎",
        "𐐀𐐨 ﬀ ﬁ ﬂ ﬃ ﬄ ﬅ ﬆ",
        "",
        "a\u{7F}\u{80}\u{A1}\u{24D6}\u{1E9E}",
    ];
    for s in samples {
        let want: String = s.chars().flat_map(char::to_uppercase).collect();
        assert_eq!(upper(s), want, "sample {s:?}");
        assert_eq!(
            case_table::upper_len(s.as_bytes()),
            Some(want.len()),
            "length sample {s:?}"
        );
    }
    assert_eq!(upper("xStraße café ωﬃy"), "XSTRASSE CAFÉ ΩFFIY");
    // Malformed UTF-8 is refused (never mapped blindly).
    for bad in [
        &[0x80u8][..],
        &[0xC0, 0x80],
        &[0xC2],
        &[0xE0, 0x80, 0x80],
        &[0xED, 0xA0, 0x80],
        &[0xF0, 0x80, 0x80, 0x80],
        &[0xF4, 0x90, 0x80, 0x80],
        &[b'a', 0xFF],
        &[0xE2, 0x82],
    ] {
        assert_eq!(case_table::upper_len(bad), None, "malformed {bad:?}");
        assert_eq!(
            case_table::upper_into(bad, &mut [0u8; 64]),
            None,
            "malformed {bad:?}"
        );
    }
    // A short output buffer is refused, not overrun.
    assert_eq!(case_table::upper_into("ß".as_bytes(), &mut [0u8; 1]), None);
    // Negative control: an ASCII-only uppercaser is NOT the reference.
    let ascii_only: String = "Straße café ωﬃ"
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_ascii_uppercase()
            } else {
                c
            }
        })
        .collect();
    assert_ne!(ascii_only, upper("Straße café ωﬃ"));
    eprintln!(
        "t05 uppercase: {} scalars ({} mapped, {} multi-character) in {:.2}s",
        0x110000 - 0x800,
        mapped,
        multi,
        started.elapsed().as_secs_f64()
    );
}

fn lower(text: &str) -> String {
    let mut out = vec![0u8; text.len() * 3 + 4];
    let n = case_table::lower_into(text.as_bytes(), &mut out).expect("valid UTF-8");
    String::from_utf8(out[..n].to_vec()).expect("valid UTF-8 out")
}

/// PLAN-1097 T-03d: the lowercase mirror, pinned against the AV
/// interpreter's own reference (`av-core/src/av.rs:6910` —
/// `text.to_lowercase()`, i.e. `str::to_lowercase` with Final_Sigma).
#[test]
fn t03d_lowercase_full_unicode_sweep() {
    let started = std::time::Instant::now();
    let mut scratch = [0u8; 4];
    let mut mapped = 0usize;
    let mut multi = 0usize;
    let mut final_sigma = 0usize;
    for cp in 0..=0x10FFFFu32 {
        if (0xD800..=0xDFFF).contains(&cp) {
            continue;
        }
        let c = char::from_u32(cp).unwrap();
        // The per-scalar mapping is compared THROUGH the whole-string path so
        // the Final_Sigma state machine runs at its "start of text" state.
        let want: String = c.to_string().to_lowercase();
        let single = lower(&c.to_string());
        assert_eq!(single, want, "scalar U+{cp:04X}");
        if want != c.to_string() {
            mapped += 1;
        }
        if want.chars().count() > 1 {
            multi += 1;
        }
        // Per-scalar `char::to_lowercase` must agree outside the context rule
        // (Σ is the only scalar whose answer depends on the context).
        if cp != 0x3A3 {
            let scalar: String = c.to_lowercase().collect();
            assert_eq!(
                std::str::from_utf8(case_table::lowercase_one(cp, &mut scratch)).unwrap(),
                scalar,
                "per-scalar U+{cp:04X}"
            );
        }
    }
    // Whole strings, including every Final_Sigma outcome the corpus can hit.
    let samples = [
        "ΟΔΟΣ",
        "ΣΟΦΟΣ",
        "Σ",
        "AΣ",
        "aΣ",
        "1Σ",
        " Σ",
        "ΣΣ",
        "AΣΣ",
        "ΑΣ.",
        "ΣΑ",
        "Straße café Ωﬃy",
        "ÄÖÜ ǅ ǈ ǋ ẞ",
        "ŉ ǰ ΐ ΰ ẖ",
        "ᾈ Ὰ ῼ",
        "日本語テキスト ἙΛΛΗΝΙΚῊ 日本",
        "𐐀𐐨 ﬀ ﬁ ﬂ ﬃ ﬄ ﬅ ﬆ",
        "",
        "a\u{7F}\u{80}\u{A1}\u{24D6}\u{1E9E}",
        // Case_Ignorable runes between the cased scalar and the sigma.
        "Α\u{0301}\u{00AD}Σ",
        "Α\u{0301}Σ",
        "\u{00AD}Σ",
    ];
    for s in samples {
        let want = s.to_lowercase();
        assert_eq!(lower(s), want, "sample {s:?}");
        assert_eq!(
            case_table::lower_len(s.as_bytes()),
            Some(want.len()),
            "length sample {s:?}"
        );
        if s.contains('\u{03A3}') {
            final_sigma += 1;
        }
    }
    // The Final_Sigma rows are discriminative: a context-free lowercase would
    // answer σ everywhere and cannot produce these.
    assert_eq!(lower("ΟΔΟΣ"), "οδος");
    assert_eq!(lower("ΣΟΦΟΣ"), "σοφος");
    assert_ne!(lower("ΟΔΟΣ"), "οδοσ");
    // Malformed UTF-8 is refused (never mapped blindly).
    for bad in [
        &[0x80u8][..],
        &[0xC0, 0x80],
        &[0xC2],
        &[0xE0, 0x80, 0x80],
        &[0xED, 0xA0, 0x80],
        &[0xF0, 0x80, 0x80, 0x80],
        &[0xF4, 0x90, 0x80, 0x80],
        &[b'a', 0xFF],
        &[0xE2, 0x82],
    ] {
        assert_eq!(case_table::lower_len(bad), None, "malformed {bad:?}");
        assert_eq!(
            case_table::lower_into(bad, &mut [0u8; 64]),
            None,
            "malformed {bad:?}"
        );
    }
    // A short output buffer is refused, not overrun.
    assert_eq!(case_table::lower_into("ẞ".as_bytes(), &mut [0u8; 1]), None);
    // Negative control: an ASCII-only lowercaser is NOT the reference.
    let ascii_only: String = "ΟΔΟΣ Straße".to_lowercase_compat_ascii();
    assert_ne!(ascii_only, lower("ΟΔΟΣ Straße"));
    eprintln!(
        "t03d lowercase: {} scalars ({} mapped, {} multi-character, {} final-sigma rows) in {:.2}s",
        0x110000 - 0x800,
        mapped,
        multi,
        final_sigma,
        started.elapsed().as_secs_f64()
    );
}

trait AsciiLower {
    fn to_lowercase_compat_ascii(&self) -> String;
}

impl AsciiLower for str {
    fn to_lowercase_compat_ascii(&self) -> String {
        self.chars()
            .map(|c| {
                if c.is_ascii() {
                    c.to_ascii_lowercase()
                } else {
                    c
                }
            })
            .collect()
    }
}
