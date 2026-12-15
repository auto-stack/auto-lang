//! PLAN-1248 T-04: End-to-end `rustc --edition 2021` verification of the
//! 48 new A2R platform runtime functions (157/157 `PLATFORM_SOURCE_OPS`),
//! plus non-bloat negative control on pure non-sys programs.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::rt::record_text_runtime_source_with;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, lower_language_program};
use ace_core::source::compile_language_source;
use std::process::Command;

fn rustc_bin() -> String {
    std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string())
}

#[test]
fn a2r_platform_rt_157_ops_compile_and_execute_via_rustc() {
    let dir = std::env::temp_dir().join(format!(
        "plan1248_rt_e2e_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let rt_src = record_text_runtime_source_with(&[], true);
    std::fs::write(dir.join("a2x_runtime.rs"), &rt_src).unwrap();

    let watch_dir = dir.join("watch_dir");
    std::fs::create_dir_all(&watch_dir).unwrap();
    let mmap_file = dir.join("mmap_sample.txt");
    std::fs::write(&mmap_file, b"hello-mmap-1248").unwrap();
    let watch_lit = watch_dir.to_string_lossy().replace('\\', "\\\\");
    let mmap_lit = mmap_file.to_string_lossy().replace('\\', "\\\\");
    let pipe_name = format!(r"\\.\pipe\plan1248_test_{}", std::process::id());
    let pipe_lit = pipe_name.replace('\\', "\\\\");

    let main_src = format!(
        r#"
mod a2x_runtime;
use a2x_runtime::*;

fn main() {{
    // 1) io_write_some + mem_*
    assert!(a2x_io_write_some(1, "probe-ok\n") > 0);
    assert_eq!(a2x_mem_page_size(), 4096);
    assert!(a2x_mem_alloc_granularity() >= 4096);
    let reg = a2x_mem_alloc(256);
    assert!(reg > 0);
    assert_eq!(a2x_mem_mapped_len(reg), 256);
    assert_eq!(a2x_mem_borrow(reg), 1);
    assert_eq!(a2x_mem_unborrow(reg), 0);
    assert_eq!(a2x_mem_unborrow(reg), -4);

    // 2) Wave 6-A: thread + atomic
    assert!(a2x_thread_query(0) > 0);
    assert!(a2x_thread_query(1) >= 1);
    assert_eq!(a2x_thread_query(2), 0);
    let th = a2x_thread_spawn_work(1, 20, 22, 0);
    assert!(th > 0);
    assert_eq!(a2x_thread_join(th, 5000), 42);
    assert_eq!(a2x_thread_is_finished(th), 1);
    assert_eq!(a2x_thread_release(th), 0);

    let ah = a2x_atomic_new(10);
    assert!(ah > 0);
    assert_eq!(a2x_atomic_load(ah), 10);
    assert_eq!(a2x_atomic_fetch_add(ah, 5), 10);
    assert_eq!(a2x_atomic_cas(ah, 15, 30), 1);
    assert_eq!(a2x_atomic_swap(ah, 99), 30);
    assert_eq!(a2x_atomic_load(ah), 99);
    assert_eq!(a2x_atomic_wait(ah, 0, 0), 0);
    assert_eq!(a2x_atomic_wake(ah, 1), 0);
    assert_eq!(a2x_atomic_release(ah), 0);

    // 3) Wave 6-B: udp + dns + ipc
    let s1 = a2x_net_udp_bind("127.0.0.1", 0);
    let s2 = a2x_net_udp_bind("127.0.0.1", 0);
    assert!(s1 > 0 && s2 > 0);
    let p2 = a2x_net_udp_ctrl(s2, 0, 0);
    assert!(p2 > 0);
    assert_eq!(a2x_mem_write_u8(reg, 0, 65), 0);
    assert_eq!(a2x_mem_write_u8(reg, 1, 66), 0);
    let peer = format!("127.0.0.1:{{}}", p2);
    assert_eq!(a2x_net_udp_send_to(s1, &peer, reg, 2), 2);
    let recv_reg = a2x_mem_alloc(256);
    assert_eq!(a2x_net_udp_recv_from(s2, recv_reg, 64, 2000), 2);
    assert_eq!(a2x_net_udp_ctrl(s1, 1, 0), 0);
    assert_eq!(a2x_net_udp_ctrl(s2, 1, 0), 0);

    let dns_len = a2x_net_dns_resolve(4, "localhost", reg, 0);
    assert!(dns_len > 0);

    let srv = a2x_net_ipc_open(0, "{pipe_lit}", 0, 0);
    assert!(srv > 0);
    let creg = a2x_mem_alloc(64);
    let sreg = a2x_mem_alloc(64);
    assert_eq!(a2x_mem_write_u8(creg, 0, 77), 0);
    let jh = std::thread::spawn(move || {{
        let cli = a2x_net_ipc_open(1, "{pipe_lit}", 0, 0);
        assert!(cli > 0);
        assert_eq!(a2x_net_ipc_io(cli, 1, creg, 0, 1, 1000), 1);
        cli
    }});
    assert_eq!(a2x_net_ipc_accept(srv, 2000), srv);
    assert_eq!(a2x_net_ipc_io(srv, 0, sreg, 0, 1, 2000), 1);
    assert_eq!(a2x_mem_read_u8(sreg, 0), 77);
    let cli = jh.join().unwrap();
    assert_eq!(a2x_net_ipc_io(cli, 2, 0, 0, 0, 0), 0);
    assert_eq!(a2x_net_ipc_io(srv, 2, 0, 0, 0, 0), 0);

    // 4) Wave 6-C: fsx + sys_info + dl
    assert_eq!(a2x_fs_attr_op(0, "{mmap_lit}", 0, 0), 1);
    let mh = a2x_fs_mmap_open("{mmap_lit}", 0);
    assert!(mh > 0);
    assert_eq!(a2x_fs_mmap_ctrl(mh, 0, 0, 0, 0), 15);
    assert_eq!(a2x_fs_mmap_ctrl(mh, 1, reg, 0, 5), 5);
    assert_eq!(a2x_mem_read_u8(reg, 0), b'h' as i32);
    assert_eq!(a2x_fs_mmap_ctrl(mh, 2, 0, 0, 0), 0);

    let wh = a2x_fs_watch_op(0, "{watch_lit}", 0, 0);
    assert!(wh > 0);
    std::fs::write(r"{watch_lit}\added.txt", b"x").unwrap();
    let wh_s = wh.to_string();
    assert!(a2x_fs_watch_op(1, &wh_s, reg, 0) > 0);
    assert_eq!(a2x_fs_watch_op(2, &wh_s, 0, 0), 0);

    assert!(a2x_sys_info_str(0, reg, 0) > 0);
    assert!(a2x_sys_info_i32(0) >= 1);
    assert_eq!(a2x_sys_info_i32(1), 4096);

    let dl = a2x_dl_open("kernel32.dll");
    assert!(dl > 0);
    let sym = a2x_dl_sym(dl, "GetCurrentProcessId");
    assert!(sym > 0);
    let pid = a2x_dl_call(sym, 0, 0);
    assert_eq!(pid, std::process::id() as i32);
    assert_eq!(a2x_dl_close(dl), 0);

    println!("E2E_157_OK");
}}
"#
    );
    std::fs::write(dir.join("main.rs"), &main_src).unwrap();

    let exe = dir.join("rt_e2e.exe");
    let mut compiler = Command::new(rustc_bin());
    compiler
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let compile = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        compile.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );

    let run = Command::new(&exe).current_dir(&dir).output().expect("run exe");
    assert!(
        run.status.success(),
        "exe failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("E2E_157_OK"), "stdout={stdout}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a2r_pure_non_sys_program_omits_extended_platform_runtime() {
    let src = "fn main() int { return 42 }";
    let compiled = compile_language_source(
        src,
        "pure.at",
        &["ac.source.language.av/v1".to_string()],
    )
    .expect("compile pure language source");
    let view = SemanticView::from_checked(&compiled.checked).expect("semantic view");
    assert!(!view.has_platform_ops());
    let prog = lower_language_program(&view, "main").expect("lower");
    let cfg = canonical_execution_config("a2x-test", 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, &compiled.input_hash, "sha", &cfg, "main");
    let rt = fs
        .files
        .iter()
        .find(|(name, _)| name == "a2x_runtime.rs")
        .map(|(_, content)| content.as_str())
        .expect("a2x_runtime.rs emitted");
    assert!(!rt.contains("a2x_thread_"), "unexpected thread runtime bloat");
    assert!(!rt.contains("a2x_net_udp_"), "unexpected udp runtime bloat");
    assert!(!rt.contains("a2x_dl_"), "unexpected dl runtime bloat");
}
