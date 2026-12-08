//! PLAN-1007 Phase B (`T-B01` & `T-B02`): Linux automatic binding/shim,
//! target/ABI/resource/callback contract verification, and real Auto source
//! dual-backend (`AV` + `A2R`) parity against both non-ROS and live ROS2 Humble
//! providers without modifying ACE core.
#![cfg(all(target_os = "linux", not(target_env = "musl")))]

use ace_abi::rust_provider::{
    build_cargo_provider, build_source, describe_rust_provider, f0_authority,
    inspect_rust_elf_cdylib, open_session_from_build, ros2_humble_provider_source, F0Session,
    RustProviderBuild,
};
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::foreign_exec::{
    ForeignCallable, ForeignDispatch, ForeignStub, ForeignStubTable, MAX_RUN_BYTES,
};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

struct Scope(PathBuf);

impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh_scope(tag: &str) -> Scope {
    let dir = std::env::temp_dir().join(format!(
        "p1007-phase-b-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp scope");
    Scope(dir)
}

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn spawn(mut cmd: Command) -> Self {
        cmd.process_group(0);
        let child = cmd.spawn().expect("spawn ROS2 child process");
        Self(Some(child))
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let pgid = child.id();
            if pgid > 1 {
                unsafe {
                    kill(-(pgid as i32), 15);
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            let _ = child.kill();
            if pgid > 1 {
                unsafe {
                    kill(-(pgid as i32), 9);
                }
            }
            let _ = child.wait();
        }
    }
}

const B01_PROVIDER: &str = r#"//! auto-ffi provider p1007_b01/1 target=x86_64-unknown-linux-gnu profile=f0-text.v1
//!
//! PLAN-1007 T-B01: Linux auto-bindgen pure, callback, and event-view provider.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);

fn buffers() -> &'static Mutex<BTreeMap<u64, Vec<u8>>> {
    static MAP: OnceLock<Mutex<BTreeMap<u64, Vec<u8>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn alloc_buf(mut bytes: Vec<u8>) -> (u64, *const u8, u64) {
    let owner = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let len = bytes.len() as u64;
    let ptr = bytes.as_mut_ptr() as *const u8;
    buffers().lock().expect("lock").insert(owner, bytes);
    (owner, ptr, len)
}

unsafe extern "C" fn release_buf(owner: u64) {
    RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
    buffers().lock().expect("lock").remove(&owner);
}

// auto-ffi fn b01_label_len symbol=p1007.b01.label_len.v1 form=pure ret=i32
pub fn b01_label_len(label: &str) -> i32 {
    label.len() as i32
}

// auto-ffi fn b01_cb_apply symbol=p1007.b01.cb_apply.v1 form=pure ret=i32
pub fn b01_cb_apply(cb: &F0Callback, ctx: i32, item: i32) -> i32 {
    cb.call(ctx, item)
}

// auto-ffi fn b01_fetch_view symbol=p1007.b01.fetch_view.v1 form=complete_event ret=view
pub fn b01_fetch_view(ctx: i64, port: u64, seed: i32, gen: i32) -> i32 {
    std::thread::spawn(move || {
        let mut data = vec![0u8; 65536];
        data[0] = (seed & 0xff) as u8;
        data[65535] = ((seed ^ 0x55) & 0xff) as u8;
        let (owner, ptr, len) = alloc_buf(data);
        let _ = ace_port_complete_view(ctx, port, ptr, len, owner, gen as u64, release_buf);
    });
    0
}

// auto-ffi fn b01_release_count symbol=p1007.b01.release_count.v1 form=pure ret=i32
pub fn b01_release_count(_tag: &str) -> i32 {
    RELEASE_COUNT.load(Ordering::SeqCst) as i32
}
"#;

const B02_PARITY_PROVIDER: &str = r#"//! auto-ffi provider p1007_b02/1 target=x86_64-unknown-linux-gnu profile=f0-text.v1
//!
//! PLAN-1007 T-B02: Linux AV + A2R dual-backend parity provider (pure + event + view).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);

fn buffers() -> &'static Mutex<BTreeMap<u64, Vec<u8>>> {
    static MAP: OnceLock<Mutex<BTreeMap<u64, Vec<u8>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn alloc_buf(mut bytes: Vec<u8>) -> (u64, *const u8, u64) {
    let owner = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let len = bytes.len() as u64;
    let ptr = bytes.as_mut_ptr() as *const u8;
    buffers().lock().expect("lock").insert(owner, bytes);
    (owner, ptr, len)
}

unsafe extern "C" fn release_buf(owner: u64) {
    RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
    buffers().lock().expect("lock").remove(&owner);
}

// auto-ffi fn b02_mix symbol=p1007.b02.mix.v1 form=pure ret=i32
pub fn b02_mix(label: &str, bias: i32) -> i32 {
    label.len() as i32 + bias
}

// auto-ffi fn b02_add_async symbol=p1007.b02.add_async.v1 form=complete_event
pub fn b02_add_async(ctx: i64, port: u64, a: i32, b: i32) -> i32 {
    std::thread::spawn(move || {
        let _ = ace_port_complete_i32(ctx, port, a + b);
    });
    0
}

// auto-ffi fn b02_notify_unit symbol=p1007.b02.notify_unit.v1 form=complete_event ret=unit
pub fn b02_notify_unit(ctx: i64, port: u64, _tag: i32) -> i32 {
    std::thread::spawn(move || {
        let _ = ace_port_complete_unit(ctx, port);
    });
    0
}

// auto-ffi fn b02_fetch_view symbol=p1007.b02.fetch_view.v1 form=complete_event ret=view
pub fn b02_fetch_view(ctx: i64, port: u64, seed: i32) -> i32 {
    std::thread::spawn(move || {
        let mut data = vec![0u8; 65536];
        data[0] = (seed & 0xff) as u8;
        data[4096] = ((seed + 13) & 0xff) as u8;
        data[65535] = ((seed ^ 0x3c) & 0xff) as u8;
        let (owner, ptr, len) = alloc_buf(data);
        let _ = ace_port_complete_view(ctx, port, ptr, len, owner, 1, release_buf);
    });
    0
}

// auto-ffi fn b02_release_count symbol=p1007.b02.release_count.v1 form=pure ret=i32
pub fn b02_release_count(_tag: &str) -> i32 {
    RELEASE_COUNT.load(Ordering::SeqCst) as i32
}
"#;

const SCHED_TASK_HEADER: &str =
    "task W {\n    on {\n        n int -> {\n            reply(n + 1)\n        }\n    }\n}\n";

fn caps_for_foreign_view() -> Vec<String> {
    vec![
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ]
}

fn run_av_program(session: &mut F0Session, source: &str) -> (ExecOutcome, String) {
    session.session.table().reset_run_bytes();
    let caps = caps_for_foreign_view();
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_phase_b.at",
        &caps,
        &session.admitted,
    )
    .unwrap_or_else(|ds| panic!("AV compile failed: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lower");
    ace_av_core::mir_verify::verify_mir(&mir).expect("verify_mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &mir.owner,
        session.session.table_shared(),
    )
    .expect("verify_abc_foreign");
    let grants: Vec<String> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.capability.clone())
        .chain(caps)
        .collect();
    let mut console = ace_av::console_host::ConsoleCapture::default();
    let cancel = Arc::new(CancelFlag::new(false));
    let (outcome, _) = execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        &cancel,
        &grants,
        &mut console,
        session.session.table(),
    )
    .expect("execute_console_foreign");
    assert!(
        session.session.table_shared().run_bytes() <= MAX_RUN_BYTES,
        "run_bytes exceeded budget"
    );
    (
        outcome,
        String::from_utf8_lossy(&console.stdout).to_string(),
    )
}

