//! PLAN-1236 T-04:
//! - V-01: L0 `std.bits` + `std.prng` + RFC 9562 UUID v4/v7 across AV & native AC PE (<= 512 KiB).
//! - V-02: L0 `std.mathx` + `std.fmt` (`format_f64`, `parse_f64`, transcendentals, templates) across AV & AC PE.
//! - V-03: Zero-OS dependency gate + same-source A2R (`rustc --edition 2021`) parity.

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/bits_1236/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_minimal(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn run_av_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 20_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(10),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
            &mut pio,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        matches!(
            out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(v),
                ..
            } if v == expected
        ),
        "{tag} AV expected {expected}, got {out:?}"
    );
}

fn run_ac_pe_check(prod: &PackageProduct, tag: &str, expected: i32) -> usize {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1236)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let run_out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(expected),
        "{tag} AC PE expected {expected}; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE size {pe_len} exceeded {MAX_BARE_METAL_PE_BYTES}"
    );
    pe_len
}

const V01_BITS_PRNG_SRC: &str = r#"
use std.bits.bit_and16
use std.bits.bit_or16
use std.bits.bit_xor16
use std.bits.bit_not16
use std.bits.popcount_u32
use std.bits.clz_u32
use std.bits.ctz_u32
use std.bits.rotl_u32_hi
use std.bits.rotl_u32_lo
use std.bits.checked_add_i32
use std.bits.saturating_add_i32
use std.bits.write_u32_be
use std.bits.read_u32_be_pair
use std.bits.encode_uleb128
use std.bits.decode_uleb128
use std.bits.zigzag_encode_i32
use std.bits.zigzag_decode_i32
use std.prng.prng_new
use std.prng.prng_next_range
use std.prng.prng_fill_bytes
use std.prng.prng_shuffle_i32
use std.prng.uuid_v4_from_bytes
use std.prng.uuid_v7_from_ms_and_bytes
use std.prng.uuid_parse
use std.prng.uuid_is_valid
use std.prng.uuid_version

fn main() int {
    if (bit_and16(0x0FF0, 0xF0F0) != 0x00F0) { return 101 }
    if (bit_or16(0x0F00, 0x000F) != 0x0F0F) { return 102 }
    if (bit_xor16(0xAAAA, 0x5555) != 0xFFFF) { return 103 }
    if (bit_not16(0) != 65535) { return 104 }
    if (popcount_u32(0x000F, 0x00F0) != 8) { return 105 }
    if (clz_u32(0, 1) != 31 || ctz_u32(1, 0) != 16) { return 106 }
    if (rotl_u32_hi(0x8000, 0x0001, 1) != 0 || rotl_u32_lo(0x8000, 0x0001, 1) != 3) { return 107 }

    let ov = checked_add_i32(2147483647, 1)
    is ov {
        Some(v_ov) -> { let _u = v_ov; return 108 }
        None -> {}
    }
    if (saturating_add_i32(2147483640, 100) != 2147483647) { return 109 }

    let buf = List<int>.new()
    let _w = write_u32_be(buf, 0x1234, 0x5678)
    let pair = List<int>.new()
    if (read_u32_be_pair(buf, 0, pair) != 0) { return 110 }
    if (pair.get(0) != 0x1234 || pair.get(1) != 0x5678) { return 111 }

    let leb = List<int>.new()
    let n_leb = encode_uleb128(624485, leb)
    if (n_leb != 3) { return 112 }
    if (decode_uleb128(leb, 0, pair) != 0 || pair.get(0) != 624485 || pair.get(1) != 3) { return 113 }
    if (zigzag_decode_i32(zigzag_encode_i32(-42)) != -42) { return 114 }

    let st1 = prng_new(1, 2)
    let st2 = prng_new(1, 2)
    let r1 = prng_next_range(st1, 10, 100)
    let r2 = prng_next_range(st2, 10, 100)
    if (r1 != r2 || r1 < 10 || r1 >= 100) { return 115 }

    let xs = List<int>.new()
    xs.push(1); xs.push(2); xs.push(3); xs.push(4)
    let _sh = prng_shuffle_i32(st1, xs)
    if (xs.len() != 4) { return 116 }

    let rand16 = List<int>.new()
    if (prng_fill_bytes(st1, 16, rand16) != 16) { return 117 }
    let u4 = uuid_v4_from_bytes(rand16)
    if (!uuid_is_valid(u4.clone()) || uuid_version(u4.clone()) != 4) { return 118 }
    let parsed = List<int>.new()
    if (uuid_parse(u4.clone(), parsed) != 0 || parsed.len() != 16) { return 119 }

    let u7 = uuid_v7_from_ms_and_bytes(0x018f, 0x12345678, rand16)
    if (!uuid_is_valid(u7.clone()) || uuid_version(u7.clone()) != 7) { return 120 }
    return 1236
}
"#;

const V02_MATHX_FMT_SRC: &str = r#"
use std.math.abs_f
use std.mathx.MATH_PI
use std.mathx.floor_f
use std.mathx.ceil_f
use std.mathx.round_f
use std.mathx.hypot_f
use std.mathx.exp_f
use std.mathx.ln_f
use std.mathx.log10_f
use std.mathx.tan_f
use std.mathx.atan2_f
use std.mathx.asin_f
use std.mathx.acos_f
use std.mathx.tanh_f
use std.mathx.gcd_i32
use std.mathx.lcm_i32
use std.mathx.isqrt_i32
use std.mathx.ipow_i32
use std.fmt.format_f64
use std.fmt.parse_f64
use std.fmt.format_hex_u32
use std.fmt.format_bin_u16
use std.fmt.pad_left
use std.fmt.format_template2

