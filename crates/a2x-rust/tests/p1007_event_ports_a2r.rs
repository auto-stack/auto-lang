//! PLAN-1007 T-C01 (C01-A2R): external event jobs on the A2R lane.
//!
//! Compiles scheduler Auto source against the SAME admitted `ManualManifest`
//! (`Completion::Event` and `Completion::EventUnit`) used on the AV lane,
//! lowers through `ace-a2x-rust` (`lower_collections_program` /
//! `assemble_collections_file_set` and `lower_language_program` /
//! `assemble_language_file_set`), compiles the emitted Rust fileset with
//! real `rustc --edition 2021`, and executes the resulting native binary.

use ace_a2x_core::target::{Family, TargetProvider};
use ace_a2x_core::SemanticView;
use ace_a2x_rust::foreign_bridge::wrapper_source;
use ace_a2x_rust::{
    assemble_collections_file_set, assemble_language_file_set, canonical_execution_config,
    lower_collections_program, lower_language_program, RustTargetProvider,
};
use ace_core::source::adapter::{
    compile_language_source_with_foreign, compile_scheduler_source_with_foreign,
};
use ace_foreign_contract::manual::{
    AdmittedForeign, HostAuthority, ManualDecl, ManualManifest, SourceDecl, MANUAL_SCHEMA_V2,
};
use ace_foreign_contract::resource::{
    FieldKind, ResKind, ResOut, ResourceForm, ResourceSig, ViewRole, RESOURCE_SIG_FORMAT,
};
use ace_foreign_contract::{
    Completion, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const SYMBOL: &str = "p1007_fetch_v1";
const UNIT_SYMBOL: &str = "p1007_start_v1";
const PLAIN_SYMBOL: &str = "p1007_plain_v1";

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

struct Scope(PathBuf);
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_scope(tag: &str) -> Scope {
    let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("p1007_a2r_{tag}_{}_{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    Scope(dir)
}

fn manifest() -> ManualManifest {
    ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "p1007-event/1".into(),
        provider: "p1007_event".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: ace_foreign_contract::plan::TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "rust/p1007_event".into(),
            content_version: "c".repeat(16),
            source: FactsSource::Typed {
                id: "p1007-event/1".into(),
            },
            functions: vec![
                FnFact {
                    completion: Some(Completion::Event),
                    symbol: SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
                FnFact {
                    completion: Some(Completion::EventUnit),
                    symbol: UNIT_SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
                FnFact {
                    completion: None,
                    symbol: PLAIN_SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
            ],
            effects: vec!["checked".into()],
            capabilities: vec![
                ace_foreign_contract::manual::SOURCE_CAP.into(),
                ace_foreign_contract::resource::RESOURCE_CAP.into(),
            ],
        },
        declarations: vec![
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_fetch".into(),
                symbol: SYMBOL.into(),
            },
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_start".into(),
                symbol: UNIT_SYMBOL.into(),
            },
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_plain".into(),
                symbol: PLAIN_SYMBOL.into(),
            },
        ],
    }
}

fn authority(m: &ManualManifest) -> HostAuthority {
    HostAuthority {
        review_id: m.review_id.clone(),
        contract_digest: m.contract_digest().unwrap(),
        provider: m.provider.clone(),
        provider_digest: "d".repeat(64),
        header_digest: m.header_digest.clone(),
        physical_table_digest: m.physical_table_digest.clone(),
        target: m.target.clone(),
        capabilities: m.facts.capabilities.iter().cloned().collect(),
        available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
        binding_generation: 1,
    }
}

fn admitted_manifest() -> AdmittedForeign {
    let m = manifest();
    m.clone().admit(&authority(&m)).expect("admits")
}

