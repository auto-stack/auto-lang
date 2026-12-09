//! PLAN-1185 T-05:
//! - V-01: Typed metadata (file/dir/Unicode/readonly/missing), directory cursor
//!   (empty EOF, early close), and unauthorized zero-dispatch.
//! - V-02: Bounded pure-Auto walk / walk_files / glob (*, ?, [...], **),
//!   absolute & `..` pattern rejection, narrow depth/entry budgets, real
//!   Windows directory junction no-follow (fixture outside worktree), and
//!   std.path Windows drive/UNC/Unicode components.
//! - V-03: Exclusive temp file/dir creation, collision non-overwrite, normal
//!   removal, keep=true preservation, and non-empty temp dir failure reporting.
//! - V-04: Same-source ordinary Auto consumer across AV, native AC PE,
//!   real `rustc` A2R, and real Python A2PY.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_net_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/fs1185/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_sys(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_sys_fs_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "rand" | "fs" | "file"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn fs_grants() -> Vec<String> {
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
        "platform.process.argv".into(),
    ]
}

fn run_av(src: &str, tag: &str, grants: &[String]) -> Result<(i32, Win32PlatformIo), String> {
    let prod = compile_sys(AssemblyBackend::Av, src);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => match value {
            Value::I32(v) => Ok((v, backend)),
            other => Err(format!("expected I32, got {other:?}")),
        },
        Ok((other, _)) => Err(format!("outcome {other:?}")),
        Err(e) => Err(format!("{e}")),
    }
}

