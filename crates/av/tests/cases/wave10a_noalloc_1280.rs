//! PLAN-1280 (Wave 10-A): MCU zero-heap subset (`std.mcu` + `std.noalloc`)
//! - `< 64 KiB` (`<= 65,536` bytes) scalar bare-metal PE gate via `MnDriver::build_checked`
//! - Six-backend conformance (AV / AC bare-metal PE <= 512 KiB / A2R / A2PY / A2C / A2TS)
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_a2x_ts::{JavaScriptTargetProvider, TypeScriptTargetProvider};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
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
use std::process::Command;

const MAX_MICRO_MCU_PE_BYTES: usize = 64 * 1024;
const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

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
    panic!("INFRA ERROR: node not found");
}

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wave10a_1280")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn verify_all_six_backends(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 20_000_000,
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

    // 2. AC bare-metal PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let ac_store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1280)
        .expect("ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let ac_run = Command::new(&linked.exe_path).output().unwrap();
    assert_eq!(ac_run.status.code(), Some(expected), "{tag} AC PE exit");
    assert!(
        pe_bytes.len() <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE {} > {}",
        pe_bytes.len(),
        MAX_BARE_METAL_PE_BYTES
    );
    eprintln!("[wave10a_noalloc_1280] {tag} AC PE_BYTES={}", pe_bytes.len());
    let _ = std::fs::remove_dir_all(&ac_store);

    // 3. A2R
    let r_store = scratch(&format!("{tag}_a2r_store"));
    let r_tgt = PackageA2xTarget::cold_aggregates(
        &r_store,
        tag,
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2r");
    let r_dir = scratch(&format!("{tag}_a2r_build"));
    for (p, b) in &r_tgt.current.files {
        let fp = r_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let r_exe = r_dir.join("app.exe");
    let mut compiler = Command::new("rustc");
    compiler
        .args(["--edition", "2021", "main.rs", "-o"])
        .arg(&r_exe)
        .current_dir(&r_dir);
    let rc = ace_core::link::run_contained_output(&mut compiler).unwrap();
    assert!(rc.status.success(), "rustc: {}", String::from_utf8_lossy(&rc.stderr));
    let r_out = Command::new(&r_exe).current_dir(&r_dir).output().unwrap();
    assert!(r_out.status.success());
    let r_stdout = String::from_utf8_lossy(&r_out.stdout);
    assert!(r_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2R: {r_stdout:?}");
    let _ = std::fs::remove_dir_all(&r_store);
    let _ = std::fs::remove_dir_all(&r_dir);

    // 4. A2PY
    let py_store = scratch(&format!("{tag}_a2py_store"));
    let py_tgt = PackageA2xTarget::cold_aggregates(
        &py_store,
        tag,
        "app",
        32 << 20,
        PythonTargetProvider,
        &av_prod,
    )
    .expect("a2py");
    let py_dir = scratch(&format!("{tag}_a2py_build"));
    for (p, b) in &py_tgt.current.files {
        let fp = py_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool =
        ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
    let py_run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).unwrap();
    assert_eq!(py_run.exit_code, Some(0), "python: {}", String::from_utf8_lossy(&py_run.stderr));
    let py_stdout = String::from_utf8_lossy(&py_run.stdout);
    assert!(py_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2PY: {py_stdout:?}");
    let _ = std::fs::remove_dir_all(&py_store);
    let _ = std::fs::remove_dir_all(&py_dir);

    // 5. A2C
    let c_store = scratch(&format!("{tag}_a2c_store"));
    let c_tgt = PackageA2xTarget::cold_aggregates(
        &c_store,
        tag,
        "app",
        32 << 20,
        CTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2c");
    let c_dir = scratch(&format!("{tag}_a2c_build"));
    for (p, b) in &c_tgt.current.files {
        std::fs::write(c_dir.join(p), b).unwrap();
    }
    std::fs::write(c_dir.join("manifest.json"), &c_tgt.current.manifest).unwrap();
    let c_exe = c_dir.join("app_c.exe");
    ace_a2x_worker::crun::compile_c_fileset(&c_dir, &c_exe).expect("a2c cl");
    let c_out = Command::new(&c_exe).current_dir(&c_dir).output().unwrap();
    assert!(
        c_out.status.success(),
        "{tag} A2C exit={:?} stdout={:?} stderr={:?}",
        c_out.status.code(),
        String::from_utf8_lossy(&c_out.stdout),
        String::from_utf8_lossy(&c_out.stderr)
    );
    let c_stdout = String::from_utf8_lossy(&c_out.stdout);
    assert!(c_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2C: {c_stdout:?}");
    let _ = std::fs::remove_dir_all(&c_store);
    let _ = std::fs::remove_dir_all(&c_dir);

    // 6. A2TS
    let ts_store = scratch(&format!("{tag}_ts_store"));
    let ts_tgt = PackageA2xTarget::cold_aggregates(
        &ts_store,
        tag,
        "app",
        32 << 20,
        TypeScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts");
    let ts_dir = scratch(&format!("{tag}_ts_build"));
    for (p, b) in &ts_tgt.current.files {
        let fp = ts_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let _ = std::fs::remove_dir_all(&ts_store);
    let _ = std::fs::remove_dir_all(&ts_dir);

    let js_store = scratch(&format!("{tag}_js_store"));
    let js_tgt = PackageA2xTarget::cold_aggregates(
        &js_store,
        tag,
        "app",
        32 << 20,
        JavaScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts js");
    let js_dir = scratch(&format!("{tag}_js_build"));
    for (p, b) in &js_tgt.current.files {
        std::fs::write(js_dir.join(p), b).unwrap();
    }
    let js_out = Command::new(find_node())
        .arg("a2x_main.mjs")
        .current_dir(&js_dir)
        .output()
        .unwrap();
    assert!(js_out.status.success(), "node: {}", String::from_utf8_lossy(&js_out.stderr));
    let js_stdout = String::from_utf8_lossy(&js_out.stdout);
    assert!(js_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2TS: {js_stdout:?}");
    let _ = std::fs::remove_dir_all(&js_store);
    let _ = std::fs::remove_dir_all(&js_dir);
}

const MCU_SCALAR_SRC: &str = r#"
use std.mcu.MCU_OK
use std.mcu.MCU_ERR_FULL
use std.mcu.MCU_ERR_EMPTY
use std.mcu.MCU_ERR_DOUBLE_FREE
use std.mcu.mcu_mask_alloc
use std.mcu.mcu_mask_set
use std.mcu.mcu_mask_free
use std.mcu.mcu_mask_is_set
use std.mcu.mcu_mask_used
use std.mcu.mcu_mask_free_count
use std.mcu.mcu_ring_init
use std.mcu.mcu_ring_len
use std.mcu.mcu_ring_tail_slot
use std.mcu.mcu_ring_push
use std.mcu.mcu_ring_pop
use std.mcu.mcu_pack_u8x2
use std.mcu.mcu_unpack_u8
use std.mcu.mcu_sat_add
use std.mcu.mcu_sat_sub
use std.mcu.mcu_clamp
use std.mcu.mcu_crc8_step

fn main() int {
    var mask = 0
    let s0 = mcu_mask_alloc(mask, 4)
    if (s0 != 0) { return 1 }
    mask = mcu_mask_set(mask, s0)
    let s1 = mcu_mask_alloc(mask, 4)
    if (s1 != 1) { return 2 }
    mask = mcu_mask_set(mask, s1)
    if (!mcu_mask_is_set(mask, 1) || mcu_mask_used(mask, 4) != 2 || mcu_mask_free_count(mask, 4) != 2) {
        return 3
    }
    mask = mcu_mask_free(mask, 0)
    if (mcu_mask_free(mask, 0) != MCU_ERR_DOUBLE_FREE()) { return 4 }
    if (mcu_mask_alloc(mask, 4) != 0) { return 5 }

    var st = mcu_ring_init()
    if (mcu_ring_pop(st, 4) != MCU_ERR_EMPTY()) { return 6 }
    if (mcu_ring_tail_slot(st, 4) != 0) { return 7 }
    st = mcu_ring_push(st, 4)
    st = mcu_ring_push(st, 4)
    if (mcu_ring_len(st) != 2 || mcu_ring_tail_slot(st, 4) != 2) { return 8 }
    st = mcu_ring_pop(st, 4)
    if (mcu_ring_len(st) != 1 || mcu_ring_tail_slot(st, 4) != 2) { return 9 }
    st = mcu_ring_push(st, 4)
    st = mcu_ring_push(st, 4)
    st = mcu_ring_push(st, 4)
    if (mcu_ring_push(st, 4) != MCU_ERR_FULL()) { return 10 }

    let w = mcu_pack_u8x2(0xab, 0xcd)
    if (mcu_unpack_u8(w, 0) != 0xab || mcu_unpack_u8(w, 1) != 0xcd) { return 11 }
    if (mcu_sat_add(90, 50, 100) != 100 || mcu_sat_sub(10, 25, 0) != 0 || mcu_clamp(150, 0, 100) != 100) {
        return 12
    }
    var crc = 0
    crc = mcu_crc8_step(crc, 0x31)
    crc = mcu_crc8_step(crc, 0x32)
    if (crc < 0 || crc > 255 || MCU_OK() != 0) { return 13 }
    return 1280 % 200
}
"#;

#[test]
fn wave10a_1280_mcu_micro_pe_under_64kib() {
    let prod = compile_pure(AssemblyBackend::Ac, MCU_SCALAR_SRC, &["mcu"]);
    let dir = scratch("mcu_scalar_micro_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked(&prod.compiled.checked, "d_main", &dir, None, None, 1280)
        .expect("mn build_checked");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "micro MCU PE must not import {dll}!{sym}"
        );
    }
    let out = Command::new(&built.exe_path).output().expect("run mcu micro pe");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(80), "mcu micro pe exit");
    assert!(
        pe_len <= MAX_MICRO_MCU_PE_BYTES,
        "std.mcu micro PE {pe_len} > {MAX_MICRO_MCU_PE_BYTES} (64 KiB)"
    );
    eprintln!(
        "[wave10a_noalloc_1280] mcu_scalar_micro_pe AC PE_BYTES={pe_len} (<= {MAX_MICRO_MCU_PE_BYTES}) PASS"
    );
}

#[test]
fn wave10a_1280_mcu_and_noalloc_six_backends() {
    verify_all_six_backends("wave10a_mcu", MCU_SCALAR_SRC, &["mcu"], 80);

    let noalloc_src = r#"
use std.noalloc.NOALLOC_ERR_FULL
use std.noalloc.NOALLOC_ERR_EMPTY
use std.noalloc.NOALLOC_ERR_BOUNDS
use std.noalloc.NOALLOC_ERR_DOUBLE_FREE
use std.noalloc.fvec_new
use std.noalloc.fvec_cap
use std.noalloc.fvec_len
use std.noalloc.fvec_push
use std.noalloc.fvec_pop
use std.noalloc.fvec_get
use std.noalloc.fvec_swap_remove
use std.noalloc.fring_new
use std.noalloc.fring_len
use std.noalloc.fring_push
use std.noalloc.fring_push_overwrite
use std.noalloc.fring_pop
use std.noalloc.fstr_new
use std.noalloc.fstr_len
use std.noalloc.fstr_append_str
use std.noalloc.fstr_eq_str
use std.noalloc.fstr_to_str
use std.noalloc.spool_new
use std.noalloc.spool_used
use std.noalloc.spool_free_count
use std.noalloc.spool_alloc
use std.noalloc.spool_free
use std.noalloc.spool_write
use std.noalloc.spool_read

fn main() int {
    var out = List<int>.new()

    // 1. FixedVec: zero-growth backing slab
    var fv = fvec_new(3)
    let fv_backing = fv.len()
    if (fvec_cap(fv) != 3 || fvec_push(fv, 10) != 0 || fvec_push(fv, 20) != 0 || fvec_push(fv, 30) != 0) {
        return 1
    }
    if (fvec_push(fv, 40) != NOALLOC_ERR_FULL() || fv.len() != fv_backing) { return 2 }
    if (fvec_swap_remove(fv, 0, out) != 0 || out.get(0) != 10 || fvec_len(fv) != 2) { return 3 }
    if (fvec_get(fv, 0, out) != 0 || out.get(0) != 30) { return 4 }
    if (fvec_pop(fv, out) != 0 || out.get(0) != 20) { return 5 }
    if (fvec_pop(fv, out) != 0 || fvec_pop(fv, out) != NOALLOC_ERR_EMPTY()) { return 6 }
    if (fv.len() != fv_backing) { return 7 }

    // 2. FixedRing: bounded FIFO + overwrite
    var fr = fring_new(3)
    let fr_backing = fr.len()
    if (fring_push(fr, 1) != 0 || fring_push(fr, 2) != 0 || fring_push(fr, 3) != 0) { return 8 }
    if (fring_push(fr, 4) != NOALLOC_ERR_FULL()) { return 9 }
    if (fring_push_overwrite(fr, 4) != 0 || fring_len(fr) != 3) { return 10 }
    if (fring_pop(fr, out) != 0 || out.get(0) != 2) { return 11 }
    if (fr.len() != fr_backing) { return 12 }

    // 3. FixedStr: atomic UTF-8 append + exact equality
    var fs = fstr_new(8)
    let fs_backing = fs.len()
    if (fstr_append_str(fs, "auto") != 0 || fstr_append_str(fs, "-mcu") != 0) { return 13 }
    if (fstr_append_str(fs, "!") != NOALLOC_ERR_FULL() || fstr_len(fs) != 8) { return 14 }
    if (!fstr_eq_str(fs, "auto-mcu") || fstr_to_str(fs) != "auto-mcu") { return 15 }
    if (fs.len() != fs_backing) { return 16 }

    // 4. StaticPool: slot alloc/write/read/free + double-free detection
    var sp = spool_new(2, 4)
    let sp_backing = sp.len()
    let a0 = spool_alloc(sp)
    let a1 = spool_alloc(sp)
    if (a0 != 0 || a1 != 1 || spool_alloc(sp) != NOALLOC_ERR_FULL()) { return 17 }
    if (spool_used(sp) != 2 || spool_free_count(sp) != 0) { return 18 }
    if (spool_write(sp, a1, 3, 9876) != 0 || spool_read(sp, a1, 3, out) != 0 || out.get(0) != 9876) {
        return 19
    }
    if (spool_write(sp, a1, 4, 1) != NOALLOC_ERR_BOUNDS()) { return 20 }
    if (spool_free(sp, a0) != 0 || spool_free(sp, a0) != NOALLOC_ERR_DOUBLE_FREE()) { return 21 }
    if (spool_alloc(sp) != 0 || sp.len() != sp_backing) { return 22 }

    return 1280
}
"#;
    verify_all_six_backends("wave10a_noalloc", noalloc_src, &["bytes", "noalloc"], 1280);
}
