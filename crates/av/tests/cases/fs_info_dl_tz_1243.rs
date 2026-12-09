//! PLAN-1243 T-05:
//! - V-01: Pure-Auto `std.tz` (fixed offset, POSIX TZ DST, IANA aliases, UTC <-> local,
//!   RFC 3339 with offset, `strftime`/`strptime`) across AV, AC PE (`<= 512 KiB`, zero OS),
//!   and A2R (`rustc --edition 2021`).
//! - V-02: Opt-in `std.fsx` (`hard_link`, `lstat_kind`, `set_mtime_epoch_ms`, `set_readonly`,
//!   non-blocking `file_lock`/`file_unlock` contention, `mmap_open_ro`/`mmap_read_bytes`/`mmap_close`,
//!   `dir_watch_open`/`dir_watch_poll`/`dir_watch_close`, plus missing `platform.file.advanced` denial)
//!   across AV and AC PE (`audit_ordinary_sysx_dl_pe_imports`).
//! - V-03: Opt-in `std.info` (`os_name`, `arch_name`, `cpu_count`, `page_size`, `hostname`,
//!   `current_exe_path`, `env_list_keys`, `sys_local_tz_offset_sec`) + `std.dl` (`kernel32.dll`
//!   `GetCurrentProcessId`) + capability denials across AV and AC PE.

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
use ace_native::platform_io::{audit_ordinary_pe_imports, audit_ordinary_sysx_dl_pe_imports};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/fs_info_dl_tz_1243/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_pure(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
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
                "compile pure {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_sys(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile sys {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn sysx_grants(include_fs_adv: bool, include_info: bool, include_dl: bool) -> Vec<String> {
    let mut g = vec![
        "platform.io.stdout".to_string(),
        "platform.io.stderr".to_string(),
        "platform.io.stdin".to_string(),
        "platform.io.write".to_string(),
        "platform.mem".to_string(),
        "platform.file".to_string(),
        "platform.file.path".to_string(),
        "platform.env".to_string(),
        "platform.clock".to_string(),
        "platform.entropy".to_string(),
        "platform.process".to_string(),
        "platform.process.argv".to_string(),
    ];
    if include_fs_adv {
        g.push("platform.file.advanced".to_string());
    }
    if include_info {
        g.push("platform.sys.info".to_string());
    }
    if include_dl {
        g.push("platform.dl".to_string());
    }
    g
}

fn run_av_sys(tag: &str, src: &str, keep_ids: &[&str], grants: &[String]) -> Result<i32, String> {
    let prod = compile_sys(AssemblyBackend::Av, src, keep_ids);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod)?;
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let mut backend = Win32PlatformIo::default();
    let res = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let (out, _) = res.map_err(|e| format!("{e:?}"))?;
    match out {
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(n),
            ..
        } => Ok(n),
        other => Err(format!("unexpected outcome: {other:?}")),
    }
}

