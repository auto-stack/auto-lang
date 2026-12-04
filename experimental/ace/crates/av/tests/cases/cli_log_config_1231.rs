//! PLAN-1231 T-05:
//! - V-01: L3 `std.cli` (POSIX/GNU flags, clustered short flags, `--opt=val`,
//!   `--`, negative positionals, subcommands, usage text, error negative controls)
//!   across AV and native AC PE.
//! - V-02: L3 `std.log` (level filtering, logfmt & JSON escaping, `BufWriter`
//!   integration) & `std.config` (`.env` & TOML-lite + 1-based error line
//!   negative controls) across AV and native AC PE.
//! - V-03: Zero-OS dependency gate + same-source A2R parity (`rustc --edition 2021`).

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

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/cli_log_config_1231/{tag}-{}", std::process::id()));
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
        max_steps: 40_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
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

fn run_ac_pe_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1231)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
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
}

const V01_CLI_SRC: &str = r#"
use std.cli.CLI_ERR_UNKNOWN_FLAG
use std.cli.CLI_ERR_MISSING_VALUE
use std.cli.CLI_ERR_INVALID_ARG
use std.cli.cli_spec_new
use std.cli.cli_spec_add_flag
use std.cli.cli_spec_add_opt
use std.cli.cli_spec_add_subcmd
use std.cli.cli_argv_new
use std.cli.cli_argv_push
use std.cli.cli_parse_buf
use std.cli.cli_parse
use std.cli.cli_ok
use std.cli.cli_err_code
use std.cli.cli_has_flag
use std.cli.cli_flag_count
use std.cli.cli_get_opt
use std.cli.cli_subcmd
use std.cli.cli_pos_count
use std.cli.cli_pos_get
use std.cli.cli_usage

fn main() int {
    var sp = cli_spec_new("mytool")
    if (cli_spec_add_flag(sp, 118, "verbose", "verbose output") != 0) { return 1 }
    if (cli_spec_add_flag(sp, 102, "force", "force overwrite") != 0) { return 2 }
    if (cli_spec_add_opt(sp, 111, "out", "a.out", "output path") != 0) { return 3 }
    if (cli_spec_add_subcmd(sp, "build", "build project") != 0) { return 4 }

    let usage = cli_usage(sp)
    if (usage.len() < 20) { return 5 }

    // 1. Clustered flags -vvf, inline -odist.bin, subcmd, negative positional, -- --literal
    var av = cli_argv_new()
    let _a0 = cli_argv_push(av, "build")
    let _a1 = cli_argv_push(av, "-vvf")
    let _a2 = cli_argv_push(av, "-odist.bin")
    let _a3 = cli_argv_push(av, "-42")
    let _a4 = cli_argv_push(av, "--")
    let _a5 = cli_argv_push(av, "--not-a-flag")
    let r1 = cli_parse_buf(sp, av)
    if (!cli_ok(r1)) { return 10 }
    if (cli_subcmd(r1) != "build") { return 11 }
    if (cli_flag_count(r1, "verbose") != 2) { return 12 }
    if (!cli_has_flag(r1, "force")) { return 13 }
    if (cli_get_opt(r1, "out") != "dist.bin") { return 14 }
    if (cli_pos_count(r1) != 2) { return 15 }
    if (cli_pos_get(r1, 0) != "-42" || cli_pos_get(r1, 1) != "--not-a-flag") { return 16 }

    // 2. --out=val + default fallback when omitted via List<Str>
    var args2 = List<Str>.new()
    args2.push("--out=custom.exe")
    args2.push("src.at")
    let r2 = cli_parse(sp, args2)
    if (!cli_ok(r2)) { return 20 }
    if (cli_get_opt(r2, "out") != "custom.exe") { return 21 }
    if (cli_has_flag(r2, "verbose")) { return 22 }
    if (cli_pos_get(r2, 0) != "src.at") { return 23 }

    // 3. Negative controls: unknown flag, missing option value, flag=val
    var bad1 = cli_argv_new()
    let _b1 = cli_argv_push(bad1, "--nope")
    let e1 = cli_parse_buf(sp, bad1)
    if (cli_ok(e1) || cli_err_code(e1) != CLI_ERR_UNKNOWN_FLAG()) { return 30 }

    var bad2 = cli_argv_new()
    let _b2 = cli_argv_push(bad2, "--out")
    let e2 = cli_parse_buf(sp, bad2)
    if (cli_ok(e2) || cli_err_code(e2) != CLI_ERR_MISSING_VALUE()) { return 31 }

    var bad3 = cli_argv_new()
    let _b3 = cli_argv_push(bad3, "--verbose=1")
    let e3 = cli_parse_buf(sp, bad3)
    if (cli_ok(e3) || cli_err_code(e3) != CLI_ERR_INVALID_ARG()) { return 32 }

    return 1231
}
"#;

