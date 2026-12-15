//! PLAN-1283 (Wave 11-A): Six-backend conformance for `std.glob`, `std.diff`,
//! `std.template`, and `std.wcwidth`
//! (AV / AC bare-metal PE <= 512 KiB zero OS DLLs / A2R / A2PY / A2C / A2TS).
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
        .join("../../target/wave11a_1283")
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
        max_steps: 40_000_000,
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
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1283)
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
    eprintln!("[wave11a_devtools_1283] {tag} AC PE_BYTES={}", pe_bytes.len());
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
    let r_comp = ace_core::link::run_contained_output(&mut compiler).unwrap();
    assert!(r_comp.status.success(), "rustc: {}", String::from_utf8_lossy(&r_comp.stderr));
    let r_run = Command::new(&r_exe).output().unwrap();
    assert!(r_run.status.success(), "{tag} A2R exit={:?}", r_run.status.code());
    let r_stdout = String::from_utf8_lossy(&r_run.stdout);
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
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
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

#[test]
fn wave11a_1283_devtools_six_backends() {
    let glob_diff_src = r#"
use std.glob.glob_match
use std.glob.glob_match_path
use std.glob.glob_filter_lines
use std.diff.diff_lines
use std.diff.diff_eq_count
use std.diff.diff_del_count
use std.diff.diff_ins_count
use std.diff.diff_unified

fn main() int {
    // 1. std.glob
    if (!glob_match("*.at", "main.at")) { return 1 }
    if (glob_match("*.at", "main.rs")) { return 2 }
    if (!glob_match("f?le_[a-c][!0-9].txt", "file_bx.txt")) { return 3 }
    if (glob_match("f?le_[a-c][!0-9].txt", "file_b5.txt")) { return 4 }
    if (!glob_match_path("src/**/test_*.at", "src/a/b/test_cli.at")) { return 5 }
    if (glob_match_path("src/*/test_*.at", "src/a/b/test_cli.at")) { return 6 }
    let matched = glob_filter_lines("src/**/*.at", "src/a.at\nsrc/sub/b.at\nreadme.md")
    if (matched != "src/a.at\nsrc/sub/b.at") { return 7 }

    // 2. std.diff
    let ops = diff_lines("alpha\nbeta\ngamma", "alpha\ndelta\ngamma\neps")
    if (diff_eq_count(ops) != 2) { return 8 }
    if (diff_del_count(ops) != 1) { return 9 }
    if (diff_ins_count(ops) != 2) { return 10 }
    let patch = diff_unified("a.txt", "b.txt", "alpha\nbeta\ngamma", "alpha\ndelta\ngamma\neps")
    let exp_patch = "--- a.txt\n+++ b.txt\n@@ -1,3 +1,4 @@\n alpha\n-beta\n+delta\n gamma\n+eps\n"
    if (patch != exp_patch) {
        return 11
    }
    return 1283
}
"#;
    verify_all_six_backends("wave11a_glob_diff", glob_diff_src, &["bytes", "glob", "diff"], 1283);

    let tpl_wc_src = r#"
use std.template.tpl_escape_html
use std.template.tpl_render_kv
use std.wcwidth.wcwidth_cp
use std.wcwidth.wcswidth_str
use std.wcwidth.wcs_truncate
use std.wcwidth.wcs_pad_right

fn main() int {
    // 1. std.template
    if (tpl_escape_html("<a&\"b\">") != "&lt;a&amp;&quot;b&quot;&gt;") { return 1 }
    let kv = "name=<Ace>\nraw=<b>ok</b>\nshow=1\nhide=0\nitems=x,y"
    let rendered = tpl_render_kv("Hi {{name}} {{{raw}}} {{#if show}}Y{{/if}}{{#unless hide}}N{{/unless}} [{{#each items}}{{.}};{{/each}}]", kv)
    if (rendered != "Hi &lt;Ace&gt; <b>ok</b> YN [x;y;]") { return 2 }

    // 2. std.wcwidth
    if (wcwidth_cp(65) != 1) { return 3 }
    if (wcwidth_cp(768) != 0) { return 4 }     // combining acute accent
    if (wcwidth_cp(20013) != 2) { return 5 }   // CJK '中'
    if (wcswidth_str("A中B") != 4) { return 6 }
    let trunc = wcs_truncate("A中B", 3)
    if (wcswidth_str(trunc) != 3) { return 7 }
    let padded = wcs_pad_right("中", 4)
    if (wcswidth_str(padded + "") != 4 || padded != "中  ") { return 8 }
    return 1283
}
"#;
    verify_all_six_backends("wave11a_tpl_wc", tpl_wc_src, &["bytes", "template", "wcwidth"], 1283);
}
