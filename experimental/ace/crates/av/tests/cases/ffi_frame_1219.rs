//! PLAN-1219 T-02/T-05: L0 `std.ffi_frame` pure-Auto boundary & normalization
//! tests across AV and native AC PE (zero extra OS imports).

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
        .join(format!("../../target/ffi1219/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_ffi_frame_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || matches!(m.id.as_str(), "bytes" | "ffi_frame"));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

const FFI_FRAME_TEST_SRC: &str = r#"
use std.ffi_frame.FFI_OK
use std.ffi_frame.FFI_ERR_NULL_PTR
use std.ffi_frame.FFI_ERR_INVALID_LEN
use std.ffi_frame.FFI_ERR_OUT_OF_BOUNDS
use std.ffi_frame.FFI_ERR_STALE_HANDLE
use std.ffi_frame.FFI_ERR_NUL_IN_PATH
use std.ffi_frame.FFI_ERR_IO
use std.ffi_frame.FFI_ERR_PATH_TOO_LONG
use std.ffi_frame.FFI_ERR_TIMEOUT
use std.ffi_frame.cview_new
use std.ffi_frame.cview_validate
use std.ffi_frame.cview_is_empty
use std.ffi_frame.cview_subslice
use std.ffi_frame.cmutview_new
use std.ffi_frame.cmutview_validate
use std.ffi_frame.cmutview_check_write
use std.ffi_frame.cmutview_advance
use std.ffi_frame.cresult_ok
use std.ffi_frame.cresult_err
use std.ffi_frame.cresult_is_ok
use std.ffi_frame.cresult_unwrap_or
use std.ffi_frame.handle_new
use std.ffi_frame.handle_is_live
use std.ffi_frame.handle_check
use std.ffi_frame.handle_close_status
use std.ffi_frame.handle_mark_closed
use std.ffi_frame.ffi_check_cstr_path
use std.ffi_frame.ffi_normalize_posix_errno
use std.ffi_frame.ffi_normalize_win32_error

fn main() int {
    // 1. CView valid, empty, null, negative, out-of-bounds, subslice
    let v = cview_new(10, 8, 16)
    if (cview_validate(v) != FFI_OK()) { return 1 }
    if (cview_is_empty(v)) { return 2 }
    let v_empty = cview_new(0, 0, 0)
    if (cview_validate(v_empty) != FFI_OK() || !cview_is_empty(v_empty)) { return 3 }
    let v_null = cview_new(0, 4, 8)
    if (cview_validate(v_null) != FFI_ERR_NULL_PTR()) { return 4 }
    let v_neg = cview_new(1, -1, 8)
    if (cview_validate(v_neg) != FFI_ERR_INVALID_LEN()) { return 5 }
    let v_oob = cview_new(1, 9, 8)
    if (cview_validate(v_oob) != FFI_ERR_OUT_OF_BOUNDS()) { return 6 }
    let sub_ok = cview_subslice(v, 2, 4)
    if (cview_validate(sub_ok) != FFI_OK() || sub_ok.off != 2 || sub_ok.len != 4) { return 7 }
    let sub_bad = cview_subslice(v, 5, 4)
    if (cview_validate(sub_bad) == FFI_OK()) { return 8 }

    // 2. CMutView writable, readonly, check_write, advance
    let mv = cmutview_new(20, 16, true)
    if (cmutview_validate(mv) != FFI_OK()) { return 9 }
    if (cmutview_check_write(mv, 10) != FFI_OK()) { return 10 }
    if (cmutview_check_write(mv, 17) != FFI_ERR_OUT_OF_BOUNDS()) { return 11 }
    let mv2 = cmutview_advance(mv, 10)
    if (cmutview_validate(mv2) != FFI_OK() || mv2.off != 10 || mv2.len != 10) { return 12 }
    let mv_ro = cmutview_new(20, 16, false)
    if (cmutview_validate(mv_ro) != FFI_ERR_OUT_OF_BOUNDS()) { return 13 }

    // 3. CResult
    let r_ok = cresult_ok(42)
    let r_err = cresult_err(FFI_ERR_IO())
    if (!cresult_is_ok(r_ok) || cresult_unwrap_or(r_ok, -1) != 42) { return 14 }
    if (cresult_is_ok(r_err) || cresult_unwrap_or(r_err, 99) != 99) { return 15 }

    // 4. OpaqueHandle lifecycle
    let h = handle_new(7, 3, 1)
    if (!handle_is_live(h)) { return 16 }
    if (handle_check(h, 3, 1) != FFI_OK()) { return 17 }
    if (handle_check(h, 4, 1) != FFI_ERR_STALE_HANDLE()) { return 18 }
    if (handle_check(h, 3, 2) != FFI_ERR_STALE_HANDLE()) { return 19 }
    let h_closed = handle_mark_closed(h)
    if (handle_is_live(h_closed)) { return 20 }
    let cr = handle_close_status(h_closed, 3)
    if (cresult_is_ok(cr) || cr.status != FFI_ERR_STALE_HANDLE()) { return 21 }

    // 5. Bounded C-string path check (UTF-8, empty, embedded NUL, overlong)
    if (ffi_check_cstr_path("A中/f.txt", 64) != 10) { return 22 }
    if (ffi_check_cstr_path("", 64) != FFI_ERR_INVALID_LEN()) { return 23 }
    if (ffi_check_cstr_path("ab\0cd", 64) != FFI_ERR_NUL_IN_PATH()) { return 24 }
    if (ffi_check_cstr_path("abcdef", 6) != FFI_ERR_PATH_TOO_LONG()) { return 25 }

    // 6. POSIX errno & Win32 error normalization
    if (ffi_normalize_posix_errno(0) != FFI_OK()) { return 26 }
    if (ffi_normalize_posix_errno(2) != FFI_ERR_IO()) { return 27 }
    if (ffi_normalize_posix_errno(22) != FFI_ERR_NUL_IN_PATH()) { return 28 }
    if (ffi_normalize_posix_errno(36) != FFI_ERR_PATH_TOO_LONG()) { return 29 }
    if (ffi_normalize_posix_errno(110) != FFI_ERR_TIMEOUT()) { return 30 }
    if (ffi_normalize_win32_error(0) != FFI_OK()) { return 31 }
    if (ffi_normalize_win32_error(2) != FFI_ERR_IO()) { return 32 }
    if (ffi_normalize_win32_error(87) != FFI_ERR_NUL_IN_PATH()) { return 33 }
    if (ffi_normalize_win32_error(206) != FFI_ERR_PATH_TOO_LONG()) { return 34 }
    if (ffi_normalize_win32_error(1460) != FFI_ERR_TIMEOUT()) { return 35 }

    return 1219
}
"#;

#[test]
fn ffi_1219_v01_asm_ffi_frame_av_and_ac_pe() {
    let t0 = Instant::now();
    let av_prod = compile_ffi_frame_minimal(AssemblyBackend::Av, FFI_FRAME_TEST_SRC);
    let av_store = scratch("av");
    let av_target = PackageAvTarget::cold(&av_store, &av_prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 20_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let (av_out, _) = av_target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
            &mut pio,
        )
        .expect("av run");
    assert!(
        matches!(
            av_out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(1219),
                ..
            }
        ),
        "AV ffi_frame oracle: got {av_out:?}"
    );

    let ac_prod = compile_ffi_frame_minimal(AssemblyBackend::Ac, FFI_FRAME_TEST_SRC);
    let ac_store = scratch("ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, "ffi1219", 1219)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit (zero extra OS imports)");
    let run_out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    assert_eq!(
        run_out.status.code(),
        Some(1219),
        "AC PE exit code 1219; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[ffi_1219] V-01 AV + AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "ffi_1219_v01 exceeded 10s: {elapsed:.3}s");
}