const V02_LOG_CONFIG_SRC: &str = r##"
use std.memstorage.fixed_new
use std.streamio.writer_new
use std.streamio.buf_writer_new
use std.streamio.buf_writer_flush
use std.streamio.buf_writer_total_flushed
use std.log.LOG_DEBUG
use std.log.LOG_INFO
use std.log.LOG_WARN
use std.log.LOG_FMT_LOGFMT
use std.log.LOG_FMT_JSON
use std.log.log_new
use std.log.log_set_format
use std.log.log_enabled
use std.log.log_rec_new
use std.log.log_rec_str
use std.log.log_rec_int
use std.log.log_rec_bool
use std.log.log_format_line
use std.log.log_emit_bytes
use std.log.log_emit_writer
use std.config.CFG_ERR_UNTERMINATED_QUOTE
use std.config.CFG_ERR_INVALID_SECTION
use std.config.CFG_ERR_SYNTAX
use std.config.dotenv_parse
use std.config.toml_parse
use std.config.cfg_ok
use std.config.cfg_err_code
use std.config.cfg_err_line
use std.config.cfg_has
use std.config.cfg_get_str
use std.config.cfg_get_int
use std.config.cfg_get_bool
use std.config.cfg_array_len
use std.config.cfg_array_get_str
use std.config.cfg_array_get_int

fn main() int {
    // 1. std.log: level filter, logfmt & JSON escaping, BufWriter sink
    var lg = log_new(LOG_INFO(), LOG_FMT_LOGFMT())
    if (log_enabled(lg, LOG_DEBUG())) { return 1 }
    if (!log_enabled(lg, LOG_WARN())) { return 2 }

    var rec_dbg = log_rec_new(LOG_DEBUG(), "skip me")
    var out_bytes = List<int>.new()
    if (log_emit_bytes(lg, rec_dbg, out_bytes) != 0 || out_bytes.len() != 0) { return 3 }

    var rec = log_rec_new(LOG_INFO(), "say \"hi\"")
    let _f1 = log_rec_str(rec, "path", "a b\\c")
    let _f2 = log_rec_int(rec, "port", 8080)
    let _f3 = log_rec_bool(rec, "tls", true)
    let lf = log_format_line(lg, rec)
    if (lf != "level=INFO msg=\"say \\\"hi\\\"\" path=\"a b\\\\c\" port=8080 tls=true") { return 4 }

    let _sf = log_set_format(lg, LOG_FMT_JSON())
    let js = log_format_line(lg, rec)
    if (js != "{\"level\":\"INFO\",\"msg\":\"say \\\"hi\\\"\",\"path\":\"a b\\\\c\",\"port\":8080,\"tls\":true}") { return 5 }

    var dst = fixed_new(512)
    var buf = fixed_new(128)
    var w = writer_new(0)
    var bw = buf_writer_new()
    let wn = log_emit_writer(lg, rec, bw, w, dst, buf)
    if (wn <= 0) { return 6 }
    if (buf_writer_flush(bw, w, dst, buf) != 0) { return 7 }
    if (buf_writer_total_flushed(bw) != wn) { return 8 }

    // 2. std.config: .env valid + error line
    let env_src = "# comment\nexport PORT=8080 # inline\nHOST=\"127.0.0.1\"\nHOST='0.0.0.0'\nMSG=\"a\\nb\"\nTLS=true\n"
    let ec = dotenv_parse(env_src)
    if (!cfg_ok(ec)) { return 10 }
    if (cfg_get_int(ec, "PORT", 0) != 8080) { return 11 }
    if (cfg_get_str(ec, "HOST", "") != "0.0.0.0") { return 12 }
    if (cfg_get_str(ec, "MSG", "") != "a\nb") { return 13 }
    if (!cfg_get_bool(ec, "TLS", false)) { return 14 }

    let env_bad = "OK=1\nBAD=\"unterminated\n"
    let eb = dotenv_parse(env_bad)
    if (cfg_ok(eb) || cfg_err_code(eb) != CFG_ERR_UNTERMINATED_QUOTE() || cfg_err_line(eb) != 2) { return 15 }

    // 3. std.config: TOML-lite valid + error line
    let toml_src = "title = \"ace\"\n[server]\nhost = 'localhost'\nport = 1_024\nenabled = true\ntags = [\"cli\", \"log\"]\nports = [80, 443]\n"
    let tc = toml_parse(toml_src)
    if (!cfg_ok(tc)) { return 20 }
    if (cfg_get_str(tc, "title", "") != "ace") { return 21 }
    if (cfg_get_str(tc, "server.host", "") != "localhost") { return 22 }
    if (cfg_get_int(tc, "server.port", 0) != 1024) { return 23 }
    if (!cfg_get_bool(tc, "server.enabled", false)) { return 24 }
    if (cfg_array_len(tc, "server.tags") != 2 || cfg_array_get_str(tc, "server.tags", 1) != "log") { return 25 }
    if (cfg_array_len(tc, "server.ports") != 2 || cfg_array_get_int(tc, "server.ports", 1) != 443) { return 26 }
    if (cfg_has(tc, "missing")) { return 27 }

    let toml_bad_sec = "a = 1\n[bad\n"
    let tb1 = toml_parse(toml_bad_sec)
    if (cfg_ok(tb1) || cfg_err_code(tb1) != CFG_ERR_INVALID_SECTION() || cfg_err_line(tb1) != 2) { return 28 }

    let toml_bad_syn = "a = 1\nb = 2\nnot_a_kv\n"
    let tb2 = toml_parse(toml_bad_syn)
    if (cfg_ok(tb2) || cfg_err_code(tb2) != CFG_ERR_SYNTAX() || cfg_err_line(tb2) != 3) { return 29 }

    return 1232
}
"##;

