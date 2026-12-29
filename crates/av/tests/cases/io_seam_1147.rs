//! PLAN-1147 T-01 platform-seam probes (evidence, not implementation).
//!
//! Each leg drives the SAME Auto source through the formal package entry
//! (`assemble_stdlib_sys_inputs` + `compile_assembled_aggregates_inputs`) on
//! AV (real `Win32PlatformIo`), AC (ordinary project lane: `MnDriver::
//! build_checked` + run exe), A2R (real `rustc`) and A2PY (real Python), and
//! records the stage each backend actually reaches with hand-set oracles:
//!   * file open/write/flush/close/reopen/read/close round trip,
//!   * the per-run 1 MiB file byte cap (write side + read side),
//!   * replace semantics (unconditional overwrite) and exclusive create,
//!   * TCP region write/read/close (packages face vs the console lane).
//!
//! A leg whose outcome on this tree is a REJECTION asserts that rejection
//! text, so the evidence is permanent and the suite stays deterministic.
//! The `rustc`/Python legs sit behind `test-toolchain` like their neighbours
//! and skip (named) when the tool is absent. Console-lane controls are
//! LABELLED as such: they use a different source profile and are not the
//! formal package entry.
//!
//! ## Static finding — buffer/view stage (no test: nothing to run)
//!
//! No language-level owned buffer or borrowed view type exists on this tree.
//! A "region" is a plain `int` ledger handle (`mem_alloc`/`mem_write_u8`/
//! `mem_read_u8`); `std.bytes` is `List<int>` + `Str` only
//! (`stdlib/ace/asm/bytes.at`). The only in-place "view" mechanism is the
//! 972 view-discipline: a `List<int>` PARAMETER carries mutations back to
//! the caller (`stdlib/ace/sys/file.at:101-106` `read_all_bytes(h, acc)`),
//! and the A2PY port table types the region offset of `file.read_some` as
//! `ParamDirection::View` over an `int`
//! (`experimental/ace/crates/a2x-python/src/ports.rs:354-394`). Neither
//! carries an owner, a bounds pair, or a lifetime: an `int` region id can be
//! passed to any op on any origin and is only checked at run time
//! (`ERR_WRONG_ORIGIN` / `ERR_INVALID_BOUNDS`).
//!
//! ## Entry facts observed while writing these probes
//!
//!   * The PUBLIC `std.file` face has no open/read-some/write-some; the
//!     stage-wise round trip is spelled through the assembled sys module
//!     `std.sysplat_win.pf_*` — the exact ops `std.file` binds internally.
//!   * This package face has no conditional `for` (`[source.syntax] expected
//!     `in` after the `for` binding, found `<``); counted loops use the
//!     stdlib's own 8-way unrolled tail recursion. That idiom cannot fill a
//!     64 KiB region: depth 8192 hits AV `Resource { kind: Frames, "platform
//!     call exceeds call depth" }` (max_frames = 1024), a Rust stack overflow
//!     on A2R (exit 0xC00000FD) and `RecursionError` on A2PY. The cap probe
//!     therefore writes from a region whose first 8 bytes are set.
//!   * A `let`-bound `Str` LOCAL passed as a call argument is moved on AV
//!     (`mir.use-after-move: read of moved slot (call argument)`), while the
//!     same source runs on A2R/A2PY. Probes therefore repeat path literals.
//!   * There is no `std.net` module in the sys package set
//!     (`[source.module-missing] unknown module `std.net``); raw
//!     `net_tcp_*` names are the only TCP spelling. They DO assemble and
//!     compile on the packages face for all four backends, so the per-backend
//!     TCP outcome is a run / build / lower-stage fact.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn sys_grants() -> Vec<String> {
    vec![
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.stdin".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
        "platform.file".into(),
        "platform.file.path".into(),
        "platform.env".into(),
        "platform.clock".into(),
        "platform.entropy".into(),
        "platform.process".into(),
    ]
}

fn net_grants() -> Vec<String> {
    vec![
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
        "platform.mem".into(),
        "platform.io.write".into(),
        "platform.clock".into(),
    ]
}

// PLAN-1147 T-03: a pid-less scratch directory (recreated at every test
// entry). The directory path is part of the Auto source text of the file
// legs, so a stable path keeps the source — and with it the A2X store
// identity — identical between runs.
fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/io1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn host_write(path: &Path, len: usize) {
    let buf: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
    std::fs::write(path, buf).unwrap();
}

/// Formal entry: assemble + compile the std sys set for one backend.
fn compile_sys(main: &str, backend: AssemblyBackend) -> Result<PackageProduct, String> {
    let files = vec![("main.at".to_string(), main.to_string())];
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .map_err(|e| format!("ASSEMBLE {backend:?}: {e}"))?;
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .map_err(|ds| {
            let text = ds
                .iter()
                .map(|d| format!("{} [{}] {}", d.module, d.diagnostic.code, d.diagnostic.message))
                .collect::<Vec<_>>()
                .join(" | ");
            format!("COMPILE {backend:?}: {text}")
        })
}

fn run_av(prod: &PackageProduct, grants: &[String], tag: &str) -> Result<Value, String> {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).map_err(|e| format!("av cold: {e}"))?;
    let mut backend = Win32PlatformIo::default();
    let (out, _) = target
        .run_platform_value(grants, &mut backend)
        .map_err(|e| format!("av run: {e}"))?;
    let _ = std::fs::remove_dir_all(&store);
    match out {
        ExecOutcome::Success { value, .. } => Ok(value),
        other => Err(format!("av outcome: {other:?}")),
    }
}

#[cfg(feature = "test-toolchain")]
fn rustc_exe() -> std::ffi::OsString {
    std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into())
}

#[cfg(feature = "test-toolchain")]
fn rustc_available() -> bool {
    std::process::Command::new(rustc_exe())
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// PLAN-1147 T-03: the A2X store root for one (backend, program) pair.
/// The store is the target layer's content-addressed fragment cache — a
/// lowered function is keyed by its semantic fingerprint together with the
/// runtime hash — so a root that survives between runs only turns a cold
/// lowering into a store HIT of the identical fragment (never an unbound
/// reuse). The root is bound to the product's input hash, so two different
/// programs never share it. `IO1147_COLD=1` forces a throw-away root (the
/// genuine cold-start evidence).
fn a2x_store(tag: &str, backend: &str, prod: &PackageProduct) -> PathBuf {
    if std::env::var_os("IO1147_COLD").is_some() {
        return scratch(&format!("{tag}_coldstore"));
    }
    let hash = &prod.bound.input_hash;
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/io1147")
        .join(format!("store-{backend}-{}", &hash[..16]))
}

/// PLAN-1147 T-05: build the A2R fileset with rustc and stop before running
/// (the compile boundary only).
#[cfg(feature = "test-toolchain")]
fn run_a2r_compile_only(prod: &PackageProduct, tag: &str) -> Result<String, String> {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let bdir = scratch(tag);
    let store = a2x_store(tag, "a2r", prod);
    let r_t = PackageA2xTarget::cold_aggregates(
        &store, "io1147c", "app", 16 << 20, RustTargetProvider::v1(), prod,
    )
    .map_err(|e| format!("a2r lower: {e}"))?;
    for (p, c) in &r_t.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("probe.exe");
    let mut cmd = std::process::Command::new(rustc_exe());
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    Ok(match compile.kind {
        auto_tool_execution::ExitKind::Success => "rustc ok".to_string(),
        _ => format!(
            "A2R rustc failed: {}",
            String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
        ),
    })
}

/// Real `rustc` leg. Output: `exit=.. stdout=.. stderr=.. phases[lower=..s/// rustc=..s run=..s]`, or the first hard `rustc` errors.
#[cfg(feature = "test-toolchain")]
fn run_a2r(prod: &PackageProduct, tag: &str) -> Result<String, String> {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t_lower = Instant::now();
    let store = a2x_store(tag, "a2r", prod);
    let r_t = PackageA2xTarget::cold_aggregates(&store, tag, "app", 16 << 20, RustTargetProvider::v1(), prod)
        .map_err(|e| format!("a2r lower: {e}"))?;
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &r_t.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let lower_s = t_lower.elapsed().as_secs_f64();
    let exe = bdir.join(format!("{tag}.exe"));
    let mut cmd = std::process::Command::new(rustc_exe());
    cmd.args(["--edition", "2021", "main.rs", "-o"]).arg(&exe).current_dir(&bdir);
    let t_rustc = Instant::now();
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    let rustc_s = t_rustc.elapsed().as_secs_f64();
    if compile.kind != auto_tool_execution::ExitKind::Success {
        // keep only the hard errors: the generated crate emits ~755 warnings
        let stderr = String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]));
        let errors: Vec<String> = stderr
            .lines()
            .filter(|l| l.starts_with("error[") || l.starts_with("error:"))
            .map(|l| l.trim().to_string())
            .take(6)
            .collect();
        let _ = std::fs::remove_dir_all(&bdir);
        return Err(format!("A2R rustc failed ({rustc_s:.2}s): {}", errors.join(" / ")));
    }
    let t_run = Instant::now();
    let run = std::process::Command::new(&exe).current_dir(&bdir).output().unwrap();
    let run_s = t_run.elapsed().as_secs_f64();
    let out = format!(
        "exit={:?} stdout={:?} stderr={:?} phases[lower={lower_s:.2}s rustc={rustc_s:.2}s run={run_s:.2}s]",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&bdir);
    Ok(out)
}

