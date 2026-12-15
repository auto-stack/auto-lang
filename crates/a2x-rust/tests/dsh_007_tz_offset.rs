//! Regression test for PLAN-007 (`vendor/cosmokit/src/time.ts`):
//! verifies `a2x_sys_info_i32(2)` returns the real OS local UTC offset in seconds
//! (rather than the former `2 => 0` stub) and pairs with `clock_unix_ms()` / `clock_hi()`.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;
use std::process::Command;

#[test]
fn sys_info_i32_local_tz_offset_and_unix_ms_clock() {
    let src = r#"
fn join_ms(hi int, lo int) i64 {
    var hi64 i64 = hi.to(i64)
    var lo64 i64 = lo.to(i64)
    if lo64 < 0i64 {
        lo64 = lo64 + 4294967296i64
    }
    return hi64 * 4294967296i64 + lo64
}

fn main() int {
    var cpus int = sys_info_i32(0)
    var page int = sys_info_i32(1)
    var tz_sec int = sys_info_i32(2)
    var lo int = clock_unix_ms()
    var hi int = clock_hi()
    var ms i64 = join_ms(hi, lo)
    var sec int = (ms / 1000i64).to(int)
    print(cpus.to(Str) + "|" + page.to(Str) + "|" + tz_sec.to(Str) + "|" + sec.to(Str))
    0
}
"#;
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = compile_language_source(src, "dsh_007_tz.at", &caps)
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").expect("lower");
    let cfg = canonical_execution_config("dsh_007_tz", 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("dsh_007_tz_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fs.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let exe = dir.join(if cfg!(windows) { "prog.exe" } else { "prog" });
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(dir.join("main.rs"));
    let build = ace_core::link::run_contained_output(&mut compiler).expect("invoke rustc");
    assert!(
        build.status.success(),
        "rustc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr),
    );
    let out = Command::new(&exe).output().expect("run compiled binary");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "binary failed: {}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first_line = stdout.lines().next().expect("output line").trim();
    let parts: Vec<&str> = first_line.split('|').collect();
    assert_eq!(parts.len(), 4, "unexpected output: {first_line}");
    let cpus: i32 = parts[0].parse().unwrap();
    let page: i32 = parts[1].parse().unwrap();
    let tz_sec: i32 = parts[2].parse().unwrap();
    let unix_sec: i64 = parts[3].parse().unwrap();
    assert!(cpus >= 1, "cpus={cpus}");
    assert_eq!(page, 4096);
    assert!((-50400..=50400).contains(&tz_sec), "tz_sec={tz_sec}");
    assert!(unix_sec > 1_700_000_000, "unix_sec={unix_sec}");

    #[cfg(windows)]
    {
        #[repr(C)]
        struct TzInfo {
            bias: i32,
            std_name: [u16; 32],
            std_date: [u16; 8],
            std_bias: i32,
            dst_name: [u16; 32],
            dst_date: [u16; 8],
            dst_bias: i32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTimeZoneInformation(lp_tzi: *mut TzInfo) -> u32;
        }
        unsafe {
            let mut tzi = core::mem::zeroed::<TzInfo>();
            let mode = GetTimeZoneInformation(&mut tzi);
            if mode != u32::MAX {
                let extra = if mode == 2 { tzi.dst_bias } else { tzi.std_bias };
                let expected = -(tzi.bias + extra) * 60;
                assert_eq!(tz_sec, expected);
            }
        }
    }
}