fn compile_and_run_a2r(
    tag: &str,
    src: &str,
    provider_impl_rs: &str,
    custom_main_rs: Option<&str>,
) -> (Option<i32>, String, String) {
    let scope = temp_scope(tag);
    let admitted = admitted_manifest();
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = compile_scheduler_source_with_foreign(src, "p1007_a2r.at", &caps, &admitted)
        .unwrap_or_else(|ds| {
            panic!(
                "compile failed: {}",
                ds.iter()
                    .map(|d| d.render("p1007_a2r.at", src))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    let view = SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = lower_collections_program(&view, "main").expect("lower_collections_program");
    let cfg = canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_a2r_sha",
        &cfg,
        "main",
    );
    write_compile_and_run(&scope.0, &fs.files, provider_impl_rs, custom_main_rs)
}

fn compile_and_run_lang_a2r(
    tag: &str,
    src: &str,
    provider_impl_rs: &str,
) -> (Option<i32>, String, String) {
    let scope = temp_scope(tag);
    let admitted = admitted_manifest();
    let caps = [
        "ac.source.language.av/v1".to_string(),
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = compile_language_source_with_foreign(src, "p1007_lang_a2r.at", &caps, &admitted)
        .unwrap_or_else(|ds| {
            panic!(
                "compile failed: {}",
                ds.iter()
                    .map(|d| d.render("p1007_lang_a2r.at", src))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    let view = SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").expect("lower_language_program");
    let cfg = canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = assemble_language_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_lang_a2r_sha",
        &cfg,
        "main",
    );
    write_compile_and_run(&scope.0, &fs.files, provider_impl_rs, None)
}

fn write_compile_and_run(
    dir: &Path,
    files: &[(String, String)],
    provider_impl_rs: &str,
    custom_main_rs: Option<&str>,
) -> (Option<i32>, String, String) {
    for (name, content) in files {
        if name == "main.rs" {
            let base = custom_main_rs.unwrap_or(content.as_str());
            let mut full_main = String::new();
            full_main.push_str(base);
            full_main.push_str("\nmod provider_impl {\n");
            full_main.push_str(provider_impl_rs);
            full_main.push_str("\n}\n");
            std::fs::write(dir.join(name), full_main).expect("write main.rs");
        } else {
            std::fs::write(dir.join(name), content).expect("write fileset file");
        }
    }
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let exe = dir.join("p1007_a2r_test.exe");
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(dir);
    let compiled = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        compiled.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&exe)
        .current_dir(dir)
        .output()
        .expect("run compiled binary");
    (
        run.status.code(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

/// Concurrent task + background provider thread completing an i32 event port;
/// duplicate completion returns `DropLate` and unknown ports return `UnknownPort`.
#[test]
fn a2r_park_then_complete_concurrent_with_task() {
    let src = r#"task W {
    on {
        n int -> {
            print(n)
            reply(n + 1)
        }
    }
}
fn main() {
    let f = p1007_fetch(1001)
    let w = Task.spawn("W", 4)
    let a = w.ask(41)
    let v = f.wait
    print(v)
    let r = a.wait
    print(r)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{
        a2x_sched_event_complete_i32, A2xEventDisposition,
    };
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, args: *const i32, argc: u8) -> i32 {
        assert_eq!(argc, 1);
        assert_eq!(*args, 1001);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            assert_eq!(a2x_sched_event_complete_i32(port, 101), A2xEventDisposition::Publish);
            assert_eq!(a2x_sched_event_complete_i32(port, 202), A2xEventDisposition::DropLate);
            assert_eq!(a2x_sched_event_complete_i32(0xDEAD_BEEF, 1), A2xEventDisposition::UnknownPort);
        });
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("park_complete", src, provider, None);
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "41\n101\n42\nvalue:0\n", "stderr={stderr}");
}

/// Same source lowered through the ordinary-language A2R channel (`lang_channel`)
/// also executes the concurrent task + event completion cleanly.
#[test]
fn a2r_lang_channel_event_job_completes() {
    let src = r#"use.rs p1007_event
task W {
    on {
        n int -> {
            reply(n + 1)
        }
    }
}
fn main() int {
    let w = Task.spawn("W", 4)
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
    let r = w.ask(10).wait
    print(r)
    return 0
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_i32, A2xEventDisposition};
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            assert_eq!(a2x_sched_event_complete_i32(port, 55), A2xEventDisposition::Publish);
        });
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_lang_a2r("lang_channel", src, provider);
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "55\n11\nvalue:0\n", "stderr={stderr}");
}

/// Completion posted synchronously inside `start` (before `.wait` runs) is
/// kept without losing the wake or deadlocking on the registry mutex.
#[test]
fn a2r_completion_before_park_is_kept() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_i32, A2xEventDisposition};
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        assert_eq!(a2x_sched_event_complete_i32(port, 77), A2xEventDisposition::Publish);
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("early_complete", src, provider, None);
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "77\nvalue:0\n", "stderr={stderr}");
}

