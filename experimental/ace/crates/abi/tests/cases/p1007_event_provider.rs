//! PLAN-1007 T-C01 (C01-AV part 2c): an EVENT provider through the REAL
//! pipeline — annotations → bindgen → generated start shim → rustc cdylib
//! → loaded on the AV scheduler.
//!
//! Scope of this leg: the START half (the export the generated shim
//! provides, called with `(ctx, port, args)`). Completing the port from
//! inside a real provider DLL needs the host export `ace_port_complete`,
//! which is C02's wiring; here the provider only starts (or refuses) jobs.
#![cfg(windows)]

use ace_abi::rust_provider::RawLibrary;
use ace_av_core::av::{execute_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::foreign_exec::{EventStartFn, ForeignCallable, ForeignStub, ForeignStubTable};
use ace_foreign_contract::manual::AdmittedForeign;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Scope(std::path::PathBuf);
impl std::ops::Deref for Scope {
    type Target = std::path::Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Both functions take the host lanes `(ctx: i64, port: u64)`. `refuse`
/// answers the negative status it is given; `accept` answers 0 and the
/// job stays pending (nobody completes it in this leg). `begin` is a UNIT
/// job (`ret=unit`): its return is still the start status, the wait yields
/// no value.
const PROVIDER: &str = r#"//! auto-ffi provider p1007_event/1 target=x86_64-pc-windows-msvc profile=f0-text.v1
//!
//! PLAN-1007 C01: event starts.

// The annotation carries the DOTTED logical symbol; bindgen derives the
// physical export name (`p1007_refuse_v1`) from it.
// auto-ffi fn refuse symbol=p1007.refuse.v1 form=complete_event
pub fn refuse(_ctx: i64, _port: u64, code: i32) -> i32 {
    -code.abs()
}

// auto-ffi fn accept symbol=p1007.accept.v1 form=complete_event
pub fn accept(_ctx: i64, _port: u64, _w: i32) -> i32 {
    0
}

// auto-ffi fn begin symbol=p1007.begin.v1 form=complete_event ret=unit
pub fn begin(_ctx: i64, _port: u64, code: i32) -> i32 {
    if code < 0 { code } else { 0 }
}
"#;

const TASK: &str = "task W {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\n";

/// The REAL pipeline: build the cdylib, bind every export as the kind the
/// annotations declare. The scope keeps the build directory alive while
/// the library is loaded.
struct RealProvider {
    _scope: Scope,
    /// Keeps the image loaded: the bound exports are addresses in it.
    _library: RawLibrary,
    environment: AdmittedForeign,
    table: ForeignStubTable,
}

fn real_provider(tag: &str) -> RealProvider {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-event-{tag}-{}", std::process::id())));
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build =
        ace_abi::rust_provider::build_source(&scope, PROVIDER).expect("the Rust provider builds");
    assert!(
        build.manifest.functions.iter().all(|f| matches!(
            f.completion,
            Some(
                auto_bindgen::rust_import::RustCompletion::Event
                    | auto_bindgen::rust_import::RustCompletion::EventUnit
            )
        )),
        "every function imports as an event start"
    );
    assert_eq!(
        build
            .manifest
            .functions
            .iter()
            .filter(|f| f.completion == Some(auto_bindgen::rust_import::RustCompletion::EventUnit))
            .count(),
        1,
        "exactly `begin` is the unit job"
    );
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");
    assert!(
        environment
            .source_declarations_ref()
            .iter()
            .all(|decl| decl.is_event()),
        "the admitted manifest carries the event kind"
    );
    let library = RawLibrary::load(&build.cdylib).expect("the cdylib loads");
    let mut table = ForeignStubTable::new(1);
    for decl in environment.source_declarations_ref() {
        let export = build
            .manifest
            .functions
            .iter()
            .find(|f| f.export == decl.function.symbol)
            .map(|f| f.export.clone())
            .expect("provider function present in manifest");
        let raw = library
            .symbol(&export)
            .expect("the generated start export is present");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Event {
                    start: unsafe { std::mem::transmute::<_, EventStartFn>(raw) },
                },
                frame: false,
            })
            .expect("binds");
    }
    assert_eq!(table.generation(), 1);
    RealProvider {
        _scope: scope,
        _library: library,
        environment,
        table,
    }
}

fn compile(source: &str, provider: &RealProvider) -> ace_av_core::LoadedModule {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007.at",
        &caps,
        &provider.environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lowers");
    ace_av_core::mir_verify::verify_mir(&mir).expect("mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &provider.table)
        .expect("admits against the real provider")
}

fn run(source: &str, tag: &str, cancel_after: Option<Duration>) -> (ExecOutcome, Duration) {
    let provider = real_provider(tag);
    let loaded = compile(source, &provider);
    let mut table = provider.table;
    let cancel = Arc::new(CancelFlag::new(false));
    if let Some(delay) = cancel_after {
        let flag = Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let started = Instant::now();
    let (outcome, _) = execute_foreign(&loaded, &ExecLimits::default(), &cancel, &mut table)
        .expect("authorized run");
    (outcome, started.elapsed())
}

/// A refusal through the REAL generated shim: the provider's negative
/// status fails the await, exactly as the in-process stub does.
#[test]
fn real_event_start_refusal_fails_the_await() {
    let source = format!("{TASK}fn main() {{\n let f = refuse(8)\n let v = f.wait\n}}\n");
    let (outcome, _) = run(&source, "refuse", None);
    match outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -8"), "{message}");
        }
        other => panic!("expected the refusal to fail the await, got {other:?}"),
    }
}