/// Real Python leg. Output: `exit=.. stdout=.. stderr=.. phases[lower=..s]`.
#[cfg(feature = "test-toolchain")]
fn run_a2py(prod: &PackageProduct, tag: &str) -> Result<String, String> {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t_lower = Instant::now();
    let store = a2x_store(tag, "a2py", prod);
    let py_t = PackageA2xTarget::cold_aggregates(&store, tag, "app", 16 << 20, PythonTargetProvider, prod)
        .map_err(|e| format!("a2py lower: {e}"))?;
    let pdir = scratch(&format!("{tag}_build"));
    for (p, c) in &py_t.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let lower_s = t_lower.elapsed().as_secs_f64();
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let t_tool = Instant::now();
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).map_err(|e| format!("PYTHON_MISSING: {e}"))?;
    let tool_s = t_tool.elapsed().as_secs_f64();
    let t_run = Instant::now();
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let run_s = t_run.elapsed().as_secs_f64();
    let out = format!(
        "exit={:?} stdout={:?} stderr={:?} phases[lower={lower_s:.2}s tool={tool_s:.2}s run={run_s:.2}s]",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&pdir);
    Ok(out)
}

/// What one AC ordinary-lane build left behind: the run line on success
/// (`exit=.. stdout=.. stderr=..`) or the exact build error text, plus the
/// files the BUILD directory holds (a rejected build must hold no exe).
#[derive(Debug)]
struct AcOutcome {
    result: Result<String, String>,
    build_dir_files: Vec<String>,
}

impl AcOutcome {
    fn exe_emitted(&self) -> bool {
        self.build_dir_files.iter().any(|f| f.ends_with(".exe"))
    }
}

/// AC ordinary project lane: native codegen + link + run exe. Output:
/// `exit=.. stdout=.. stderr=..`, or the exact build error text.
fn run_ac(prod: &PackageProduct, tag: &str) -> Result<String, String> {
    run_ac_detailed(prod, &[], tag).result
}

/// PLAN-1147 T-02: the SAME ordinary lane through
/// `MnDriver::build_checked_with_capabilities(grants)`. An empty grant list
/// goes through the unchanged `build_checked` signature (the default).
fn run_ac_detailed(prod: &PackageProduct, grants: &[String], tag: &str) -> AcOutcome {
    let dir = scratch(tag);
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    let built = if grants.is_empty() {
        driver.build_checked(&prod.compiled.checked, "d_main", &dir, None, None, 1147)
    } else {
        driver.build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1147,
            grants,
        )
    }
    .map_err(|e| format!("AC build_checked: {e:?}"));
    let build_dir_files = |d: &Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(d)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.path().is_file())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    };
    let result = match &built {
        Err(e) => Err(e.clone()),
        Ok(b) => {
            let st = std::process::Command::new(&b.exe_path)
                .current_dir(&dir)
                .output()
                .expect("run mn exe");
            Ok(format!(
                "exit={:?} stdout={:?} stderr={:?}",
                st.status.code(),
                String::from_utf8_lossy(&st.stdout),
                String::from_utf8_lossy(&st.stderr)
            ))
        }
    };
    let files = build_dir_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    AcOutcome {
        result,
        build_dir_files: files,
    }
}

/// PLAN-1147 T-02: the file names a rejected build must not have touched
/// (checked in the program's DATA directory, which is separate from the
/// build directory).
const RT_FILES: [&str; 2] = ["rt.bin", "rt_keep.bin"];

fn data_dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `host.unauthorized` as the AC ordinary lane reports it: the T-01 text at
/// MIR admission (default signature) and the T-02 authorization text.
fn is_ac_unauthorized(result: &Result<String, String>) -> bool {
    match result {
        Err(e) => {
            e.contains("AC build_checked:")
                && e.contains("host.unauthorized")
                && !e.contains("ASSEMBLE")
                && !e.contains("COMPILE")
        }
        Ok(_) => false,
    }
}

/// Grants for the authorized control: the caller's explicit platform
/// capabilities. The lane authorizes capabilities the built module declares
/// AND the caller granted; the assembled std sys set declares the whole
/// sys973 platform surface regardless of what `main` calls, so authorizing
/// this project means granting that surface as a whole (`sys_grants()` plus
/// `platform.process.argv`).
fn ac_file_grants() -> Vec<String> {
    let mut grants = sys_grants();
    grants.push("platform.process.argv".into());
    grants
}

// ---------------------------------------------------------------------------
// Shared Auto sources (formal package face).
// ---------------------------------------------------------------------------

const USE_PF: &str = "use std.sysplat_win.pf_open\nuse std.sysplat_win.pf_read_some\nuse std.sysplat_win.pf_write_some\nuse std.sysplat_win.pf_flush\nuse std.sysplat_win.pf_close\nuse std.sysplat_win.pf_delete\nuse std.sysplat_win.OPEN_READ\nuse std.sysplat_win.OPEN_WRITE\nuse std.sysplat_win.OPEN_CREATE\nuse std.sysplat_win.OPEN_TRUNCATE\nuse std.sysplat_win.OPEN_EXCLUSIVE\n";

/// 8-way unrolled tail recursion writing `i % 251` (the stdlib loop idiom).
const FILL: &str = r#"fn fill(region int, n int, k int) int {
    if (k + 8 <= n) {
        let d0 = mem_write_u8(region, k, k % 251)
        let d1 = mem_write_u8(region, k + 1, (k + 1) % 251)
        let d2 = mem_write_u8(region, k + 2, (k + 2) % 251)
        let d3 = mem_write_u8(region, k + 3, (k + 3) % 251)
        let d4 = mem_write_u8(region, k + 4, (k + 4) % 251)
        let d5 = mem_write_u8(region, k + 5, (k + 5) % 251)
        let d6 = mem_write_u8(region, k + 6, (k + 6) % 251)
        let d7 = mem_write_u8(region, k + 7, (k + 7) % 251)
        return fill(region, n, k + 8)
    }
    if (k >= n) {
        return 0
    }
    let d = mem_write_u8(region, k, k % 251)
    return fill(region, n, k + 1)
}