/// `ret=unit` (`Completion::EventUnit`) waits as `f.wait` statement and resumes
/// once `a2x_sched_event_complete_unit` publishes; duplicate completion drops.
#[test]
fn a2r_unit_job_waits_as_statement() {
    let src = r#"task W {
    on { n int -> { reply(n + 1) } }
}
fn main() {
    let f = p1007_start(1001)
    f.wait
    print("done")
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_unit, A2xEventDisposition};
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(25));
            assert_eq!(a2x_sched_event_complete_unit(port), A2xEventDisposition::Publish);
            assert_eq!(a2x_sched_event_complete_unit(port), A2xEventDisposition::DropLate);
        });
        0
    }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("unit_wait", src, provider, None);
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "done\nvalue:0\n", "stderr={stderr}");
}

/// Negative start status (refusal) fails at `.wait` for both i32 and unit jobs,
/// skipping subsequent code and treating any late completion as `DropLate`.
#[test]
fn a2r_refused_i32_and_unit_jobs_fail_at_wait() {
    let src_i32 = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(2001)
    let v = f.wait
    print(v)
}
"#;
    let provider_i32 = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_i32, A2xEventDisposition};
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        // Attempting to complete after refusal must be DropLate once start_event settles.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let _ = a2x_sched_event_complete_i32(port, 999);
        });
        -7
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("refuse_i32", src_i32, provider_i32, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("external job refused with status -7"),
        "stderr={stderr}"
    );

    let src_unit = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_start(2001)
    f.wait
    print("unreachable")
}
"#;
    let provider_unit = r#"
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 {
        -7
    }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("refuse_unit", src_unit, provider_unit, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(!stdout.contains("unreachable"), "stdout={stdout}");
    assert!(
        stderr.contains("external job refused with status -7"),
        "stderr={stderr}"
    );
}

/// Positive start status (shim panic convention) fails at `.wait` for both i32 and unit jobs.
#[test]
fn a2r_failed_start_i32_and_unit_jobs_fail_at_wait() {
    let src_i32 = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(3001)
    let v = f.wait
    print(v)
}
"#;
    let provider = r#"
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 1 }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 1 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("fail_start_i32", src_i32, provider, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("event provider failed to start the job (status 1)"),
        "stderr={stderr}"
    );

    let src_unit = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_start(3001)
    f.wait
    print("unreachable")
}
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("fail_start_unit", src_unit, provider, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(!stdout.contains("unreachable"), "stdout={stdout}");
    assert!(
        stderr.contains("event provider failed to start the job (status 1)"),
        "stderr={stderr}"
    );
}

/// Status completion (`a2x_sched_event_complete_status`) fails `.wait` with
/// the named status message.
#[test]
fn a2r_status_completion_fails_at_wait() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_status, A2xEventDisposition};
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            assert_eq!(a2x_sched_event_complete_status(port, -9), A2xEventDisposition::Publish);
        });
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("status_fail", src, provider, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("external job failed with status -9"),
        "stderr={stderr}"
    );
}

/// Cancelling an active event port wakes the parked waiter with
/// `"sched: task closed without replying"`, and any late completion drops.
#[test]
fn a2r_cancel_wakes_waiter_and_late_completion_drops() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{
        a2x_sched_cancel_event, a2x_sched_event_complete_i32, A2xEventDisposition,
    };
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            assert!(a2x_sched_cancel_event(port));
            assert!(!a2x_sched_cancel_event(port));
            assert_eq!(a2x_sched_event_complete_i32(port, 42), A2xEventDisposition::DropLate);
        });
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("cancel_wake", src, provider, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("sched: task closed without replying"),
        "stderr={stderr}"
    );
}

