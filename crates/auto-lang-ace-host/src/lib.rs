//! PLAN-969 E0 (T-E0-I): the reference explicit-ACE executor bridge.
//!
//! This crate is the executable side of the public facade frozen in
//! `auto_host_runtime::ace_entry` (`AceRequest`/`AceOutcome`/`run_ace`):
//! the host calls [`install()`] once and every
//! `auto_host_runtime::run_ace(AceEngineChoice::AceAV, ..)` request is
//! served here — synchronously, on the caller's (UI main) thread, with
//! per-run authorization/identity re-checks and no path into the legacy
//! AutoVM.
//!
//! Spine (frozen E0 lane selection):
//! - pure Auto source → `ace_av::query_entry::compile_scalar_or_core_source_product`
//!   → `ace_lowering::lower_checked_owned` → `verify_mir` → ABC encode/
//!   decode/`verify_abc` → `ace_av_core::av::execute`;
//! - provider source (`use.rs` frontdoor) → per-run manifest admission +
//!   provider load (own `ForeignStubTable`) → `compile_text_record_product`
//!   with the admitted environment → same lower/verify/wire chain →
//!   `ForeignSession` adopt/execute/teardown (a torn-down session refuses
//!   late callees before any dispatch).
//!
//! E0 scope: ONE synchronous run per request; the provider registry is
//! host-owned lifecycle (build/admit/revoke/readmit/teardown). Sessions
//! are created and closed inside the request — cross-request warm
//! sessions, edits and async are NOT part of this slice.

// PLAN-1007 T-C04: the `ace-abi` F0 provider lane compiles and loads via
// `dlopen(RTLD_NOW | RTLD_LOCAL)` on glibc Linux in addition to Windows.
// Win32 sys-stdlib argv script lane remains `#[cfg(windows)]`.

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
use std::collections::HashMap;
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
use std::path::{Path, PathBuf};
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
use std::sync::atomic::AtomicBool;
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
use std::sync::RwLock;
use std::sync::{Arc, OnceLock};

use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{fnv1a64, ExecOutcome, Value};
use ace_av_core::mir::MirModule;
use ace_core::atom_text::Diagnostic;
use ace_core::verify::CheckedModule;
use auto_host_runtime::{
    AceConsoleReport, AceExecutor, AceOutcome, AceRequest, AceRunReport, AceSpan, AceValue,
};

/// PLAN-1585 (A-09): Deterministic sharded AVAD (`.abc`) module/function
/// fragment splitter and linker for the AACE L2 incremental query cache.
pub mod abc_link;
pub mod l2_cache;
pub mod resident_session;
/// PLAN-982（B-CONFIG-I E6）：配置文档与 MCP 桥接由平台无关的 `auto-ace-config` 提供。
pub mod c_transpile;
pub use auto_ace_config::{config, config_document, mcp_server};
/// The engine identity this bridge serves (matches
/// `auto_host_runtime::AceEngineChoice::AceAV`).
mod debug;
/// PLAN-1476 (M6 B3): Production in-process Rust <-> Auto service admission,
/// linking, transactional dispatch, non-scalar global ownership, and shutdown.
pub mod inprocess_service;
pub mod project;
#[cfg(windows)]
pub mod project_script;
pub mod python_transpile;
pub mod rust_transpile;
pub mod script_transpile;
/// PLAN-1470 (M6): `ace_core::Diagnostic` adapter into neutral `ServiceDiagnosticEnvelope`.
pub mod service_diag_adapter;
/// PLAN-1150: the public Shell host bridge (`ShellHost`, `run_shell_script`).
pub mod shell_bridge;
/// PLAN-1240: the public ACE template evaluation bridge (`eval_template`).
pub mod template;
pub use ace_session_host as session_bridge;

pub const ENGINE_ID: &str = "av";

/// Parse Auto source via the ACE front-end parser and return a debug summary.
pub fn parse_source_ast_debug(code: &str) -> Result<String, String> {
    ace_core::source::parser::parse_program(code)
        .map(|program| format!("{program:#?}"))
        .map_err(|diag| format!("{}: {} ({})", diag.stage.as_str(), diag.message, diag.code))
}

// ---------------------------------------------------------------------------
// Host-owned provider registry
// ---------------------------------------------------------------------------

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
use std::sync::atomic::Ordering;

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
enum ProviderBackend {
    DynamicLibrary,
    Inproc(ace_abi::rust_provider::InprocSymbolResolver),
}

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
struct ProviderEntry {
    build: ace_abi::rust_provider::RustProviderBuild,
    backend: ProviderBackend,
    /// Revoked entries refuse every request BEFORE any dispatch until the
    /// host readmits them.
    revoked: AtomicBool,
    /// The capability names this provider's admission actually grants;
    /// request grants are checked against this set per run.
    granted_caps: Vec<String>,
}

struct HostExecutor {
    #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
    providers: RwLock<HashMap<String, Arc<ProviderEntry>>>,
}

static EXECUTOR: OnceLock<Arc<HostExecutor>> = OnceLock::new();

fn host() -> &'static Arc<HostExecutor> {
    EXECUTOR.get_or_init(|| {
        Arc::new(HostExecutor {
            #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
            providers: RwLock::new(HashMap::new()),
        })
    })
}

/// Install the process-wide ACE executor (idempotent — the same host
/// singleton serves every call). Until this runs, explicit ACE requests
/// report `ace.host/executor-unregistered`.
///
/// PLAN-971 B-PROOF-I: installing the host also installs the reference
/// PROJECT executor (the `ace_entry::run_ace_project` face) over the
/// 960 packages lane — same single-owner discipline, idempotent with
/// the same singleton. The project registry is released only by
/// `shutdown_ace_project_executor`; the E0 [`shutdown`] below
/// intentionally does not touch it, so E0 consumers keep their close
/// semantics unchanged.
pub fn install() -> Result<(), String> {
    auto_host_runtime::install_ace_executor(host().clone() as Arc<dyn AceExecutor>)?;
    auto_host_runtime::install_ace_project_executor(project::project_host())
}