/// An accepted start through the REAL generated shim: the chain parks on
/// the port (nobody completes it here) until the host cancels.
#[test]
fn real_event_start_parks_the_chain_until_cancel() {
    let source = format!("{TASK}fn main() {{\n let f = accept(640)\n let v = f.wait\n}}\n");
    let (outcome, elapsed) = run(&source, "accept", Some(Duration::from_millis(300)));
    assert!(
        matches!(outcome, ExecOutcome::Cancelled),
        "expected the parked chain to be cancelled, got {outcome:?}"
    );
    // It really parked: the run lived until the cancel.
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
}

/// A unit job that REFUSES through the REAL generated shim: the start
/// status survives `ret=unit`, and `f.wait` is where it is named.
#[test]
fn real_unit_job_refusal_fails_the_wait() {
    let source = format!("{TASK}fn main() {{\n let f = begin(-5)\n f.wait\n}}\n");
    let (outcome, _) = run(&source, "unit-refuse", None);
    match outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -5"), "{message}");
        }
        other => panic!("expected the refusal to fail the wait, got {other:?}"),
    }
}

/// An accepted unit job through the REAL generated shim: `f.wait` as a
/// statement parks the chain (nobody completes it in this leg) until the
/// host cancels.
#[test]
fn real_unit_job_wait_parks_the_chain_until_cancel() {
    let source = format!("{TASK}fn main() {{\n let f = begin(1)\n f.wait\n}}\n");
    let (outcome, elapsed) = run(&source, "unit-accept", Some(Duration::from_millis(300)));
    assert!(
        matches!(outcome, ExecOutcome::Cancelled),
        "expected the parked chain to be cancelled, got {outcome:?}"
    );
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
}

fn compile_and_run_a2r_real(source: &str, tag: &str) -> std::process::Command {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-event-a2r-{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&scope.0);
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build =
        ace_abi::rust_provider::build_source(&scope, PROVIDER).expect("the Rust provider builds");
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");

    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_a2r.at",
        &caps,
        &environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let view = ace_a2x_core::SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = ace_a2x_rust::lower_collections_program(&view, "main")
        .expect("lowers event program to A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = ace_a2x_rust::assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_a2r_real_sha",
        &cfg,
        "main",
    );

    let out_dir = scope.join("fileset");
    std::fs::create_dir_all(&out_dir).expect("fileset dir");
    for (name, content) in &fs.files {
        std::fs::write(out_dir.join(name), content).expect("write fileset");
    }
    let dll_name = build
        .cdylib
        .file_name()
        .expect("cdylib filename")
        .to_owned();
    let lib_src = build.cdylib.with_file_name("f0_text_provider.dll.lib");
    std::fs::copy(&build.cdylib, out_dir.join(&dll_name)).expect("stage cdylib");
    std::fs::copy(&lib_src, out_dir.join("f0_text_provider.lib")).expect("stage import lib");

    let exe = out_dir.join("p1007_a2r_real.exe");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut cmd = std::process::Command::new(&rustc);
    cmd.args([
        "--edition",
        "2021",
        "main.rs",
        "-o",
        exe.to_str().unwrap(),
        "-L",
        out_dir.to_str().unwrap(),
        "-l",
        "f0_text_provider",
    ]);
    cmd.current_dir(&out_dir);
    let compiled_bin = ace_core::link::run_deadlined_typed(
        &mut cmd,
        Duration::from_secs(120),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .expect("rustc spawn");
    assert_eq!(
        compiled_bin.exit_code,
        Some(0),
        "rustc failed: {}",
        String::from_utf8_lossy(&compiled_bin.stderr)
    );
    // Keep the temp scope on disk until the caller finishes running `exe` by
    // returning a command whose current_dir holds the staged DLL, and clean up
    // via a wrapper in the tests below.
    let _ = std::mem::ManuallyDrop::new(scope);
    let mut run_cmd = std::process::Command::new(exe);
    run_cmd.current_dir(out_dir);
    run_cmd
}

#[test]
fn real_a2r_event_start_refusal_fails_the_await() {
    let source = format!("{TASK}fn main() {{\n let f = refuse(8)\n let v = f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "refuse");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run a2r real binary");
    assert_eq!(out.status.code(), Some(70));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("status -8"), "{stderr}");
}

#[test]
fn real_a2r_unit_job_refusal_fails_the_wait() {
    let source = format!("{TASK}fn main() {{\n let f = begin(-5)\n f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "unit-refuse");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run a2r real binary");
    assert_eq!(out.status.code(), Some(70));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("status -5"), "{stderr}");
}

#[test]
fn real_a2r_event_start_parks_on_wait() {
    let source = format!("{TASK}fn main() {{\n let f = accept(640)\n let v = f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "accept-park");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let mut child = cmd.spawn().expect("spawn a2r real binary");
    std::thread::sleep(Duration::from_millis(250));
    let polled = child.try_wait().expect("poll child");
    assert!(
        polled.is_none(),
        "expected A2R binary to remain parked on uncompleted event port, got {polled:?}"
    );
    let _ = child.kill();
    let _ = child.wait();
}