/// Drain ruling: a background `go` waiter parked on an uncompleted event port
/// is closed cleanly by `a2x_sched_drain()` when `main` returns (no deadlock).
#[test]
fn a2r_drain_closes_pending_background_event_without_hanging() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn waiter() {
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
}
fn main() {
    go waiter()
    let sync_ready = p1007_fetch(1002)
    let ok = sync_ready.wait
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_i32, A2xEventDisposition};
    use std::sync::{Condvar, Mutex, OnceLock};

    static STARTED: OnceLock<(Mutex<Option<u64>>, Condvar)> = OnceLock::new();
    fn cell() -> &'static (Mutex<Option<u64>>, Condvar) {
        STARTED.get_or_init(|| (Mutex::new(None), Condvar::new()))
    }

    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, args: *const i32, _argc: u8) -> i32 {
        let code = *args;
        if code == 1001 {
            let (m, cv) = cell();
            *m.lock().unwrap() = Some(port);
            cv.notify_all();
            0
        } else {
            std::thread::spawn(move || {
                let (m, cv) = cell();
                let mut g = m.lock().unwrap();
                while g.is_none() {
                    g = cv.wait(g).unwrap();
                }
                assert_eq!(a2x_sched_event_complete_i32(port, 1), A2xEventDisposition::Publish);
            });
            0
        }
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("drain_bg", src, provider, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("sched: task closed without replying"),
        "stderr={stderr}"
    );
}

/// Generation safety: Run 1 creates an event port with seq=1 on gen=1; after
/// `a2x_sched_drain()` + `a2x_sched_reset_for_next_run()`, Run 2 creates seq=1
/// on gen=2. Completing Run 1's port returns `DropLate` and cannot wake Run 2.
#[test]
fn a2r_previous_generation_cannot_complete_next_run() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch(1001)
    let v = f.wait
    print(v)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{a2x_sched_event_complete_i32, A2xEventDisposition};
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    pub static RUN: AtomicUsize = AtomicUsize::new(1);
    pub static GEN1_PORT: AtomicU64 = AtomicU64::new(0);
    pub static GEN2_DONE: AtomicUsize = AtomicUsize::new(0);

    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_v1(_ctx: i64, port: u64, _args: *const i32, _argc: u8) -> i32 {
        let run = RUN.load(Ordering::SeqCst);
        if run == 1 {
            GEN1_PORT.store(port, Ordering::SeqCst);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(15));
                assert_eq!(a2x_sched_event_complete_i32(port, 11), A2xEventDisposition::Publish);
            });
        } else {
            let p1 = GEN1_PORT.load(Ordering::SeqCst);
            assert_ne!(p1, 0);
            assert_eq!(p1 & 0xFFFF_FFFF, port & 0xFFFF_FFFF, "same lower seq id");
            assert_ne!(p1, port, "different generation tag");
            std::thread::spawn(move || {
                assert_eq!(a2x_sched_event_complete_i32(p1, 999), A2xEventDisposition::DropLate);
                std::thread::sleep(std::time::Duration::from_millis(60));
                assert_eq!(GEN2_DONE.load(Ordering::SeqCst), 0, "stale completion must not wake run 2");
                assert_eq!(a2x_sched_event_complete_i32(port, 22), A2xEventDisposition::Publish);
            });
        }
        0
    }
    #[no_mangle]
    pub unsafe extern "C" fn p1007_start_v1(_ctx: i64, _port: u64, _args: *const i32, _argc: u8) -> i32 { 0 }
    #[no_mangle]
    pub extern "C" fn p1007_plain_v1(x: i32) -> i32 { x }
"#;
    let custom_main = r#"
mod a2x_runtime;
mod generated;
use std::sync::atomic::Ordering;

