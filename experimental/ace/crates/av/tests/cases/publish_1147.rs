//! PLAN-1147 T-07: the publish operation — `fail-if-exists` / `overwrite`
//! from a same-directory staging file, and the concurrent same-target
//! control (at most one no-clobber commit succeeds).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};

const PRELUDE: &str = "use std.sysplat_win.pf_open\nuse std.sysplat_win.pf_write_some\nuse std.sysplat_win.pf_publish\nuse std.sysplat_win.pf_close\nuse std.sysplat_win.OPEN_READ\nuse std.sysplat_win.OPEN_WRITE\nuse std.sysplat_win.OPEN_CREATE\nuse std.sysplat_win.OPEN_TRUNCATE\n";

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/pub1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn grants() -> Vec<String> {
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

fn compile(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let src = format!("{PRELUDE}{src}");
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.clone())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn run_av(src: &str, tag: &str) -> Value {
    let prod = compile(src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 64_000_000,
            wall: std::time::Duration::from_secs(60),
            ..ace_av_core::ExecLimits::default()
        },
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    }
}

/// Writes `n` bytes `seed + i%251` into the staging file, publishes it to
/// `dst` with `mode`, and returns 0 on success or 1000 - status.
fn publish_src(staging: &str, dst: &str, mode: i32, n: i32, seed: i32) -> String {
    format!(
        r#"
fn fill(region int, n int, k int) int {{
    if (k + 8 <= n) {{
        let a = mem_write_u8(region, k, ({seed} + k) % 251)
        let b = mem_write_u8(region, k + 1, ({seed} + k + 1) % 251)
        let c = mem_write_u8(region, k + 2, ({seed} + k + 2) % 251)
        let d = mem_write_u8(region, k + 3, ({seed} + k + 3) % 251)
        let e = mem_write_u8(region, k + 4, ({seed} + k + 4) % 251)
        let f = mem_write_u8(region, k + 5, ({seed} + k + 5) % 251)
        let g = mem_write_u8(region, k + 6, ({seed} + k + 6) % 251)
        let h = mem_write_u8(region, k + 7, ({seed} + k + 7) % 251)
        return fill(region, n, k + 8)
    }}
    if (k >= n) {{
        return 0
    }}
    let one = mem_write_u8(region, k, ({seed} + k) % 251)
    return fill(region, n, k + 1)
}}

fn push_all(h int, region int, n int, off int) int {{
    if (off >= n) {{
        return 0
    }}
    let w = pf_write_some(h, region, off, n - off)
    if (w <= 0) {{
        return w
    }}
    return push_all(h, region, n, off + w)
}}

fn main() int {{
    let r = mem_alloc({n})
    if (r < 0) {{
        return 100 - r
    }}
    let f = fill(r, {n}, 0)
    if (f != 0) {{
        return 150 - f
    }}
    let h = pf_open("{staging}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{
        return 200 - h
    }}
    let w = push_all(h, r, {n}, 0)
    let c = pf_close(h)
    if (w != 0) {{
        return 300 - w
    }}
    if (c != 0) {{
        return 400 - c
    }}
    let commit = pf_publish("{staging}", "{dst}", {mode})
    let fd = mem_free(r)
    if (commit != 0) {{
        return 1000 - commit
    }}
    return 0
}}
"#
    )
}

fn payload(seed: u32, n: usize) -> Vec<u8> {
    (0..n).map(|i| ((seed + i as u32) % 251) as u8).collect()
}