/// Release the installed executor (host close; see
/// `auto_host_runtime::shutdown_ace_executor`).
pub fn shutdown() -> bool {
    auto_host_runtime::shutdown_ace_executor()
}

/// Build the frozen F0 text provider (`text_byte_len`/`text_is_ascii`/
/// `text_first_byte`) from its source and register it under `name`.
/// `root` is the caller-owned scratch root for the rustc build products
/// (transient scratch; not plan evidence).
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn build_f0_text_provider(name: &str, root: &Path) -> Result<(), String> {
    build_f0_text_providers(&[name], root)
}

/// Build the frozen F0 text provider ONCE and register it under every
/// name in `names` (separate host identities sharing one build unit —
/// used to prove authorization isolation between identities).
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn build_f0_text_providers(names: &[&str], root: &Path) -> Result<(), String> {
    let build = ace_abi::rust_provider::build_f0(root)
        .map_err(|e| format!("F0 provider build failed: {e}"))?;
    for name in names {
        register_built_provider(name, &build)?;
    }
    Ok(())
}

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
fn register_built_provider_with_backend(
    name: &str,
    build: &ace_abi::rust_provider::RustProviderBuild,
    backend: ProviderBackend,
) -> Result<(), String> {
    let granted_caps = vec![
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let mut providers = host()
        .providers
        .write()
        .map_err(|e| format!("provider registry lock poisoned: {e}"))?;
    if providers.contains_key(name) {
        return Err(format!("provider `{name}` is already registered"));
    }
    providers.insert(
        name.to_string(),
        Arc::new(ProviderEntry {
            build: clone_build(build),
            backend,
            revoked: AtomicBool::new(false),
            granted_caps,
        }),
    );
    Ok(())
}

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
fn register_built_provider(
    name: &str,
    build: &ace_abi::rust_provider::RustProviderBuild,
) -> Result<(), String> {
    register_built_provider_with_backend(name, build, ProviderBackend::DynamicLibrary)
}

/// Field-wise copy of an already-built provider unit (registry entries
/// own their copy; the build products on disk are shared read-only).
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
fn clone_build(
    build: &ace_abi::rust_provider::RustProviderBuild,
) -> ace_abi::rust_provider::RustProviderBuild {
    ace_abi::rust_provider::RustProviderBuild {
        cdylib: build.cdylib.clone(),
        staticlib: build.staticlib.clone(),
        manifest: build.manifest.clone(),
        shim_source: build.shim_source.clone(),
        manual: build.manual.clone(),
        provider_digest: build.provider_digest.clone(),
        rustc_identity: build.rustc_identity.clone(),
    }
}

/// PLAN-980 NATIVE (B-NATIVE-I): register an arbitrary annotated Rust
/// provider SOURCE under `name` — the generic admission face for
/// domain-owned providers (the frozen F0 fixtures above stay the only
/// special-cased identities). The build rides `build_source`'s freshness
/// cache (same provider/shim digests + rustc identity + artifacts on
/// disk ⇒ no rustc); `root` is the caller-owned scratch root. Returns
/// the built cdylib path (hosts load it to install their own
/// side-channel exports — same module, LoadLibraryW refcounting).
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn register_source_provider(name: &str, root: &Path, source: &str) -> Result<PathBuf, String> {
    let build = ace_abi::rust_provider::build_source(root, source)
        .map_err(|e| format!("source provider build failed: {e}"))?;
    let cdylib = build.cdylib.clone();
    register_built_provider(name, &build)?;
    Ok(cdylib)
}

/// Admit a provider from previously built source-bound artifacts, without compiling.
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn register_prepared_source_provider(
    name: &str,
    root: &Path,
    source: &str,
    rustc_identity: &str,
) -> Result<PathBuf, String> {
    let build = ace_abi::rust_provider::load_prepared_source(root, source, rustc_identity)?;
    register_built_provider(name, &build)?;
    Ok(build.cdylib)
}

/// Admit an in-process static Rust provider without any external `.so`/`.dll`
/// or `rustc` invocation, enforcing identical F0 manifest, digest, and stub
/// binding checks.
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn register_inproc_source_provider(
    name: &str,
    source: &str,
    resolver: ace_abi::rust_provider::InprocSymbolResolver,
) -> Result<(), String> {
    let build = ace_abi::rust_provider::describe_rust_provider(
        source,
        "inproc-builtin".into(),
        PathBuf::new(),
        PathBuf::new(),
    )?;
    let _table = ace_abi::rust_provider::load_inproc(&build, 1, &resolver)?;
    register_built_provider_with_backend(name, &build, ProviderBackend::Inproc(resolver))
}

/// Report whether the provider is registered and currently admits requests.
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn provider_is_admitted(name: &str) -> bool {
    lookup_provider(name).is_some_and(|entry| !entry.revoked.load(Ordering::SeqCst))
}

/// Revoke a provider: every later request naming it is refused before any
/// dispatch until [`readmit_provider`]. Returns whether an admitted
/// provider was revoked.
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn revoke_provider(name: &str) -> bool {
    lookup_provider(name).is_some_and(|entry| !entry.revoked.swap(true, Ordering::SeqCst))
}

/// Readmit a revoked provider (the exact-fix path: the SAME public door
/// serves again after the host restores authority).
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn readmit_provider(name: &str) -> bool {
    lookup_provider(name).is_some_and(|entry| entry.revoked.swap(false, Ordering::SeqCst))
}

/// Tear a provider down entirely (host close): the registration dies and
/// later requests report `ace.provider/unknown`.
#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
pub fn teardown_provider(name: &str) -> bool {
    let Ok(mut providers) = host().providers.write() else {
        return false;
    };
    providers.remove(name).is_some()
}

#[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
fn lookup_provider(name: &str) -> Option<Arc<ProviderEntry>> {
    let providers = host().providers.read().ok()?;
    providers.get(name).cloned()
}

// ---------------------------------------------------------------------------
// Executor: lane selection + mapping
// ---------------------------------------------------------------------------

impl AceExecutor for HostExecutor {
    /// PLAN-982（983 文本面）：**受检文本入口**——Text profile 编译 → 受检
    /// lowering → MIR/ABC 验证 → `execute_entry_text`（文本在本次执行的 arena 内
    /// 分配，借用 `str` 不逃逸）。argv/stdin 的既有拒绝保持不变。
    fn execute_text(&self, request: &AceRequest<'_>, texts: &[&[u8]]) -> AceRunReport {
        if !request.args.is_empty() {
            return denied_report(
                "ace.args/unsupported",
                "the AV execution lane has no argv surface; the text entry takes `texts` only",
            );
        }
        // PLAN-982（EXEC · 脚本 stdin）：console 请求走 **console 车道的文本入口**
        // （`fn main(input str)` + `print`），与 run_console 同一编译/授权纪律。
        if request.console {
            return self.run_console_text(request, texts);
        }
        let mut caps: Vec<String> = request.capabilities.iter().map(|c| c.to_string()).collect();
        if !caps.iter().any(|c| c == "ac.runtime.text.v1") {
            caps.push("ac.runtime.text.v1".to_string());
        }
        let product =
            match ace_core::source::compile_text_source(request.source, "p982-text.at", &caps) {
                Ok(product) => product,
                Err(diags) => return diag_list_report(&diags),
            };
        let mir = match lower_and_check_entry(
            &product.checked,
            request.entry_def_id,
            request.source,
            true,
        ) {
            Ok(mir) => mir,
            Err(report) => return report,
        };
        let loaded = match wire_admit(&mir, None) {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        let limits = ace_av_core::av::ExecLimits::default();
        let cancel = ace_av_core::av::CancelFlag::new(false);
        let (outcome, _trace) =
            ace_av_core::av::execute_entry_text(&loaded, &limits, &cancel, texts);
        map_outcome(outcome, None, None)
    }

    /// PLAN-982（B-CONFIG-I E6）：配置文档走 ACE 宿主车道
    /// （compile→lower→verify→ABC→session→execute→export）。没有桥时 SDK 侧
    /// 的默认实现返回 ce.config/executor-unsupported——这里必须真的服务，
    /// 且失败不回退旧配置引擎。
    fn eval_config(
        &self,
        request: &auto_host_runtime::ace_config::AceConfigRequest<'_>,
    ) -> auto_host_runtime::ace_config::AceConfigReport {
        config_document::eval_request(request)
    }

    fn execute(&self, request: &AceRequest<'_>) -> AceRunReport {
        // T-08 compat discipline: argv/stdin are EXPLICIT request inputs
        // the AV lane cannot serve yet — named refusals before any lane
        // work (never a silent drop, never a legacy-VM route).
        if !request.args.is_empty() {
            return denied_report(
                "ace.args/unsupported",
                "the AV execution lane has no argv surface yet; the request is refused rather than silently dropped",
            );
        }
        if request.input.is_some() {
            return denied_report(
                "ace.input/unsupported",
                "the AV execution lane has no stdin surface yet; the request is refused rather than silently dropped",
            );
        }
        if request.console {
            if request.provider.is_some() {
                // Freeze (T-02): the console lane and the F0 foreign lane
                // are not composed yet — an explicit named refusal, never
                // a silent route to the other lane.
                return denied_report(
                    "ace.console/foreign-unsupported",
                    "console+provider composition is outside the frozen T-02 surface",
                );
            }
            return self.run_console(request);
        }
        match request.provider {
            None => self.run_pure(request),
            Some(name) => self.run_foreign(request, name),
        }
    }
}

fn report(
    outcome: AceOutcome,
    diag_count: usize,
    callee: Option<u64>,
    rejected: Option<u64>,
) -> AceRunReport {
    AceRunReport {
        engine: ENGINE_ID,
        outcome,
        diag_count,
        diagnostics: Vec::new(),
        callee_count: callee,
        rejected_count: rejected,
        wall_ms: 0.0, // filled by auto_host_runtime::run_ace (whole-request wall)
        console: None,
    }
}

fn diag_report(
    stage: &str,
    code: &str,
    message: impl Into<String>,
    span: Option<AceSpan>,
) -> AceRunReport {
    report(
        AceOutcome::Diagnostic {
            stage: stage.to_string(),
            code: code.to_string(),
            message: message.into(),
            span,
        },
        1,
        None,
        None,
    )
}

fn host_report(code: &str, message: impl Into<String>) -> AceRunReport {
    report(
        AceOutcome::HostFailure {
            code: code.to_string(),
            message: message.into(),
        },
        0,
        None,
        None,
    )
}

fn denied_report(code: &str, message: impl Into<String>) -> AceRunReport {
    report(
        AceOutcome::Denied {
            code: code.to_string(),
            message: message.into(),
        },
        0,
        None,
        None,
    )
}

/// The ACE frontend's own diagnostics (stage/code/message/span) preserved
/// verbatim — the facade never rewrites the producing stage or span.
fn diag_list_report(diags: &[Diagnostic]) -> AceRunReport {
    let Some(primary) = diags.first() else {
        return host_report(
            "ace.host/empty-diagnostics",
            "compile failed without a diagnostic",
        );
    };
    let mut out = report(
        AceOutcome::Diagnostic {
            stage: primary.stage.as_str().to_string(),
            code: primary.code.clone(),
            message: primary.message.clone(),
            span: Some(AceSpan {
                start: primary.span.start as u64,
                end: primary.span.end as u64,
            }),
        },
        diags.len(),
        None,
        None,
    );
    out.diagnostics = diags
        .iter()
        .map(|d| auto_host_runtime::AceDiagnostic {
            module: String::new(),
            function: None,
            stage: d.stage.as_str().to_string(),
            code: d.code.clone(),
            message: d.message.clone(),
            span: Some(AceSpan {
                start: d.span.start as u64,
                end: d.span.end as u64,
            }),
        })
        .collect();
    out
}

fn limits_from(request: &AceRequest<'_>) -> ExecLimits {
    let mut limits = ExecLimits::default();
    if let Some(wall) = request.wall {
        limits.wall = wall;
    }
    limits
}

fn cancel_flag<'a>(request: &'a AceRequest<'_>, fallback: &'a CancelFlag) -> &'a CancelFlag {
    match request.cancel {
        Some(flag) => flag,
        None => fallback,
    }
}