"#;

/// Returns the first mismatching index, or -1 when all n bytes equal `i % 251`.
const VERIFY: &str = r#"fn verify(region int, n int, k int) int {
    if (k + 8 <= n) {
        let b0 = mem_read_u8(region, k)
        let b1 = mem_read_u8(region, k + 1)
        let b2 = mem_read_u8(region, k + 2)
        let b3 = mem_read_u8(region, k + 3)
        let b4 = mem_read_u8(region, k + 4)
        let b5 = mem_read_u8(region, k + 5)
        let b6 = mem_read_u8(region, k + 6)
        let b7 = mem_read_u8(region, k + 7)
        if (b0 != k % 251) {
            return k
        }
        if (b1 != (k + 1) % 251) {
            return k + 1
        }
        if (b2 != (k + 2) % 251) {
            return k + 2
        }
        if (b3 != (k + 3) % 251) {
            return k + 3
        }
        if (b4 != (k + 4) % 251) {
            return k + 4
        }
        if (b5 != (k + 5) % 251) {
            return k + 5
        }
        if (b6 != (k + 6) % 251) {
            return k + 6
        }
        if (b7 != (k + 7) % 251) {
            return k + 7
        }
        return verify(region, n, k + 8)
    }
    if (k >= n) {
        return -1
    }
    let b = mem_read_u8(region, k)
    if (b != k % 251) {
        return k
    }
    return verify(region, n, k + 1)
}

"#;

/// File round trip through the platform-op layer of the assembled sys set
/// (`std.sysplat_win.pf_*`): open(create|trunc|write) -> write 300 bytes
/// (incl. NUL and 0xFF) -> flush -> close -> reopen(read) -> read back ->
/// -> EOF probe -> close -> exclusive-create-over-existing (must be refused)
/// -> write the read-back region to `rt_keep.bin` (stays on disk for the
/// test's independent byte check) -> delete `rt.bin`. Exit 0 only on the
/// full round trip; distinct codes per stage.
fn file_roundtrip_src(dir: &str) -> String {
    format!(
        "{USE_PF}{FILL}{VERIFY}{}",
        format!(
            r#"fn main() int {{
    let h = pf_open("{dir}/rt.bin", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{
        return 1000 - h
    }}
    let region = mem_alloc(300)
    if (region < 0) {{
        return 2000 - region
    }}
    let fw = fill(region, 300, 0)
    if (fw != 0) {{
        return 2500 - fw
    }}
    let w = pf_write_some(h, region, 0, 300)
    if (w < 0) {{
        return 3000 - w
    }}
    if (w != 300) {{
        return 3500 + w
    }}
    let f = pf_flush(h)
    if (f != 0) {{
        return 4000 - f
    }}
    let c = pf_close(h)
    if (c != 0) {{
        return 5000 - c
    }}
    let h2 = pf_open("{dir}/rt.bin", OPEN_READ())
    if (h2 < 0) {{
        return 6000 - h2
    }}
    let region2 = mem_alloc(400)
    if (region2 < 0) {{
        return 6500 - region2
    }}
    let n = pf_read_some(h2, region2, 0, 400)
    if (n < 0) {{
        return 7000 - n
    }}
    if (n != 300) {{
        return 7500 + n
    }}
    let bad = verify(region2, 300, 0)
    if (bad >= 0) {{
        return 8000 + bad
    }}
    let n2 = pf_read_some(h2, region2, 0, 400)
    if (n2 != 0) {{
        return 9000 + n2
    }}
    let c2 = pf_close(h2)
    if (c2 != 0) {{
        return 9500 - c2
    }}
    let hx = pf_open("{dir}/rt.bin", OPEN_CREATE() + OPEN_EXCLUSIVE() + OPEN_WRITE())
    if (hx >= 0) {{
        let cx = pf_close(hx)
        return 9700 + hx + cx * 100
    }}
    let hk = pf_open("{dir}/rt_keep.bin", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (hk < 0) {{
        return 9600 - hk
    }}
    let wk = pf_write_some(hk, region2, 0, 300)
    if (wk != 300) {{
        return 9650 + wk
    }}
    let ck = pf_close(hk)
    if (ck != 0) {{
        return 9675 - ck
    }}
    let d = pf_delete("{dir}/rt.bin")
    if (d != 0) {{
        return 9800 - d
    }}
    let _f = mem_free(region)
    let _f2 = mem_free(region2)
    return 0
}}
"#
        )
    )
}

/// 1 MiB cap probe. One program, two measurements, exit = W*100000 + R where
/// W/R = chunks*1000 + (-status) (EOF on the read side: +500); at most
/// 20 x 64 KiB = 1.25 MiB per side. A cap firing exactly at the 1 MiB
/// boundary gives 16*1000 + 9 = 16009 on both sides -> 1600916009; no cap
/// gives W=20000, R=20500 (20 full chunks, then EOF) -> 2000020000.
/// The read side reads a host-written 1.25 MiB file. Only the first 8 bytes
/// of the write region are set (see the module notes: a 64 KiB byte fill is
/// not expressible on any end); content is irrelevant to the cap.
fn cap_src(dir: &str) -> String {
    format!(
        "{USE_PF}{FILL}{}",
        format!(
            r#"fn wr_chunks(h int, region int, chunks int) int {{
    if (chunks >= 20) {{
        return chunks * 1000
    }}
    let w = pf_write_some(h, region, 0, 65536)
    if (w < 0) {{
        return chunks * 1000 - w
    }}
    if (w != 65536) {{
        return chunks * 1000 + 9000 + w
    }}
    return wr_chunks(h, region, chunks + 1)
}}

fn rd_chunks(h int, region int, chunks int) int {{
    if (chunks >= 20) {{
        return chunks * 1000
    }}
    let n = pf_read_some(h, region, 0, 65536)
    if (n < 0) {{
        return chunks * 1000 - n
    }}
    if (n == 0) {{
        return chunks * 1000 + 500
    }}
    if (n != 65536) {{
        return chunks * 1000 + 9000 + n
    }}
    return rd_chunks(h, region, chunks + 1)
}}

fn cap_write(path Str) int {{
    let region = mem_alloc(65536)
    if (region < 0) {{
        return 200000 - region
    }}
    let fw = fill(region, 8, 0)
    if (fw != 0) {{
        return 210000 - fw
    }}
    let h = pf_open(path, OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{
        return 220000 - h
    }}
    let r = wr_chunks(h, region, 0)
    let f = pf_flush(h)
    let c = pf_close(h)
    let _fr = mem_free(region)
    if (f < 0) {{
        return 230000 - f
    }}
    if (c < 0) {{
        return 240000 - c
    }}
    return r
}}

fn cap_read(path Str) int {{
    let h = pf_open(path, OPEN_READ())
    if (h < 0) {{
        return 320000 - h
    }}
    let region = mem_alloc(65536)
    if (region < 0) {{
        return 330000 - region
    }}
    let r = rd_chunks(h, region, 0)
    let c = pf_close(h)
    let _fr = mem_free(region)
    if (c < 0) {{
        return 340000 - c
    }}
    return r
}}

fn main() int {{
    let w = cap_write("{dir}/cap.bin")
    let r = cap_read("{dir}/capread.bin")
    return w * 100000 + r
}}
"#
        )
    )
}