fn main() {
    let out1 = generated::fn_main();
    a2x_runtime::a2x_sched_drain();
    assert!(out1.is_ok(), "run 1 failed: {:?}", out1);

    a2x_runtime::a2x_sched_reset_for_next_run();
    provider_impl::RUN.store(2, Ordering::SeqCst);
    let out2 = generated::fn_main();
    provider_impl::GEN2_DONE.store(1, Ordering::SeqCst);
    a2x_runtime::a2x_sched_drain();
    assert!(out2.is_ok(), "run 2 failed: {:?}", out2);
}
"#;
    let (code, stdout, stderr) =
        compile_and_run_a2r("gen_safety", src, provider, Some(custom_main));
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "11\n22\n", "stderr={stderr}");
}

/// Non-scheduler module referencing an event foreign declaration is rejected
/// with `a2r.foreign-unsupported` in both lowering and `RustTargetProvider::runtime_source`.
#[test]
fn a2r_event_outside_scheduler_rejected_at_lowering() {
    let admitted = admitted_manifest();
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let src = "use.rs p1007_event\nfn main() int {\n    let x = p1007_plain(4)\n    return x\n}\n";
    let compiled = compile_language_source_with_foreign(src, "non_sched.at", &caps, &admitted)
        .expect("compiles plain call");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    assert!(!view.has_sched_ops());
    let provider = RustTargetProvider::v1();
    let err = provider
        .runtime_source(&view, Family::Collections)
        .unwrap_err();
    assert_eq!(err.code, "a2r.foreign-unsupported", "{err:?}");
}

/// Direct bridge checks for `Completion::Event`, `Completion::EventUnit`, and
/// out-of-domain negative controls.
#[test]
fn a2r_bridge_wrapper_unit_checks() {
    let admitted = admitted_manifest();
    let decls = admitted.source_declarations_ref();
    let ev = decls
        .iter()
        .find(|d| d.function.symbol == SYMBOL)
        .expect("event decl");
    let unit = decls
        .iter()
        .find(|d| d.function.symbol == UNIT_SYMBOL)
        .expect("unit decl");

    let w_ev = wrapper_source(ev).expect("event wrapper");
    assert!(
        w_ev.contains("ctx: i64, port: u64, args: *const i32, argc: u8"),
        "{w_ev}"
    );
    assert!(
        w_ev.contains("a2x_sched_event_start(p1007_fetch_v1, &args, false)"),
        "{w_ev}"
    );

    let w_unit = wrapper_source(unit).expect("unit wrapper");
    assert!(
        w_unit.contains("a2x_sched_event_start(p1007_start_v1, &args, true)"),
        "{w_unit}"
    );

    // Out-of-domain event signatures must be rejected.
    let bad = |params: Vec<ResKind>, form: ResourceForm| -> SourceDecl {
        let mut d = ev.clone();
        d.function.resource = Some(ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        });
        d
    };
    let err_zero =
        wrapper_source(&bad(vec![], ResourceForm::Pure { ret: ResOut::I32 })).unwrap_err();
    assert_eq!(err_zero.code, "a2r.foreign-unsupported");

    let err_five = wrapper_source(&bad(
        vec![ResKind::I32; 5],
        ResourceForm::Pure { ret: ResOut::I32 },
    ))
    .unwrap_err();
    assert_eq!(err_five.code, "a2r.foreign-unsupported");

    let err_str = wrapper_source(&bad(
        vec![ResKind::ViewText],
        ResourceForm::Pure { ret: ResOut::I32 },
    ))
    .unwrap_err();
    assert_eq!(err_str.code, "a2r.foreign-unsupported");

    let err_rec = wrapper_source(&bad(
        vec![ResKind::Rec {
            rec: "P".into(),
            fields: vec![("x".into(), FieldKind::I32)],
            role: ViewRole::Const,
        }],
        ResourceForm::Pure { ret: ResOut::I32 },
    ))
    .unwrap_err();
    assert_eq!(err_rec.code, "a2r.foreign-unsupported");
}