pub(crate) fn map_value(value: Value) -> AceValue {
    match value {
        Value::Unit => AceValue::Unit,
        Value::Bool(b) => AceValue::Bool(b),
        Value::I8(v) => AceValue::I8(v),
        Value::U8(v) => AceValue::U8(v),
        Value::I32(v) => AceValue::I32(v),
        Value::U32(v) => AceValue::U32(v),
        Value::I64(v) => AceValue::I64(v),
        Value::U64(v) => AceValue::U64(v),
        Value::F32(v) => AceValue::F32(v),
        Value::F64(v) => AceValue::F64(v),
        Value::Char(c) => AceValue::Char(c),
        Value::Record(_) => AceValue::Opaque("record"),
        _ => AceValue::Opaque("opaque"),
    }
}

fn map_span(span: &ace_av_core::contract::SpanInfo) -> AceSpan {
    AceSpan {
        start: span.start as u64,
        end: span.end as u64,
    }
}

fn map_outcome(outcome: ExecOutcome, callee: Option<u64>, rejected: Option<u64>) -> AceRunReport {
    let mapped = match outcome {
        ExecOutcome::Success { value, steps } => AceOutcome::Success {
            value: map_value(value),
            steps,
        },
        ExecOutcome::Trap { kind, span } => AceOutcome::Diagnostic {
            stage: "run".to_string(),
            code: format!("av.trap/{kind:?}"),
            message: format!("language trap: {kind:?}"),
            span: span.as_ref().map(map_span),
        },
        ExecOutcome::Error { message, span } => AceOutcome::Diagnostic {
            stage: "run".to_string(),
            code: "av.error".to_string(),
            message,
            span: span.as_ref().map(map_span),
        },
        ExecOutcome::Resource { kind, message } => AceOutcome::ResourceDenied {
            kind: format!("{kind:?}"),
            message,
        },
        ExecOutcome::Cancelled => AceOutcome::Cancelled,
        ExecOutcome::Infra(message) => AceOutcome::HostFailure {
            code: "ace.executor/infra".to_string(),
            message,
        },
        // PLAN-973: the guest requested its own termination — a normal
        // named outcome (the requested exit code rides the message).
        ExecOutcome::Exit { code } => AceOutcome::HostFailure {
            code: "av.exit".to_string(),
            message: format!("process exit requested: {code}"),
        },
    };
    report(mapped, 0, callee, rejected)
}