/// Replace semantics through the PUBLIC `std.file` face: dst=A(3 bytes),
/// src=B(1 byte), `replace_atomic(src, dst)`, read dst; then publish onto
/// an ABSENT target. Exit 77 iff dst was overwritten unconditionally and
/// the same op publishes onto an absent path (no mode parameter exists).
fn replace_src(dir: &str) -> String {
    format!(
        r#"use std.file.write_bytes
use std.file.read_bytes
use std.file.replace_atomic
use std.file.delete
use std.file.exists

fn main() int {{
    let a = List<int>.new()
    a.push(1)
    a.push(2)
    a.push(3)
    if (write_bytes("{dir}/dst.bin", a) != 0) {{
        return 1
    }}
    let b = List<int>.new()
    b.push(9)
    if (write_bytes("{dir}/src.bin", b) != 0) {{
        return 2
    }}
    let r = replace_atomic("{dir}/src.bin", "{dir}/dst.bin")
    if (r != 0) {{
        return 100 - r
    }}
    let d = read_bytes("{dir}/dst.bin")
    is d {{
        None -> {{
            return 200
        }}
        Some(xs) -> {{
            if (xs.len() != 1) {{
                return 300 + xs.len()
            }}
            if (xs.get(0) != 9) {{
                return 400 + xs.get(0)
            }}
        }}
    }}
    let b2 = List<int>.new()
    b2.push(7)
    if (write_bytes("{dir}/src2.bin", b2) != 0) {{
        return 3
    }}
    let r2 = replace_atomic("{dir}/src2.bin", "{dir}/dst.bin.fresh")
    if (r2 != 0) {{
        return 500 - r2
    }}
    if (exists("{dir}/dst.bin.fresh") == false) {{
        return 600
    }}
    let d1 = delete("{dir}/dst.bin")
    let d2 = delete("{dir}/dst.bin.fresh")
    if (d1 != 0) {{
        return 700 + d1
    }}
    if (d2 != 0) {{
        return 800 + d2
    }}
    return 77
}}
"#
    )
}

/// TCP client, raw `platform.net/1` names: connect -> write region (5) ->
/// read into region (8 cap) -> close -> double close. Exit `c*100 - again`
/// (c = close status, again = second close) once the 5 bytes echoed back.
fn tcp_raw_src(port: u16) -> String {
    format!(
        r#"fn main() int {{
    let s = net_tcp_connect("127.0.0.1", {port})
    if (s <= 0) {{
        return 1000 + s
    }}
    let region = mem_alloc(5)
    let d0 = mem_write_u8(region, 0, 65)
    let d1 = mem_write_u8(region, 1, 66)
    let d2 = mem_write_u8(region, 2, 67)
    let d3 = mem_write_u8(region, 3, 68)
    let d4 = mem_write_u8(region, 4, 69)
    let w = net_tcp_write_region(s, region, 0, 5)
    let inr = mem_alloc(8)
    // PLAN-1147 T-05: a non-blocking read may report WOULD-BLOCK first; retry
    // a bounded number of times before judging the round trip.
    var n = 0
    var round = 0
    for round < 40 {{
        n = net_tcp_read_into(s, inr, 0, 8)
        if (n == -10) {{
            let z = sleep_ms(5)
        }}
        if (n != -10) {{ round = 40 }}
        round = round + 1
    }}
    let c = net_tcp_close(s)
    let again = net_tcp_close(s)
    if (w != 5) {{
        return 2000 + w
    }}
    if (n != 5) {{
        return 3000 + n
    }}
    if (mem_read_u8(inr, 0) != 65) {{
        return 4001
    }}
    if (mem_read_u8(inr, 1) != 66) {{
        return 4002
    }}
    if (mem_read_u8(inr, 2) != 67) {{
        return 4003
    }}
    if (mem_read_u8(inr, 3) != 68) {{
        return 4004
    }}
    if (mem_read_u8(inr, 4) != 69) {{
        return 4005
    }}
    let _f = mem_free(region)
    let _f2 = mem_free(inr)
    return c * 100 - again
}}
"#
    )
}

/// TCP through a `std.net` public module face.
fn tcp_std_net_src(port: u16) -> String {
    format!(
        "use std.net.net_get\n\nfn main() int {{\n    return net_get(\"127.0.0.1\", {port}, \"/p1147\")\n}}\n"
    )
}

/// One-shot loopback echo server: reads exactly `n` bytes, echoes them,
/// waits for the client close. Returns (addr, server result: 0 ok).
fn spawn_echo(n: usize) -> (std::net::SocketAddr, std::thread::JoinHandle<i32>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let handle = std::thread::spawn(move || {
        let Ok((mut conn, _)) = listener.accept() else {
            return 1;
        };
        let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(3)));
        let mut got = vec![0u8; n];
        let mut seen = 0usize;
        while seen < n {
            match conn.read(&mut got[seen..]) {
                Ok(0) => return 2,
                Ok(k) => seen += k,
                Err(_) => return 3,
            }
        }
        if conn.write_all(&got).is_err() {
            return 4;
        }
        let _ = conn.flush();
        let mut sink = [0u8; 8];
        match conn.read(&mut sink) {
            Ok(0) => 0,
            _ => 5,
        }
    });
    (addr, handle)
}

const CAP_EXIT_CAPPED: i32 = 16_009_160_09; // W=16009 R=16009: 16 chunks then -9 on both sides
const CAP_EXIT_NO_CAP: i32 = 2_000_020_500; // W=20000 R=20000: 20 chunks on both sides, no error

const AC_UNAUTHORIZED: &str =
    "AC build_checked: Admit(\"mir\", \"Invalid { code: \\\"host.unauthorized\\\", message: \\\"platform capability requirement is missing\\\", span: None }\")";

// ===========================================================================
// Leg 1 — file stage, same source, cross-end.
// ===========================================================================

#[test]
fn io_seam_1147_file_roundtrip_av() {
    let t0 = Instant::now();
    let dir = scratch("rt_av_data");
    let prod = compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::Av).expect("AV assemble+compile");
    let v = run_av(&prod, &sys_grants(), "rt_av_store").expect("AV run");
    let rt_exists = dir.join("rt.bin").exists();
    eprintln!("[io_seam_1147] file_roundtrip AV elapsed={:.3}s value={v:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "AV file round trip exit");
    assert!(!rt_exists, "exclusive-create probe refused, then delete removed rt.bin");
}

/// NEGATIVE + DEFAULT control (PLAN-1147 T-02): the formal-entry program
/// assembles and compiles for `Ac`, but the UNCHANGED
/// `MnDriver::build_checked` signature carries no capabilities, so the
/// platform ops stop at admission with the T-01 text — and nothing ran:
/// no exe was emitted and the data directory holds no program file.
#[test]
fn io_seam_1147_file_roundtrip_ac_ordinary_lane_rejected() {
    let t0 = Instant::now();
    let dir = scratch("rt_ac_data");
    let observed = compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::Ac)
        .map(|p| run_ac_detailed(&p, &[], "rt_ac_build"));
    eprintln!(
        "[io_seam_1147] file_roundtrip AC default elapsed={:.3}s observed={:?} build_dir={:?}",
        t0.elapsed().as_secs_f64(),
        observed.as_ref().map(|o| &o.result),
        observed.as_ref().map(|o| &o.build_dir_files)
    );
    let on_disk = data_dir_names(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let observed = observed.expect("AC assemble+compile");
    assert_eq!(observed.result, Err(AC_UNAUTHORIZED.into()), "AC ordinary lane default stops at admission");
    assert!(!observed.exe_emitted(), "no PE for an unauthorized build: {:?}", observed.build_dir_files);
    assert_eq!(on_disk, Vec::<String>::new(), "no file side effect: data dir is empty");
    for name in RT_FILES {
        assert!(!dir.join(name).exists(), "{name} must not exist");
    }
}