fn escape_auto_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[test]
fn fs_1185_v01_metadata_and_cursor_av() {
    let t0 = Instant::now();
    let dir = scratch("v01_fixture");
    let empty_dir = dir.join("empty");
    std::fs::create_dir_all(&empty_dir).unwrap();
    let file_a = dir.join("hello.txt");
    std::fs::write(&file_a, b"hello-1185!").unwrap();
    let file_u = dir.join("测试-α.txt");
    std::fs::write(&file_u, b"12345").unwrap();
    let ro_file = dir.join("ro.txt");
    std::fs::write(&ro_file, b"ro").unwrap();
    let mut perms = std::fs::metadata(&ro_file).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro_file, perms).unwrap();

    let src = format!(
        r#"
use std.fs.fs_metadata
use std.fs.fs_dir_open
use std.fs.fs_dir_next
use std.fs.fs_dir_close

fn main() int {{
    let m_file = fs_metadata("{file_a}")
    if (!m_file.ok || m_file.kind != "file" || m_file.size_lo != 11 || m_file.size_hi != 0 || (m_file.mtime_hi == 0 && m_file.mtime_lo == 0) || m_file.is_link || m_file.read_only) {{ return 1 }}

    let m_u = fs_metadata("{file_u}")
    if (!m_u.ok || m_u.kind != "file" || m_u.size_lo != 5 || m_u.size_hi != 0) {{ return 2 }}

    let m_ro = fs_metadata("{ro_file}")
    if (!m_ro.ok || !m_ro.read_only) {{ return 3 }}

    let m_dir = fs_metadata("{dir}")
    if (!m_dir.ok || m_dir.kind != "dir" || m_dir.is_link) {{ return 4 }}

    let m_miss = fs_metadata("{dir}/missing_1185.txt")
    if (m_miss.ok || m_miss.err != "not_found") {{ return 5 }}

    let c_empty = fs_dir_open("{empty}")
    if (!c_empty.ok) {{ return 6 }}
    let e_empty = fs_dir_next(c_empty)
    let _c1 = fs_dir_close(c_empty)
    if (!e_empty.ok || !e_empty.eof) {{ return 7 }}

    let c_early = fs_dir_open("{dir}")
    if (!c_early.ok) {{ return 8 }}
    let e1 = fs_dir_next(c_early)
    let rc_close = fs_dir_close(c_early)
    if (!e1.ok || e1.eof || rc_close != 0) {{ return 9 }}

    return 0
}}
"#,
        file_a = escape_auto_str(&file_a),
        file_u = escape_auto_str(&file_u),
        ro_file = escape_auto_str(&ro_file),
        dir = escape_auto_str(&dir),
        empty = escape_auto_str(&empty_dir),
    );

    let (code, _) = run_av(&src, "v01_av", &fs_grants()).expect("v01 run_av");
    assert_eq!(code, 0, "V-01 exited with {code}");

    // Unauthorized run must reject before dispatch with zero OS calls.
    let unauth = run_av(&src, "v01_unauth", &[]);
    assert!(unauth.is_err(), "expected unauthorized error, got {unauth:?}");

    let mut perms_w = std::fs::metadata(&ro_file).unwrap().permissions();
    perms_w.set_readonly(false);
    let _ = std::fs::set_permissions(&ro_file, perms_w);
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[fs_1185] V-01 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn fs_1185_v02_walk_glob_and_junction_av() {
    let t0 = Instant::now();
    struct JunctionFixtureGuard {
        ext_root: PathBuf,
        junc: PathBuf,
    }
    impl Drop for JunctionFixtureGuard {
        fn drop(&mut self) {
            if self.junc.exists() {
                let _ = std::process::Command::new("cmd")
                    .args(["/c", "rmdir", &self.junc.to_string_lossy().replace('/', "\\")])
                    .output();
            }
            let _ = std::fs::remove_dir_all(&self.ext_root);
        }
    }
    // Link fixture lives strictly OUTSIDE any git worktree.
    let ext_root =
        std::env::temp_dir().join(format!("ace-1185-junction-fixture-{}", std::process::id()));
    let junc = ext_root.join("tree\\sub\\junc_target");
    let _fixture_guard = JunctionFixtureGuard {
        ext_root: ext_root.clone(),
        junc: junc.clone(),
    };
    if junc.exists() {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "rmdir", &junc.to_string_lossy().replace('/', "\\")])
            .output();
    }
    let _ = std::fs::remove_dir_all(&ext_root);
    let tree = ext_root.join("tree");
    let sub = tree.join("sub");
    let target = ext_root.join("external_target");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(tree.join("a1.at"), b"a1").unwrap();
    std::fs::write(tree.join("b2.txt"), b"b2").unwrap();
    std::fs::write(sub.join("c3.at"), b"c3").unwrap();
    std::fs::write(sub.join("note.md"), b"md").unwrap();
    std::fs::write(target.join("secret_inside_target.at"), b"x").unwrap();

    let mk = std::process::Command::new("cmd")
        .args([
            "/c",
            "mklink",
            "/J",
            &junc.to_string_lossy().replace('/', "\\"),
            &target.to_string_lossy().replace('/', "\\"),
        ])
        .output()
        .expect("mklink /J");
    assert!(
        mk.status.success(),
        "mklink /J failed: {}",
        String::from_utf8_lossy(&mk.stderr)
    );

    let src = format!(
        r#"
use std.fs.FsWalkResult
use std.fs.fs_metadata
use std.fs.fs_walk
use std.fs.fs_walk_files
use std.fs.fs_walk_count
use std.fs.fs_walk_entry_rel
use std.fs.fs_walk_entry_kind
use std.fs.fs_glob
use std.fs.fs_glob_match
use std.fs.fs_glob_validate_pattern
use std.path.join
use std.path.parent
use std.path.filename
use std.path.extension
use std.path.stem
use std.syscommon.ticks64

fn has_rel(res FsWalkResult, target Str) bool {{
    var i = 0
    let t64 = ticks64()
    for _k in t64 {{
        if (i >= res.count) {{ break }}
        if (fs_walk_entry_rel(res, i) == target) {{
            return true
        }}
        i = i + 1
    }}
    return false
}}

fn main() int {{
    let mj = fs_metadata("{junc}")
    if (!mj.ok || !mj.is_link || mj.kind != "dir_symlink") {{ return 1 }}

    let w = fs_walk("{tree}", 64, 128)
    if (!w.ok || w.truncated) {{ return 2 }}
    // Must not descend into external_target via junction
    if (has_rel(w, "sub/junc_target/secret_inside_target.at")) {{ return 3 }}
    if (!has_rel(w, "sub/junc_target")) {{ return 4 }}
    if (!has_rel(w, "sub/c3.at")) {{ return 5 }}

    let wf = fs_walk_files("{tree}", 64, 128)
    if (!wf.ok || fs_walk_count(wf) != 4) {{ return 6 }}

    let w_narrow = fs_walk("{tree}", 1, 2)
    if (!w_narrow.ok || !w_narrow.truncated || w_narrow.count != 2) {{ return 7 }}

    if (fs_glob_validate_pattern("/abs/*.at") != "pattern_absolute") {{ return 8 }}
    if (fs_glob_validate_pattern("C:\\foo\\*.at") != "pattern_absolute") {{ return 9 }}
    if (fs_glob_validate_pattern("a/../b.at") != "pattern_traversal") {{ return 10 }}

    if (!fs_glob_match("**/*.at", "sub/c3.at")) {{ return 11 }}
    if (!fs_glob_match("sub\\?[!0-2].at", "sub/c3.at")) {{ return 12 }}
    if (fs_glob_match("sub/[a-b]?.at", "sub/c3.at")) {{ return 13 }}

    let g = fs_glob("{tree}", "**/*.at", 64, 128)
    if (!g.ok || g.count != 2 || !has_rel(g, "a1.at") || !has_rel(g, "sub/c3.at")) {{ return 14 }}

    // Windows drive, UNC, and Unicode path components
    if (filename("C:\\work\\测试.txt") != "测试.txt") {{ return 15 }}
    if (extension("C:\\work\\测试.txt") != "txt") {{ return 16 }}
    if (stem("C:\\work\\测试.txt") != "测试") {{ return 17 }}
    if (parent("\\\\srv\\share\\dir\\f.bin") != "\\\\srv\\share\\dir") {{ return 18 }}
    if (join("C:\\work", "a.txt") != "C:\\work/a.txt") {{ return 19 }}

    return 0
}}
"#,
        junc = escape_auto_str(&junc),
        tree = escape_auto_str(&tree),
    );

    let res = run_av(&src, "v02_av", &fs_grants());
    // Remove ONLY the junction link first, then clean the fixture dir.
    let _ = std::process::Command::new("cmd")
        .args(["/c", "rmdir", &junc.to_string_lossy().replace('/', "\\")])
        .output();
    let _ = std::fs::remove_dir_all(&ext_root);

    let (code, _) = res.expect("v02 run_av");
    assert_eq!(code, 0, "V-02 exited with {code}");
    eprintln!(
        "[fs_1185] V-02 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn fs_1185_v03_temp_exclusive_and_cleanup_av() {
    let t0 = Instant::now();
    let dir = scratch("v03_fixture");
    let existing_file = dir.join("existing.tmp");
    std::fs::write(&existing_file, b"keep-me").unwrap();
    let existing_dir = dir.join("existing_dir");
    std::fs::create_dir_all(&existing_dir).unwrap();
    let non_empty_dir = dir.join("nonempty_dir");

    let src = format!(
        r#"
use std.fs.fs_temp_file_create_at
use std.fs.fs_temp_file_in
use std.fs.fs_temp_file_close
use std.fs.fs_temp_dir_create_at
use std.fs.fs_temp_dir_in
use std.fs.fs_temp_dir_close
use std.file.exists
use std.file.write_text

fn main() int {{
    // Collision must not overwrite existing file/dir
    let cf = fs_temp_file_create_at("{ef}")
    if (cf.ok || cf.err != "already_exists") {{ return 1 }}
    let cd = fs_temp_dir_create_at("{ed}")
    if (cd.ok || cd.err != "already_exists") {{ return 2 }}

    // Exclusive temp file create + auto-remove on close
    let tf1 = fs_temp_file_in("{dir}", "t1185-", 8)
    if (!tf1.ok || !exists(tf1.path)) {{ return 3 }}
    let c1 = fs_temp_file_close(tf1, false)
    if (!c1.ok || !c1.removed || exists(c1.path)) {{ return 4 }}

    // keep=true preserves temp file
    let tf2 = fs_temp_file_in("{dir}", "keep-", 8)
    if (!tf2.ok) {{ return 5 }}
    let c2 = fs_temp_file_close(tf2, true)
    if (!c2.ok || c2.removed || !exists(c2.path)) {{ return 6 }}

    // Exclusive temp dir create + empty removal
    let td1 = fs_temp_dir_in("{dir}", "d1185-", 8)
    if (!td1.ok || !exists(td1.path)) {{ return 7 }}
    let dc1 = fs_temp_dir_close(td1, false)
    if (!dc1.ok || !dc1.removed || exists(dc1.path)) {{ return 8 }}

    // Non-empty temp dir reports not_empty and path without masking
    let td2 = fs_temp_dir_create_at("{ned}")
    if (!td2.ok) {{ return 9 }}
    let wr = write_text("{ned}/inside.txt", "data")
    if (wr != 0) {{ return 10 }}
    let dc2 = fs_temp_dir_close(td2, false)
    if (dc2.ok || dc2.removed || dc2.err != "not_empty" || dc2.path != "{ned}") {{ return 11 }}

    return 0
}}
"#,
        ef = escape_auto_str(&existing_file),
        ed = escape_auto_str(&existing_dir),
        dir = escape_auto_str(&dir),
        ned = escape_auto_str(&non_empty_dir),
    );

    let (code, _) = run_av(&src, "v03_av", &fs_grants()).expect("v03 run_av");
    assert_eq!(code, 0, "V-03 exited with {code}");
    assert_eq!(
        std::fs::read(&existing_file).unwrap(),
        b"keep-me",
        "existing file was modified!"
    );
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[fs_1185] V-03 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn consumer_source(root: &Path) -> String {
    format!(
        r#"
use std.fs.fs_metadata
use std.fs.fs_metadata_json
use std.fs.fs_read_dir_json
use std.fs.fs_glob
use std.fs.fs_temp_file_in
use std.fs.fs_temp_file_close
use std.fs.fs_temp_dir_in
use std.fs.fs_temp_dir_close
use std.file.exists
use std.file.write_text
use std.text.contains

fn main() int {{
    let m = fs_metadata("{root}/alpha.txt")
    if (!m.ok || m.kind != "file" || m.size_lo != 5 || m.size_hi != 0) {{ return 1 }}
    let mj = fs_metadata_json("{root}/alpha.txt")
    if (!contains(mj, "\"is_file\":true")) {{ return 2 }}
    let rj = fs_read_dir_json("{root}")
    if (!contains(rj, "alpha.txt")) {{ return 3 }}
    let g = fs_glob("{root}", "**/*.at", 16, 64)
    if (!g.ok || g.count != 1) {{ return 4 }}

    let td = fs_temp_dir_in("{root}", "cdir-", 8)
    if (!td.ok) {{ return 5 }}
    let tf = fs_temp_file_in(td.path, "cfile-", 8)
    if (!tf.ok) {{ return 6 }}
    let cf = fs_temp_file_close(tf, false)
    if (!cf.ok || !cf.removed) {{ return 7 }}
    let cd = fs_temp_dir_close(td, false)
    if (!cd.ok || !cd.removed || exists(cd.path)) {{ return 8 }}

    return 0
}}
"#,
        root = escape_auto_str(root)
    )
}

fn setup_consumer_tree(tag: &str) -> PathBuf {
    let d = scratch(tag);
    std::fs::create_dir_all(d.join("nested")).unwrap();
    std::fs::write(d.join("alpha.txt"), b"alpha").unwrap();
    std::fs::write(d.join("nested/mod.at"), b"fn x() int { return 1 }").unwrap();
    d
}

#[test]
fn fs_1185_v04_consumer_av() {
    let t0 = Instant::now();
    let root = setup_consumer_tree("v04_av_tree");
    let (code, _) = run_av(&consumer_source(&root), "v04_av", &fs_grants()).expect("v04 av");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(code, 0, "V-04 AV exited with {code}");
    eprintln!(
        "[fs_1185] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn fs_1185_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let root = setup_consumer_tree("v04_ac_tree");
    let prod = compile_sys_fs_minimal(AssemblyBackend::Ac, &consumer_source(&root));
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &bdir,
            None,
            None,
            1185,
            &fs_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "file consumer must not import ws2_32.dll ({sym})"
        );
    }
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&bdir)
        .output()
        .expect("run AC PE");
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-04 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[fs_1185] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn fs_1185_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let root = setup_consumer_tree("v04_a2r_tree");
    let prod = compile_sys_fs_minimal(AssemblyBackend::A2R, &consumer_source(&root));
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "fs1185",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v04_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("fs1185.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-l", "advapi32", "-o"])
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
    let _ = std::fs::remove_dir_all(&root);
    assert!(text.contains("value:0"), "V-04 A2R consumer: {text}");
    eprintln!(
        "[fs_1185] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn fs_1185_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let root = setup_consumer_tree("v04_a2py_tree");
    let prod = compile_sys_fs_minimal(AssemblyBackend::A2Py, &consumer_source(&root));
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "fs1185",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    )
    .unwrap();
    let pdir = scratch("v04_a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let text = format!(
        "exit={:?} stdout={:?} stderr={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim(),
        String::from_utf8_lossy(&run.stderr).trim()
    );
    let _ = std::fs::remove_dir_all(&store);
    assert!(text.contains("value:0"), "V-04 A2PY consumer ({}): {text}", pdir.display());
    let _ = std::fs::remove_dir_all(&pdir);
    let _ = std::fs::remove_dir_all(&root);
    eprintln!(
        "[fs_1185] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