#[test]
fn pub_1147_overwrite_av() {
    let dir = scratch("overwrite");
    let dst = dir.join("target.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let src = fwd(&dir.join("stage.tmp"));
    let v = run_av(&publish_src(&src, &fwd(&dst), 0, 300, 7), "overwrite_av");
    let got = std::fs::read(&dst).unwrap();
    let staged = dir.join("stage.tmp").exists();
    eprintln!("[pub_1147] overwrite v={v:?} len={} staged={staged}", got.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "overwrite publish");
    assert_eq!(got, payload(7, 300), "the target carries the staged bytes");
    assert!(!staged, "the staging file is consumed by the commit");
}

#[test]
fn pub_1147_fail_if_exists_refuses_and_preserves_av() {
    let dir = scratch("fails");
    let dst = dir.join("target.bin");
    std::fs::write(&dst, b"KEEP").unwrap();
    let src = fwd(&dir.join("stage.tmp"));
    let v = run_av(&publish_src(&src, &fwd(&dst), 1, 300, 9), "fails_av");
    let got = std::fs::read(&dst).unwrap();
    let staged = dir.join("stage.tmp").exists();
    eprintln!("[pub_1147] fail-if-exists v={v:?} target={got:?} staged={staged}");
    let _ = std::fs::remove_dir_all(&dir);
    // The platform returns its OS failure code; the ledger surfaces -8.
    assert_eq!(v, Value::I32(1008), "fail-if-exists refuses (-8)");
    assert_eq!(got, b"KEEP", "the existing target is untouched");
    assert!(staged, "the staging file survives (the caller cleans it up)");
}

#[test]
fn pub_1147_fail_if_exists_commits_onto_absent_target_av() {
    let dir = scratch("fresh");
    let dst = dir.join("target.bin");
    let src = fwd(&dir.join("stage.tmp"));
    let v = run_av(&publish_src(&src, &fwd(&dst), 1, 300, 11), "fresh_av");
    let got = std::fs::read(&dst).unwrap();
    let staged = dir.join("stage.tmp").exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "no-clobber commit onto an absent target");
    assert_eq!(got, payload(11, 300), "the target carries the staged bytes");
    assert!(!staged, "the staging file is consumed by the commit");
}

#[test]
fn pub_1147_cross_directory_staging_is_refused_av() {
    let dir = scratch("cross");
    let other = scratch("cross_other");
    let dst = dir.join("target.bin");
    let src = fwd(&other.join("stage.tmp"));
    let v = run_av(&publish_src(&src, &fwd(&dst), 0, 64, 3), "cross_av");
    let exists = dst.exists();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
    assert_eq!(v, Value::I32(1007), "cross-directory publish is refused (-7)");
    assert!(!exists, "no target appears");
}

/// One publish leg, driven by a separate PROCESS so the outer test gets real
/// OS-level concurrency (the AV executor is not `Send`). `#[ignore]` keeps it
/// out of the ordinary selection; the race test spawns the same binary with
/// `--ignored --exact` twice. Env: PUB_STAGING / PUB_DST / PUB_SEED / PUB_MODE.
#[test]
#[ignore]
fn pub_1147_race_helper() {
    let staging = std::env::var("PUB_STAGING").expect("PUB_STAGING");
    let dst = std::env::var("PUB_DST").expect("PUB_DST");
    let seed: i32 = std::env::var("PUB_SEED").unwrap().parse().unwrap();
    let mode: i32 = std::env::var("PUB_MODE").unwrap().parse().unwrap();
    let v = run_av(&publish_src(&staging, &dst, mode, 400, seed), &format!("race_{seed}"));
    assert_eq!(v, Value::I32(0), "helper publish {seed}");
}

/// Two concurrent no-clobber commits onto the SAME target from two real
/// PROCESSES: at most one succeeds, and the target carries exactly the
/// winner's bytes.
#[test]
fn pub_1147_concurrent_same_target_at_most_one_commit() {
    let dir = scratch("race");
    let dst = dir.join("target.bin");
    let exe = std::env::current_exe().expect("test binary");
    let spawn = |staging: &Path, seed: i32| {
        std::process::Command::new(&exe)
            .args(["--ignored", "--exact", "publish_1147::pub_1147_race_helper"])
            .env("PUB_STAGING", fwd(staging))
            .env("PUB_DST", fwd(&dst))
            .env("PUB_SEED", seed.to_string())
            .env("PUB_MODE", "1")
            .spawn()
            .expect("spawn helper")
    };
    let mut a = spawn(&dir.join("a.tmp"), 13);
    let mut b = spawn(&dir.join("b.tmp"), 77);
    let ca = a.wait().unwrap().code();
    let cb = b.wait().unwrap().code();
    let got = std::fs::read(&dst).ok();
    let staged = (dir.join("a.tmp").exists(), dir.join("b.tmp").exists());
    eprintln!("[pub_1147] race exits=({ca:?},{cb:?}) len={:?} staged={staged:?}", got.as_ref().map(|g| g.len()));
    let _ = std::fs::remove_dir_all(&dir);
    let winners = [ca, cb].iter().filter(|c| **c == Some(0)).count();
    assert_eq!(winners, 1, "exactly one no-clobber commit succeeds");
    let expected = if ca == Some(0) { payload(13, 400) } else { payload(77, 400) };
    assert_eq!(got, Some(expected), "the target is the winner's payload, byte-exact");
    assert!(staged.0 ^ staged.1, "exactly one staging file survives");
}