/// NEGATIVE control, explicit entry with an EMPTY grant list: the same
/// rejection text as the default signature (the additive entry does not
/// widen anything), no exe, no file.
#[test]
fn io_seam_1147_file_roundtrip_ac_explicit_empty_grants_rejected() {
    let t0 = Instant::now();
    let dir = scratch("rt_ac_empty_data");
    let observed = compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::Ac)
        .map(|p| run_ac_detailed(&p, &["platform.clock".to_string()], "rt_ac_empty_build"));
    eprintln!(
        "[io_seam_1147] file_roundtrip AC wrong-grant elapsed={:.3}s observed={:?} build_dir={:?}",
        t0.elapsed().as_secs_f64(),
        observed.as_ref().map(|o| &o.result),
        observed.as_ref().map(|o| &o.build_dir_files)
    );
    let on_disk = data_dir_names(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let observed = observed.expect("AC assemble+compile");
    assert!(
        is_ac_unauthorized(&observed.result),
        "a grant the program does not use authorizes nothing: {:?}",
        observed.result
    );
    assert!(!observed.exe_emitted(), "no PE: {:?}", observed.build_dir_files);
    assert_eq!(on_disk, Vec::<String>::new(), "no file side effect: data dir is empty");
}

/// PARTIAL-grant control. The program's FIRST platform op is
/// `pf_open(rt.bin, CREATE|TRUNC|WRITE)` (`platform.file`), its second is
/// `mem_alloc` (`platform.mem`). Granting ONLY the file capability must be
/// refused BEFORE the first op — so `rt.bin` is never created (a lazy,
/// per-op run-time check would have created and truncated it first).
#[test]
fn io_seam_1147_file_roundtrip_ac_partial_grant_rejected_before_first_file_op() {
    let t0 = Instant::now();
    let dir = scratch("rt_ac_partial_data");
    // A pre-existing target makes "bytes unchanged" checkable too: a run
    // would have truncated it.
    std::fs::write(dir.join("rt.bin"), b"PRE-EXISTING-SENTINEL").unwrap();
    let observed = compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::Ac)
        .map(|p| run_ac_detailed(&p, &["platform.file".to_string()], "rt_ac_partial_build"));
    eprintln!(
        "[io_seam_1147] file_roundtrip AC partial elapsed={:.3}s observed={:?} build_dir={:?}",
        t0.elapsed().as_secs_f64(),
        observed.as_ref().map(|o| &o.result),
        observed.as_ref().map(|o| &o.build_dir_files)
    );
    let sentinel = std::fs::read(dir.join("rt.bin")).ok();
    let keep = dir.join("rt_keep.bin").exists();
    let _ = std::fs::remove_dir_all(&dir);
    let observed = observed.expect("AC assemble+compile");
    assert!(
        is_ac_unauthorized(&observed.result),
        "a partial grant is refused: {:?}",
        observed.result
    );
    assert!(!observed.exe_emitted(), "no PE: {:?}", observed.build_dir_files);
    assert_eq!(sentinel, Some(b"PRE-EXISTING-SENTINEL".to_vec()), "the pre-existing target's bytes are unchanged");
    assert!(!keep, "rt_keep.bin must not exist");
}

/// AUTHORIZED control (rulings 6a/6a(b)/7b): the SAME source with the sys
/// surface granted builds a real Windows PE on the ordinary package lane and
/// runs the full round trip — write, flush, close, reopen, read back —
/// byte-exact. The authorized route carries the checked `PlatformCall`
/// through the closures emitter and the shared platform shim, lays out only
/// the types its reachable units use, and links only the units the entry can
/// reach. The controls below distinguish admitted numeric arguments from
/// unsupported wide record fields and ungranted imports.
#[test]
fn io_seam_1147_file_roundtrip_ac_explicit_capabilities_roundtrip() {
    let t0 = Instant::now();
    let dir = scratch("rt_ac_granted_data");
    let observed = compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::Ac)
        .map(|p| run_ac_detailed(&p, &ac_file_grants(), "rt_ac_granted_build"));
    let surviving = std::fs::read(dir.join("rt.bin")).ok();
    let keep = std::fs::read(dir.join("rt_keep.bin")).ok();
    eprintln!(
        "[io_seam_1147] file_roundtrip AC granted elapsed={:.3}s observed={:?} build_dir={:?} keep={:?}",
        t0.elapsed().as_secs_f64(),
        observed.as_ref().map(|o| &o.result),
        observed.as_ref().map(|o| &o.build_dir_files),
        keep.as_ref().map(|b| b.len())
    );
    let _ = std::fs::remove_dir_all(&dir);
    let observed = observed.expect("AC assemble+compile");
    match &observed.result {
        Ok(run) => assert!(
            run.starts_with("exit=Some(0) "),
            "AC authorized round trip exits 0: {run}"
        ),
        Err(e) => panic!("AC authorized build must produce a PE: {e}"),
    }
    assert!(
        observed.exe_emitted(),
        "a real PE is linked: {:?}",
        observed.build_dir_files
    );
    assert_eq!(surviving, None, "the program deletes rt.bin after its read-back");
    let keep = keep.expect("the PE left rt_keep.bin with the payload");
    assert_eq!(keep.len(), 300, "host reads the payload length: {keep:?}");
    assert_eq!(keep.first().copied(), Some(0), "payload keeps its NUL byte");
    assert_eq!(keep.get(1).copied(), Some(1), "payload keeps its i%251 sequence");
    assert_eq!(keep.get(250).copied(), Some(250), "payload keeps its i%251 sequence");
    assert_eq!(keep.get(299).copied(), Some((299u32 % 251) as u8), "payload tail byte");
}