fn compile_and_run_linux_a2r(
    source: &str,
    tag: &str,
    build: &RustProviderBuild,
) -> (ExitStatus, String, String) {
    let scope = fresh_scope(&format!("a2r-{tag}"));
    let authority = f0_authority(build, 1);
    let admitted = build.manual.clone().admit(&authority).expect("admit");
    let caps = caps_for_foreign_view();
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_b02_a2r.at",
        &caps,
        &admitted,
    )
    .unwrap_or_else(|ds| panic!("A2R compile failed: {ds:?}"));
    let view = ace_a2x_core::SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = ace_a2x_rust::lower_collections_program(&view, "main")
        .expect("lower collections program to A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = ace_a2x_rust::assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_b02_a2r_sha",
        &cfg,
        "main",
    );

    let out_dir = scope.0.join("fileset");
    std::fs::create_dir_all(&out_dir).expect("create fileset dir");
    for (name, content) in &fs.files {
        std::fs::write(out_dir.join(name), content).expect("write generated file");
    }

    let file_name = build
        .cdylib
        .file_name()
        .and_then(|s| s.to_str())
        .expect("cdylib filename");
    let stem = file_name
        .strip_prefix("lib")
        .and_then(|s| s.strip_suffix(".so"))
        .unwrap_or_else(|| panic!("expected lib<name>.so, got {file_name}"));
    std::fs::copy(&build.cdylib, out_dir.join(file_name)).expect("stage Linux .so");

    let exe = out_dir.join("p1007_b02_a2r_bin");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compile_cmd = Command::new(&rustc);
    compile_cmd
        .args([
            "--edition",
            "2021",
            "main.rs",
            "-o",
            exe.to_str().expect("utf8 exe"),
            "-L",
            &format!("native={}", out_dir.display()),
            "-l",
            &format!("dylib={stem}"),
            "-C",
            &format!("link-arg=-Wl,-rpath,{}", out_dir.display()),
            "-C",
            "link-arg=-Wl,--no-as-needed",
        ])
        .current_dir(&out_dir);
    if Path::new("/opt/ros/humble/lib").is_dir() {
        compile_cmd.args(["-C", "link-arg=-Wl,-rpath-link,/opt/ros/humble/lib"]);
    }
    let built = ace_core::link::run_deadlined_typed(
        &mut compile_cmd,
        Duration::from_secs(120),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 20,
            stderr_max: 1 << 20,
        },
        vec![],
    )
    .expect("rustc spawn");
    assert_eq!(
        built.exit_code,
        Some(0),
        "Linux A2R rustc link failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );

    let out = Command::new(&exe)
        .current_dir(&out_dir)
        .output()
        .expect("execute compiled Linux A2R binary");
    (
        out.status,
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn strip_a2r_trailer(stdout: &str) -> String {
    stdout
        .strip_suffix("value:0\n")
        .unwrap_or_else(|| panic!("expected trailing `value:0\\n` from A2R, got {stdout:?}"))
        .to_string()
}

fn ros2_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("P1007_ROS2_PROVIDER_CACHE") {
        return PathBuf::from(dir);
    }
    PathBuf::from("/var/tmp/p1007-ros2-provider")
}

fn rustc_version_line() -> String {
    let out = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    assert!(out.status.success(), "rustc --version failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn cached_ros2_build() -> &'static RustProviderBuild {
    static BUILD: OnceLock<RustProviderBuild> = OnceLock::new();
    BUILD.get_or_init(|| {
        let src = ros2_humble_provider_source();
        let digest = auto_bindgen::rust_import::provider_digest(src);
        let root = ros2_cache_dir();
        std::fs::create_dir_all(&root).expect("create ros2 cache dir");
        let stamp_path = root.join(".provider_digest");
        let cdylib = root.join("cargo-unit/target/debug/libprovider_unit.so");
        let staticlib = root.join("cargo-unit/target/debug/libprovider_unit.a");
        let stamp_ok = std::fs::read_to_string(&stamp_path)
            .map(|s| s.trim() == digest)
            .unwrap_or(false);
        let build = if stamp_ok && cdylib.is_file() && staticlib.is_file() {
            describe_rust_provider(src, rustc_version_line(), cdylib, staticlib)
                .expect("describe cached ros2 provider")
        } else {
            let built = build_cargo_provider(&root, src).expect("build ros2_humble provider");
            std::fs::write(&stamp_path, &digest).expect("write digest stamp");
            built
        };
        let bytes = std::fs::read(&build.cdylib).expect("read ros2 .so");
        let elf = inspect_rust_elf_cdylib(&bytes).expect("inspect ros2 ELF64");
        assert!(elf.needed.iter().any(|n| n.starts_with("librcl.so")));
        build
    })
}

unsafe extern "C" fn cross_thread_callback_probe(
    target: extern "C" fn(i64, i64) -> i64,
    ctx: i64,
    item: i32,
) -> i32 {
    let raw = target as usize;
    let res = std::thread::spawn(move || {
        let cb: extern "C" fn(i64, i64) -> i64 = unsafe { std::mem::transmute(raw) };
        cb(ctx, i64::from(item))
    })
    .join()
    .expect("join cross-thread callback probe");
    if res == i64::MIN {
        1
    } else {
        -1
    }
}

#[test]
fn phase_b01_linux_auto_bindgen_abi_resource_and_callback_contract() {
    let scope = fresh_scope("b01");
    let build = build_source(&scope.0, B01_PROVIDER).expect("build Linux B01 provider via bindgen");
    assert_eq!(
        build.manifest.target,
        auto_bindgen::rust_import::F0_LINUX_TARGET
    );
    assert_eq!(
        build.manual.target,
        ace_foreign_contract::plan::LINUX_TARGET
    );
    assert_eq!(
        build.manual.callconv,
        ace_foreign_contract::plan::LINUX_CALLCONV
    );

    // 1. ELF64 dynamic export & DT_NEEDED audit.
    let bytes = std::fs::read(&build.cdylib).expect("read B01 .so");
    let elf = inspect_rust_elf_cdylib(&bytes).expect("inspect B01 ELF64");
    for f in &build.manifest.functions {
        assert!(
            elf.exports.contains(&f.export),
            "missing generated export `{}`",
            f.export
        );
    }
    assert!(elf.needed.iter().any(|n| n.starts_with("libc.so")));

    // 2. Target/ABI negative controls: Windows manifest on Linux & mismatched callconv.
    let win_src = B01_PROVIDER.replacen(
        "target=x86_64-unknown-linux-gnu",
        "target=x86_64-pc-windows-msvc",
        1,
    );
    let win_manifest = auto_bindgen::rust_import::import(&win_src).expect("import windows shape");
    let win_shim = auto_bindgen::rust_import::generate_shim(&win_manifest);
    assert!(
        auto_bindgen::rust_import::to_manual_manifest_for_target(
            &win_manifest,
            "f0-rust-provider/1",
            &auto_bindgen::rust_import::provider_digest(&win_src),
            &auto_bindgen::rust_import::shim_digest(&win_shim),
            auto_bindgen::rust_import::F0_LINUX_TARGET,
        )
        .is_err(),
        "Windows target manifest must be rejected under Linux expected target"
    );

    let mut bad_callconv = build.manual.clone();
    bad_callconv.callconv = "windows-x64".into();
    assert!(
        bad_callconv.validate().is_err(),
        "Linux target with win64 callconv must fail ManualManifest::validate()"
    );

    let tampered = B01_PROVIDER.replacen(
        "// auto-ffi fn b01_fetch_view symbol=p1007.b01.fetch_view.v1 form=complete_event ret=view",
        "// auto-ffi fn b01_fetch_view symbol=p1007.b01.fetch_view.v1 form=pure ret=i32",
        1,
    );
    assert!(
        auto_bindgen::rust_import::import(&tampered).is_err(),
        "tampered event-lane annotation must be rejected by rust_import"
    );

    // 3. Callback contract: same-thread F0Callback succeeds; cross-thread trampoline rejects (i64::MIN).
    let mut session = open_session_from_build(&build, 1).expect("open B01 Linux session");
    let cb_decl = session
        .admitted
        .source_declarations_ref()
        .iter()
        .find(|d| d.name == "b01_cb_apply")
        .expect("cb_apply admitted")
        .clone();
    let ok_cb = session
        .session
        .table()
        .dispatch_callback(&cb_decl, 10, 7, |ctx, item| Some(ctx + item))
        .expect("same-thread callback succeeds");
    assert_eq!(ok_cb, ForeignDispatch::PureI32(17));

    let mut cross_table = ForeignStubTable::new(1);
    cross_table
        .insert(ForeignStub {
            provider: cb_decl.provider.clone(),
            symbol: cb_decl.function.symbol.clone(),
            content_version: cb_decl.content_version.clone(),
            generation: 1,
            callable: ForeignCallable::Callback(cross_thread_callback_probe),
            frame: false,
        })
        .expect("insert cross-thread stub");
    let host_invocations = AtomicUsize::new(0);
    let cross_res = cross_table
        .dispatch_callback(&cb_decl, 10, 7, |ctx, item| {
            host_invocations.fetch_add(1, Ordering::SeqCst);
            Some(ctx + item)
        })
        .expect("cross-thread probe completes cleanly");
    assert_eq!(
        cross_res,
        ForeignDispatch::PureI32(1),
        "cross-thread trampoline must return i64::MIN"
    );
    assert_eq!(
        host_invocations.load(Ordering::SeqCst),
        0,
        "host closure must never execute on a foreign OS thread"
    );

    // 4. Resource contract: valid ForeignView succeeds & releases once; stale generation,
    // out-of-bounds view_at, and double view_close fail closed without leaking.
    let ok_src = r#"
fn main() {
    let n = b01_label_len("humble")
    let v = b01_fetch_view(33, 1).wait
    print(n)
    print(view_len(v))
    print(view_at(v, 0))
    print(view_at(v, 65535))
    view_close(v)
    print(b01_release_count("after"))
}
"#;
    let (ok_out, ok_stdout) = run_av_program(&mut session, ok_src);
    assert!(matches!(ok_out, ExecOutcome::Success { .. }), "{ok_out:?}");
    assert_eq!(ok_stdout, "6\n65536\n33\n116\n1\n");

    // Stale generation (gen=99 on session gen=1) fails with -12 and still releases owner once.
    let stale_src = r#"
fn main() {
    let v = b01_fetch_view(12, 99).wait
    print(view_len(v))
}
"#;
    let (stale_out, _) = run_av_program(&mut session, stale_src);
    assert!(
        matches!(stale_out, ExecOutcome::Error { ref message, .. } if message.contains("-12")),
        "expected stale generation rejection (-12), got {stale_out:?}"
    );
    let (rel_out, rel_stdout) = run_av_program(
        &mut session,
        "fn main() {\n    print(b01_release_count(\"stale\"))\n}\n",
    );
    assert!(matches!(rel_out, ExecOutcome::Success { .. }));
    assert_eq!(
        rel_stdout, "2\n",
        "rejected stale-generation view must invoke release exactly once"
    );

    // Double view_close fails closed.
    let dbl_close_src = r#"
fn main() {
    let v = b01_fetch_view(5, 1).wait
    view_close(v)
    view_close(v)
}
"#;
    let (dbl_out, _) = run_av_program(&mut session, dbl_close_src);
    assert!(
        !matches!(dbl_out, ExecOutcome::Success { .. }),
        "double view_close must not succeed: {dbl_out:?}"
    );

    // Out-of-bounds view_at fails closed and releases owner on teardown.
    let oob_src = r#"
fn main() {
    let v = b01_fetch_view(5, 1).wait
    print(view_at(v, 65536))
}
"#;
    let (oob_out, _) = run_av_program(&mut session, oob_src);
    assert!(
        !matches!(oob_out, ExecOutcome::Success { .. }),
        "out-of-bounds view_at must fail closed: {oob_out:?}"
    );
}

#[test]
fn phase_b02_linux_av_and_a2r_dual_backend_parity() {
    let scope = fresh_scope("b02-nonros");
    let build = build_source(&scope.0, B02_PARITY_PROVIDER).expect("build B02 Linux provider");
    let source = format!(
        "{SCHED_TASK_HEADER}\
fn main() {{\n\
    let m = b02_mix(\"ros2-b02\", 10)\n\
    let s = b02_add_async(19, 23).wait\n\
    b02_notify_unit(0).wait\n\
    let v = b02_fetch_view(71).wait\n\
    print(m)\n\
    print(s)\n\
    print(view_len(v))\n\
    print(view_at(v, 0))\n\
    print(view_at(v, 4096))\n\
    print(view_at(v, 65535))\n\
    view_close(v)\n\
    print(b02_release_count(\"done\"))\n\
}}\n"
    );

    let mut av_session = open_session_from_build(&build, 1).expect("open B02 AV session");
    let (av_outcome, av_stdout) = run_av_program(&mut av_session, &source);
    assert!(
        matches!(av_outcome, ExecOutcome::Success { .. }),
        "AV failed: {av_outcome:?}"
    );
    assert_eq!(av_stdout, "18\n42\n65536\n71\n84\n123\n1\n");

    let (a2r_status, a2r_raw_stdout, a2r_stderr) =
        compile_and_run_linux_a2r(&source, "nonros", &build);
    assert!(
        a2r_status.success(),
        "Linux A2R failed: status={a2r_status:?} stderr={a2r_stderr}"
    );
    let a2r_stdout = strip_a2r_trailer(&a2r_raw_stdout);
    assert_eq!(
        a2r_stdout, av_stdout,
        "Linux AV and A2R must produce identical output on the same Auto source"
    );
}

#[test]
#[ignore = "requires Linux ROS2 Humble environment (/opt/ros/humble) + cached rclrs cargo-home"]
fn phase_b02_ros2_humble_av_and_a2r_same_source_parity_and_negatives() {
    let build = cached_ros2_build();
    let srv_bin = "/opt/ros/humble/lib/demo_nodes_cpp/add_two_ints_server";
    assert!(
        Path::new(srv_bin).is_file(),
        "official Humble C++ add_two_ints_server not found at {srv_bin}"
    );
    let mut cmd = Command::new(srv_bin);
    cmd.args([
        "--ros-args",
        "-r",
        "__node:=p1007_b02_add_server",
        "-r",
        "add_two_ints:=/p1007/b02_add_two_ints",
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    let _server = ChildGuard::spawn(cmd);

    let shared_source = format!(
        "{SCHED_TASK_HEADER}\
fn main() {{\n\
    let init = ros_init(\"ace_b02_node\", 1)\n\
    let svc = ros_set_topic(\"/p1007/b02_add_two_ints\")\n\
    let s1 = ros_add_two_ints(41, 1, svc, 8000).wait\n\
    let s2 = ros_add_two_ints(-17, 5, svc, 8000).wait\n\
    let topic = ros_set_topic(\"/p1007/b02_img\")\n\
    let sub = ros_sub_image_start(topic, 1, 8, 0).wait\n\
    let matched = ros_pub_prepare(\"/p1007/b02_img\", 1, 1)\n\
    let m1 = ros_meter_begin(\"64k\", 32768)\n\
    let p1 = ros_pub_image(\"/p1007/b02_img\", 65536, 11)\n\
    let v1 = ros_sub_recv(sub, 5000).wait\n\
    let n1 = view_len(v1)\n\
    let b1_0 = view_at(v1, 0)\n\
    let b1_last = view_at(v1, 65535)\n\
    view_close(v1)\n\
    let prov_large_64k = ros_meter_stat(\"m\", 0)\n\
    let m2 = ros_meter_begin(\"1m\", 524288)\n\
    let p2 = ros_pub_image(\"/p1007/b02_img\", 1048576, 29)\n\
    let v2 = ros_sub_recv(sub, 5000).wait\n\
    let n2 = view_len(v2)\n\
    let b2_0 = view_at(v2, 0)\n\
    let b2_last = view_at(v2, 1048575)\n\
    view_close(v2)\n\
    let prov_large_1m = ros_meter_stat(\"m\", 0)\n\
    ros_sub_stop(sub).wait\n\
    ros_shutdown(0).wait\n\
    let live_after = ros_meter_stat(\"m\", 3)\n\
    print(init)\n\
    print(s1)\n\
    print(s2)\n\
    print(matched)\n\
    print(m1)\n\
    print(p1)\n\
    print(n1)\n\
    print(b1_0)\n\
    print(b1_last)\n\
    print(prov_large_64k)\n\
    print(m2)\n\
    print(p2)\n\
    print(n2)\n\
    print(b2_0)\n\
    print(b2_last)\n\
    print(prov_large_1m)\n\
    print(live_after)\n\
}}\n"
    );

    // 1. AV leg on Linux against live ROS2 Humble.
    let mut av_session = std::mem::ManuallyDrop::new(
        open_session_from_build(build, 1).expect("open ROS2 AV session"),
    );
    let (av_out, av_stdout) = run_av_program(&mut av_session, &shared_source);
    assert!(
        matches!(av_out, ExecOutcome::Success { .. }),
        "ROS2 AV parity run failed: {av_out:?} stdout={av_stdout:?}"
    );

    // 2. A2R leg on Linux compiling and executing the exact same Auto source.
    let (a2r_status, a2r_raw_stdout, a2r_stderr) =
        compile_and_run_linux_a2r(&shared_source, "ros2-parity", build);
    assert!(
        a2r_status.success(),
        "ROS2 A2R parity run failed: status={a2r_status:?} stderr={a2r_stderr}"
    );
    let a2r_stdout = strip_a2r_trailer(&a2r_raw_stdout);
    assert_eq!(
        a2r_stdout, av_stdout,
        "ROS2 AV and A2R outputs diverged:\nAV:\n{av_stdout}\nA2R:\n{a2r_stdout}"
    );
    let lines: Vec<i32> = av_stdout
        .lines()
        .map(|l| l.trim().parse::<i32>().expect("numeric stdout"))
        .collect();
    assert_eq!(lines[0], 1, "ros_init");
    assert_eq!(lines[1], 42, "41 + 1");
    assert_eq!(lines[2], -12, "-17 + 5");
    assert_eq!(lines[6], 65536);
    assert_eq!(lines[9], 0, "64KiB zero-copy large allocs");
    assert_eq!(lines[12], 1048576);
    assert_eq!(lines[15], 0, "1MiB zero-copy large allocs");
    assert_eq!(lines[16], 0, "live owners after ros_shutdown");

    // 3. Dual-backend negative controls: absent service (-110) and QoS mismatch (-110).
    let absent_src = format!(
        "{SCHED_TASK_HEADER}\
fn main() {{\n\
    let init = ros_init(\"ace_b02_absent\", 1)\n\
    let svc = ros_set_topic(\"/p1007/b02_absent_srv\")\n\
    print(init)\n\
    let s = ros_add_two_ints(1, 2, svc, 400).wait\n\
    print(s)\n\
}}\n"
    );
    let (av_abs, _) = run_av_program(&mut av_session, &absent_src);
    assert!(
        matches!(av_abs, ExecOutcome::Error { ref message, .. } if message.contains("-110")),
        "AV absent service should fail with -110, got {av_abs:?}"
    );
    let _ = run_av_program(
        &mut av_session,
        "fn main() {\n    ros_shutdown(0).wait\n}\n",
    );
    let (a2r_abs_status, a2r_abs_out, a2r_abs_err) =
        compile_and_run_linux_a2r(&absent_src, "ros2-absent", build);
    assert!(
        !a2r_abs_status.success()
            && (a2r_abs_err.contains("-110") || a2r_abs_out.contains("-110")),
        "A2R absent service should fail with -110: status={a2r_abs_status:?} out={a2r_abs_out:?} err={a2r_abs_err:?}"
    );

    let qos_src = format!(
        "{SCHED_TASK_HEADER}\
fn main() {{\n\
    let init = ros_init(\"ace_b02_qos\", 1)\n\
    let topic = ros_set_topic(\"/p1007/b02_qos_mismatch\")\n\
    let sub = ros_sub_image_start(topic, 1, 4, 0).wait\n\
    let pub1 = ros_pub_image(\"/p1007/b02_qos_mismatch\", 65536, 3)\n\
    let v = ros_sub_recv(sub, 500).wait\n\
    print(init)\n\
    print(pub1)\n\
    print(view_len(v))\n\
}}\n"
    );
    let (av_qos, _) = run_av_program(&mut av_session, &qos_src);
    assert!(
        matches!(av_qos, ExecOutcome::Error { ref message, .. } if message.contains("-110")),
        "AV QoS mismatch should fail with -110, got {av_qos:?}"
    );
    let _ = run_av_program(
        &mut av_session,
        "fn main() {\n    ros_shutdown(0).wait\n}\n",
    );
    let (a2r_qos_status, a2r_qos_out, a2r_qos_err) =
        compile_and_run_linux_a2r(&qos_src, "ros2-qos", build);
    assert!(
        !a2r_qos_status.success()
            && (a2r_qos_err.contains("-110") || a2r_qos_out.contains("-110")),
        "A2R QoS mismatch should fail with -110: status={a2r_qos_status:?} out={a2r_qos_out:?} err={a2r_qos_err:?}"
    );
    eprintln!(
        "T-B02 ROS2 DUAL-BACKEND PARITY PASS: AV == A2R ({} lines, 64KiB/1MiB large_allocs=0, live_after=0, absent/QoS=-110 on both)",
        lines.len()
    );
}