#[test]
fn cli_log_config_1231_v01_cli_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Av, V01_CLI_SRC, &["bytes", "cli"]);
    run_av_check(&prod, "v01_av", 1231);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[cli_log_config_1231] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn cli_log_config_1231_v01_cli_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Ac, V01_CLI_SRC, &["bytes", "cli"]);
    run_ac_pe_check(&prod, "v01_ac", 1231);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[cli_log_config_1231] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn cli_log_config_1231_v02_log_and_config_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(
        AssemblyBackend::Av,
        V02_LOG_CONFIG_SRC,
        &["bytes", "conv", "memstorage", "streamio", "log", "config"],
    );
    run_av_check(&prod, "v02_av", 1232);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[cli_log_config_1231] V-02 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn cli_log_config_1231_v02_log_and_config_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(
        AssemblyBackend::Ac,
        V02_LOG_CONFIG_SRC,
        &["bytes", "conv", "memstorage", "streamio", "log", "config"],
    );
    run_ac_pe_check(&prod, "v02_ac", 1232);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[cli_log_config_1231] V-02 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn cli_log_config_1231_v03_zero_os_and_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let combined_src = r#"
use std.cli.cli_spec_new
use std.cli.cli_spec_add_flag
use std.cli.cli_argv_new
use std.cli.cli_argv_push
use std.cli.cli_parse_buf
use std.cli.cli_has_flag
use std.log.LOG_INFO
use std.log.LOG_FMT_JSON
use std.log.log_new
use std.log.log_rec_new
use std.log.log_rec_int
use std.log.log_format_line
use std.config.toml_parse
use std.config.cfg_get_int

fn main() int {
    var sp = cli_spec_new("app")
    let _f = cli_spec_add_flag(sp, 118, "verbose", "v")
    var av = cli_argv_new()
    let _p = cli_argv_push(av, "-v")
    let res = cli_parse_buf(sp, av)
    if (!cli_has_flag(res, "verbose")) { return 1 }

    let lg = log_new(LOG_INFO(), LOG_FMT_JSON())
    var rec = log_rec_new(LOG_INFO(), "ok")
    let _ri = log_rec_int(rec, "n", 7)
    let line = log_format_line(lg, rec)
    if (line.len() < 10) { return 2 }

    let cfg = toml_parse("[app]\nport = 1_231\n")
    return cfg_get_int(cfg, "app.port", 0)
}
"#;
    // 1. Default assembly must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), combined_src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "cli+log+config assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Real rustc A2R parity
    let prod = compile_minimal(
        AssemblyBackend::A2R,
        combined_src,
        &["bytes", "conv", "memstorage", "streamio", "cli", "log", "config"],
    );
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "cli_log_config_1231",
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
    let exe = bdir.join("cli_log_config_1231.exe");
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
    assert!(text.contains("value:1231"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[cli_log_config_1231] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