/// Entry-existence pre-check (the `d_main` convention): a wrong entry id
/// is diagnosed at the `entry` stage, not as a lower-stage crash.
fn entry_missing(entry_def_id: &str) -> AceRunReport {
    diag_report(
        "entry",
        "ace.entry/missing",
        format!("entry def `{entry_def_id}` not found in the checked module"),
        None,
    )
}

/// Lower the checked module to MIR through the shared seams, after the
/// entry pre-check; every failure maps to a staged diagnostic.
fn lower_and_check_entry(
    checked: &CheckedModule,
    entry_def_id: &str,
    source: &str,
    owned: bool,
) -> Result<MirModule, AceRunReport> {
    let bundle = checked.bundle();
    let module = bundle
        .modules
        .first()
        .ok_or_else(|| host_report("ace.host/empty-bundle", "checked bundle has no module"))?;
    if !module.defs.iter().any(|d| d.id_text == entry_def_id) {
        return Err(entry_missing(entry_def_id));
    }
    // Lane-correct lowering entry: `lower_checked_owned` is the F0
    // owned/text-record family; `lower_checked` is the scalar lane — the
    // same seam the AV warm session uses for its cold compile.
    let lowered = if owned {
        ace_lowering::hir_adapter::lower_checked_owned(
            checked,
            entry_def_id,
            fnv1a64(source.as_bytes()),
        )
    } else {
        ace_lowering::hir_adapter::lower_checked(checked, entry_def_id, fnv1a64(source.as_bytes()))
    };
    let mir =
        lowered.map_err(|e| diag_report("lower", "ace.lower/failed", format!("{e:?}"), None))?;
    ace_av_core::mir_verify::verify_mir(&mir)
        .map_err(|e| diag_report("verify", "ace.mir/verify-failed", format!("{e:?}"), None))?;
    Ok(mir)
}