/// PLAN-1224 admits i64 arithmetic. PLAN-1448 extends authorized function
/// signatures to f64, but not the record-field ABI. Keep the original ID
/// for the used, unsupported wide field and check the same lane's grants.
#[test]
fn io_seam_1147_ac_used_wide_type_still_rejected() {
    // One PE, two inputs. These literals differ in f64 and coincide in
    // f32, so rounding the argument to f32 cannot pass both runs.
    let source = r#"use std.process.args
fn take_f64(x f64) int {
    if (x == 1.5f64) { return 37 }
    if (x == 1.50000001f64) { return 42 }
    return 91
}
fn main() int {
    let v = 40i64 + 2i64
    if (v != 42i64) { return 92 }
    let argv = args()
    if (argv.len() == 1) { return take_f64(1.5f64) }
    if (argv.len() == 2) { return take_f64(1.50000001f64) }
    return 93
}
"#;
    let package = compile_sys(source, AssemblyBackend::Ac).expect("AC assemble numeric arguments");
    let build = |product: &PackageProduct, grants: &[String], dir: &Path| {
        ace_native::driver::MnDriver::ephemeral().build_checked_with_capabilities(
            &product.compiled.checked,
            "d_main",
            dir,
            None,
            None,
            1147,
            grants,
        )
    };
    let grants = ac_file_grants();
    let dir = scratch("wide_ac_build");
    let built = build(&package, &grants, &dir).expect("authorized numeric AC build");
    let pe = std::fs::read(&built.exe_path).expect("read ordinary PE");
    ace_native::platform_io::audit_ordinary_pe_imports(&pe).expect("ordinary PE imports");
    for (args, expected) in [(&[][..], 37), (&["second"][..], 42)] {
        let out = std::process::Command::new(&built.exe_path)
            .current_dir(&dir)
            .args(args)
            .output()
            .expect("run numeric AC PE");
        assert_eq!(
            out.status.code(),
            Some(expected),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();

    let reject = |product: &PackageProduct, grants: &[String], tag: &str, code: &str| {
        let dir = scratch(tag);
        let error = build(product, grants, &dir).err().expect("AC must refuse");
        assert_eq!(error.code(), code, "{error:?}");
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            assert!(
                !path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
                "unexpected PE after {code}: {path:?}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    };
    // Either process grant permits argv. Deny both on the very same HIR.
    let mut denied = grants.clone();
    denied.retain(|g| g != "platform.process" && g != "platform.process.argv");
    reject(
        &package,
        &denied,
        "wide_ac_denied",
        "mn.unsupported.host.unauthorized",
    );
    let record = compile_sys(
        r#"type Wide { value f64 }
fn main() int {
    let p = Wide { value: 1.5f64 }
    if (p.value == 1.5f64) { return 37 }
    return 91
}
"#,
        AssemblyBackend::Ac,
    )
    .expect("the wide record reaches native admission");
    reject(
        &record,
        &grants,
        "wide_ac_record",
        "mn.unsupported.record-field",
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_file_roundtrip_a2r() {
    let t0 = Instant::now();
    let dir = scratch("rt_a2r_data");
    let observed = if rustc_available() {
        compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::A2R).and_then(|p| run_a2r(&p, "rt_a2r"))
    } else {
        eprintln!("[io_seam_1147] SKIP: rustc not available");
        return;
    };
    let rt_exists = dir.join("rt.bin").exists();
    eprintln!("[io_seam_1147] file_roundtrip A2R elapsed={:.3}s observed={observed:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:0\\n\"")), "A2R round trip: {observed:?}");
    assert!(!rt_exists);
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_file_roundtrip_a2py() {
    let t0 = Instant::now();
    let dir = scratch("rt_a2py_data");
    let observed = match compile_sys(&file_roundtrip_src(&fwd(&dir)), AssemblyBackend::A2Py) {
        Err(e) => Err(e),
        Ok(p) => match run_a2py(&p, "rt_a2py") {
            Err(e) if e.starts_with("PYTHON_MISSING") => {
                eprintln!("[io_seam_1147] SKIP: {e}");
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            other => other,
        },
    };
    let rt_exists = dir.join("rt.bin").exists();
    eprintln!("[io_seam_1147] file_roundtrip A2PY elapsed={:.3}s observed={observed:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:0\\n\"")), "A2PY round trip: {observed:?}");
    assert!(!rt_exists);
}

// ===========================================================================
// Leg 2 — 1 MiB per-run cap: write side and read side.
// ===========================================================================

#[test]
fn io_seam_1147_cap_1mib_av() {
    let t0 = Instant::now();
    let dir = scratch("cap_av_data");
    host_write(&dir.join("capread.bin"), 20 * 65536);
    let prod = compile_sys(&cap_src(&fwd(&dir)), AssemblyBackend::Av).expect("AV assemble+compile");
    let v = run_av(&prod, &sys_grants(), "cap_av_store").expect("AV run");
    let on_disk = std::fs::metadata(dir.join("cap.bin")).map(|m| m.len()).ok();
    eprintln!(
        "[io_seam_1147] cap AV elapsed={:.3}s value={v:?} cap.bin on disk={on_disk:?} bytes",
        t0.elapsed().as_secs_f64()
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(CAP_EXIT_CAPPED), "AV: 16 x 64 KiB then -9 on write AND read");
    assert_eq!(on_disk, Some(1_048_576), "AV: exactly 1 MiB reached the disk");
}

#[test]
fn io_seam_1147_cap_1mib_ac_ordinary_lane_rejected() {
    let t0 = Instant::now();
    let dir = scratch("cap_ac_data");
    host_write(&dir.join("capread.bin"), 20 * 65536);
    let observed = compile_sys(&cap_src(&fwd(&dir)), AssemblyBackend::Ac).and_then(|p| run_ac(&p, "cap_ac_build"));
    eprintln!("[io_seam_1147] cap AC elapsed={:.3}s observed={observed:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(observed, Err(AC_UNAUTHORIZED.into()), "AC ordinary lane stops at admission");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_cap_1mib_a2r() {
    let t0 = Instant::now();
    let dir = scratch("cap_a2r_data");
    host_write(&dir.join(CAP_READ_FILE), 20 * 65536);
    let observed = if rustc_available() {
        compile_sys(&cap_src(&fwd(&dir)), AssemblyBackend::A2R).and_then(|p| run_a2r(&p, "cap_a2r"))
    } else {
        eprintln!("[io_seam_1147] SKIP: rustc not available");
        return;
    };
    let on_disk = std::fs::metadata(dir.join(CAP_FILE)).map(|m| m.len()).ok();
    eprintln!("[io_seam_1147] cap A2R elapsed={:.3}s observed={observed:?} cap.bin on disk={on_disk:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:2000020000\\n\"")), "A2R: NO cap on either side: {observed:?}");
    assert_eq!(on_disk, Some(20 * 65536), "A2R: all 1.25 MiB reached the disk");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_cap_1mib_a2py() {
    let t0 = Instant::now();
    let dir = scratch("cap_a2py_data");
    host_write(&dir.join(CAP_READ_FILE), 20 * 65536);
    let observed = match compile_sys(&cap_src(&fwd(&dir)), AssemblyBackend::A2Py) {
        Err(e) => Err(e),
        Ok(p) => match run_a2py(&p, "cap_a2py") {
            Err(e) if e.starts_with("PYTHON_MISSING") => {
                eprintln!("[io_seam_1147] SKIP: {e}");
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            other => other,
        },
    };
    let on_disk = std::fs::metadata(dir.join(CAP_FILE)).map(|m| m.len()).ok();
    eprintln!("[io_seam_1147] cap A2PY elapsed={:.3}s observed={observed:?} cap.bin on disk={on_disk:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:2000020000\\n\"")), "A2PY: NO cap on either side: {observed:?}");
    assert_eq!(on_disk, Some(20 * 65536), "A2PY: all 1.25 MiB reached the disk");
}

const CAP_READ_FILE: &str = "capread.bin";
const CAP_FILE: &str = "cap.bin";

// ===========================================================================
// Leg 3 — replace semantics (public std.file face).
// ===========================================================================

#[test]
fn io_seam_1147_replace_av_and_ac_ordinary_lane() {
    let t0 = Instant::now();
    let av_dir = scratch("repl_av_data");
    let av = compile_sys(&replace_src(&fwd(&av_dir)), AssemblyBackend::Av)
        .and_then(|p| run_av(&p, &sys_grants(), "repl_av_store").map(|v| format!("{v:?}")));
    let _ = std::fs::remove_dir_all(&av_dir);
    let ac_dir = scratch("repl_ac_data");
    let ac = compile_sys(&replace_src(&fwd(&ac_dir)), AssemblyBackend::Ac).and_then(|p| run_ac(&p, "repl_ac_build"));
    let _ = std::fs::remove_dir_all(&ac_dir);
    eprintln!("[io_seam_1147] replace AV={av:?} AC={ac:?} elapsed={:.3}s", t0.elapsed().as_secs_f64());
    assert_eq!(av, Ok("I32(77)".into()), "AV: replace_atomic overwrote dst unconditionally and published onto an absent path");
    // The PUBLIC read_bytes face returns ?List<int>; the AC ordinary lane
    // cannot lower a nested List as a variant payload — one stage earlier
    // than the capability wall of legs 1/2.
    assert_eq!(
        ac,
        Err("AC build_checked: Admit(\"mir\", \"Unsupported { code: \\\"mir.type.variant-payload\\\", message: \\\"type #6 uses a nested List as an element/payload kind\\\", span: None }\")".into())
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_replace_a2r() {
    let t0 = Instant::now();
    let dir = scratch("repl_a2r_data");
    let observed = if rustc_available() {
        compile_sys(&replace_src(&fwd(&dir)), AssemblyBackend::A2R).and_then(|p| run_a2r(&p, "repl_a2r"))
    } else {
        eprintln!("[io_seam_1147] SKIP: rustc not available");
        return;
    };
    eprintln!("[io_seam_1147] replace A2R elapsed={:.3}s observed={observed:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:77\\n\"")), "A2R replace: {observed:?}");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_replace_a2py() {
    let t0 = Instant::now();
    let dir = scratch("repl_a2py_data");
    let observed = match compile_sys(&replace_src(&fwd(&dir)), AssemblyBackend::A2Py) {
        Err(e) => Err(e),
        Ok(p) => match run_a2py(&p, "repl_a2py") {
            Err(e) if e.starts_with("PYTHON_MISSING") => {
                eprintln!("[io_seam_1147] SKIP: {e}");
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            other => other,
        },
    };
    eprintln!("[io_seam_1147] replace A2PY elapsed={:.3}s observed={observed:?}", t0.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(observed, Ok(ref s) if s.starts_with("exit=Some(0) stdout=\"value:77\\n\"")), "A2PY replace: {observed:?}");
}

// ===========================================================================
// Leg 4 — TCP stage (packages face).
// ===========================================================================

#[test]
fn io_seam_1147_tcp_packages_face_av_runs_ac_admits_no_capability() {
    let t0 = Instant::now();
    let (addr, server) = spawn_echo(5);
    let raw = tcp_raw_src(addr.port());
    // The packages face grants the WHOLE assembled sys set: admission
    // demands every capability any declared op carries, used or not
    // ("platform capability `platform.file` is required by
    // `auto.platform.file.open_bytes.v1` but not granted").
    let mut grants = sys_grants();
    grants.extend(net_grants());
    let av = compile_sys(&raw, AssemblyBackend::Av).and_then(|p| run_av(&p, &grants, "tcp_av_store"));
    drop(std::net::TcpStream::connect(addr)); // release the accept if no client connected
    let served = server.join().unwrap();
    let ac = compile_sys(&raw, AssemblyBackend::Ac).and_then(|p| run_ac(&p, "tcp_ac_build"));
    let stdnet = ["Av", "Ac"]
        .iter()
        .map(|name| {
            let b = if *name == "Av" { AssemblyBackend::Av } else { AssemblyBackend::Ac };
            (*name, compile_sys(&tcp_std_net_src(addr.port()), b).err())
        })
        .collect::<Vec<_>>();
    eprintln!("[io_seam_1147] tcp packages AV={av:?} served={served} AC={ac:?} std.net={stdnet:?} elapsed={:.3}s", t0.elapsed().as_secs_f64());
    // AV: the packages face admits raw net_tcp_* (with net grants) and the
    // ops have bodies: full region round trip, close=0, double close=-6.
    assert_eq!(av, Ok(Value::I32(6)), "AV TCP region round trip (close*100 - double_close)");
    assert_eq!(served, 0);
    // AC ordinary lane: same admission wall as the file legs.
    assert_eq!(ac, Err(AC_UNAUTHORIZED.into()));
    for (name, obs) in stdnet {
        assert_eq!(
            obs,
            Some(format!("COMPILE {name}: app::main [source.module-missing] unknown module `std.net`")),
            "std.net is not a package module"
        );
    }
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_tcp_packages_face_a2r_roundtrip() {
    // PLAN-1147 T-05: the A2R runtime defines the four net stubs, and the
    // packages-face source reaches the loopback on real rustc.
    let t0 = Instant::now();
    let (addr, server) = spawn_echo(5);
    let raw = tcp_raw_src(addr.port());
    let observed: Option<Result<String, String>> = if rustc_available() {
        Some(compile_sys(&raw, AssemblyBackend::A2R).and_then(|p| run_a2r(&p, "tcp_a2r")))
    } else {
        eprintln!("[io_seam_1147] SKIP: rustc not available");
        None
    };
    // Always release the echo server's accept: if the client never connected
    // (compile/run failure) the accept would otherwise block this join
    // forever — that is exactly how the first attempt hung to the nextest
    // slow-timeout.
    drop(std::net::TcpStream::connect(addr));
    let served = server.join().unwrap();
    eprintln!(
        "[io_seam_1147] tcp packages A2R={observed:?} served={served} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
    let Some(observed) = observed else { return };
    assert_eq!(served, 0, "the echo server saw the client's bytes and its EOF");
    match observed {
        Ok(out) => assert!(
            out.contains("value:6"),
            "A2R TCP round trip: 5 echoed bytes, close 0, double close -6 -> 6: {out}"
        ),
        other => panic!("A2R TCP round trip: {other:?}"),
    }
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_seam_1147_tcp_packages_face_a2py_roundtrip() {
    // PLAN-1147 T-05: the A2PY runtime carries the four TCP ports (host is a
    // TEXT parameter — see the plan's Str-parameter port ABI), so the SAME
    // packages-face source reaches the loopback on real Python.
    let t0 = Instant::now();
    let (addr, server) = spawn_echo(5);
    let raw = tcp_raw_src(addr.port());
    let observed = match compile_sys(&raw, AssemblyBackend::A2Py) {
        Err(e) => Some(Err(e)),
        Ok(p) => match run_a2py(&p, "tcp_a2py") {
            Err(e) if e.starts_with("PYTHON_MISSING") => {
                eprintln!("[io_seam_1147] SKIP: {e}");
                drop(std::net::TcpStream::connect(addr));
                let _ = server.join();
                return;
            }
            other => Some(other),
        },
    };
    // Always release the accept so a failed client cannot hang the join.
    drop(std::net::TcpStream::connect(addr));
    let served = server.join().unwrap();
    eprintln!(
        "[io_seam_1147] tcp packages A2PY={observed:?} served={served} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
    let observed = observed.expect("A2PY compile");
    assert_eq!(served, 0, "the echo server saw the client's bytes and its EOF");
    match observed {
        Ok(out) => assert!(
            out.contains("value:6"),
            "A2PY TCP round trip: 5 echoed bytes, close 0, double close -6 -> 6: {out}"
        ),
        other => panic!("A2PY TCP round trip: {other:?}"),
    }
}

// ===========================================================================
// Console-lane CONTROLS (labelled: not the formal package entry).
// ===========================================================================

/// Console-profile path stager (ASCII -> UTF-16LE at offset 0), the native
/// `stdlib_sys_973` spelling.
const STAGE_S: &str = r#"
fn stage_s(m int, s str, n int) int {
    var i = 0
    for i < n {
        let u = s.char_at(i).to_codepoint()
        if mem_write_u8(m, i * 2, u) != 0 { return -900 }
        if mem_write_u8(m, i * 2 + 1, 0) != 0 { return -901 }
        i = i + 1
    }
    return 0
}
"#;

/// Same cap measurement as `cap_src`, in the console profile (which HAS a
/// conditional `for`): exit = W*100000 + R, W/R = chunks*1000 - status,
/// EOF on the read side = +500.
fn console_cap_src(dir: &str) -> String {
    let (p, q) = (format!("{dir}/cap.bin"), format!("{dir}/capread.bin"));
    format!(
        r#"{STAGE_S}
fn main() int {{
    let p = mem_alloc(512)
    let q = mem_alloc(512)
    let m = mem_alloc(65536)
    if stage_s(p, "{p}", {}) != 0 {{ return -1 }}
    if stage_s(q, "{q}", {}) != 0 {{ return -2 }}
    let h = file_open_w16(p, 0, {}, 14)
    if h <= 0 {{ return 1000 + h }}
    var chunks = 0
    var st = 0
    var cont = 1
    for cont == 1 {{
        let w = file_write_some(h, m, 0, 65536)
        if w < 0 {{
            st = w
            cont = 0
        }}
        if w == 65536 {{
            chunks = chunks + 1
        }}
        if w >= 0 {{
            if w != 65536 {{
                st = 9000 + w
                cont = 0
            }}
        }}
        if chunks >= 20 {{
            cont = 0
        }}
    }}
    let f = file_flush(h)
    let c = file_close(h)
    if f != 0 {{ return 2000 + f }}
    if c != 0 {{ return 3000 + c }}
    let wv = chunks * 1000 - st
    let h2 = file_open_w16(q, 0, {}, 1)
    if h2 <= 0 {{ return 4000 + h2 }}
    var rchunks = 0
    var rst = 0
    var rcont = 1
    for rcont == 1 {{
        let n = file_read_some(h2, m, 0, 65536)
        if n < 0 {{
            rst = n
            rcont = 0
        }}
        if n == 0 {{
            rcont = 0
            rst = 500
        }}
        if n == 65536 {{
            rchunks = rchunks + 1
        }}
        if n > 0 {{
            if n != 65536 {{
                rst = 9000 + n
                rcont = 0
            }}
        }}
        if rchunks >= 20 {{
            rcont = 0
        }}
    }}
    let c2 = file_close(h2)
    if c2 != 0 {{ return 5000 + c2 }}
    let rv = rchunks * 1000 + rst
    let _f = mem_free(m)
    let _f2 = mem_free(p)
    let _f3 = mem_free(q)
    return wv * 100000 + rv
}}
"#,
        p.len(),
        q.len(),
        p.len(),
        q.len()
    )
}

/// AC console lane (`console_compile` + `console_authorize(grants)` +
/// `console_native_run`): the 1 MiB cap fires (read side one chunk earlier
/// than AV), and the raw `net_tcp_*` source is refused by the native
/// builder ("outside the native support domain").
#[test]
fn io_seam_1147_ac_console_lane_controls() {
    use ace_native::console::{console_authorize, console_compile, console_native_run};
    let t0 = Instant::now();
    let dir = scratch("ac_console_data");
    host_write(&dir.join("capread.bin"), 20 * 65536);
    assert!(fwd(&dir).is_ascii(), "stage_s covers ASCII paths");

    let cap: Result<ace_native::console::ConsoleNativeRun, String> =
        console_compile(&console_cap_src(&fwd(&dir)), "d_main")
            .map_err(|d| format!("compile {:?} {}", d.code, d.message))
            .and_then(|mir| {
                console_authorize(&mir, &sys_grants()).map_err(|d| format!("authorize {:?} {}", d.code, d.message))?;
                Ok(mir)
            })
            .and_then(|mir| {
                console_native_run(&mir, "d_main", &scratch("ac_console_cap")).map_err(|e| format!("native run {e:?}"))
            });
    let on_disk = std::fs::metadata(dir.join("cap.bin")).map(|m| m.len()).ok();
    eprintln!(
        "[io_seam_1147] AC console cap: exit={:?} cap.bin on disk={on_disk:?} bytes",
        cap.as_ref().map(|r| r.exit_code)
    );
    let _ = std::fs::remove_dir_all(&dir);
    // Write side: identical to AV (16 x 64 KiB = exactly 1 MiB accepted, the
    // 17th request refused with -9). Read side: AC fires one chunk EARLIER —
    // 15 chunks (983,040 bytes) accepted, the 16th refused with -9. The native
    // shims share one H_READ_TOTAL counter across every read-shaped op
    // (native/src/platform_io_sys973.rs:1183 file read, :2448 rand fill,
    // :2872 pipe read), whereas AV keeps `read_total_bytes` on file reads
    // only; which earlier op was charged the extra <= 65,535 bytes was not
    // determined (AV accepts 16 chunks with the same two prior opens).
    assert_eq!(cap.as_ref().map(|r| r.exit_code), Ok(Some(16_009_159_91)), "AC console lane: W=16009 R=15991");
    assert_eq!(on_disk, Some(1_048_576));
    assert_eq!(cap.map(|r| r.stdout), Ok(Vec::new()), "AC console lane: nothing on stdout");

    let (addr, server) = spawn_echo(5);
    let tcp: Result<ace_native::console::ConsoleNativeRun, String> =
        console_compile(&tcp_raw_src(addr.port()), "d_main")
            .map_err(|d| format!("compile {:?} {}", d.code, d.message))
            .and_then(|mir| {
                console_authorize(&mir, &net_grants()).map_err(|d| format!("authorize {:?} {}", d.code, d.message))?;
                Ok(mir)
            })
            .and_then(|mir| {
                console_native_run(&mir, "d_main", &scratch("ac_console_tcp")).map_err(|e| format!("native run {e:?}"))
            });
    drop(std::net::TcpStream::connect(addr)); // release the accept if nothing connected
    let served = server.join().unwrap();
    eprintln!("[io_seam_1147] AC console tcp: {tcp:?} served={served} elapsed={:.3}s", t0.elapsed().as_secs_f64());
    // Compile + console_authorize(net grants) succeed; the native build has
    // no net body in this lane (WinSock bodies live only in the scheduler
    // lane, experimental/ace/crates/sched-runtime/src/net.rs).
    assert_eq!(served, 2, "no AC client reached the loopback");
    assert_eq!(
        tcp.as_ref().map(|r| format!("exit={:?}", r.exit_code)).map_err(|e| e.as_str()),
        Err("native run Unsupported(\"native.net-unsupported\", \"platform.net `auto.platform.net.tcp_connect.v1` is outside the native support domain\")".into())
    );
}

/// AV console-lane control (`ace_av::console_host::compile`, raw names).
#[test]
fn io_seam_1147_av_console_lane_tcp_region_roundtrip() {
    let t0 = Instant::now();
    let (addr, server) = spawn_echo(5);
    let src = tcp_raw_src(addr.port());
    let program = ace_av::console_host::compile(&src, "d_main").unwrap_or_else(|e| panic!("console compile: {e:#?}"));
    let mut backend = Win32PlatformIo::default();
    let (out, _trace, _summary) = program
        .run_platform(
            &net_grants(),
            &ace_av_core::av::ExecLimits::default(),
            &ace_av_core::av::CancelFlag::new(false),
            None,
            &mut backend,
        )
        .expect("console run");
    let served = server.join().expect("server thread");
    eprintln!(
        "[io_seam_1147] tcp console AV out={out:?} served={served} net_connect={} elapsed={:.3}s",
        backend.dispatches.net_connect,
        t0.elapsed().as_secs_f64()
    );
    assert!(matches!(out, ExecOutcome::Success { value: Value::I32(6), .. }), "AV console lane TCP: {out:?}");
    assert_eq!(served, 0);
    assert_eq!(backend.dispatches.net_connect, 1);
}