fn main() int {
    if (floor_f(-2.3d) != -3.0d || ceil_f(2.1d) != 3.0d || round_f(2.5d) != 3.0d) { return 201 }
    if (abs_f(hypot_f(3.0d, 4.0d) - 5.0d) > 0.000000001d) { return 202 }
    if (abs_f(ln_f(exp_f(2.5d)) - 2.5d) > 0.000000001d) { return 203 }
    if (abs_f(log10_f(1000.0d) - 3.0d) > 0.000000001d) { return 204 }
    if (abs_f(atan2_f(1.0d, 1.0d) - MATH_PI() * 0.25d) > 0.000000001d) { return 205 }
    if (abs_f(asin_f(0.5d) + acos_f(0.5d) - MATH_PI() * 0.5d) > 0.000000001d) { return 206 }
    if (abs_f(tan_f(0.0d)) > 0.000000001d || abs_f(tanh_f(0.0d)) > 0.000000001d) { return 207 }

    if (gcd_i32(48, 18) != 6) { return 208 }
    if (isqrt_i32(10000) != 100) { return 209 }
    let l = lcm_i32(12, 18)
    is l {
        Some(v) -> { if (v != 36) { return 210 } }
        None -> { return 211 }
    }
    let p = ipow_i32(2, 10)
    is p {
        Some(v2) -> { if (v2 != 1024) { return 212 } }
        None -> { return 213 }
    }

    if (format_f64(-3.14159d, 2) != "-3.14") { return 214 }
    if (format_f64(1.999d, 2) != "2.00") { return 215 }
    let pf = parse_f64("-1.25e2")
    is pf {
        Some(fv) -> { if (abs_f(fv + 125.0d) > 0.000000001d) { return 216 } }
        None -> { return 217 }
    }
    let bad_f = parse_f64("abc")
    is bad_f {
        Some(bv) -> { let _bv = bv; return 218 }
        None -> {}
    }

    if (format_hex_u32(0x1234, 0x00AB, true) != "123400AB") { return 219 }
    if (format_bin_u16(5, 4) != "0101") { return 220 }
    if (pad_left("7", 3, "0") != "007") { return 221 }

    let msg = format_template2("hi {0}, #{1} {{ok}}", "ACE", "42")
    if (msg != "hi ACE, #42 {ok}") { return 222 }
    return 1236
}
"#;

#[test]
fn bits_mathx_fmt_prng_1236_v01_bits_prng_uuid_av_and_ac_pe() {
    let t0 = Instant::now();
    let av_prod = compile_minimal(AssemblyBackend::Av, V01_BITS_PRNG_SRC, &["bits", "prng"]);
    run_av_check(&av_prod, "v01_av", 1236);
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V01_BITS_PRNG_SRC, &["bits", "prng"]);
    let pe_len = run_ac_pe_check(&ac_prod, "v01_ac", 1236);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[bits_1236] V-01 AV + AC PE ({pe_len} B) PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn bits_mathx_fmt_prng_1236_v02_mathx_fmt_av_and_ac_pe() {
    let t0 = Instant::now();
    let keep = ["math", "mathx", "conv", "fmt"];
    let av_prod = compile_minimal(AssemblyBackend::Av, V02_MATHX_FMT_SRC, &keep);
    run_av_check(&av_prod, "v02_av", 1236);
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V02_MATHX_FMT_SRC, &keep);
    let pe_len = run_ac_pe_check(&ac_prod, "v02_ac", 1236);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[bits_1236] V-02 AV + AC PE ({pe_len} B) PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn bits_mathx_fmt_prng_1236_v03_zero_os_and_a2r_parity() {
    let t0 = Instant::now();
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::A2R,
        ProviderChoice::Auto,
        TargetOs::Windows,
    );
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), V01_BITS_PRNG_SRC.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !matches!(m.id.as_str(), "file" | "fs" | "env" | "process" | "http" | "rand" | "sysplat_win"),
                "1236 zero-OS assembly pulled std.{}",
                m.id
            );
        }
    }

    let combined = r#"
use std.bits.popcount_u32
use std.mathx.gcd_i32
use std.fmt.format_f64
use std.prng.prng_new
use std.prng.prng_fill_bytes
use std.prng.uuid_v4_from_bytes
use std.prng.uuid_version

fn main() int {
    let st = prng_new(7, 9)
    let bs = List<int>.new()
    let _n = prng_fill_bytes(st, 16, bs)
    let u = uuid_v4_from_bytes(bs)
    if (popcount_u32(3, 7) == 5 && gcd_i32(24, 36) == 12 && format_f64(1.5d, 1) == "1.5" && uuid_version(u) == 4) {
        return 1236
    }
    return 1
}
"#;
    let prod = compile_minimal(
        AssemblyBackend::A2R,
        combined,
        &["bits", "math", "mathx", "conv", "fmt", "prng"],
    );
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "bits_1236",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v03_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("bits_1236.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(
        compile.kind,
        auto_tool_execution::ExitKind::Success,
        "{}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:1236"), "V-03 A2R parity: {text}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[bits_1236] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