/// PLAN-982 (Q-982-2 ruling (a), step 1): run ONE script through the
/// SYS-STDLIB packages lane with host-provided argv — the explicit
/// candidate entry for the argv real-CLI acceptance (the console-lane
/// default switch is step 2, after the EXEC compatibility gate).
///
/// Contract (the user ruling's three clauses):
/// * `request.args` becomes `[argv0, ...args]` (argv0 = the host process's
///   own argv[0], the legacy `process.args()` contract); the line is
///   per-execution (a fresh backend per call — consecutive and concurrent
///   runs each read their own arguments);
/// * the script source keeps the `fn main()` entry ABI and reads argv via
///   the stdlib `process.args()` (`List<Str>` never enters the entry ABI);
/// * grants are the lane's OWN minimal set — `platform.process.argv`
///   (argv reading; the cmdline-read imports accept it) plus the stdlib
///   machinery the args path itself needs (`platform.mem` regions,
///   `platform.clock` for the parser's tick loops). The spawn family
///   (`platform.process`) is NOT granted.
#[cfg(windows)]
pub fn run_sys_script(request: &AceRequest<'_>) -> AceRunReport {
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::{
        stdlib_sys_argv_process_source, AssemblyBackend, PackageAssemblyContext,
        PackageModuleInput, ProviderChoice, TargetOs, STDLIB_PACKAGE, STDLIB_VERSION,
    };
    use ace_source_query::modules::packages::{
        assemble_package_inputs, compile_assembled_aggregates_inputs,
    };

    // ① MINIMAL argv assembly (Q-982-2 ruling B): the script as `app::main` +
    //    the narrow frozen `process` face (args only — no sysplat, no spawn)
    //    + the two clean codecs its closure needs (`syscommon` for the
    //    win32 cmdline parser, `bytes` for the utf8 tail). The final
    //    product's import table is the grant authority (front door checks
    //    declared imports item by item).
    let app_files = vec![("main.at".to_string(), request.source.to_string())];
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = match assemble_package_inputs(&app_files, "app::main", &mut ctx) {
        Ok(inputs) => inputs,
        Err(e) => return denied_report("ace.sys/assemble", format!("app assembly failed: {e}")),
    };
    let narrow = |id: &str, source: &str| PackageModuleInput {
        package: STDLIB_PACKAGE.to_string(),
        version: STDLIB_VERSION.to_string(),
        id: id.to_string(),
        source: source.to_string(),
        provider: None,
    };
    let syscommon = ace_core::source::packages::stdlib_sys_files()
        .into_iter()
        .find(|(name, _)| name == "syscommon.at")
        .map(|(_, content)| content);
    let Some(syscommon) = syscommon else {
        return denied_report("ace.sys/assemble", "the frozen syscommon source is missing");
    };
    let bytes = ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .find(|(name, _)| name == "bytes.at")
        .map(|(_, content)| content);
    let Some(bytes) = bytes else {
        return denied_report("ace.sys/assemble", "the frozen bytes source is missing");
    };
    inputs.push(narrow("process", stdlib_sys_argv_process_source()));
    inputs.push(narrow("syscommon", &syscommon));
    inputs.push(narrow("bytes", &bytes));
    let product = match compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    ) {
        Ok(product) => product,
        Err(diags) => {
            // 第一现场：首个生产者诊断（模块身份保留在 message 侧文本）。
            return match diags.first() {
                Some(d) => diag_report(
                    "text",
                    &d.diagnostic.code.clone(),
                    format!("{}: {}", d.module, d.diagnostic.message),
                    Some(AceSpan {
                        start: d.diagnostic.span.start as u64,
                        end: d.diagnostic.span.end as u64,
                    }),
                ),
                None => denied_report(
                    "ace.sys/empty-diagnostics",
                    "the script was rejected without a diagnostic",
                ),
            };
        }
    };

    // ② Per-run scratch + cold link (same discipline as the project door).
    let scratch = match crate::project::ScratchStore::new() {
        Ok(scratch) => scratch,
        Err(e) => {
            return report(
                AceOutcome::HostFailure {
                    code: "ace.sys/scratch-open".to_string(),
                    message: format!("scratch store open failed: {e}"),
                },
                0,
                None,
                None,
            );
        }
    };
    let target = match ace_av::modules::packages::PackageAvTarget::cold_with_entry(
        &scratch.path,
        &product,
        request.entry_def_id,
    ) {
        Ok(target) => target,
        Err(e) => {
            return report(
                AceOutcome::HostFailure {
                    code: "ace.sys/link".to_string(),
                    message: format!("entry link failed: {e}"),
                },
                0,
                None,
                None,
            );
        }
    };

    // ③ The per-run argv line rides the backend (isolated per execution).
    //    Over-limit is a NAMED pre-check refusal (the .at side reads with a
    //    32768-unit cap; the ruling: over-limit must never masquerade as
    //    "unset" or fall back to the host process command line).
    let line = sys_argv_line(request.args);
    if line.len() > 32768 {
        return denied_report(
            "ace.sys/argv-overlimit",
            format!(
                "the argv line for this execution is {} UTF-16 units (cap 32768); \
                 refusing instead of truncating or falling back",
                line.len()
            ),
        );
    }
    let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
    backend.set_run_argv_w16(line);

    // ④ Grants per the minimal closure's OWN import table (Q-982-2 ruling B):
    //    `platform.mem` (the argv line's region reads) + the narrow
    //    `platform.process.argv` (argv reading) + the console streams when
    //    the script uses the console face. The front door re-checks every
    //    declared import item by item and names anything missed.
    //    `platform.process` — the spawn family — is deliberately ABSENT.
    let mut grants = vec![
        "platform.mem".to_string(),
        "platform.process.argv".to_string(),
    ];
    if request.console {
        grants.push("console.stdout".to_string());
        grants.push("console.stderr".to_string());
    }

    // ⑤ PLAN-982 (Q-982-2 step 2): the product-entry budgets — the door
    //    owns wall/cancel and the CONSOLE HOST (capture for the CLI face;
    //    the re-emission discipline is the caller's).
    //    PLAN-982（aggregates 文本入口裁定，2026-11-19）：`request.input`
    //    ⇒ 受检文本入口（入口单元借用 `str` 形参收 stdin 文本；执行端核对
    //    入口单元的 `ac.runtime.text.v1` 与全 `StrView` 签名，arena 归零）；
    //    `None` 保持零参路径（`fn main()` 入口 ABI 不变）。
    let limits = limits_from(request);
    let fallback = CancelFlag::new(false);
    let cancel = cancel_flag(request, &fallback);
    let mut cap = ace_av::console_host::ConsoleCapture::default();
    let console: Option<&mut dyn ace_av_core::host::ConsoleHost> = if request.console {
        Some(&mut cap)
    } else {
        None
    };
    let run = match request.input {
        Some(text) => target.run_platform_text_value_with(
            &limits,
            cancel,
            console,
            &grants,
            &mut backend,
            &[text.as_bytes()],
        ),
        None => target.run_platform_value_with(&limits, cancel, console, &grants, &mut backend),
    };
    let mut out = match run {
        Ok((outcome, _summary)) => map_outcome(outcome, None, None),
        Err(e) => return denied_report("ace.sys/run", e),
    };
    if request.console {
        out.console = Some(AceConsoleReport {
            stdout: cap.stdout.clone(),
            stderr: cap.stderr.clone(),
            dispatches: cap.dispatches,
        });
    }
    out
}