#[cfg(feature = "test-toolchain")]
fn build_a2r_exe(src: &str, tag: &str) -> std::path::PathBuf {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile(src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "pub1147", "app", 16 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("pub.exe");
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
    let _ = std::fs::remove_dir_all(&store);
    exe
}

#[cfg(feature = "test-toolchain")]
fn run_a2py(src: &str, tag: &str) -> String {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile(src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "pub1147", "app", 16 << 20, PythonTargetProvider, &prod,
    )
    .unwrap();
    let pdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    format!(
        "exit={:?} stdout={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim()
    )
}

#[cfg(feature = "test-toolchain")]
#[test]
fn pub_1147_a2r_overwrite_and_fail_legs() {
    let dir = scratch("a2r_legs");
    let dst = dir.join("target.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let ov = build_a2r_exe(
        &publish_src(&fwd(&dir.join("ov.tmp")), &fwd(&dst), 0, 300, 5),
        "a2r_ov",
    );
    let ov_out = std::process::Command::new(&ov).output().unwrap();
    let ov_text = String::from_utf8_lossy(&ov_out.stdout).trim().to_string();
    let after_ov = std::fs::read(&dst).unwrap();
    let ov_staged = dir.join("ov.tmp").exists();
    std::fs::write(&dst, b"KEEP").unwrap();
    let fl = build_a2r_exe(
        &publish_src(&fwd(&dir.join("fl.tmp")), &fwd(&dst), 1, 300, 6),
        "a2r_fl",
    );
    let fl_out = std::process::Command::new(&fl).output().unwrap();
    let fl_text = String::from_utf8_lossy(&fl_out.stdout).trim().to_string();
    let after_fl = std::fs::read(&dst).unwrap();
    let fl_staged = dir.join("fl.tmp").exists();
    eprintln!("[pub_1147] A2R ov={ov_text} fl={fl_text} staged=({ov_staged},{fl_staged})");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ov_text.contains("value:0"), "A2R overwrite: {ov_text}");
    assert_eq!(after_ov, payload(5, 300), "A2R overwrite carries the staged bytes");
    assert!(!ov_staged, "A2R overwrite consumes the staging file");
    assert!(fl_text.contains("value:1008"), "A2R fail-if-exists refuses (-8): {fl_text}");
    assert_eq!(after_fl, b"KEEP", "A2R keeps the existing target");
    assert!(fl_staged, "A2R keeps the staging file on refusal");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn pub_1147_a2py_overwrite_and_fail_legs() {
    let dir = scratch("a2py_legs");
    let dst = dir.join("target.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let ov = run_a2py(
        &publish_src(&fwd(&dir.join("ov.tmp")), &fwd(&dst), 0, 300, 5),
        "a2py_ov",
    );
    let after_ov = std::fs::read(&dst).unwrap();
    let ov_staged = dir.join("ov.tmp").exists();
    std::fs::write(&dst, b"KEEP").unwrap();
    let fl = run_a2py(
        &publish_src(&fwd(&dir.join("fl.tmp")), &fwd(&dst), 1, 300, 6),
        "a2py_fl",
    );
    let after_fl = std::fs::read(&dst).unwrap();
    let fl_staged = dir.join("fl.tmp").exists();
    eprintln!("[pub_1147] A2PY ov={ov} fl={fl} staged=({ov_staged},{fl_staged})");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ov.contains("value:"), "A2PY overwrite ran: {ov}");
    assert!(ov.contains("value:0"), "A2PY overwrite succeeds: {ov}");
    assert_eq!(after_ov, payload(5, 300), "A2PY overwrite carries the staged bytes");
    assert!(!ov_staged, "A2PY overwrite consumes the staging file");
    assert!(fl.contains("value:1008"), "A2PY fail-if-exists refuses (-8): {fl}");
    assert_eq!(after_fl, b"KEEP", "A2PY keeps the existing target");
    assert!(fl_staged, "A2PY keeps the staging file on refusal");
}
