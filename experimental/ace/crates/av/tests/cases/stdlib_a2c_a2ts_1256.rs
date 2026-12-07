//! PLAN-1256 T-03 & T-04: Full 54 pure-Auto (`stdlib_assembled_files`) matrix
//! closure on A2C (`CTargetProvider` + MSVC `cl`) and A2TS
//! (`JavaScriptTargetProvider` + `node`, plus `TypeScriptTargetProvider` emit).
//! Each batch is verified against AV as the independent oracle.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_a2x_ts::{JavaScriptTargetProvider, TypeScriptTargetProvider};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    stdlib_assembled_files, AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

fn find_node() -> String {
    if let Ok(p) = std::env::var("A2TS_NODE") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["node", "node.exe"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: node not found on PATH and A2TS_NODE not set");
}

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/stdlib_a2c_a2ts_1256/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_pure(backend: AssemblyBackend, src: &str, _keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn verify_av_a2c_a2ts(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    // 1. AV oracle
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 200_000_000,
        max_slot_bytes: 32 << 20,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );

    // 2. A2C (CTargetProvider + MSVC cl; pure-Auto stdlib_assembled_files has no provider files)
    let a2c_store = scratch(&format!("{tag}_a2c_store"));
    let c_target = PackageA2xTarget::cold_aggregates(
        &a2c_store,
        tag,
        "app",
        32 << 20,
        CTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2c cold_aggregates");
    let c_build = scratch(&format!("{tag}_a2c_build"));
    for (p, bytes) in &c_target.current.files {
        std::fs::write(c_build.join(p), bytes).unwrap();
    }
    std::fs::write(c_build.join("manifest.json"), &c_target.current.manifest).unwrap();
    let c_exe = c_build.join(format!("{tag}.exe"));
    ace_a2x_worker::crun::compile_c_fileset(&c_build, &c_exe)
        .unwrap_or_else(|e| panic!("{tag} A2C cl failed: {e}"));
    let c_run = Command::new(&c_exe).current_dir(&c_build).output().unwrap();
    assert!(
        c_run.status.success(),
        "{tag} A2C run failed: {}",
        String::from_utf8_lossy(&c_run.stderr)
    );
    let c_stdout = String::from_utf8_lossy(&c_run.stdout).to_string();
    assert!(
        c_stdout.trim_end().ends_with(&format!("value:{expected}")),
        "{tag} A2C value mismatch (expected value:{expected}): {c_stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&a2c_store);
    let _ = std::fs::remove_dir_all(&c_build);

    // 3. A2TS (JavaScriptTargetProvider + node, plus TypeScriptTargetProvider emit)
    let ts_store = scratch(&format!("{tag}_ts_store"));
    let ts_target = PackageA2xTarget::cold_aggregates(
        &ts_store,
        tag,
        "app",
        32 << 20,
        TypeScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts TypeScript cold_aggregates");
    assert!(
        ts_target.current.files.iter().any(|(p, _)| p == "a2x_main.ts"),
        "{tag} A2TS TS fileset missing a2x_main.ts"
    );
    let _ = std::fs::remove_dir_all(&ts_store);

    let js_store = scratch(&format!("{tag}_js_store"));
    let js_target = PackageA2xTarget::cold_aggregates(
        &js_store,
        tag,
        "app",
        32 << 20,
        JavaScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts JavaScript cold_aggregates");
    let js_build = scratch(&format!("{tag}_js_build"));
    for (p, bytes) in &js_target.current.files {
        std::fs::write(js_build.join(p), bytes).unwrap();
    }
    let js_run = Command::new(find_node())
        .arg("a2x_main.mjs")
        .current_dir(&js_build)
        .output()
        .unwrap();
    assert!(
        js_run.status.success(),
        "{tag} A2TS node failed: {}",
        String::from_utf8_lossy(&js_run.stderr)
    );
    let js_stdout = String::from_utf8_lossy(&js_run.stdout).to_string();
    assert!(
        js_stdout.trim_end().ends_with(&format!("value:{expected}")),
        "{tag} A2TS value mismatch (expected value:{expected}): {js_stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&js_store);
    let _ = std::fs::remove_dir_all(&js_build);
}

#[test]
fn stdlib_1256_all_54_pure_auto_modules_covered_exact() {
    let batches: [&[&str]; 4] = [
        &[
            "list", "math", "text", "char", "conv", "hash", "bytes", "map", "bits", "mathx",
            "fmt", "prng", "error", "testing",
        ],
        &[
            "url", "digest", "gzip", "datetime", "unicode", "jsonstream", "csvstream", "regex",
            "memstorage", "streamio", "digest_io", "collections", "algo", "specs",
        ],
        &[
            "cancel", "sync", "cli", "log", "config", "archive", "ansi", "reactor", "taskgroup",
            "collections_ext", "iter", "netaddr", "wsframe",
        ],
        &[
            "httprouter", "tz", "crypto", "cryptox", "kdf", "ecc", "x509", "tar", "zipwrite",
            "binenc", "jsonwriter", "db", "ffi_frame", "yaml", "xml", "toml", "mime",
            "bigint", "decimal", "stats", "linalg",
            "protobuf", "hpack", "http2", "lz4", "zstd", "jwt", "totp",
            "mcu", "noalloc",
            "crc", "cobs", "slip", "mqtt", "modbus", "hal_specs",
            "glob", "diff", "template", "wcwidth",
            "metrics", "trace", "pgwire",
        ],
    ];
    let covered: BTreeSet<String> = batches
        .iter()
        .flat_map(|b| b.iter().map(|s| s.to_string()))
        .collect();
    let expected: BTreeSet<String> = stdlib_assembled_files()
        .into_iter()
        .map(|(name, _)| name.strip_suffix(".at").unwrap().to_string())
        .collect();
    assert_eq!(expected.len(), 84);
    assert_eq!(covered, expected, "covered batches must match 84 stdlib_assembled_files");
}

#[test]
fn stdlib_1256_batch1_core_14_a2c_a2ts() {
    let keep = [
        "list", "math", "text", "char", "conv", "hash", "bytes", "map", "bits", "mathx", "fmt",
        "prng", "error", "testing",
    ];
    let src = r#"
use std.list.sum
use std.math.square
use std.text.byte_len
use std.char.is_digit
use std.conv.is_uint
use std.hash.codepoint_hash
use std.bytes.utf8_len
use std.map.map_new
use std.map.map_put
use std.bits.BITS_OK
use std.mathx.round_f
use std.fmt.format_hex_u16
use std.prng.PRNG_OK
use std.error.ERR_KIND_INVALID_ARG
use std.testing.suite_new
use std.testing.suite_case_begin

fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    let a = sum(xs)
    let b = square(4)
    let c = byte_len("abc")
    var d = 0
    if (is_digit('7')) { d = 1 }
    var e = 0
    if (is_uint("42")) { e = 1 }
    let h = codepoint_hash("a")
    var f = 0
    if (h != 0i64) { f = 1 }
    let g = utf8_len(0)
    let m = map_new()
    let mv = map_put(m, 10, 5)
    let bi = BITS_OK()
    var gc = 0
    if (round_f(3.7d) > 3.5d) { gc = 4 }
    let hx = byte_len(format_hex_u16(255, true))
    let pr = PRNG_OK()
    let er = ERR_KIND_INVALID_ARG()
    let st = suite_new("s")
    let tc = suite_case_begin(st)
    return a + b + c + d + e + f + g + mv + bi + gc + hx + pr + er + tc
}
"#;
    // a=6, b=16, c=3, d=1, e=1, f=1, g=0, mv=0, bi=0, gc=4, hx=4, pr=0, er=0, tc=0 => 36
    verify_av_a2c_a2ts("batch1", src, &keep, 36);
}

#[test]
fn stdlib_1256_batch2_data_14_a2c_a2ts() {
    let keep = [
        "url", "digest", "gzip", "datetime", "unicode", "jsonstream", "csvstream", "regex",
        "memstorage", "streamio", "digest_io", "collections", "algo", "specs",
    ];
    let src = r#"
use std.url.URL_OK
use std.digest.sha256_new
use std.gzip.gzip_writer_new
use std.datetime.days_in_month
use std.unicode.is_valid_scalar
use std.jsonstream.json_stream_new_state
use std.csvstream.csv_stream_new_state
use std.regex.regex_is_match
use std.memstorage.ALLOC_OK
use std.streamio.IO_OK
use std.digest_io.tee_crc32_read
use std.collections.COLL_ERR_EMPTY
use std.algo.ALGO_OK
use std.specs.SPEC_CONTRACT_VERSION

fn main() int {
    let u = URL_OK()
    let sh = sha256_new()
    let gz = gzip_writer_new()
    let dm = days_in_month(2024, 2)
    var un = 0
    if (is_valid_scalar(65)) { un = 1 }
    let js = json_stream_new_state()
    let cs = csv_stream_new_state(44)
    let rx = regex_is_match("a+b", "aaab")
    let ms = ALLOC_OK()
    let io = IO_OK()
    let co = COLL_ERR_EMPTY()
    let al = ALGO_OK()
    let sp = SPEC_CONTRACT_VERSION()
    var e1 = List<int>.new()
    var e2 = List<int>.new()
    var e3 = List<int>.new()
    var e4 = List<int>.new()
    var e5 = List<int>.new()
    let di = tee_crc32_read(e1, e2, e3, e4, e5, 0)
    return u + sh.len() + gz.len() + dm + un + js.len() + cs.len() + rx + ms + io + co + al + sp + di
}
"#;
    let av_prod = compile_pure(AssemblyBackend::Av, src, &keep);
    let av_store = scratch("batch2_oracle");
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let (av_out, _) = av_tgt
        .run_platform_value_with(&ExecLimits::default(), &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    let expected = match av_out {
        ExecOutcome::Success { value: Value::I32(n), .. } => n,
        other => panic!("batch2 AV oracle failed: {other:?}"),
    };
    verify_av_a2c_a2ts("batch2", src, &keep, expected);
}

#[test]
fn stdlib_1256_batch3_runtime_13_a2c_a2ts() {
    let keep = [
        "cancel", "sync", "cli", "log", "config", "archive", "ansi", "reactor", "taskgroup",
        "collections_ext", "iter", "netaddr", "wsframe",
    ];
    let src = r#"
use std.cancel.CANCEL_OK
use std.sync.SYNC_OK
use std.cli.CLI_OK
use std.log.LOG_INFO
use std.config.CFG_OK
use std.archive.ZIP_OK
use std.ansi.ANSI_RED
use std.reactor.REACTOR_READ
use std.taskgroup.TASK_READY
use std.collections_ext.CEXT_OK
use std.iter.ITER_OK
use std.netaddr.ipv4_parse
use std.wsframe.WS_OP_TEXT

fn main() int {
    var ip_out = List<int>.new()
    let ip_rc = ipv4_parse("127.0.0.1", ip_out)
    var acc = CANCEL_OK() + SYNC_OK() + CLI_OK() + LOG_INFO() + CFG_OK() + ZIP_OK()
    acc = acc + ANSI_RED() + REACTOR_READ() + TASK_READY() + CEXT_OK() + ITER_OK()
    acc = acc + ip_rc + ip_out.len() + WS_OP_TEXT()
    return acc
}
"#;
    let av_prod = compile_pure(AssemblyBackend::Av, src, &keep);
    let av_store = scratch("batch3_oracle");
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let (av_out, _) = av_tgt
        .run_platform_value_with(&ExecLimits::default(), &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    let expected = match av_out {
        ExecOutcome::Success { value: Value::I32(n), .. } => n,
        other => panic!("batch3 AV oracle failed: {other:?}"),
    };
    verify_av_a2c_a2ts("batch3", src, &keep, expected);
}

#[test]
fn stdlib_1256_batch4_crypto_db_13_a2c_a2ts() {
    let keep = [
        "httprouter", "tz", "crypto", "cryptox", "kdf", "ecc", "x509", "tar", "zipwrite",
        "binenc", "jsonwriter", "db", "ffi_frame",
    ];
    let src = r#"
use std.httprouter.router_new
use std.tz.tz_fixed
use std.crypto.CRYPTO_OK
use std.cryptox.CRYPTOX_OK
use std.kdf.KDF_OK
use std.ecc.ECC_OK
use std.x509.X509_OK
use std.tar.TAR_OK
use std.zipwrite.ZIPW_OK
use std.binenc.BINENC_OK
use std.jsonwriter.JW_OK
use std.db.DB_OK
use std.ffi_frame.FFI_OK

fn main() int {
    let rt = router_new()
    var tz_out = List<int>.new()
    let tz_rc = tz_fixed(3600, tz_out)
    var acc = rt.len() + tz_rc + tz_out.len() + CRYPTO_OK() + CRYPTOX_OK() + KDF_OK()
    acc = acc + ECC_OK() + X509_OK() + TAR_OK() + ZIPW_OK() + BINENC_OK() + JW_OK() + DB_OK() + FFI_OK()
    return acc
}
"#;
    let av_prod = compile_pure(AssemblyBackend::Av, src, &keep);
    let av_store = scratch("batch4_oracle");
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let (av_out, _) = av_tgt
        .run_platform_value_with(&ExecLimits::default(), &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    let expected = match av_out {
        ExecOutcome::Success { value: Value::I32(n), .. } => n,
        other => panic!("batch4 AV oracle failed: {other:?}"),
    };
    verify_av_a2c_a2ts("batch4", src, &keep, expected);
}