/// 非 Windows：sys-stdlib 脚本车道缺席（Win32 平台后台不可用）⇒ 具名拒绝。
#[cfg(not(windows))]
pub fn run_sys_script(_request: &AceRequest<'_>) -> AceRunReport {
    denied_report(
        "ace.sys/lane-unavailable",
        "the sys-stdlib script lane requires the Win32 platform backend; this target has none",
    )
}

/// Build the per-run win32-quoted argv line `[argv0, ...args]` (UTF-16).
#[cfg(windows)]
fn sys_argv_line(args: &[&str]) -> Vec<u16> {
    let mut line = String::new();
    // argv0 沿用 legacy 契约：宿主进程自己的 argv[0]。
    quote_win32_arg(&std::env::args().next().unwrap_or_default(), &mut line);
    for arg in args {
        line.push(' ');
        quote_win32_arg(arg, &mut line);
    }
    line.encode_utf16().collect()
}

/// MSVCRT argument quoting — the exact inverse of the stdlib's
/// `parse_win32_cmdline` (empty/space/tab/quote-bearing args are quoted;
/// backslashes before a quote double up; a trailing run doubles too).
#[cfg(windows)]
fn quote_win32_arg(arg: &str, out: &mut String) {
    let needs = arg.is_empty() || arg.chars().any(|c| c == ' ' || c == '\t' || c == '"');
    if !needs {
        out.push_str(arg);
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                backslashes = 0;
                out.push('"');
            }
            other => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(other);
            }
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
}

/// Shared ABC encode/decode/admission tail (pure lane admits without a
/// stub table; the foreign lane admits through its loaded table).
fn wire_admit(
    mir: &MirModule,
    table: Option<&mut ace_av_core::foreign_exec::ForeignStubTable>,
) -> Result<ace_av_core::abc_verify::LoadedModule, AceRunReport> {
    let encoded = ace_av_core::abc::encode_abc(mir)
        .map_err(|e| diag_report("wire", "ace.abc/encode-failed", format!("{e:?}"), None))?
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&encoded)
        .map_err(|e| diag_report("wire", "ace.abc/decode-failed", format!("{e:?}"), None))?;
    match table {
        None => ace_av_core::abc_verify::verify_abc(decoded, &mir.owner),
        Some(table) => ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, table),
    }
    .map_err(|e| denied_report("ace.abc/refused", format!("{e:?}")))
}

impl HostExecutor {
    // -- pure Auto lane -----------------------------------------------------