#[test]
fn fs_info_dl_tz_1243_v01_pure_auto_tz_av_ac_a2r() {
    let t0 = Instant::now();
    let src = r#"
use std.tz.tz_fixed
use std.tz.tz_from_iana
use std.tz.tz_is_dst_utc
use std.tz.tz_utc_to_local
use std.tz.tz_local_to_utc
use std.tz.tz_format_rfc3339
use std.tz.tz_parse_rfc3339
use std.tz.tz_strftime
use std.tz.tz_strptime

fn main() int {
    var r_sh = List<int>.new()
    if (tz_from_iana("Asia/Shanghai", r_sh) != 0) { return 1 }
    if (r_sh.get(1) != 28800 || r_sh.get(0) != 0) { return 2 }

    var r_ny = List<int>.new()
    if (tz_from_iana("America/New_York", r_ny) != 0) { return 3 }
    // 2026-07-15 12:00:00 UTC -> EDT (-14400s -> 08:00 local)
    if (!tz_is_dst_utc(r_ny, 2026, 7, 15, 12, 0, 0)) { return 4 }
    // 2026-01-15 12:00:00 UTC -> EST (-18000s -> 07:00 local)
    if (tz_is_dst_utc(r_ny, 2026, 1, 15, 12, 0, 0)) { return 5 }

    var utc = List<int>.new()
    utc.push(2026)
    utc.push(7)
    utc.push(15)
    utc.push(12)
    utc.push(30)
    utc.push(45)
    utc.push(0)
    var loc = List<int>.new()
    if (tz_utc_to_local(r_ny, utc, loc) != 0) { return 6 }
    if (loc.get(3) != 8 || loc.get(7) != -14400 || loc.get(8) != 1) { return 7 }
    if (tz_format_rfc3339(loc) != "2026-07-15T08:30:45-04:00") { return 8 }

    var back_utc = List<int>.new()
    if (tz_local_to_utc(r_ny, loc, back_utc) != 0) { return 9 }
    if (back_utc.get(3) != 12 || back_utc.get(4) != 30) { return 10 }

    var parsed = List<int>.new()
    if (tz_parse_rfc3339("2026-07-15T08:30:45-04:00", parsed) != 0) { return 11 }
    if (parsed.get(0) != 2026 || parsed.get(3) != 8 || parsed.get(7) != -14400) { return 12 }

    let fmt = tz_strftime("%Y-%m-%d %H:%M:%S %z %Z %%", loc, "EDT")
    if (fmt != "2026-07-15 08:30:45 -0400 EDT %") { return 13 }

    var sp = List<int>.new()
    if (tz_strptime("2026-07-15 08:30:45 -0400", "%Y-%m-%d %H:%M:%S %z", sp) != 0) { return 14 }
    if (sp.get(0) != 2026 || sp.get(3) != 8 || sp.get(7) != -14400) { return 15 }

    var fx = List<int>.new()
    if (tz_fixed(5400, fx) != 0 || fx.get(1) != 5400) { return 16 }
    return 0
}
"#;
    let keep = &["bytes", "conv", "text", "datetime", "tz"];

    // 1) AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep);
    let av_store = scratch("v01_av");
    let av_target = PackageAvTarget::cold(&av_store, &av_prod).expect("v01 av cold");
    let mut pio = Win32PlatformIo::default();
    let (out, _) = av_target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
            &mut pio,
        )
        .expect("v01 av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(matches!(
        out,
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));

    // 2) AC PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep);
    let ac_store = scratch("v01_ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, "v01", 1243)
        .expect("v01 ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read v01 pe");
    let pe_len = pe_bytes.len();
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "std.tz PE {pe_len} > {MAX_BARE_METAL_PE_BYTES}"
    );
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll")
                && !dll.to_ascii_lowercase().starts_with("api-ms-win-"),
            "std.tz PE must not import {dll}!{sym}"
        );
    }
    let run = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run v01 ac pe");
    let _ = std::fs::remove_dir_all(&ac_store);
    assert_eq!(run.status.code(), Some(0), "v01 AC PE failed: {:?}", run.status);

    // 3) A2R
    let a2r_prod = compile_pure(AssemblyBackend::A2R, src, keep);
    let a2r_store = scratch("v01_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &a2r_store,
        "v01_a2r",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .expect("v01 a2r cold");
    let bdir = scratch("v01_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("v01_a2r.exe");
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
    let r_out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("v01 a2r run");
    let text = String::from_utf8_lossy(&r_out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&a2r_store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:0"), "V-01 A2R parity: {text}");

    eprintln!(
        "[fs_info_dl_tz_1243] V-01 std.tz AV+AC+A2R PASS pe_bytes={pe_len} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn fs_info_dl_tz_1243_v02_fsx_av_ac_pe_and_denial() {
    let t0 = Instant::now();
    let dir = scratch("v02_work");
    let f1 = dir.join("base.txt");
    let f2 = dir.join("hard.txt");
    let f3 = dir.join("watch_new.txt");
    std::fs::write(&f1, b"HELLO_MMAP_1243").unwrap();
    let dir_s = dir.to_string_lossy().replace('\\', "/");
    let f1_s = f1.to_string_lossy().replace('\\', "/");
    let f2_s = f2.to_string_lossy().replace('\\', "/");
    let f3_s = f3.to_string_lossy().replace('\\', "/");

    let src = format!(
        r#"
use std.file.write_text
use std.sysplat_win.pf_open
use std.sysplat_win.pf_close
use std.sysplat_win.OPEN_READ
use std.sysplat_win.OPEN_WRITE
use std.fsx.LSTAT_FILE
use std.fsx.hard_link
use std.fsx.lstat_kind
use std.fsx.set_readonly
use std.fsx.set_mtime_epoch_ms
use std.fsx.file_lock
use std.fsx.file_unlock
use std.fsx.mmap_open_ro
use std.fsx.mmap_len
use std.fsx.mmap_read_bytes
use std.fsx.mmap_close
use std.fsx.dir_watch_open
use std.fsx.dir_watch_poll
use std.fsx.dir_watch_close

fn main() int {{
    if (lstat_kind("{f1_s}") != LSTAT_FILE()) {{ return 1 }}
    if (hard_link("{f1_s}", "{f2_s}") != 0) {{ return 2 }}
    if (lstat_kind("{f2_s}") != LSTAT_FILE()) {{ return 3 }}
    if (set_mtime_epoch_ms("{f1_s}", 0, 400) != 0) {{ return 4 }}
    if (set_readonly("{f1_s}", true) != 0) {{ return 5 }}
    if (set_readonly("{f1_s}", false) != 0) {{ return 6 }}

    let fh1 = pf_open("{f1_s}", OPEN_READ() + OPEN_WRITE())
    if (fh1 <= 0) {{ return 7 }}
    let fh2 = pf_open("{f1_s}", OPEN_READ() + OPEN_WRITE())
    if (fh2 <= 0) {{ return 8 }}
    if (file_lock(fh1, true, true) != 0) {{ return 9 }}
    if (file_lock(fh2, true, true) >= 0) {{ return 10 }}
    if (file_unlock(fh1) != 0) {{ return 11 }}
    if (file_lock(fh2, true, true) != 0) {{ return 12 }}
    let _u2 = file_unlock(fh2)
    let _c1 = pf_close(fh1)
    let _c2 = pf_close(fh2)

    let mh = mmap_open_ro("{f1_s}", 65536)
    if (mh <= 0) {{ return 13 }}
    if (mmap_len(mh) != 15) {{ return 14 }}
    var bs = List<int>.new()
    if (mmap_read_bytes(mh, 0, 15, bs) != 15) {{ return 15 }}
    if (bs.get(0) != 72 || bs.get(14) != 51) {{ return 16 }}
    if (mmap_close(mh) != 0) {{ return 17 }}

    let wh = dir_watch_open("{dir_s}")
    if (wh <= 0) {{ return 18 }}
    let _wt = write_text("{f3_s}", "ev")
    let ev = dir_watch_poll(wh)
    if (ev.len() == 0) {{ return 19 }}
    if (dir_watch_close(wh) != 0) {{ return 20 }}
    return 0
}}
"#
    );
    let keep = &[
        "syscommon",
        "sysplat_win",
        "bytes",
        "conv",
        "text",
        "datetime",
        "time",
        "file",
        "sysplat_fsx",
        "fsx",
    ];
    let full = sysx_grants(true, false, false);
    let av_rc = run_av_sys("v02_av", &src, keep, &full).expect("v02 AV");
    assert_eq!(av_rc, 0, "v02 AV returned {av_rc}");

    // Denial without platform.file.advanced
    let no_adv = sysx_grants(false, false, false);
    assert!(
        run_av_sys("v02_no_adv", &src, keep, &no_adv).is_err(),
        "missing platform.file.advanced must deny"
    );

    // AC PE
    let _ = std::fs::remove_file(&f2);
    let _ = std::fs::remove_file(&f3);
    let ac_prod = compile_sys(AssemblyBackend::Ac, &src, keep);
    let ac_store = scratch("v02_ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_checked_with_capabilities(
            &ac_prod.compiled.checked,
            "main",
            &ac_store,
            None,
            None,
            1243,
            &full,
        )
        .expect("v02 ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read v02 pe");
    let pe_len = pe_bytes.len();
    let _ = audit_ordinary_sysx_dl_pe_imports(&pe_bytes).expect("sysx PE audit");
    let run = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run v02 ac pe");
    let _ = std::fs::remove_dir_all(&ac_store);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(0), "v02 AC PE failed: {:?}", run.status);

    eprintln!(
        "[fs_info_dl_tz_1243] V-02 std.fsx AV+denial+AC PE PASS pe_bytes={pe_len} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn fs_info_dl_tz_1243_v03_info_and_dl_av_ac_pe_and_denials() {
    let t0 = Instant::now();
    let src = r#"
use std.info.sys_os_name
use std.info.sys_arch_name
use std.info.sys_hostname
use std.info.current_exe_path
use std.info.env_list_keys
use std.info.sys_cpu_count
use std.info.sys_page_size
use std.info.sys_local_tz_offset_sec
use std.dl.dl_open_lib
use std.dl.dl_find_sym
use std.dl.dl_call_0
use std.dl.dl_close_lib

fn main() int {
    if (sys_os_name() != "windows") { return 1 }
    if (sys_arch_name().len() == 0) { return 2 }
    if (sys_hostname().len() == 0) { return 3 }
    if (current_exe_path().len() == 0) { return 4 }
    if (env_list_keys().len() == 0) { return 5 }
    if (sys_cpu_count() < 1) { return 6 }
    if (sys_page_size() < 4096) { return 7 }
    let off = sys_local_tz_offset_sec()
    if (off < -86400 || off > 86400) { return 8 }

    let dh = dl_open_lib("kernel32.dll")
    if (dh <= 0) { return 9 }
    let sh = dl_find_sym(dh, "GetCurrentProcessId")
    if (sh <= 0) { return 10 }
    let pid = dl_call_0(sh)
    if (pid <= 0) { return 11 }
    if (dl_close_lib(dh) != 0) { return 12 }
    return 0
}
"#;
    let keep = &[
        "syscommon",
        "bytes",
        "conv",
        "text",
        "sysplat_info",
        "info",
        "sysplat_dl",
        "dl",
    ];
    let full = sysx_grants(false, true, true);
    let av_rc = run_av_sys("v03_av", src, keep, &full).expect("v03 AV");
    assert_eq!(av_rc, 0, "v03 AV returned {av_rc}");

    // Denials
    let no_dl = sysx_grants(false, true, false);
    assert!(
        run_av_sys("v03_no_dl", src, keep, &no_dl).is_err(),
        "missing platform.dl must deny"
    );
    let no_info = sysx_grants(false, false, true);
    assert!(
        run_av_sys("v03_no_info", src, keep, &no_info).is_err(),
        "missing platform.sys.info must deny"
    );

    // AC PE
    let ac_prod = compile_sys(AssemblyBackend::Ac, src, keep);
    let ac_store = scratch("v03_ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_checked_with_capabilities(
            &ac_prod.compiled.checked,
            "main",
            &ac_store,
            None,
            None,
            1243,
            &full,
        )
        .expect("v03 ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read v03 pe");
    let pe_len = pe_bytes.len();
    let _ = audit_ordinary_sysx_dl_pe_imports(&pe_bytes).expect("sysx_dl PE audit");
    let run = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run v03 ac pe");
    let _ = std::fs::remove_dir_all(&ac_store);
    assert_eq!(run.status.code(), Some(0), "v03 AC PE failed: {:?}", run.status);

    eprintln!(
        "[fs_info_dl_tz_1243] V-03 std.info + std.dl AV+denials+AC PE PASS pe_bytes={pe_len} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