    fn run_pure(&self, request: &AceRequest<'_>) -> AceRunReport {
        if !request.grants.is_empty() {
            // Grants are provider-lane authority in E0; a pure run has
            // nothing admitted to check them against — refuse explicitly.
            return denied_report(
                "ace.grant/no-provider",
                "grants require an admitted provider; the pure lane grants nothing",
            );
        }
        let product = match ace_av::query_entry::compile_scalar_or_core_source_product(
            request.source,
            "p969.at",
            request.capabilities,
            "auto-lang-ace-host",
        ) {
            Ok(product) => product,
            Err(diags) => return diag_list_report(&diags),
        };
        let mir = match lower_and_check_entry(
            &product.compiled.checked,
            request.entry_def_id,
            request.source,
            false,
        ) {
            Ok(mir) => mir,
            Err(report) => return report,
        };
        let loaded = match wire_admit(&mir, None) {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        let fallback = CancelFlag::new(false);
        let (outcome, _trace) = ace_av_core::av::execute(
            &loaded,
            &limits_from(request),
            cancel_flag(request, &fallback),
        );
        map_outcome(outcome, None, None)
    }

    // -- console lane (T-02: print/eprint under per-run grants) ----------

    /// PLAN-982（EXEC · 脚本 stdin，2026-11-18）：**console 车道的文本入口**——
    /// 管道 stdin 作为运行时文本交给 `fn main(input str)` 形脚本（982
    /// round-182 通道）。编译/授权与 [`Self::run_console`] 同纪律；执行用
    /// `execute_entry_text_platform`（console 捕获 + 平台后台；纯 console
    /// 脚本无平台操作，grants 即 console 面）。
    #[cfg(any(windows, target_os = "linux"))]
    fn run_console_text(&self, request: &AceRequest<'_>, texts: &[&[u8]]) -> AceRunReport {
        let compiled = match ace_core::source::compile_host_console_source(
            request.source,
            "p969.at",
            request.capabilities,
        ) {
            Ok(compiled) => compiled,
            Err(diags) => return diag_list_report(&diags),
        };
        let mir = match ace_lowering::hir_adapter::lower_checked_owned(
            &compiled.checked,
            request.entry_def_id,
            fnv1a64(request.source.as_bytes()),
        ) {
            Ok(mir) => mir,
            Err(e) => return diag_report("lower", &e.code(), format!("{e:?}"), None),
        };
        if let Err(e) = ace_av_core::mir_verify::verify_mir(&mir) {
            return diag_report("verify", "ace.mir/verify-failed", format!("{e:?}"), None);
        }
        let loaded = match wire_admit(&mir, None) {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        let mut cap = ace_av::console_host::ConsoleCapture::default();
        let fallback = CancelFlag::new(false);
        #[cfg(windows)]
        let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
        #[cfg(target_os = "linux")]
        let mut backend = ace_av_core::platform_io::LinuxPlatformIo::default();
        let result = ace_av_core::av::execute_entry_text_platform(
            &loaded,
            &limits_from(request),
            cancel_flag(request, &fallback),
            request.grants,
            texts,
            Some(&mut cap),
            &mut backend,
        );
        let mut out = match result {
            Ok((outcome, _trace, _summary)) => map_outcome(outcome, None, None),
            Err(e) => report(
                AceOutcome::Denied {
                    code: e.code.to_string(),
                    message: e.message.clone(),
                },
                0,
                None,
                None,
            ),
        };
        out.console = Some(AceConsoleReport {
            stdout: cap.stdout.clone(),
            stderr: cap.stderr.clone(),
            dispatches: cap.dispatches,
        });
        out
    }

    /// 非 Windows / 非 Linux：console 文本入口缺席 ⇒ 具名拒绝。
    #[cfg(not(any(windows, target_os = "linux")))]
    fn run_console_text(&self, _request: &AceRequest<'_>, _texts: &[&[u8]]) -> AceRunReport {
        denied_report(
            "ace.text/console-unavailable",
            "the console text entry requires a Win32 or Linux platform backend; this target has none",
        )
    }

    fn run_console(&self, request: &AceRequest<'_>) -> AceRunReport {
        let compiled = match ace_core::source::compile_host_console_source(
            request.source,
            "p969.at",
            request.capabilities,
        ) {
            Ok(compiled) => compiled,
            Err(diags) => return diag_list_report(&diags),
        };
        // Named console entries must exist and satisfy the console signature.
        // A missing entry surfaces the adapter's `lower.entry` diagnostic.
        let mir = match ace_lowering::hir_adapter::lower_checked_owned(
            &compiled.checked,
            request.entry_def_id,
            fnv1a64(request.source.as_bytes()),
        ) {
            Ok(mir) => mir,
            Err(e) => return diag_report("lower", &e.code(), format!("{e:?}"), None),
        };
        if let Err(e) = ace_av_core::mir_verify::verify_mir(&mir) {
            return diag_report("verify", "ace.mir/verify-failed", format!("{e:?}"), None);
        }
        let loaded = match wire_admit(&mir, None) {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        let mut cap = ace_av::console_host::ConsoleCapture::default();
        let fallback = CancelFlag::new(false);
        // Per-run console authorization: the request grants are the ONLY
        // authority (structural credentials carry none).
        let result = ace_av_core::av::execute_console(
            &loaded,
            &limits_from(request),
            cancel_flag(request, &fallback),
            request.grants,
            &mut cap,
        );
        let mut out = match result {
            Ok((outcome, _trace)) => map_outcome(outcome, None, None),
            Err(e) => report(
                AceOutcome::Denied {
                    code: e.code.to_string(),
                    message: e.message.clone(),
                },
                0,
                None,
                None,
            ),
        };
        out.console = Some(AceConsoleReport {
            stdout: cap.stdout.clone(),
            stderr: cap.stderr.clone(),
            dispatches: cap.dispatches,
        });
        out
    }

    // -- F0 Rust provider lane (Windows & Linux glibc: build/load chain) ---

    #[cfg(not(any(windows, all(target_os = "linux", not(target_env = "musl")))))]
    fn run_foreign(&self, _request: &AceRequest<'_>, name: &str) -> AceRunReport {
        denied_report(
            "ace.provider/unsupported",
            format!(
                "foreign provider `{name}` requires Windows/MSVC or Linux/glibc in this bridge"
            ),
        )
    }

    #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
    fn run_foreign(&self, request: &AceRequest<'_>, name: &str) -> AceRunReport {
        let Some(entry) = lookup_provider(name) else {
            return host_report(
                "ace.provider/unknown",
                format!("provider `{name}` is not registered with this host"),
            );
        };
        if entry.revoked.load(Ordering::SeqCst) {
            // Pre-dispatch refusal: nothing is compiled, loaded or called.
            return denied_report(
                "ace.provider/revoked",
                format!("provider `{name}` admission withdrawn by the host"),
            );
        }
        // Explicit capability discipline (freeze): the E0 foreign lane
        // serves exactly the frozen F0 capability set; a request that
        // names any OTHER capability is refused before admission instead
        // of silently dropping it.
        for capability in request.capabilities {
            if capability != ace_foreign_contract::manual::SOURCE_CAP
                && capability != ace_foreign_contract::resource::RESOURCE_CAP
            {
                return denied_report(
                    "ace.capability/unsupported",
                    format!(
                        "capability `{capability}` is outside the frozen E0 foreign lane {{foreign.scalar, foreign.resource}}"
                    ),
                );
            }
        }
        for grant in request.grants {
            if !entry.granted_caps.iter().any(|cap| cap == grant) {
                return denied_report(
                    "ace.grant/unadmitted",
                    format!("grant `{grant}` is not admitted by provider `{name}`"),
                );
            }
        }
        // Per-run identity + admission re-check (fresh authority every run).
        let generation = 1;
        let authority = ace_abi::rust_provider::f0_authority(&entry.build, generation);
        let admitted = match entry.build.manual.clone().admit(&authority) {
            Ok(admitted) => admitted,
            Err(e) => {
                return denied_report(
                    "ace.admission/refused",
                    format!("per-run manifest admission failed: {e}"),
                );
            }
        };
        // Per-run provider load: an OWN table gives this request isolated
        // counters and a session that can be torn down atomically.
        let (mut _loaded_dyn, mut table) = match &entry.backend {
            ProviderBackend::DynamicLibrary => {
                let mut loaded = match ace_abi::rust_provider::load(&entry.build, generation) {
                    Ok(loaded) => loaded,
                    Err(e) => {
                        return host_report(
                            "ace.provider/load-failed",
                            format!("provider `{name}` failed to load: {e}"),
                        );
                    }
                };
                let table = std::mem::replace(
                    &mut loaded.table,
                    ace_av_core::foreign_exec::ForeignStubTable::new(generation),
                );
                (Some(loaded), table)
            }
            ProviderBackend::Inproc(resolver) => {
                let table =
                    match ace_abi::rust_provider::load_inproc(&entry.build, generation, resolver) {
                        Ok(table) => table,
                        Err(e) => {
                            return host_report(
                                "ace.provider/load-failed",
                                format!("in-process provider `{name}` failed to bind: {e}"),
                            );
                        }
                    };
                (None, table)
            }
        };
        // Compile the source against the admitted environment.
        let mut query = ace_source_query::SourceQuerySession::new("p969", "m969");
        query.set_foreign(Some(admitted));
        let caps = [
            ace_foreign_contract::manual::SOURCE_CAP.to_string(),
            ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ];
        let product = match ace_source_query::consumer::compile_text_record_product(
            request.source,
            "p969.at",
            &caps,
            "p969",
            "m969",
            &mut query,
        ) {
            Ok(product) => product,
            Err(diags) => return diag_list_report(&diags),
        };
        let mir = match lower_and_check_entry(
            &product.compiled.checked,
            request.entry_def_id,
            request.source,
            true,
        ) {
            Ok(mir) => mir,
            Err(report) => return report,
        };
        let loaded_module = match wire_admit(&mir, Some(&mut table)) {
            Ok(loaded_module) => loaded_module,
            Err(report) => return report,
        };
        // Session spine: adopt → execute (per-run authority re-check) →
        // teardown (late callees refuse before any dispatch).
        let mut session = ace_av_core::foreign_exec::ForeignSession::new();
        session.adopt(table);
        let fallback = CancelFlag::new(false);
        let result = session.execute(
            &loaded_module,
            &limits_from(request),
            cancel_flag(request, &fallback),
        );
        let callee = session.table_shared().callee_count();
        let rejected = session.table_shared().rejected_count();
        session.teardown();
        match result {
            Ok((outcome, _trace)) => map_outcome(outcome, Some(callee), Some(rejected)),
            Err(e) => report(
                AceOutcome::Denied {
                    code: e.code.to_string(),
                    message: e.message.clone(),
                },
                0,
                Some(callee),
                Some(rejected),
            ),
        }
    }
}

#[cfg(all(test, target_os = "linux", not(target_env = "musl")))]
mod linux_provider_tests {
    use super::*;
    use auto_host_runtime::AceEngineChoice;

    #[test]
    fn linux_host_executor_f0_provider_lifecycle_works() {
        let dir = tempfile::tempdir().expect("tempdir");
        let name = "p1007_linux_host_f0";
        build_f0_text_provider(name, dir.path()).expect("build and register F0 on Linux");
        assert!(provider_is_admitted(name));

        let _ = install();
        let caps = [
            ace_foreign_contract::manual::SOURCE_CAP.to_string(),
            ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ];
        let mut req =
            AceRequest::simple("use.rs f0_text\nfn main() int { return text_byte_len(\"abc\") }");
        req.capabilities = &caps;
        req.grants = &caps;
        req.provider = Some(name);

        let out = auto_host_runtime::run_ace(AceEngineChoice::AceAV, &req);
        assert!(
            matches!(
                out.outcome,
                AceOutcome::Success {
                    value: AceValue::I32(3),
                    ..
                }
            ),
            "{out:?}"
        );

        assert!(revoke_provider(name));
        assert!(!provider_is_admitted(name));
        let denied = auto_host_runtime::run_ace(AceEngineChoice::AceAV, &req);
        assert!(
            matches!(&denied.outcome, AceOutcome::Denied { code, .. } if code == "ace.provider/revoked"),
            "{denied:?}"
        );

        assert!(readmit_provider(name));
        assert!(provider_is_admitted(name));
        let out2 = auto_host_runtime::run_ace(AceEngineChoice::AceAV, &req);
        assert!(
            matches!(
                out2.outcome,
                AceOutcome::Success {
                    value: AceValue::I32(3),
                    ..
                }
            ),
            "{out2:?}"
        );

        assert!(teardown_provider(name));
        assert!(!provider_is_admitted(name));
        let unknown = auto_host_runtime::run_ace(AceEngineChoice::AceAV, &req);
        assert!(
            matches!(&unknown.outcome, AceOutcome::HostFailure { code, .. } if code == "ace.provider/unknown"),
            "{unknown:?}"
        );
    }
}
