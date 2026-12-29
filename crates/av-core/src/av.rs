//! The AV executor for `av.core-i32/1` (PLAN-798 §5.2).
//!
//! Explicit frame/slot stack and a flat dispatch loop: guest recursion
//! never rides the host Rust stack. Budgets: instruction fuel, frame count,
//! live slot bytes, wall clock, test-trace bytes; cancellation is polled at
//! most every [`CANCEL_CHECK_INTERVAL`] instructions. Language traps are
//! distinct from resource exhaustion and cancellation; a trap on an
//! unexecuted branch stays latent because traps are only raised by actually
//! executed instructions.

use crate::abc_verify::LoadedModule;
use crate::contract::{
    ExecOutcome, ObjectData, ObjectKey, ResourceKind, SpanInfo, TrapKind, Value,
    CANCEL_CHECK_INTERVAL, MAX_AV_FRAMES, MAX_AV_INSTR_STEPS, MAX_AV_SLOT_BYTES, MAX_AV_WALL,
    MAX_TRACE_BYTES,
};
use crate::mir::{
    BinOp, CalleeRef, MirFunction, MirInstr, MirModule, MirType, NumOp, NumTy, Terminator,
    TraceEvent, UnOp,
};
use crate::clock::MonotonicInstant as Instant;

/// Per-execution limits (defaults = the frozen probe budgets).
#[derive(Clone, Copy, Debug)]
pub struct ExecLimits {
    pub max_steps: u64,
    pub max_frames: usize,
    pub max_slot_bytes: usize,
    pub wall: std::time::Duration,
    pub max_trace_bytes: usize,
    /// Test-only fault-injection seam (V-07): fail the Nth value
    /// allocation (any slot write with a positive data delta) with an
    /// Infra outcome BEFORE the write lands — prior frames/values/trace
    /// stay intact, proving allocation failure does not corrupt state.
    /// `None` in every production path.
    pub fault_after_allocs: Option<u64>,
    /// PLAN-915: gated place-fact observation (`None`/false in every
    /// production path). When enabled the executor counts List-Place
    /// mint/get/set outcomes and the buffer accesses that actually ran
    /// AFTER validation, so the R03 scenario's "checked before any access"
    /// claim is a measured fact rather than a code-reading claim. The flag
    /// is a single branch per place op; no counter is allocated otherwise.
    pub observe_places: bool,
    /// PLAN-915 test-only MEASUREMENT control (never set in production):
    /// when true the List-Place resolution performs the element ACCESS
    /// before the identity/epoch/element-generation validation — the wrong
    /// order — so the observation counter proves the scenario's
    /// "checked before any access" claim is measurable rather than a
    /// code-reading assertion.
    pub place_access_before_validate: bool,
    /// Per-call console output byte ceiling (default = `host::MAX_CALL_BYTES`).
    pub max_console_call_bytes: usize,
    /// Per-run total console output byte ceiling (default = `host::MAX_RUN_BYTES`).
    pub max_console_run_bytes: usize,
}

impl Default for ExecLimits {
    fn default() -> Self {
        ExecLimits {
            max_steps: MAX_AV_INSTR_STEPS,
            max_frames: MAX_AV_FRAMES,
            max_slot_bytes: MAX_AV_SLOT_BYTES,
            wall: MAX_AV_WALL,
            max_trace_bytes: MAX_TRACE_BYTES,
            fault_after_allocs: None,
            observe_places: false,
            place_access_before_validate: false,
            max_console_call_bytes: crate::host::MAX_CALL_BYTES,
            max_console_run_bytes: crate::host::MAX_RUN_BYTES,
        }
    }
}

/// Cancellation handle: an atomic flag owned by the host (probe driver /
/// worker).
pub type CancelFlag = std::sync::atomic::AtomicBool;

/// The frozen cancellation contract: a single relaxed load per poll.
pub struct CancelCheck;

impl CancelCheck {
    pub fn poll(flag: &CancelFlag) -> bool {
        flag.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// B3-C03: the process-wide AV execution sequence — every entry-point
/// execution takes the next number. A publication whose dispatched-
/// payload record carries seq N while the CURRENT seq is > N describes
/// an execution that is not the latest one (e.g. a redundant deep-copy
/// execution ran after the recorded run) — the formal judge refuses it.
static EXECUTION_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The current process-wide AV execution sequence (see [`EXECUTION_SEQ`]).
pub fn execution_seq() -> u64 {
    EXECUTION_SEQ.load(std::sync::atomic::Ordering::Relaxed)
}

#[derive(Clone, Debug, Default)]
pub struct ExecTrace {
    pub events: Vec<TraceEvent>,
    /// PLAN-821: the execution's owned-text arena (allocated even for
    /// non-owned profiles — an empty ledger; `None` keeps the struct
    /// cheap on the historic paths).
    pub arena: Option<crate::owned_text::StrArena>,
    /// This execution's process-wide sequence number (B3-C03).
    pub execution_seq: u64,
    /// High-water live slot data across all frames during execution (the
    /// execution partition of the managed 32 MiB budget, §3).
    pub peak_slot_bytes: u64,
    /// B3-C03 (F-02 axis AT THE EXECUTOR): the payload identities the
    /// executor dispatched for THE program passed to this execution —
    /// object address, mint generation, and a content digest over the
    /// same Debug view `ProgramSnapshot::dispatched_payload_same_content`
    /// compares. Collected inside the execution entries, so this evidence
    /// always describes the program that produced the trace — never a
    /// wrapper's view of some other snapshot it chose not to execute.
    pub dispatched: Vec<DispatchedPayload>,
    pub loaded_index_builds: u64,
    pub loaded_index_reuses: u64,
    pub loaded_index_bytes: u64,
    pub loaded_pc_lookups: u64,
    pub reference_pc_lookups: u64,
    pub loaded_param_map_queries: u64,
    pub reference_param_map_copies: u64,
    pub root_frame_commits: u64,
    pub call_frame_commits: u64,
    pub frames_remaining: u64,
    pub handled_language_errors: u64,
    /// Shared queue and completion counters for one scheduler execution.
    pub scheduler: Option<SchedulerFacts>,
    pub last_language_error: Option<crate::contract::LanguageErrorOrigin>,
    /// PLAN-915: the value-allocation ordinal the fault seam counted during
    /// THIS execution (0 when no fault seam was configured). A discovery
    /// run arms `fault_after_allocs = Some(u64::MAX)` and reads the total
    /// number of value-allocation attempts here before sweeping 1..=N.
    pub alloc_events: u64,
    /// PLAN-915: gated place facts (`observe_places`); `None` in every
    /// production path.
    pub place_facts: Option<PlaceFacts>,
    /// PLAN-919: the bounded per-owner lifecycle event log (disabled and
    /// empty unless the execution was started through
    /// [`execute_observed`]; shares its storage with the arena free hook
    /// so post-execution result drops keep appending `free` facts).
    pub lifecycle: crate::lifecycle::LifecycleLog,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SchedulerFacts {
    pub parked_senders: u64,
    pub woken_senders: u64,
    pub parked_awaits: u64,
    pub woken_awaits: u64,
    pub text_allocations: usize,
    /// Owned text retained after scheduler frames and queues were released.
    /// The caller can still own a text result.
    pub live_text_after_cleanup: usize,
}

/// PLAN-915 R03 observation: what the List-Place path actually did.
///
/// `buffer_reads` counts only accesses that ran AFTER the full
/// frame/slot/buffer-identity/epoch/element-generation validation — the
/// rejected (stale) uses therefore contribute nothing, and a scenario that
/// claims "checked before any access" must report `*_stale > 0` with
/// `buffer_reads` unchanged across the stale step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceFacts {
    /// `LIST_PLACE` mints that reached the slot write.
    pub mints: u64,
    /// `PLACE_GET` uses that validated and read the current element.
    pub get_ok: u64,
    /// `PLACE_GET` uses rejected by stale-place validation.
    pub get_stale: u64,
    /// `PLACE_SET` uses that validated and replaced the element.
    pub set_ok: u64,
    /// `PLACE_SET` uses rejected by stale-place validation.
    pub set_stale: u64,
    /// Buffer accesses that ran after validation (the dangerous-access
    /// counter's complement: a stale use never reaches this).
    pub buffer_reads: u64,
}

/// One dispatched payload's identity evidence (see [`ExecTrace::dispatched`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DispatchedPayload {
    /// The function's stable def-id name (`d_main`).
    pub name: String,
    /// The `FunctionCode` Arc object address — the identity axis
    /// (`Arc::ptr_eq` semantics).
    pub ptr: u64,
    /// The code object's mint generation.
    pub generation: u64,
    /// FNV-1a over the unit payload's Debug view (the content axis —
    /// equal digests ⇔ `dispatched_payload_same_content` equality).
    pub content: u64,
}

/// Collect the dispatch identity evidence for the program THIS execution
/// is about to run (all four public entries route through here).
fn observe_dispatched(prog: &crate::program_snapshot::ProgramSnapshot) -> Vec<DispatchedPayload> {
    use std::sync::Arc;
    prog.code()
        .iter()
        .map(|c| DispatchedPayload {
            name: c.name().to_string(),
            ptr: Arc::as_ptr(c) as u64,
            generation: c.generation(),
            content: c.content_digest(),
        })
        .collect()
}

struct Frame {
    func: u32,
    block: u32,
    ip: usize,
    slots: Vec<Value>,
    /// Per-slot WRITE generation (PLAN-821 V-05): bumped by every
    /// [`commit_slot_write`]; a frame-rooted view/mut handle whose recorded
    /// generation no longer matches is stale and rejected at use.
    gens: Vec<u64>,
    /// This frame ACTIVATION's identity (monotonic; the MutRef token's
    /// runtime rooting key — PLAN-821 T-03).
    seq: u64,
    _allocation: Option<crate::frame_allocation::AllocationLease>,
    /// Caller bookkeeping: destination slot written on return (None = root).
    ret_dst: Option<u32>,
    /// PLAN-823: the closure-env-store handle this frame ACTIVATION is
    /// bound to (set by CALL_CLOSURE; the env itself is owned by the
    /// store/closure value, never by the frame).
    closure_env: Option<u64>,
    /// `mut` record parameters paired with the caller's actual-argument
    /// slots. Normal Return already carries the `t_MutRet` wrapper; this
    /// table is used only when a language error unwinds the activation.
    mut_writebacks: Vec<(u32, u32)>,
}

/// Evaluation error: language traps vs. admission-violation internals stay
/// separated even inside the arithmetic helpers.
enum EvalErr {
    Trap(TrapKind),
    Infra(String),
}

/// Execute the loaded module's entry function under the given limits.
/// The entry contract is zero-params/i32 (enforced at admission).
pub fn execute(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_entry(module, limits, cancel, &[])
}

pub fn execute_reference(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_entry_reference(module, limits, cancel, &[])
}

pub fn execute_with_arena(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    arena: crate::owned_text::StrArena,
) -> (ExecOutcome, ExecTrace) {
    execute_module_impl(module, limits, cancel, &[], arena, true)
}

pub fn execute_entry(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
) -> (ExecOutcome, ExecTrace) {
    execute_module_impl(
        module,
        limits,
        cancel,
        args,
        crate::owned_text::StrArena::new(),
        true,
    )
}

/// PLAN-982（983 文本面）：**受检文本入口**——宿主把请求文本作为**运行时数据**
/// 交给入口的借用 `str` 形参。
///
/// 语义（用户裁定）：
/// - 文本在**本次执行的 arena** 内分配，再用 `StrViewSrc::Share` 构造借用视图；
///   视图**无 drop 权**，缓冲由最后一个引用（owning handle 或 view）释放；
/// - 入口形参必须是 `StrView`，且模块必须声明 `ac.runtime.text.v1`
///   （否则 `owned_entry_ok` / `entry_param_ok` 早已拒绝，通用
///   `execute_entry` 的契约不变）；
/// - **预算前置**：文本字节在进入执行前计入 `limits`，超预算 ⇒ 不进入 handler；
/// - **arena 收支**：返回时核对 `arena.live()`，成功/失败都必须归零。
///
/// 每个 `texts` 元素对应一个入口实参；非法 UTF‑8 在**分配前**拒绝。
pub fn execute_entry_text(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    texts: &[&[u8]],
) -> (ExecOutcome, ExecTrace) {
    let arena = crate::owned_text::StrArena::new();
    let mut args: Vec<Value> = Vec::with_capacity(texts.len());
    for bytes in texts {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return (
                ExecOutcome::Infra("entry text argument is not valid UTF-8".into()),
                ExecTrace::default(),
            );
        };
        let handle = arena.alloc(bytes);
        let scalars = text.chars().count() as u32;
        args.push(Value::StrView(crate::contract::StrView {
            src: crate::contract::StrViewSrc::Share(handle),
            start: 0,
            end: scalars,
        }));
    }
    let (mut outcome, trace) = execute_module_impl(module, limits, cancel, &args, arena, true);
    if module.module().capabilities.iter()
        .any(|cap| cap == crate::contract::TEXT_I32_LIST_ENTRY_CAPABILITY)
    {
        if let ExecOutcome::Success { value, .. } = &mut outcome {
            let Value::List(list) = value else {
                return (ExecOutcome::Infra("expected text entry integer list".into()), trace);
            };
            // The verified i32 elements contain no arena values. Move the
            // result out of the guest arena before checking its live ledger.
            let elems = list.rc.borrow().elems.clone();
            *value = Value::List(crate::contract::ListHandle::detached(elems));
        }
    } else if module.module().capabilities.iter()
        .any(|cap| cap == crate::contract::TEXT_STR_ENTRY_CAPABILITY)
    {
        if let ExecOutcome::Success { value, .. } = &mut outcome {
            let bytes: Vec<u8> = match value {
                Value::Str(handle) => handle.bytes().to_vec(),
                Value::StrView(view) => {
                    let raw: &[u8] = match &view.src {
                        crate::contract::StrViewSrc::Share(h) => h.bytes(),
                        crate::contract::StrViewSrc::Static { buf } => buf,
                    };
                    let Ok(text) = std::str::from_utf8(raw) else {
                        return (
                            ExecOutcome::Infra("text entry string result is not valid UTF-8".into()),
                            trace,
                        );
                    };
                    let start_b = text
                        .char_indices()
                        .nth(view.start as usize)
                        .map(|(i, _)| i)
                        .unwrap_or(text.len());
                    let end_b = text
                        .char_indices()
                        .nth(view.end as usize)
                        .map(|(i, _)| i)
                        .unwrap_or(text.len());
                    text.as_bytes()[start_b..end_b].to_vec()
                }
                _ => {
                    return (
                        ExecOutcome::Infra("expected text entry string result".into()),
                        trace,
                    );
                }
            };
            let detached = crate::contract::StrHandle::detached(bytes.into_boxed_slice());
            *value = Value::Str(detached);
        }
    }
    // 实参里持有 `StrViewSrc::Share(StrHandle)`（视图的**共享缓冲**引用）：
    // 先释放实参，再核对 arena 收支——这样"归零"校验的是**执行本身**是否泄漏。
    drop(args);
    // 借用视图不逃逸：执行结束后 arena 必须**归零**（成功/失败同要求）。
    if let Some(arena) = &trace.arena {
        let live = arena.live();
        if live != 0 {
            return (
                ExecOutcome::Infra(format!(
                    "text arena imbalance after the entry: {live} live allocation(s)"
                )),
                trace,
            );
        }
    }
    (outcome, trace)
}
pub fn execute_entry_reference(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
) -> (ExecOutcome, ExecTrace) {
    execute_module_impl(
        module,
        limits,
        cancel,
        args,
        crate::owned_text::StrArena::new(),
        false,
    )
}

fn execute_module_impl(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
    arena: crate::owned_text::StrArena,
    optimize: bool,
) -> (ExecOutcome, ExecTrace) {
    execute_module_impl_with_host(
        module, limits, cancel, args, arena, optimize, None, None, None, None,
    )
}

/// PLAN-919: execute the zero-arg entry with the per-owner lifecycle
/// channel ENABLED (`av.lifecycle/1`). Identical language semantics to
/// [`execute`]; the returned trace's `lifecycle` log carries every frame /
/// own / disown / free / end event of the run, and keeps receiving `free`
/// facts while the caller still holds the result value.
pub fn execute_observed(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    let log = crate::lifecycle::LifecycleLog::default();
    log.enable();
    execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        true,
        None,
        None,
        None,
        Some(log),
    )
}

/// PLAN-1039: session observation summary after checked platform I/O / OS memory execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformSessionSummary {
    pub session_id: u64,
    pub last_os_error: u32,
    pub written_total_bytes: usize,
    pub leaked_regions_cleaned: usize,
    pub live_mapped_at_exit: usize,
}

static NEXT_PLATFORM_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// PLAN-863: structural credentials carry no authority; current grants are checked per run.
pub fn execute_console(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    provider: &mut dyn crate::host::ConsoleHost,
) -> Result<(ExecOutcome, ExecTrace), crate::host::AdmissionError> {
    crate::host::authorize(module.module(), grants)?;
    Ok(execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        false,
        Some(provider),
        None,
        None,
        None,
    ))
}

/// PLAN-1026: the py training lane — a module mixing console/1 host
/// calls with source foreign calls: per-run console grants AND the
/// foreign stub table are both re-checked (the two admission paths are
/// independent; neither preserves the other's authority).
pub fn execute_console_foreign(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    provider: &mut dyn crate::host::ConsoleHost,
    stubs: &mut crate::foreign_exec::ForeignStubTable,
) -> Result<(ExecOutcome, ExecTrace), crate::host::AdmissionError> {
    // PLAN-1026: console authority is per-IMPORT — a closures-profile
    // module (the py lane) mixes at most console print intrinsics with
    // foreign calls; the strict host-console-profile rule stays with
    // `execute_console`. No console imports → no console authority used.
    if module.module().host_imports.is_empty() {
        crate::host::validate(module.module())?;
    } else {
        crate::host::authorize(module.module(), grants)?;
    }
    stubs.authorize_module(module.module())?;
    stubs.reset_run_bytes();
    if has_scheduler_instructions(module) {
        return Ok(execute_sched_with_providers(
            module,
            limits,
            cancel,
            Some(provider),
            Some(stubs),
        ));
    }
    Ok(execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        false,
        Some(provider),
        None,
        Some(stubs),
        None,
    ))
}

/// PLAN-967 F0: execute a module carrying source foreign calls through
/// the executor's admitted stub table. Per-run authority is re-checked
/// (structural credentials never preserve grants): every `ForeignCall`
/// declaration must admit exactly at the table's CURRENT generation,
/// and the per-run foreign byte ledger starts fresh.
pub fn execute_foreign(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    stubs: &mut crate::foreign_exec::ForeignStubTable,
) -> Result<(ExecOutcome, ExecTrace), crate::host::AdmissionError> {
    stubs.authorize_module(module.module())?;
    stubs.reset_run_bytes();
    if has_scheduler_instructions(module) {
        return Ok(execute_sched_with_providers(
            module,
            limits,
            cancel,
            None,
            Some(stubs),
        ));
    }
    Ok(execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        false,
        None,
        None,
        Some(stubs),
        None,
    ))
}

/// PLAN-982（983 组合入口，用户裁定）：**受检文本入口 × 平台 I/O 的最小组合**——
/// 同一份已编译的 handler 收**借用 `str` 实参**（`texts`，请求内借用），并在
/// **同一次执行**里通过**显式授权**（`grants`，如 `platform.file`）使用平台
/// 文件/目录。
///
/// 纪律与两个父入口完全一致：
/// - 授权**前置**：缺授权 ⇒ [`crate::host::AdmissionError`]（`host.unauthorized`），
///   **执行前**拒绝（与 `execute_platform` 同一扇门）；
/// - 文本在本次执行的 arena 内分配，`StrViewSrc::Share` 构造借用视图；执行后
///   先释放实参再核对 arena **归零**（与 `execute_entry_text` 同一账本）；
/// - 平台资源由 session ledger 核收：退出后 `cleanup`，summary 报告
///   `leaked_regions_cleaned`/`live_mapped_at_exit`（资源释放的外部见证）。
pub fn execute_entry_text_platform(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    texts: &[&[u8]],
    console: Option<&mut dyn crate::host::ConsoleHost>,
    backend: &mut dyn crate::platform_io::PlatformIoBackend,
) -> Result<(ExecOutcome, ExecTrace, PlatformSessionSummary), crate::host::AdmissionError> {
    // 授权前置（缺授权在执行前拒绝）。先做**具名**前门（与
    // `execute_program_platform` 同款：第一个缺失能力点名 `platform ... is
    // required by ...`），再走共享的深度授权。
    let granted: std::collections::BTreeSet<&str> = grants.iter().map(|g| g.as_str()).collect();
    for h in module.module().host_imports.iter() {
        if !granted.contains(h.capability.as_str()) {
            return Err(crate::host::AdmissionError {
                code: "host.unauthorized",
                message: format!(
                    "platform capability `{}` is required by `{}` but not granted",
                    h.capability, h.symbol
                ),
            });
        }
    }
    crate::host::authorize(module.module(), grants)?;
    let session_id = NEXT_PLATFORM_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut ledger = crate::platform_io::PlatformResourceLedger::new(session_id, grants);
    let arena = crate::owned_text::StrArena::new();
    let mut args: Vec<Value> = Vec::with_capacity(texts.len());
    for bytes in texts {
        let Ok(text) = std::str::from_utf8(bytes) else {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: 0,
                written_total_bytes: 0,
                leaked_regions_cleaned: 0,
                live_mapped_at_exit: 0,
            };
            return Ok((
                ExecOutcome::Infra("entry text argument is not valid UTF-8".into()),
                ExecTrace::default(),
                summary,
            ));
        };
        let handle = arena.alloc(bytes);
        let scalars = text.chars().count() as u32;
        args.push(Value::StrView(crate::contract::StrView {
            src: crate::contract::StrViewSrc::Share(handle),
            start: 0,
            end: scalars,
        }));
    }
    let (outcome, trace) = execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &args,
        arena,
        true,
        console,
        Some((&mut ledger, backend)),
        None,
        None,
    );
    // 实参持有共享引用：先释放再核对 arena 收支。
    drop(args);
    if let Some(a) = &trace.arena {
        let live = a.live();
        if live != 0 {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: ledger.last_os_error,
                written_total_bytes: ledger.written_total_bytes,
                leaked_regions_cleaned: ledger.active_regions(),
                live_mapped_at_exit: ledger.live_mapped_bytes,
            };
            ledger.cleanup(backend);
            return Ok((
                ExecOutcome::Infra(format!(
                    "text arena imbalance after the entry: {live} live allocation(s)"
                )),
                trace,
                summary,
            ));
        }
    }
    let summary = PlatformSessionSummary {
        session_id,
        last_os_error: ledger.last_os_error,
        written_total_bytes: ledger.written_total_bytes,
        leaked_regions_cleaned: ledger.active_regions(),
        live_mapped_at_exit: ledger.live_mapped_bytes,
    };
    ledger.cleanup(backend);
    Ok((outcome, trace, summary))
}

/// PLAN-1039: execute an AVHC module with per-run grants, fresh session resource ledger, and
/// Win32 platform I/O / OS memory provider (plus optional ConsoleHost if console/1 ops are mixed).
pub fn execute_platform(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    console: Option<&mut dyn crate::host::ConsoleHost>,
    backend: &mut dyn crate::platform_io::PlatformIoBackend,
) -> Result<(ExecOutcome, ExecTrace, PlatformSessionSummary), crate::host::AdmissionError> {
    crate::host::authorize(module.module(), grants)?;
    let session_id = NEXT_PLATFORM_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut ledger = crate::platform_io::PlatformResourceLedger::new(session_id, grants);
    let (outcome, trace) = execute_module_impl_with_host(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        false,
        console,
        Some((&mut ledger, backend)),
        None,
        None,
    );
    let leaked_regions_cleaned = ledger.active_regions();
    let live_mapped_at_exit = ledger.live_mapped_bytes;
    let summary = PlatformSessionSummary {
        session_id,
        last_os_error: ledger.last_os_error,
        written_total_bytes: ledger.written_total_bytes,
        leaked_regions_cleaned,
        live_mapped_at_exit,
    };
    ledger.cleanup(backend);
    Ok((outcome, trace, summary))
}

/// PLAN-981（`IF-981-GFX-HOST-PORT`）：执行一个携带 AGE 图形服务调用的模块。
///
/// 宿主 op 分流到**本线程注册**的 provider（[`crate::age_gfx::install`] /
/// [`crate::age_gfx::uninstall`]）；未注册 → `age-gfx.host-unavailable` 具名拒，
/// provider fault → `age-gfx.<code>`（不写结果槽 = 零效果）。预算与生命周期在
/// `ace_av::age_gfx::AgeGfxSession`（费率与语言侧同源），本入口只做派发。
pub fn execute_with_age_gfx(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_module_impl(
        module,
        limits,
        cancel,
        &[],
        crate::owned_text::StrArena::new(),
        false,
    )
}

/// PLAN-915: fold the loop-state observation facts into the returned trace.
/// `alloc_events` is the value-allocation ordinal (0 without a fault seam);
/// the place facts exist only while `observe_places` is enabled, so a
/// production trace never carries a counter that no path produced.
fn finish_trace(st: &mut LoopState, limits: &ExecLimits) {
    st.trace.frames_remaining = st.frames.len() as u64;
    st.trace.alloc_events = st.alloc_events;
    st.trace.place_facts = if limits.observe_places {
        Some(st.place_facts)
    } else {
        None
    };
}

fn execute_module_impl_with_host(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
    arena: crate::owned_text::StrArena,
    optimize: bool,
    host: Option<&mut dyn crate::host::ConsoleHost>,
    platform: Option<(
        &mut crate::platform_io::PlatformResourceLedger,
        &mut dyn crate::platform_io::PlatformIoBackend,
    )>,
    foreign: Option<&mut crate::foreign_exec::ForeignStubTable>,
    observed: Option<crate::lifecycle::LifecycleLog>,
) -> (ExecOutcome, ExecTrace) {
    let m = module.module();
    // PLAN-982：配置文档原语走宿主车道但既不需要 console provider，也不是
    // 平台 provider——它们要求一个**显式打开的配置会话**。
    let needs_console = m.host_imports.iter().any(|h| {
        !crate::platform_io::is_platform_symbol(&h.symbol)
            && !crate::config_document::is_config_symbol(&h.symbol)
            // PLAN-108：http 效应 import 不在 console/provider 准入门——
            // 其缺席在 HttpCall 执行点具名 fail-closed（会话 provider 注
            // 入面在组件事件会话，无 console host 语义）。
            && !crate::http_client::is_http_symbol(&h.symbol)
            // PLAN-117（round-45）：json 值原语同律——执行为本域
            // PlatformCall 分流（json_value::dispatch 进程内），无外部
            // provider 语义；其缺席在执行点具名 fail-closed。
            && !crate::json_value::is_json_symbol(&h.symbol)
            && h.symbol != crate::widget_identity::SYMBOL
            && h.symbol != crate::math_value::SYMBOL
            && !crate::widget_host::is_widget_host_symbol(&h.symbol)
            // PLAN-1150：Shell 宿主内建同律——本域 PlatformCall 分流，宿主
            // 经按次运行的挂载作用域提供；缺席在执行点具名 fail-closed。
            // `shell_run` 例外：它把捕获的流写进 console，所以要 console 宿主。
            && !(crate::shell_host::is_shell_symbol(&h.symbol)
                && h.symbol != crate::shell_host::RUN)
        });
    let needs_platform = m.host_imports.iter().any(|h| {
        crate::platform_io::is_platform_symbol(&h.symbol)
            && !h.symbol.starts_with("auto.platform.view.")
    });
    let needs_view = m
        .host_imports
        .iter()
        .any(|h| h.symbol.starts_with("auto.platform.view."));
    let needs_config = m
        .host_imports
        .iter()
        .any(|h| crate::config_document::is_config_symbol(&h.symbol));
    if needs_config && !crate::config_document::session_is_open() {
        return (
            ExecOutcome::Infra(
                "host.unauthorized: explicit configuration document session required".into(),
            ),
            ExecTrace::default(),
        );
    }
    if needs_console && host.is_none() {
        return (
            ExecOutcome::Infra(
                "host.unauthorized: explicit console execution/provider required".into(),
            ),
            ExecTrace::default(),
        );
    }
    if needs_platform && platform.is_none() {
        return (
            ExecOutcome::Infra("host.unauthorized: explicit platform provider required".into()),
            ExecTrace::default(),
        );
    }
    if needs_view && foreign.is_none() {
        return (
            ExecOutcome::Infra("host.unauthorized: explicit foreign view table required".into()),
            ExecTrace::default(),
        );
    }
    if !module.executable() {
        let unit_kind = m.is_unit;
        return (
            ExecOutcome::Infra(format!(
                "admission violation: credential is a re-verifiable unit ({}), not an executable closure — close it into a whole module first",
                if unit_kind { "unit kind" } else { "unresolved import call" }
            )),
            ExecTrace::default(),
        );
    }
    let loaded = if optimize && m.profile == crate::contract::AV_PROFILE {
        match crate::loaded_program::LoadedProgram::build(module, limits.max_slot_bytes) {
            Ok(loaded) => Some(loaded),
            Err(crate::loaded_program::IndexError::Budget) => {
                return (
                    ExecOutcome::Resource {
                        kind: ResourceKind::SlotBytes,
                        message: format!(
                            "loaded-program indexes exceed execution budget {}",
                            limits.max_slot_bytes
                        ),
                    },
                    ExecTrace::default(),
                )
            }
            Err(e) => {
                return (
                    ExecOutcome::Infra(format!("loaded-program preparation: {e}")),
                    ExecTrace::default(),
                )
            }
        }
    } else {
        None
    };
    let retained = host.as_ref().map_or(0, |h| h.retained_bytes());
    // Output quota takes precedence if both retained-byte limits are exceeded.
    if retained > crate::host::MAX_RUN_BYTES {
        return (
            ExecOutcome::Resource {
                kind: ResourceKind::ConsoleOutput,
                message: "existing provider capture exceeds budget".into(),
            },
            ExecTrace::default(),
        );
    }
    if retained > limits.max_slot_bytes {
        return (
            ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "existing provider capture exceeds execution memory budget".into(),
            },
            ExecTrace::default(),
        );
    }
    let mut st = LoopState {
        slot_bytes: retained,
        output_bytes: retained,
        arena,
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    // PLAN-919: wire the lifecycle channel BEFORE the first frame commits
    // so the root frame's `frame-enter` is the first event; the arena free
    // hook routes every buffer free (during AND after the run) into the
    // same seq-ordered log.
    if let Some(log) = observed {
        st.lifecycle_on = true;
        st.trace.lifecycle = log.clone();
        let hook_log = log;
        st.arena
            .set_free_hook(crate::owned_text::FreeHook(std::rc::Rc::new(
                move |id, bytes| hook_log.push_free(id, bytes),
            )));
    }
    let index_bytes = loaded.as_ref().map_or(0, |loaded| loaded.usage().0);
    let limits = match limits_with_loaded_index(limits, index_bytes) {
        Ok(limits) => limits,
        Err(out) => return (out, st.trace),
    };
    let out = if let Some(loaded) = loaded.as_ref() {
        st.trace.loaded_index_builds = loaded.builds();
        st.trace.loaded_index_reuses = loaded.reuses();
        st.trace.loaded_index_bytes = loaded.usage().1 as u64;
        dispatch_with_host(
            &LoadedView(m, loaded),
            &limits,
            cancel,
            args,
            &mut st,
            None,
            false,
            host,
            platform,
            foreign,
        )
    } else {
        dispatch_with_host(
            &MergedView(m),
            &limits,
            cancel,
            args,
            &mut st,
            None,
            false,
            host,
            platform,
            foreign,
        )
    }
    .expect("no budget: the loop always terminates with an outcome");
    if !st.frames.is_empty() {
        cleanup_owned_frames(&mut st);
    }
    finish_trace(&mut st, &limits);
    // PLAN-919: seal the lifecycle log AFTER the shared trace finisher.
    if st.lifecycle_on {
        st.trace
            .lifecycle
            .push_end(lifecycle_end_info(&out, st.steps));
    }
    (out, st.trace)
}

/// PLAN-919: the `end` marker's pure-data view of an execution outcome.
fn lifecycle_end_info(out: &ExecOutcome, steps: u64) -> crate::lifecycle::EndInfo {
    use crate::lifecycle::EndInfo;
    match out {
        ExecOutcome::Success { value, .. } => EndInfo {
            outcome: "success",
            value: match value {
                Value::I32(v) => Some(*v),
                _ => None,
            },
            trap: None,
            resource: None,
            steps,
        },
        ExecOutcome::Trap { kind, .. } => EndInfo {
            outcome: "trap",
            value: None,
            trap: Some(kind.code().to_string()),
            resource: None,
            steps,
        },
        ExecOutcome::Resource { kind, .. } => EndInfo {
            outcome: "resource",
            value: None,
            trap: None,
            resource: Some(kind.code().to_string()),
            steps,
        },
        ExecOutcome::Cancelled => EndInfo {
            outcome: "cancelled",
            value: None,
            trap: None,
            resource: None,
            steps,
        },
        ExecOutcome::Error { message, .. } => EndInfo {
            outcome: "error",
            value: None,
            trap: Some(message.clone()),
            resource: None,
            steps,
        },
        ExecOutcome::Infra(_) => EndInfo {
            outcome: "infra",
            value: None,
            trap: None,
            resource: None,
            steps,
        },
        ExecOutcome::Exit { code } => EndInfo {
            outcome: "exit",
            value: Some(*code),
            trap: None,
            resource: None,
            steps,
        },
    }
}

/// PLAN-919: the owner identity of a slot value — `(kind, id, order key)`;
/// `None` for scalars/views/placeholders (not owners). Buffer kinds carry
/// the arena id; composites carry `id 0` and the sweep ordering key.
fn owned_identity(val: &Value) -> Option<(crate::lifecycle::OwnerKind, u64, u64)> {
    use crate::lifecycle::OwnerKind;
    match val {
        // Detached handles (typed placeholders) and `ty == u32::MAX`
        // composites are never-observed placeholders, not owners.
        Value::Str(h) if h.is_attached() => Some((OwnerKind::Str, h.rc.id, h.rc.id)),
        Value::List(h) if h.is_attached() => {
            let id = h.buf_id();
            Some((OwnerKind::List, id, id))
        }
        Value::Record(r) if r.ty != u32::MAX => Some((OwnerKind::Record, 0, min_buffer_id(val))),
        // A variant written by VariantSwitch inherits the placeholder's
        // `ty == u32::MAX` (the switch carries no nominal type), so the
        // placeholder test is "no nominal type AND no payload": a
        // payload-less shell owns nothing; any payload makes it an owner.
        Value::Variant(v) if v.ty != u32::MAX || v.payload.is_some() => {
            Some((OwnerKind::Variant, 0, min_buffer_id(val)))
        }
        Value::Closure(cref) => Some((OwnerKind::ClosureEnv, cref.env, cref.env)),
        _ => None,
    }
}

/// PLAN-919: emit `own` for the value now held by `(frame, slot)` of the
/// CURRENT frame (after the write landed and the generation bumped).
fn lifecycle_own_current(st: &LoopState, slot: usize) {
    if !st.lifecycle_on {
        return;
    }
    let fr = st.frames.last().expect("frame present");
    if let Some((kind, id, key)) = owned_identity(&fr.slots[slot]) {
        st.trace
            .lifecycle
            .push_own(kind, id, key, fr.seq, slot as u32, fr.gens[slot]);
    }
}

/// PLAN-919: emit `disown` for a value about to leave `(frame, slot)` of
/// the CURRENT frame, `gen_back` generations before the slot's current
/// one (callers that already bumped the generation pass 1).
fn lifecycle_disown_at(
    st: &LoopState,
    slot: usize,
    val: &Value,
    via: crate::lifecycle::DisownVia,
    gen_back: u64,
) {
    if !st.lifecycle_on {
        return;
    }
    let fr = st.frames.last().expect("frame present");
    if let Some((kind, id, key)) = owned_identity(val) {
        st.trace.lifecycle.push_disown(
            kind,
            id,
            key,
            via,
            fr.seq,
            slot as u32,
            fr.gens[slot].wrapping_sub(gen_back),
        );
    }
}

fn limits_with_loaded_index(
    limits: &ExecLimits,
    index_bytes: usize,
) -> Result<ExecLimits, ExecOutcome> {
    let mut remaining = *limits;
    remaining.max_slot_bytes = limits
        .max_slot_bytes
        .checked_sub(index_bytes)
        .ok_or_else(|| ExecOutcome::Resource {
            kind: ResourceKind::SlotBytes,
            message: format!(
                "resident indexes {index_bytes} bytes exceed execution budget {}",
                limits.max_slot_bytes
            ),
        })?;
    Ok(remaining)
}

/// Execute a linked [`ProgramSnapshot`]'s entry (PLAN-828 T-01): the
/// snapshot's merged view is dispatchable BY CONSTRUCTION — it was linked
/// from ABC-admitted single-function units with signature-checked call
/// bindings, so no whole-closure credential exists or is needed here. A new
/// top-level call captures the snapshot it wants to see; the immutable
/// snapshot keeps in-flight chains on their own revision.
/// PLAN-828 D-02 first case: execute the entry through the UNIT view —
/// the original per-function payloads with link-time call resolution
/// (no merged re-materialization). This prototype and the three merged
/// entries share the ONE `dispatch`; T-05/06 switch the snapshot link
/// to binding tables and make this the default path.
pub fn execute_program_units(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_program(prog, limits, cancel)
}

/// PLAN-973: execute a linked packages-lane `ProgramSnapshot` under the
/// console lane's platform discipline — per-run grants, a fresh resource
/// ledger, an explicit backend, and a front-door capability check over
/// every declared host import across the linked code units (a missing
/// grant is a named admission rejection BEFORE execution, not a per-op
/// runtime sentinel).
pub fn execute_program_platform(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    console: Option<&mut dyn crate::host::ConsoleHost>,
    backend: &mut dyn crate::platform_io::PlatformIoBackend,
) -> Result<(ExecOutcome, ExecTrace, PlatformSessionSummary), crate::host::AdmissionError> {
    authorize_program_imports(prog, grants)?;
    let session_id = NEXT_PLATFORM_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut ledger = crate::platform_io::PlatformResourceLedger::new(session_id, grants);
    let mut st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.trace.dispatched = observe_dispatched(prog);
    let limits = match limits_with_loaded_index(limits, prog.loaded_program().usage().0) {
        Ok(limits) => limits,
        Err(out) => {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: 0,
                written_total_bytes: 0,
                leaked_regions_cleaned: 0,
                live_mapped_at_exit: 0,
            };
            return Ok((out, st.trace, summary));
        }
    };
    // module inits run under the same platform provider (a platform-using
    // init is legal — e.g. seeding from the environment).
    if let Some(out) = run_module_inits_with(prog, &mut st, cancel, |slot, st| {
        dispatch_with_host(
            &prog.unit_view_at(slot),
            &limits,
            cancel,
            &[],
            st,
            None,
            false,
            None,
            Some((&mut ledger, backend)),
            None,
        )
        .expect("no budget: the loop always terminates with an outcome")
    }) {
        finish_trace(&mut st, &limits);
        let summary = PlatformSessionSummary {
            session_id,
            last_os_error: ledger.last_os_error,
            written_total_bytes: ledger.written_total_bytes,
            leaked_regions_cleaned: ledger.active_regions(),
            live_mapped_at_exit: ledger.live_mapped_bytes,
        };
        ledger.cleanup(backend);
        return Ok((out, st.trace, summary));
    }
    let view = prog.unit_view();
    let out = dispatch_with_host(
        &view,
        &limits,
        cancel,
        &[],
        &mut st,
        None,
        false,
        console,
        Some((&mut ledger, backend)),
        None,
    )
    .expect("no budget: the loop always terminates with an outcome");
    if !st.frames.is_empty() {
        cleanup_owned_frames(&mut st);
    }
    finish_trace(&mut st, &limits);
    let summary = PlatformSessionSummary {
        session_id,
        last_os_error: ledger.last_os_error,
        written_total_bytes: ledger.written_total_bytes,
        leaked_regions_cleaned: ledger.active_regions(),
        live_mapped_at_exit: ledger.live_mapped_bytes,
    };
    ledger.cleanup(backend);
    Ok((out, st.trace, summary))
}

/// PLAN-982（aggregates 文本入口，2026-11-19）：包车道执行的前门——逐单元
/// 声明导入核对（每个 code unit 经其受检单元模块的 host imports）。三个
/// argv-READ 导入（两个 cmdline 读＋每运行 argv 行）双向接受窄键
/// `platform.process.argv` 或宽键 `platform.process`（宽键⊇argv 读）；spawn
/// 族仍需精确宽键（镜像 `platform_io::capability_satisfied`）。
fn authorize_program_imports(
    prog: &crate::program_snapshot::ProgramSnapshot,
    grants: &[String],
) -> Result<(), crate::host::AdmissionError> {
    let granted: std::collections::BTreeSet<&str> = grants.iter().map(|g| g.as_str()).collect();
    for code in prog.code() {
        for h in code.unit().module().host_imports.iter() {
            let is_argv_read = matches!(
                h.symbol.as_str(),
                "auto.platform.process.cmdline_w16.v1"
                    | "auto.platform.process.cmdline_fill_bytes.v1"
                    | "auto.platform.process.run_argv_w16.v1"
            );
            let satisfied = granted.contains(h.capability.as_str())
                || (is_argv_read
                    && ((h.capability.as_str() == crate::platform_io::CAP_PROC
                        && granted.contains(crate::platform_io::CAP_PROC_ARGV))
                        || (h.capability.as_str() == crate::platform_io::CAP_PROC_ARGV
                            && granted.contains(crate::platform_io::CAP_PROC))));
            if !satisfied {
                return Err(crate::host::AdmissionError {
                    code: "host.unauthorized",
                    message: format!(
                        "platform capability `{}` is required by `{}` but not granted",
                        h.capability, h.symbol
                    ),
                });
            }
        }
    }
    Ok(())
}

/// PLAN-982（aggregates 文本入口裁定，2026-11-19）：包车道（分单元
/// `ProgramSnapshot`）的**受检文本入口**——宿主把请求文本（如管道 stdin）
/// 作为运行时数据交给入口单元的借用 `str` 形参。与单模块通道
/// [`execute_entry_text_platform`] 同一账本：
/// - 授权前置：逐单元声明导入核对（与 [`execute_program_platform`] 同扇门）；
/// - **入口单元核对**（裁定原文：运行端从入口所属单元核对能力与 `StrView`
///   签名）——入口所属单元声明 `ac.runtime.text.v1` 且入口形参**全为
///   `StrView`**，否则执行前具名拒；
/// - 文本在本次执行的 arena 内分配（`StrViewSrc::Share` 借用视图，无 drop
///   权）；非法 UTF-8 在分配前拒；init 链零参、初始化顺序不变；
/// - 实参持有共享引用：执行结束先释放实参再核对 arena **归零**；平台资源
///   由 session ledger 核收（`cleanup`＋summary）。
pub fn execute_program_text_platform(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    grants: &[String],
    texts: &[&[u8]],
    console: Option<&mut dyn crate::host::ConsoleHost>,
    backend: &mut dyn crate::platform_io::PlatformIoBackend,
) -> Result<(ExecOutcome, ExecTrace, PlatformSessionSummary), crate::host::AdmissionError> {
    authorize_program_imports(prog, grants)?;
    // 入口单元核对：能力 + 全 StrView 形参（执行前，缺一具名拒）。
    let entry_code = prog
        .code()
        .iter()
        .find(|c| c.name() == prog.entry())
        .ok_or_else(|| crate::host::AdmissionError {
            code: "host.entry",
            message: format!("the entry unit `{}` is not linked", prog.entry()),
        })?;
    {
        let m = entry_code.unit().module();
        let sig_all_strview = m
            .funcs
            .get(m.entry as usize)
            .and_then(|f| m.sig_of(f.sig))
            .map(|sig| {
                !sig.params.is_empty()
                    && sig.params.iter().all(|p| {
                        matches!(m.types.get(*p as usize), Some(crate::mir::MirType::StrView))
                    })
            })
            .unwrap_or(false);
        if !(m.has_text_entry_capability() && sig_all_strview) {
            return Err(crate::host::AdmissionError {
                code: "host.text-entry",
                message: format!(
                    "the entry unit `{}` does not declare the checked text entry (`ac.runtime.text.v1` with an all-StrView entry signature); the text arguments are refused rather than dropped",
                    prog.entry()
                ),
            });
        }
    }
    let session_id = NEXT_PLATFORM_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut ledger = crate::platform_io::PlatformResourceLedger::new(session_id, grants);
    let arena = crate::owned_text::StrArena::new();
    let mut args: Vec<Value> = Vec::with_capacity(texts.len());
    for bytes in texts {
        let Ok(text) = std::str::from_utf8(bytes) else {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: 0,
                written_total_bytes: 0,
                leaked_regions_cleaned: 0,
                live_mapped_at_exit: 0,
            };
            return Ok((
                ExecOutcome::Infra("entry text argument is not valid UTF-8".into()),
                ExecTrace::default(),
                summary,
            ));
        };
        let handle = arena.alloc(bytes);
        let scalars = text.chars().count() as u32;
        args.push(Value::StrView(crate::contract::StrView {
            src: crate::contract::StrViewSrc::Share(handle),
            start: 0,
            end: scalars,
        }));
    }
    let mut st = LoopState {
        arena,
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.trace.dispatched = observe_dispatched(prog);
    let limits = match limits_with_loaded_index(limits, prog.loaded_program().usage().0) {
        Ok(limits) => limits,
        Err(out) => {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: 0,
                written_total_bytes: 0,
                leaked_regions_cleaned: 0,
                live_mapped_at_exit: 0,
            };
            drop(args);
            return Ok((out, st.trace, summary));
        }
    };
    // init 链零参不变（初始化顺序 = link 序；console/1 宿主仍随入口分派——
    // 与 execute_program_platform 同纪律）。
    if let Some(out) = run_module_inits_with(prog, &mut st, cancel, |slot, st| {
        dispatch_with_host(
            &prog.unit_view_at(slot),
            &limits,
            cancel,
            &[],
            st,
            None,
            false,
            None,
            Some((&mut ledger, backend)),
            None,
        )
        .expect("no budget: the loop always terminates with an outcome")
    }) {
        drop(args);
        finish_trace(&mut st, &limits);
        let summary = PlatformSessionSummary {
            session_id,
            last_os_error: ledger.last_os_error,
            written_total_bytes: ledger.written_total_bytes,
            leaked_regions_cleaned: ledger.active_regions(),
            live_mapped_at_exit: ledger.live_mapped_bytes,
        };
        ledger.cleanup(backend);
        return Ok((out, st.trace, summary));
    }
    let view = prog.unit_view();
    let out = dispatch_with_host(
        &view,
        &limits,
        cancel,
        &args,
        &mut st,
        None,
        false,
        console,
        Some((&mut ledger, backend)),
        None,
    )
    .expect("no budget: the loop always terminates with an outcome");
    if !st.frames.is_empty() {
        cleanup_owned_frames(&mut st);
    }
    finish_trace(&mut st, &limits);
    // 实参持有共享缓冲引用：先释放再核对 arena 收支（成功/失败同要求）。
    drop(args);
    if let Some(a) = &st.trace.arena {
        let live = a.live();
        if live != 0 {
            let summary = PlatformSessionSummary {
                session_id,
                last_os_error: ledger.last_os_error,
                written_total_bytes: ledger.written_total_bytes,
                leaked_regions_cleaned: ledger.active_regions(),
                live_mapped_at_exit: ledger.live_mapped_bytes,
            };
            ledger.cleanup(backend);
            return Ok((
                ExecOutcome::Infra(format!(
                    "text arena imbalance after the entry: {live} live allocation(s)"
                )),
                st.trace,
                summary,
            ));
        }
    }
    let summary = PlatformSessionSummary {
        session_id,
        last_os_error: ledger.last_os_error,
        written_total_bytes: ledger.written_total_bytes,
        leaked_regions_cleaned: ledger.active_regions(),
        live_mapped_at_exit: ledger.live_mapped_bytes,
    };
    ledger.cleanup(backend);
    Ok((out, st.trace, summary))
}

pub fn execute_program(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_program_impl(prog, limits, cancel, true)
}

pub fn execute_program_reference(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
) -> (ExecOutcome, ExecTrace) {
    execute_program_impl(prog, limits, cancel, false)
}

fn execute_program_impl(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    optimize: bool,
) -> (ExecOutcome, ExecTrace) {
    let mut st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.trace.dispatched = observe_dispatched(prog);
    if optimize {
        st.trace.loaded_index_builds = prog.loaded_program().builds();
        st.trace.loaded_index_reuses = prog.loaded_program().reuses();
        st.trace.loaded_index_bytes = prog.loaded_program().usage().1 as u64;
    }
    let index_bytes = optimize
        .then(|| prog.loaded_program().usage().0)
        .unwrap_or(0);
    let limits = match limits_with_loaded_index(limits, index_bytes) {
        Ok(limits) => limits,
        Err(out) => return (out, st.trace),
    };
    // PLAN-960: module initialization runs once per program generation
    // before the entry (dependency order; a failing init aborts the run
    // and leaves the cells unpublished for this generation).
    if let Some(out) = run_module_inits(prog, &limits, cancel, &mut st, optimize) {
        finish_trace(&mut st, &limits);
        return (out, st.trace);
    }
    let view = if optimize {
        prog.unit_view()
    } else {
        prog.reference_unit_view()
    };
    let out = dispatch(&view, &limits, cancel, &[], &mut st, None, false)
        .expect("no budget: the loop always terminates with an outcome");
    if !st.frames.is_empty() {
        cleanup_owned_frames(&mut st);
    }
    finish_trace(&mut st, &limits);
    (out, st.trace)
}

/// PLAN-1106（ASE 增量事件会话）：单事件入口的实参——标量按值，文本按
/// `ac.runtime.text.v1` 纪律在**本执行 arena** 内分配借用 `StrView`（入口
/// 形参须为借用 `str`；owned `Str` 不是合法入口实参形）。
#[derive(Clone, Debug)]
pub enum EntryArg<'a> {
    Value(Value),
    Text(std::borrow::Cow<'a, [u8]>),
}

/// PLAN-1106（ASE 增量事件会话）：按**稳定 def id**派发快照上单个已链函数，
/// 形参由运行时实参绑定。模块 init 链先于目标入口执行（每代一次，与
/// [`execute_program`] 同一纪律——失败即整次拒绝，代次保持未初始化）。
///
/// 这是增量组件事件会话的**单事件入口**：一次被接纳的事件 = 恰一次目标
/// handler 派发（经同一 `dispatch` 解释器与同一 link 绑定表），不是重启
/// 入口链。未知名/未链函数是具名 `Infra` 拒（不静默落到 entry）。
pub fn execute_program_entry_at(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
) -> (ExecOutcome, ExecTrace) {
    let plain: Vec<EntryArg<'_>> = args.iter().map(|v| EntryArg::Value(v.clone())).collect();
    execute_program_entry_args(prog, def_id, limits, cancel, &plain)
}

/// [`execute_program_entry_at`] 的混合实参形（标量 + 文本）。
pub fn execute_program_entry_args(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[EntryArg<'_>],
) -> (ExecOutcome, ExecTrace) {
    execute_program_entry_args_with_http(prog, def_id, limits, cancel, args, None)
}

/// PLAN-108：Http 挂起运行（跨续跑的帧保留态；`def_id`/`values` 为续跑
/// 再入的入口实参——handler 帧内局部与簿记全在 `st`）。
pub struct SuspendedHttp {
    st: Box<LoopState>,
    /// 挂起 handler 的入口 def（续跑再入用）。
    pub def_id: String,
    values: Vec<Value>,
}

pub enum HttpEntryOutcome {
    Completed(ExecOutcome, ExecTrace),
    Suspended(SuspendedHttp),
    /// PLAN-1134（T-02）：本执行段用完步数预算，帧保留待续（不提交、不结算）。
    Sliced(SuspendedHttp),
}

/// PLAN-108（T-03c M2/M3）：携带宿主 HTTP provider 的会话派发入口
/// （UI 桥注入；None=M1 fail-closed 语义）。HttpCall 经 job 式 provider
/// 挂起时返回 [`HttpEntryOutcome::Suspended`]（st 不清理、帧保留）。
pub fn execute_program_entry_args_with_http(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[EntryArg<'_>],
    http: Option<std::sync::Arc<std::sync::Mutex<dyn crate::http_client::HttpProvider>>>,
) -> (ExecOutcome, ExecTrace) {
    execute_program_entry_args_with_hosts(prog, def_id, limits, cancel, args, http, None)
}

/// Dispatch an entry with optional HTTP and widget-host providers.
pub fn execute_program_entry_args_with_hosts(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[EntryArg<'_>],
    http: Option<std::sync::Arc<std::sync::Mutex<dyn crate::http_client::HttpProvider>>>,
    widget_host: Option<std::sync::Arc<std::sync::Mutex<dyn crate::widget_host::WidgetHostProvider>>>,
) -> (ExecOutcome, ExecTrace) {
    match execute_program_http_resumable_with_widget_host(
        prog,
        def_id,
        limits,
        cancel,
        args,
        http,
        widget_host,
        None,
        None,
    ) {
        HttpEntryOutcome::Completed(out, trace) => (out, trace),
        HttpEntryOutcome::Suspended(_) | HttpEntryOutcome::Sliced(_) => (
            ExecOutcome::Infra("http.client: parked without a resume lane".into()),
            ExecTrace::default(),
        ),
    }
}

/// PLAN-108（T-03c M3）：可续跑的 http 派发——`resume` 为上次的挂起态
/// （同一 def/实参，簿记与帧原样继续）。
pub fn execute_program_http_resumable(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[EntryArg<'_>],
    http: Option<std::sync::Arc<std::sync::Mutex<dyn crate::http_client::HttpProvider>>>,
    resume: Option<SuspendedHttp>,
) -> HttpEntryOutcome {
    execute_program_http_resumable_with_widget_host(prog, def_id, limits, cancel, args, http, None, resume, None)
}

/// PLAN-1134（T-02）/ PLAN-1146：统一入口——`slice` = 本次执行段的步数预算
/// （`None` = 一次跑完，旧语义逐字节不变）。用尽即返回
/// [`HttpEntryOutcome::Sliced`]，帧全部保留；调用方在**两次派发之间**处理
/// 输入/绘制，再以 `resume` 传回继续。让出点**不产生提交**（handler 的提交在
/// 体尾统一一次）。`widget_host` 是 master 侧（PLAN-1146 系）加的控件宿主通道。
#[allow(clippy::too_many_arguments)]
pub fn execute_program_http_resumable_with_widget_host(
    prog: &crate::program_snapshot::ProgramSnapshot,
    def_id: &str,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[EntryArg<'_>],
    http: Option<std::sync::Arc<std::sync::Mutex<dyn crate::http_client::HttpProvider>>>,
    widget_host: Option<std::sync::Arc<std::sync::Mutex<dyn crate::widget_host::WidgetHostProvider>>>,
    resume: Option<SuspendedHttp>,
    slice: Option<u64>,
) -> HttpEntryOutcome {
    let (mut st, values) = match resume {
        Some(s) => (*s.st, s.values),
        None => {
            let mut st = LoopState {
                arena: crate::owned_text::StrArena::new(),
                http,
                widget_host,
                ..Default::default()
            };
            st.trace.arena = Some(st.arena.clone());
            st.trace.execution_seq =
                EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            st.trace.dispatched = observe_dispatched(prog);
            st.trace.loaded_index_builds = prog.loaded_program().builds();
            st.trace.loaded_index_reuses = prog.loaded_program().reuses();
            st.trace.loaded_index_bytes = prog.loaded_program().usage().1 as u64;
            let limits2 = match limits_with_loaded_index(limits, prog.loaded_program().usage().0) {
                Ok(limits2) => limits2,
                Err(out) => return HttpEntryOutcome::Completed(out, st.trace),
            };
            if let Some(out) = run_module_inits(prog, &limits2, cancel, &mut st, true) {
                finish_trace(&mut st, &limits2);
                return HttpEntryOutcome::Completed(out, st.trace);
            }
            let mut values: Vec<Value> = Vec::with_capacity(args.len());
            for arg in args {
                match arg {
                    EntryArg::Value(v) => values.push(v.clone()),
                    EntryArg::Text(bytes) => {
                        let Ok(text) = std::str::from_utf8(bytes.as_ref()) else {
                            let out = ExecOutcome::Infra("entry text argument is not valid UTF-8".into());
                            finish_trace(&mut st, &limits2);
                            return HttpEntryOutcome::Completed(out, st.trace);
                        };
                        let handle = st.arena.alloc(bytes);
                        let scalars = text.chars().count() as u32;
                        values.push(Value::StrView(crate::contract::StrView {
                            src: crate::contract::StrViewSrc::Share(handle),
                            start: 0,
                            end: scalars,
                        }));
                    }
                }
            }
            (st, values)
        }
    };
    let slot = match prog.resolve_or_compile_entry(def_id) {
        Ok(slot) => slot,
        Err(msg) => {
            finish_trace(&mut st, limits);
            return HttpEntryOutcome::Completed(ExecOutcome::Infra(msg), st.trace);
        }
    };
    let view = prog.unit_view_at(slot);
    let out = match dispatch(&view, limits, cancel, &values, &mut st, slice, false) {
        Some(out) => out,
        None => {
            // 步数预算用尽：帧/值/arena 全留，交调用方在两段之间处理输入。
            return HttpEntryOutcome::Sliced(SuspendedHttp {
                st: Box::new(st),
                def_id: def_id.to_string(),
                values,
            });
        }
    };
    if st.http_park.is_some() {
        return HttpEntryOutcome::Suspended(SuspendedHttp {
            st: Box::new(st),
            def_id: def_id.to_string(),
            values,
        });
    }
    if !st.frames.is_empty() {
        cleanup_owned_frames(&mut st);
    }
    finish_trace(&mut st, limits);
    HttpEntryOutcome::Completed(out, st.trace)
}

/// PLAN-960: run the snapshot's module init functions (once per generation).
/// Returns `Some(outcome)` on a non-Ok init result; the generation stays
/// uninitialized so a retry re-runs from a clean cell table.
fn run_module_inits(
    prog: &crate::program_snapshot::ProgramSnapshot,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    st: &mut LoopState,
    optimize: bool,
) -> Option<ExecOutcome> {
    run_module_inits_with(prog, st, cancel, |slot, st| {
        let view = if optimize {
            prog.unit_view_at(slot)
        } else {
            prog.reference_unit_view_at(slot)
        };
        dispatch(&view, limits, cancel, &[], st, None, false)
            .expect("no budget: the loop always terminates with an outcome")
    })
}

fn run_module_inits_with(
    prog: &crate::program_snapshot::ProgramSnapshot,
    st: &mut LoopState,
    cancel: &CancelFlag,
    mut run: impl FnMut(u32, &mut LoopState) -> ExecOutcome,
) -> Option<ExecOutcome> {
    if CancelCheck::poll(cancel) {
        return Some(ExecOutcome::Cancelled);
    }
    let init = match prog.begin_initialization() {
        Ok(Some(init)) => init,
        Ok(None) => return None,
        Err(message) => return Some(ExecOutcome::Infra(message.into())),
    };
    for &slot in prog.init_slots() {
        if CancelCheck::poll(cancel) {
            return Some(ExecOutcome::Cancelled);
        }
        let out = run(slot, st);
        if !st.frames.is_empty() {
            cleanup_owned_frames(st);
        }
        if !matches!(out, ExecOutcome::Success { .. }) {
            return Some(out);
        }
    }
    if CancelCheck::poll(cancel) {
        return Some(ExecOutcome::Cancelled);
    }
    init.commit();
    None
}

/// A paused in-flight execution (PLAN-828 T-06): the live call chain plus
/// the PINNED snapshot it runs against. Resuming continues the same chain
/// over the same revision — an install that lands while this run is parked
/// cannot mix callee versions into it.
pub struct PausedRun {
    prog: std::sync::Arc<crate::program_snapshot::ProgramSnapshot>,
    limits: ExecLimits,
    state: LoopState,
    /// PLAN-866: this pause parked the chain exactly at a guest call
    /// boundary (right before the next `Call`/`CallClosure` dispatch) —
    /// the online-reload safety point, as opposed to a plain fuel
    /// boundary.
    at_call_boundary: bool,
}

/// PLAN-971 B (T-02): one frame's source-level debug position — the
/// function symbol, the owning module identity and the ORIGINAL-source span
/// of the instruction the frame is paused before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugPosition {
    pub function: String,
    pub module: String,
    pub span: Option<SpanInfo>,
    /// True when the frame is paused before the function's FIRST instruction
    /// (a function-entry breakpoint matches exactly here, not on every
    /// instruction of the body).
    pub at_function_entry: bool,
}

/// PLAN-971 B (T-02): one local slot of a paused frame (the value is the
/// executor's own rendering — a handle/aggregate is named, never silently
/// coerced). `name` is the MIR slot name when the executing generation
/// carries one; the ABC wire does not serialize slot names, so a host that
/// needs source-level names supplies them from its lowering facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugLocal {
    pub slot: u32,
    pub name: Option<String>,
    pub value: String,
}

/// PLAN-971 B (T-02): one frame of the paused call stack, outermost first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugFrame {
    pub function: String,
    pub module: String,
    pub span: Option<SpanInfo>,
    pub locals: Vec<DebugLocal>,
}

/// PLAN-971 B (T-02): the debug view of one paused chain — its call stack
/// and the cumulative step count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugSnapshot {
    pub frames: Vec<DebugFrame>,
    pub steps: u64,
}

/// Bound the rendered local text so a huge aggregate cannot balloon the
/// debug view; the truncation is explicit (never a silent empty value) and
/// happens on a CHARACTER boundary (F-971-B-03: slicing at a fixed byte
/// offset could split a multi-byte char and panic).
fn render_debug_value(value: &Value) -> String {
    const LIMIT: usize = 96;
    let text = format!("{value:?}");
    if text.len() <= LIMIT {
        text
    } else {
        format!("{}…", truncate_at_char_boundary(&text, LIMIT))
    }
}

/// The longest prefix of `text` that is at most `limit` bytes and ends on a
/// char boundary.
fn truncate_at_char_boundary(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod p971_debug_render_tests {
    use super::truncate_at_char_boundary;

    /// F-971-B-03: a cut inside a multi-byte character must back off to the
    /// previous boundary instead of panicking on a non-char-boundary slice.
    #[test]
    fn p971_debug_value_truncation_respects_char_boundaries() {
        let text = "abc中def"; // '中' occupies bytes 3..6
        assert_eq!(truncate_at_char_boundary(text, 4), "abc");
        assert_eq!(truncate_at_char_boundary(text, 6), "abc中");
        assert_eq!(truncate_at_char_boundary(text, 5), "abc");
        assert_eq!(truncate_at_char_boundary(text, 0), "");
        let long = "中".repeat(200);
        let cut = truncate_at_char_boundary(&long, 96);
        assert!(cut.len() <= 96 && cut.is_char_boundary(cut.len()));
        assert_eq!(cut.chars().count(), 32);
    }
}

impl PausedRun {
    /// Cumulative guest instruction steps executed so far across all
    /// segments of this chain (B2-C04 observability: a zero-budget
    /// resume must not move it).
    pub fn step_count(&self) -> u64 {
        self.state.steps
    }

    /// PLAN-971 B (T-02): the source-level position of the instruction the
    /// chain is paused BEFORE (innermost frame) — the producer's own
    /// per-instruction span table of the ORIGINAL module source, never a
    /// legacy AST position. `None` means the paused frame has no span entry
    /// (a synthesized or span-less instruction).
    pub fn debug_position(&self) -> Option<DebugPosition> {
        let fr = self.state.frames.last()?;
        let code = self.prog.code_at(fr.func as usize)?;
        let m = code.unit().module();
        let f = m.funcs.first()?;
        let flat = f.block_base(fr.block) + fr.ip as u32;
        let span = f
            .spans
            .iter()
            .rev()
            .find(|(instr, _)| *instr <= flat)
            .map(|(_, span)| *span);
        Some(DebugPosition {
            function: f.name.clone(),
            module: m.owner.module.clone(),
            span,
            at_function_entry: fr.ip == 0 && fr.block == f.entry,
        })
    }

    /// The number of live guest frames (1 = outermost only). Cheap accessor
    /// for debugger step-over/step-out depth tracking.
    pub fn frame_depth(&self) -> usize {
        self.state.frames.len()
    }

    /// PLAN-971 B (T-02): the full debug view of the paused chain — the
    /// call stack (outermost first, matching a source-level "call stack")
    /// and each frame's current original-source span and named locals.
    /// Reads the admitted code objects' span/slot tables and the live frame
    /// slots; nothing is re-executed and no legacy engine is consulted.
    pub fn debug_snapshot(&self) -> DebugSnapshot {
        let mut frames = Vec::with_capacity(self.state.frames.len());
        for fr in &self.state.frames {
            let Some(code) = self.prog.code_at(fr.func as usize) else {
                frames.push(DebugFrame {
                    function: format!("<missing code #{}>", fr.func),
                    module: String::new(),
                    span: None,
                    locals: Vec::new(),
                });
                continue;
            };
            let m = code.unit().module();
            let f = m.funcs.first();
            let function = f
                .map(|f| f.name.clone())
                .unwrap_or_else(|| code.name().to_string());
            let module = m.owner.module.clone();
            let (span, locals) = match f {
                Some(f) => {
                    let flat = f.block_base(fr.block) + fr.ip as u32;
                    let span = f
                        .spans
                        .iter()
                        .rev()
                        .find(|(instr, _)| *instr <= flat)
                        .map(|(_, span)| *span);
                    let mut locals = Vec::new();
                    for (i, slot) in f.slots.iter().enumerate() {
                        let Some(value) = fr.slots.get(i) else {
                            continue;
                        };
                        locals.push(DebugLocal {
                            slot: i as u32,
                            name: slot.name.clone(),
                            value: render_debug_value(value),
                        });
                    }
                    (span, locals)
                }
                None => (None, Vec::new()),
            };
            frames.push(DebugFrame {
                function,
                module,
                span,
                locals,
            });
        }
        DebugSnapshot {
            frames,
            steps: self.state.steps,
        }
    }

    /// Whether this pause is a PLAN-866 call-boundary safety point (true
    /// only for pauses produced by `resume_program_at_call_boundary`).
    pub fn at_call_boundary(&self) -> bool {
        self.at_call_boundary
    }

    /// The pinned snapshot this chain currently executes against (its
    /// resolution table). PLAN-866 release oracle: downgrade this before
    /// a swapped resume to observe the retired generation die with its
    /// last in-flight frame.
    pub fn prog(&self) -> &std::sync::Arc<crate::program_snapshot::ProgramSnapshot> {
        &self.prog
    }

    /// The function-slot indices currently live on this chain's frame
    /// stack (innermost last). PLAN-866 deferral guard: the host refuses
    /// to swap a revision whose changed function is still executing —
    /// its old body runs to return, the new one waits for the next run
    /// (frozen contract §2.3).
    pub fn frame_funcs(&self) -> Vec<u32> {
        self.state.frames.iter().map(|f| f.func).collect()
    }

    /// The current closure frame and its published environment, if live.
    pub fn active_closure_frame(&self) -> Option<(&str, u64)> {
        let frame = self.state.frames.last()?;
        let handle = frame.closure_env?;
        if !self.state.closure_envs.contains_key(&handle) {
            return None;
        }
        Some((self.prog.code_at(frame.func as usize)?.name(), handle))
    }

    /// The paused chain's owned-text ledger — the read-only seam for
    /// mid-run state proofs (R1-F04: proving the committed env state
    /// before triggering a cancellation).
    pub fn arena(&self) -> &crate::owned_text::StrArena {
        &self.state.arena
    }
}

/// Result of a possibly-paused program execution.
pub enum SteppedOutcome {
    Finished(ExecOutcome, ExecTrace),
    Paused(PausedRun),
}

/// Execute up to `max_steps` guest instructions of the snapshot's entry,
/// then park the chain deterministically (no sleeps, no races — the
/// boundary is a step count). Fuel/frames/slot budgets and the trace carry
/// into the [`PausedRun`]; the wall budget applies per execution segment.
pub fn execute_program_steps(
    prog: &std::sync::Arc<crate::program_snapshot::ProgramSnapshot>,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    max_steps: u64,
) -> SteppedOutcome {
    let mut st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.trace.dispatched = observe_dispatched(prog);
    st.trace.loaded_index_builds = prog.loaded_program().builds();
    st.trace.loaded_index_reuses = prog.loaded_program().reuses();
    st.trace.loaded_index_bytes = prog.loaded_program().usage().1 as u64;
    let dispatch_limits = match limits_with_loaded_index(limits, prog.loaded_program().usage().0) {
        Ok(limits) => limits,
        Err(out) => return SteppedOutcome::Finished(out, st.trace),
    };
    match dispatch(
        &prog.unit_view(),
        &dispatch_limits,
        cancel,
        &[],
        &mut st,
        Some(max_steps),
        false,
    ) {
        Some(out) => {
            if !st.frames.is_empty() {
                cleanup_owned_frames(&mut st);
            }
            finish_trace(&mut st, &dispatch_limits);
            SteppedOutcome::Finished(out, st.trace)
        }
        None => SteppedOutcome::Paused(PausedRun {
            prog: prog.clone(),
            limits: *limits,
            state: st,
            at_call_boundary: false,
        }),
    }
}

/// PLAN-971 B (T-02): like [`execute_program_steps`], but the snapshot's
/// module initializers run to completion FIRST (once per generation, the
/// same discipline as [`execute_program`]); the pause budget applies to the
/// entry chain only, so a debug session starts at the entry's first
/// instruction over initialized module cells. A failing initializer
/// finishes the run immediately (no paused chain to debug).
pub fn execute_program_steps_after_init(
    prog: &std::sync::Arc<crate::program_snapshot::ProgramSnapshot>,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    max_steps: u64,
) -> SteppedOutcome {
    let mut st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.trace.dispatched = observe_dispatched(prog);
    st.trace.loaded_index_builds = prog.loaded_program().builds();
    st.trace.loaded_index_reuses = prog.loaded_program().reuses();
    st.trace.loaded_index_bytes = prog.loaded_program().usage().1 as u64;
    let dispatch_limits = match limits_with_loaded_index(limits, prog.loaded_program().usage().0) {
        Ok(limits) => limits,
        Err(out) => return SteppedOutcome::Finished(out, st.trace),
    };
    if let Some(out) = run_module_inits(prog, &dispatch_limits, cancel, &mut st, true) {
        finish_trace(&mut st, &dispatch_limits);
        return SteppedOutcome::Finished(out, st.trace);
    }
    match dispatch(
        &prog.unit_view(),
        &dispatch_limits,
        cancel,
        &[],
        &mut st,
        Some(max_steps),
        false,
    ) {
        Some(out) => {
            if !st.frames.is_empty() {
                cleanup_owned_frames(&mut st);
            }
            finish_trace(&mut st, &dispatch_limits);
            SteppedOutcome::Finished(out, st.trace)
        }
        None => SteppedOutcome::Paused(PausedRun {
            prog: prog.clone(),
            limits: *limits,
            state: st,
            at_call_boundary: false,
        }),
    }
}

/// Continue a paused run (optionally up to another step budget; `None` =
/// run to completion). The chain keeps its original snapshot.
pub fn resume_program(
    paused: PausedRun,
    cancel: &CancelFlag,
    max_steps: Option<u64>,
) -> SteppedOutcome {
    resume_program_mode(paused, cancel, max_steps, ResumeMode::Plain)
}

/// Continue a paused run and park it right BEFORE the next guest call
/// dispatch (`Call`/`CallClosure`) — the PLAN-866 safety point: one
/// completed call boundary, independent of host fuel slicing. The
/// returned pause reports [`PausedRun::at_call_boundary`]; a plain fuel
/// pause inside this same segment does not. A chain that completes
/// without meeting another call returns `Finished` (the caller commits
/// at chain end — trivially "after all calls").
pub fn resume_program_at_call_boundary(
    paused: PausedRun,
    cancel: &CancelFlag,
    max_steps: Option<u64>,
) -> SteppedOutcome {
    resume_program_mode(paused, cancel, max_steps, ResumeMode::AtCallBoundary)
}

/// Continue a paused run with callee RESOLUTION redirected to
/// `resolution` (PLAN-866 online swap): already-dispatched frames keep
/// executing their pinned code objects — the old generation — to return,
/// while every call dispatched from here on resolves through the NEW
/// snapshot. The caller must guarantee the 828 outline-stable body-edit
/// contract (unchanged declaration set and order), which keeps function
/// slot indices comparable across the two snapshots; this segment's
/// dispatch evidence is re-observed from the resolution snapshot it
/// actually dispatches against.
pub fn resume_program_with_resolution(
    paused: PausedRun,
    cancel: &CancelFlag,
    max_steps: Option<u64>,
    resolution: &std::sync::Arc<crate::program_snapshot::ProgramSnapshot>,
) -> SteppedOutcome {
    resume_program_mode(
        paused,
        cancel,
        max_steps,
        ResumeMode::Swapped(resolution.clone()),
    )
}

enum ResumeMode {
    Plain,
    AtCallBoundary,
    Swapped(std::sync::Arc<crate::program_snapshot::ProgramSnapshot>),
}

fn resume_program_mode(
    paused: PausedRun,
    cancel: &CancelFlag,
    max_steps: Option<u64>,
    mode: ResumeMode,
) -> SteppedOutcome {
    let PausedRun {
        mut prog,
        limits,
        mut state,
        ..
    } = paused;
    if let ResumeMode::Swapped(resolution) = &mode {
        prog = resolution.clone();
    }
    // The resumed segment keeps the chain's dispatch evidence — the
    // pinned snapshot it actually continues to execute — and takes its
    // own sequence number (each entry-point execution is one). A swapped
    // segment re-observes from the RESOLUTION snapshot: it is the
    // program this segment's callee dispatches resolve against.
    state.trace.execution_seq =
        EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if state.trace.dispatched.is_empty() || matches!(mode, ResumeMode::Swapped(_)) {
        state.trace.dispatched = observe_dispatched(&prog);
    }
    let dispatch_limits = match limits_with_loaded_index(&limits, prog.loaded_program().usage().0) {
        Ok(limits) => limits,
        Err(out) => {
            if !state.frames.is_empty() {
                cleanup_owned_frames(&mut state);
            }
            finish_trace(&mut state, &limits);
            return SteppedOutcome::Finished(out, state.trace);
        }
    };
    let stop_before_call = matches!(mode, ResumeMode::AtCallBoundary);
    match dispatch(
        &prog.unit_view(),
        &dispatch_limits,
        cancel,
        &[],
        &mut state,
        max_steps,
        stop_before_call,
    ) {
        Some(out) => {
            if !state.frames.is_empty() {
                cleanup_owned_frames(&mut state);
            }
            finish_trace(&mut state, &dispatch_limits);
            SteppedOutcome::Finished(out, state.trace)
        }
        None => SteppedOutcome::Paused(PausedRun {
            prog,
            limits,
            state,
            at_call_boundary: stop_before_call,
        }),
    }
}

/// Resumable interpreter state: the live call chain of one top-level run.
#[derive(Default)]
struct LoopState {
    output_bytes: usize,
    frames: Vec<Frame>,
    slot_bytes: usize,
    steps: u64,
    trace: ExecTrace,
    /// Value-allocation events (V-07 observability: budget-rejections
    /// before the attempt report 0; injected faults report the count).
    alloc_events: u64,
    /// Step counter at the last cancellation poll.
    last_poll: u64,
    // A synchronous foreign callback cannot unwind into its caller while
    // the provider is still on the native stack.
    foreign_callback: Option<(usize, Instant)>,
    /// PLAN-821 owned-text ledger: every owned Str allocation/free event
    /// (ids in creation order; the LIFO/release oracles read the traces).
    arena: crate::owned_text::StrArena,
    /// Monotonic frame ACTIVATION sequence (V-05 handle domain).
    frame_seq: u64,
    /// PLAN-915 gated place facts (only written under `observe_places`).
    place_facts: PlaceFacts,
    /// PLAN-823 closure env store: handle → the owned env aggregate. The
    /// store outlives frames (a closure escapes its creator's frame); env
    /// bytes count toward `slot_bytes` (the one value-data line).
    closure_envs: std::collections::HashMap<u64, ClosureEntry>,
    /// PLAN-919: fast gate for the lifecycle channel (one bool check per
    /// hook site; the RefCell is only touched when enabled).
    lifecycle_on: bool,
    /// PLAN-108（T-03c M2）：宿主 HTTP provider（UI 桥注入；None=HttpCall
    /// 具名 fail-closed——M1 语义保持）。
    http: Option<std::sync::Arc<std::sync::Mutex<dyn crate::http_client::HttpProvider>>>,
    /// PLAN-120 (T-14): host readback/effect provider for checked widgets.
    widget_host: Option<std::sync::Arc<std::sync::Mutex<dyn crate::widget_host::WidgetHostProvider>>>,
    /// PLAN-108（T-03c M3）：Http 挂起簿记——Some=HttpCall 已启动 job 并挂起
    /// （ip 回退、帧保留）；续跑 poll job，命中则写 dst 继续。
    http_park: Option<HttpPark>,
    /// PLAN-968: the shared scheduler tables (mailboxes, reply ports,
    /// virtual clock). Present only inside `execute_sched` chains.
    sched: Option<std::sync::Arc<std::sync::Mutex<SchedTables>>>,
    /// PLAN-968: set when this chain must park; the parking instruction
    /// does NOT advance (ip is rewound) and re-executes on wake.
    sched_park: Option<SchedPark>,
    /// PLAN-968: this chain's scheduler identity (index into the outer
    /// chain vector); used by sleep timers.
    sched_chain_id: usize,
    /// PLAN-968: the task slot this chain drives (None for the main and
    /// `go` chains).
    sched_task_id: Option<usize>,
    /// PLAN-968: spawn requests recorded by SCHED_SPAWN/SCHED_GO — the
    /// outer scheduler materializes the chains after the step.
    sched_spawned: Vec<SchedSpawnReq>,
    /// PLAN-968: the reply port of the most recently received message
    /// (0 = send mode).
    sched_reply_port: i32,
    /// PLAN-968: the wake pass fired this chain's sleep — the re-executed
    /// SCHED_SLEEP consumes it instead of re-arming.
    sched_sleep_fired: bool,
}

#[derive(Clone, Debug)]
struct ClosureEntry {
    env: std::rc::Rc<std::cell::RefCell<crate::closures::ClosureEnv>>,
    func: u32,
    sig: u32,
    borrows: Vec<ClosureBorrow>,
}

#[derive(Clone, Copy, Debug)]
struct ClosureBorrow {
    frame: u64,
    slot: u32,
    generation: u64,
}

/// A generation owns its saved global value and any frame-independent
/// environment required to use it after the execution that created it.
#[derive(Clone, Debug)]
pub(crate) struct GlobalValue {
    pub(crate) value: Value,
    closure: Option<ClosureEntry>,
}

impl GlobalValue {
    pub(crate) fn closure_environment(
        &self,
    ) -> Option<&std::rc::Rc<std::cell::RefCell<crate::closures::ClosureEnv>>> {
        self.closure.as_ref().map(|entry| &entry.env)
    }

    pub(crate) fn plain(value: Value) -> Self {
        Self {
            value,
            closure: None,
        }
    }

    fn for_store(st: &LoopState, value: Value) -> Result<Self, TrapKind> {
        let closure = if let Value::Closure(reference) = value {
            let entry = st
                .closure_envs
                .get(&reference.env)
                .filter(|entry| entry.borrows.is_empty() && closure_ref_valid(st, reference))
                .ok_or(TrapKind::InvalidHandle)?;
            Some(entry.clone())
        } else {
            None
        };
        Ok(Self { value, closure })
    }

    fn load(
        mut self,
        st: &mut LoopState,
        dst: usize,
        limits: &ExecLimits,
    ) -> Result<(), ExecOutcome> {
        let Some(entry) = self.closure.take() else {
            let value = std::mem::replace(&mut self.value, Value::Unit);
            return commit_slot_write(st, dst, value, limits);
        };
        let mut visited = 0;
        let env_bytes = {
            let env = entry.env.borrow();
            env.deep_size(&mut visited)
                .saturating_add(closure_binding_bytes(env.field_count(), 0))
        };
        st.steps = st.steps.saturating_add(visited);
        if st.slot_bytes.saturating_add(env_bytes) > limits.max_slot_bytes {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "global closure environment exceeds the slot budget".into(),
            });
        }
        let handle = reserve_closure_handle().ok_or_else(|| ExecOutcome::Resource {
            kind: ResourceKind::TableEntries,
            message: "closure handle space exhausted".into(),
        })?;
        st.closure_envs
            .try_reserve(1)
            .map_err(|_| ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "could not reserve global closure binding".into(),
            })?;
        let value = Value::Closure(crate::contract::ClosureRefV {
            func: entry.func,
            sig: entry.sig,
            env: handle,
            gen: handle,
        });
        st.slot_bytes += env_bytes;
        st.closure_envs.insert(handle, entry);
        if let Err(outcome) = commit_slot_write(st, dst, value, limits) {
            release_closure_env(st, handle);
            return Err(outcome);
        }
        Ok(())
    }
}

impl Drop for GlobalValue {
    fn drop(&mut self) {
        // Cell replacement, init rollback and generation close own the final
        // handle when the dispatcher has already returned. Use the same
        // iterative release as frame cleanup for owned aggregate chains.
        let mut cleanup_steps = 0;
        if matches!(
            self.value,
            Value::List(_) | Value::Record(_) | Value::Variant(_) | Value::External(_)
        ) {
            let value = std::mem::replace(&mut self.value, Value::Unit);
            release_owned_worklist(&mut cleanup_steps, vec![value]);
        }
        if let Some(entry) = self.closure.take() {
            if let Ok(env) = std::rc::Rc::try_unwrap(entry.env) {
                release_owned_worklist(&mut cleanup_steps, env.into_inner().into_fields());
            }
        }
    }
}

fn closure_borrows_valid(st: &LoopState, cref: crate::contract::ClosureRefV) -> bool {
    st.closure_envs
        .get(&cref.env)
        .map(|entry| {
            entry.borrows.iter().all(|b| {
                st.frames
                    .iter()
                    .find(|frame| frame.seq == b.frame)
                    .and_then(|frame| frame.gens.get(b.slot as usize))
                    == Some(&b.generation)
            })
        })
        .unwrap_or(false)
}

fn closure_binding_bytes(fields: usize, borrows: usize) -> usize {
    // The entry includes the environment and vector headers; its backing
    // field values are charged by deep_size, while moved flags and borrow
    // metadata are charged here.
    std::mem::size_of::<ClosureEntry>()
        .saturating_add(fields.saturating_mul(std::mem::size_of::<bool>()))
        .saturating_add(borrows.saturating_mul(std::mem::size_of::<ClosureBorrow>()))
}
static NEXT_CLOSURE_HANDLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn reserve_closure_handle() -> Option<u64> {
    use std::sync::atomic::Ordering;
    NEXT_CLOSURE_HANDLE
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .ok()
}

fn closure_ref_valid(st: &LoopState, cref: crate::contract::ClosureRefV) -> bool {
    cref.gen == cref.env
        && st
            .closure_envs
            .get(&cref.env)
            .map(|entry| entry.func == cref.func && entry.sig == cref.sig)
            .unwrap_or(false)
}

/// The shared flat dispatch loop: explicit frames, budgets and traps.
/// Fresh state seeds the root frame (entry lookup, argument admission,
/// root budgets); non-empty state resumes the chain untouched. Returns
/// `None` when the step budget pauses the chain; the wall budget applies
/// per call (per execution segment).
/// PLAN-828 D-02: the ONE dispatch consumption seam over a program's
/// functions. `MergedView` reads the snapshot's merged module (all three
/// public entries today); the unit view (program_snapshot.rs) reads each
/// function's ORIGINAL unit payload — blocks/slots/PC/consts/types stay
/// UNIT-LOCAL — and resolves cross-function calls through the link-time
/// binding table instead of a re-materialized merged copy.
pub(crate) trait ModuleView {
    fn host_imports(&self) -> &[crate::mir::MirHostImport] {
        &[]
    }
    /// PLAN-973: func-aware host-import resolution — unit views keep
    /// host indices LOCAL to the owning unit's module (the merged view
    /// keeps the module-wide table; func is ignored there).
    fn host_import_at(&self, _func: u32, idx: u32) -> Option<crate::mir::MirHostImport> {
        self.host_imports().get(idx as usize).cloned()
    }
    /// The function payload execution reads (blocks/slots/spans).
    fn fn_at(&self, idx: u32) -> Option<&MirFunction>;
    /// A constant by the index space function `func`'s instructions use
    /// (merged: global; unit: fn-local).
    fn const_at(&self, func: u32, idx: u32) -> Option<crate::mir::MirConst>;
    /// The typed zero for a slot type index in `func`'s type space. Record
    /// slots receive the documented empty-fields placeholder (never read:
    /// definite initialization gates every read).
    fn zero_of(&self, func: u32, ty: u32) -> Value;
    /// The scalar shape of a type index in `func`'s type space (`None` =
    /// not a scalar — Fn or Record; entry-arg admission fails on None).
    fn scalar_shape_of(&self, func: u32, ty: u32) -> Option<crate::mir::ScalarShape>;
    /// Resolve a call site's callee to a function slot (None = an
    /// admission violation: unresolved import or foreign index space).
    fn resolve_callee(&self, func: u32, callee: &CalleeRef) -> Option<u32>;
    /// Checked callee resolution supporting on-demand `CompileLazy`
    /// materialization on lazy snapshots while preserving `resolve_callee`
    /// parity on eager snapshots.
    fn resolve_callee_checked(&self, func: u32, callee: &CalleeRef) -> Result<u32, String> {
        self.resolve_callee(func, callee).ok_or_else(|| {
            format!("callee resolution failed in func #{func}: {callee:?}")
        })
    }
    /// PLAN-981（IF-981-GFX-HOST-PORT）：a guest import's symbol. Host
    /// dispatch reads it BEFORE callee resolution — AGE graphics calls never
    /// resolve to a guest function; an unresolved graphics import is a host
    /// dispatch (or a named refusal), not an admission violation. Views
    /// without an import table (linked units) return `None`.
    fn import_symbol(&self, _idx: u32) -> Option<&str> {
        None
    }
    /// PLAN-1388: per-function unit import lookup (`UnitView` indexes into each
    /// unit's own `imports` table).
    fn import_symbol_at(&self, _func: u32, idx: u32) -> Option<&str> {
        self.import_symbol(idx)
    }
    /// PLAN-982：模块是否声明了受检文本入口能力（`ac.runtime.text.v1`）。
    /// 默认 `false`——只有显式声明该能力的模块才允许入口收借用 `str`。
    fn has_text_entry_capability(&self) -> bool {
        false
    }
    /// Whether a type index denotes `StrView` (PLAN-821; drives the
    /// field-get borrow-view materialization).
    fn is_strview_type(&self, func: u32, ty: u32) -> bool;
    /// The raw MIR type of an index (PLAN-821 entry admission for char).
    fn mir_type_of(&self, func: u32, ty: u32) -> Option<&crate::mir::MirType>;
    fn find_record_type(&self, func: u32, owner: &str, name: &str) -> Option<u32> {
        let mut idx = 0u32;
        while let Some(ty) = self.mir_type_of(func, idx) {
            if let crate::mir::MirType::Record(r) = ty {
                if r.owner_module == owner && r.name == name {
                    return Some(idx);
                }
            }
            idx += 1;
        }
        None
    }
    /// Whether a type index OWNS resources (Str / resource record) —
    /// move-in CALL semantics and slot kills (PLAN-821).
    fn type_is_owned(&self, func: u32, ty: u32) -> bool;
    /// PLAN-964: whether the underlying module is a collections-family
    /// profile (List/Variant params share their cell instead of moving in).
    fn shares_collection_arguments(&self) -> bool {
        false
    }
    fn logical_pc(&self, func: u32, block: u32, ip: usize) -> Option<(bool, u32)> {
        let f = self.fn_at(func)?;
        Some((false, f.block_base(block) + ip as u32))
    }
    fn param_slots(&self, _func: u32) -> Option<&[u32]> {
        None
    }

    /// Project a TRAP span of the EXECUTING function (frame slot `func`)
    /// into the outcome's published coordinates. The default is the
    /// identity — module-level views publish their own payload
    /// coordinates; the snapshot UNIT view maps through ITS OWN
    /// per-code-slot source map (B2-C03).
    fn map_span(&self, _func: u32, span: SpanInfo) -> SpanInfo {
        span
    }
    /// The entry function slot.
    fn entry(&self) -> u32;
    fn mir_module(&self) -> Option<&MirModule> {
        None
    }
    /// PLAN-960: module global cells (program-scoped). Default: none.
    fn global_read(&self, _idx: u32) -> Option<Option<GlobalValue>> {
        None
    }
    fn global_can_take(&self, _idx: u32) -> bool {
        false
    }
    fn clear_global(&self, _idx: u32) {}
    fn global_write(&self, _idx: u32, _value: GlobalValue) -> Result<(), String> {
        Err("global.reference: this view has no global cells".into())
    }
}

/// The whole-module view over the merged MirModule (today's behavior,
/// unchanged).
pub(crate) struct MergedView<'a>(pub &'a MirModule);

impl ModuleView for MergedView<'_> {
    fn host_imports(&self) -> &[crate::mir::MirHostImport] {
        &self.0.host_imports
    }
    fn has_text_entry_capability(&self) -> bool {
        self.0.has_text_entry_capability()
    }
    fn fn_at(&self, idx: u32) -> Option<&MirFunction> {
        self.0.funcs.get(idx as usize)
    }
    fn const_at(&self, _func: u32, idx: u32) -> Option<crate::mir::MirConst> {
        self.0.consts.get(idx as usize).cloned()
    }
    fn zero_of(&self, _func: u32, ty: u32) -> Value {
        typed_zero(self.0.types.get(ty as usize))
    }
    fn scalar_shape_of(&self, _func: u32, ty: u32) -> Option<crate::mir::ScalarShape> {
        self.0.type_shape(ty)
    }
    fn resolve_callee(&self, _func: u32, callee: &CalleeRef) -> Option<u32> {
        match callee {
            CalleeRef::Func(idx) => self.0.funcs.get(*idx as usize).map(|_| *idx),
            CalleeRef::Import(_) => None,
        }
    }
    fn import_symbol(&self, idx: u32) -> Option<&str> {
        self.0.imports.get(idx as usize).map(|i| i.symbol.as_str())
    }
    fn is_strview_type(&self, _func: u32, ty: u32) -> bool {
        matches!(
            self.0.types.get(ty as usize),
            Some(crate::mir::MirType::StrView)
        )
    }
    fn mir_type_of(&self, _func: u32, ty: u32) -> Option<&crate::mir::MirType> {
        self.0.types.get(ty as usize)
    }
    fn type_is_owned(&self, _func: u32, ty: u32) -> bool {
        crate::ownership::type_is_owned(self.0, ty)
    }
    fn shares_collection_arguments(&self) -> bool {
        self.0.shares_collection_arguments()
    }
    fn entry(&self) -> u32 {
        self.0.entry
    }
    fn mir_module(&self) -> Option<&MirModule> {
        Some(self.0)
    }
}

struct LoadedView<'a>(&'a MirModule, &'a crate::loaded_program::LoadedProgram<'a>);

impl ModuleView for LoadedView<'_> {
    fn has_text_entry_capability(&self) -> bool {
        self.0
            .capabilities
            .iter()
            .any(|c| c == "ac.runtime.text.v1")
    }
    fn fn_at(&self, idx: u32) -> Option<&MirFunction> {
        self.0.funcs.get(idx as usize)
    }
    fn const_at(&self, _func: u32, idx: u32) -> Option<crate::mir::MirConst> {
        self.0.consts.get(idx as usize).cloned()
    }
    fn zero_of(&self, _func: u32, ty: u32) -> Value {
        typed_zero(self.0.types.get(ty as usize))
    }
    fn scalar_shape_of(&self, _func: u32, ty: u32) -> Option<crate::mir::ScalarShape> {
        self.0.type_shape(ty)
    }
    fn resolve_callee(&self, _func: u32, callee: &CalleeRef) -> Option<u32> {
        match callee {
            CalleeRef::Func(idx) => self.0.funcs.get(*idx as usize).map(|_| *idx),
            CalleeRef::Import(_) => None,
        }
    }
    fn import_symbol(&self, idx: u32) -> Option<&str> {
        self.0.imports.get(idx as usize).map(|i| i.symbol.as_str())
    }
    fn is_strview_type(&self, _func: u32, ty: u32) -> bool {
        matches!(self.0.types.get(ty as usize), Some(MirType::StrView))
    }
    fn mir_type_of(&self, _func: u32, ty: u32) -> Option<&MirType> {
        self.0.types.get(ty as usize)
    }
    fn type_is_owned(&self, _func: u32, ty: u32) -> bool {
        crate::ownership::type_is_owned(self.0, ty)
    }
    fn shares_collection_arguments(&self) -> bool {
        self.0.shares_collection_arguments()
    }
    fn logical_pc(&self, func: u32, block: u32, ip: usize) -> Option<(bool, u32)> {
        self.1.logical_pc(func, block, ip).map(|pc| (true, pc))
    }
    fn param_slots(&self, func: u32) -> Option<&[u32]> {
        self.1.param_slots(func)
    }
    fn entry(&self) -> u32 {
        self.0.entry
    }
    fn mir_module(&self) -> Option<&MirModule> {
        Some(self.0)
    }
}

fn mir_param_slots(func: &MirFunction) -> Vec<u32> {
    func.param_slots()
}

/// The typed zero / never-read placeholder for a slot type (see
/// [`ModuleView::zero_of`]). The record placeholder carries `ty: u32::MAX`
/// and no fields — distinct from any admitted record value (verification
/// guarantees record slots are written by AGGREGATE/FIELD_SET/Copy/param
/// before any read).
pub(crate) fn typed_zero(t: Option<&MirType>) -> Value {
    match t {
        // PLAN-862: the unit value — a real value of the zero-width result
        // type (NOT a placeholder for `I32(0)`). The verifier admits a Unit
        // slot only as the Unit entry's return operand, so this is the value
        // that entry's `Return` hands back.
        Some(MirType::Unit) => Value::Unit,
        Some(MirType::Bool) => Value::Bool(false),
        Some(MirType::I64) => Value::I64(0),
        Some(MirType::U64) => Value::U64(0),
        Some(MirType::F32) => Value::F32(f32::from_bits(0)),
        Some(MirType::F64) => Value::F64(f64::from_bits(0)),
        Some(MirType::Record(_)) => Value::Record(std::rc::Rc::new(crate::contract::RecordValue {
            ty: u32::MAX,
            fields: Vec::new(),
        })),
        // PLAN-821 placeholders: definite initialization gates every read,
        // so these are never observed (the detached Str carries NO arena
        // hook — no free event can fire for a placeholder).
        Some(MirType::Char) => Value::Char('\0'),
        Some(MirType::Str) => Value::Str(crate::contract::StrHandle::detached(Box::from([]))),
        Some(MirType::RecordView(_)) => {
            Value::Record(std::rc::Rc::new(crate::contract::RecordValue {
                ty: u32::MAX,
                fields: Vec::new(),
            }))
        }
        Some(MirType::StrView) => Value::StrView(crate::contract::StrView {
            // Never observed (definite initialization gates every read):
            // an empty immortal buffer (F821-R1-03 shape).
            src: crate::contract::StrViewSrc::Static {
                buf: std::rc::Rc::new(crate::contract::StaticText::new(Box::from([]))),
            },
            start: 0,
            end: 0,
        }),
        Some(MirType::MutRef) => Value::MutRef(crate::contract::MutRefV {
            frame: u32::MAX,
            slot: u32::MAX,
            gen: 0,
        }),
        // PLAN-822 placeholders: never observed (definite initialization
        // gates every read); the detached list carries NO arena hook.
        Some(MirType::List(_)) | Some(MirType::Array(_)) => {
            Value::List(crate::contract::ListHandle::detached(Vec::new()))
        }
        Some(MirType::Variant(_)) => Value::Variant(crate::contract::VariantValue {
            ty: u32::MAX,
            disc: 0,
            payload: None,
        }),
        // PLAN-822 R2: a never-read place placeholder (definite
        // initialization gates every use; never observed).
        Some(MirType::Place(_)) => Value::Place(crate::contract::ListPlaceV {
            frame: u32::MAX,
            slot: u32::MAX,
            buf_id: u64::MAX,
            epoch: u64::MAX,
            index: u32::MAX,
            elem_gen: u32::MAX,
        }),
        // I32 and (unusable) Fn slots keep the historic scalar zero.
        Some(MirType::ExternHandle(_)) => {
            Value::External(std::rc::Rc::new(std::cell::RefCell::new(
                crate::contract::ExternalCell {
                    provider: String::new(),
                    kind: 0,
                    token: 0,
                    drop_hook: None,
                },
            )))
        }
        _ => Value::I32(0),
    }
}

// -- value/budget helpers (PLAN-820 deep slot-data accounting) ----------------

/// Σ deep data size of one frame's slot values (the live-data accounting
/// base; `visited` accumulates field visits so callers charge fuel).
fn frame_slots_bytes(slots: &[Value], visited: &mut u64) -> usize {
    slots.iter().map(|s| s.deep_size(visited)).sum()
}

/// PLAN-824: resolve a module type index to the self-contained
/// [`crate::dynamic::DynType`] tree (the MIR→DynType adapter the Dyn
/// instructions consume). PATH-based cycle detection (a type table is a
/// DAG — shared children are fine, only a back-reference to the current
/// path is a cycle); the 256 depth bound matches the verifier's
/// `dyn_whitelisted`.
///
/// Every materialized node, name and vector allocation is checked against
/// the execution budget before construction; cancellation is polled during
/// the traversal rather than after the complete tree has been allocated.
enum DynTypeResolve {
    Ready(crate::dynamic::DynType),
    OutsideClosure,
    Stopped(ExecOutcome),
}

fn dyn_exec_work(
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> Result<(), ExecOutcome> {
    charge_exec_work(st, 1, limits, cancel, started)
}

fn charge_exec_work(
    st: &mut LoopState,
    units: u64,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> Result<(), ExecOutcome> {
    st.steps = st.steps.saturating_add(units);
    if st.steps > limits.max_steps {
        return Err(ExecOutcome::Resource {
            kind: ResourceKind::InstrSteps,
            message: format!("execution exceeded {} instruction steps", limits.max_steps),
        });
    }
    if st.steps - st.last_poll >= CANCEL_CHECK_INTERVAL {
        st.last_poll = st.steps;
        if CancelCheck::poll(cancel) {
            return Err(ExecOutcome::Cancelled);
        }
        if started.elapsed() > limits.wall {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::ExecutionWall,
                message: "execution exceeded wall budget".to_string(),
            });
        }
    }
    Ok(())
}

// A mutation may attach a new edge only if its value cannot already
// reach the mutable cell. The walk tracks visited shared nodes, bills
// every edge before queuing it, and leaves every source owner untouched.
fn check_container_cycle(
    target: &Value,
    value: &Value,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
    span: impl FnOnce() -> Option<SpanInfo>,
) -> Result<(), ExecOutcome> {
    use std::rc::Rc;

    fn identity(value: &Value) -> Option<usize> {
        match value {
            Value::Object(cell) => Some(Rc::as_ptr(cell) as usize),
            Value::List(list) => Some(Rc::as_ptr(&list.rc) as usize),
            Value::Record(record) => Some(Rc::as_ptr(record) as usize),
            Value::Variant(variant) => variant.payload.as_ref().map(|p| Rc::as_ptr(p) as usize),
            Value::Dyn(dynamic) => Some(Rc::as_ptr(dynamic) as usize),
            _ => None,
        }
    }

    let (Some(target), Some(first)) = (identity(target), identity(value)) else {
        return Ok(());
    };
    let mut seen = std::collections::HashSet::from([first]);
    let mut stack = vec![(first, value.clone())];
    while let Some((id, node)) = stack.pop() {
        dyn_exec_work(st, limits, cancel, started)?;
        if id == target {
            return Err(ExecOutcome::Trap {
                kind: TrapKind::ObjectCycle,
                span: span(),
            });
        }
        let mut enqueue = |child: &Value| -> Result<(), ExecOutcome> {
            dyn_exec_work(st, limits, cancel, started)?;
            if let Some(id) = identity(child) {
                if seen.insert(id) {
                    stack.push((id, child.clone()));
                }
            }
            Ok(())
        };
        match &node {
            Value::Object(cell) => {
                for (_, child) in &cell.borrow().entries {
                    enqueue(child)?;
                }
            }
            Value::List(list) => {
                for child in &list.rc.borrow().elems {
                    enqueue(child)?;
                }
            }
            Value::Record(record) => {
                for child in &record.fields {
                    enqueue(child)?;
                }
            }
            Value::Variant(variant) => {
                if let Some(payload) = &variant.payload {
                    enqueue(payload)?;
                }
            }
            Value::Dyn(dynamic) => enqueue(dynamic.as_value())?,
            _ => {}
        }
    }
    Ok(())
}

/// Compare only after charging every visited node and every field/arm,
/// including payload-less arms, to the executor's fuel and poll cadence.
fn dyn_type_equal(
    a: &crate::dynamic::DynType,
    b: &crate::dynamic::DynType,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> Result<bool, ExecOutcome> {
    use crate::dynamic::DynType;
    let mut stack = vec![(a, b)];
    while let Some((a, b)) = stack.pop() {
        dyn_exec_work(st, limits, cancel, started)?;
        match (a, b) {
            (DynType::List(a), DynType::List(b)) => stack.push((a, b)),
            (
                DynType::Record {
                    owner: ao,
                    name: an,
                    fields: af,
                },
                DynType::Record {
                    owner: bo,
                    name: bn,
                    fields: bf,
                },
            ) => {
                if ao != bo || an != bn || af.len() != bf.len() {
                    return Ok(false);
                }
                for (x, y) in af.iter().zip(bf) {
                    dyn_exec_work(st, limits, cancel, started)?;
                    if x.name != y.name {
                        return Ok(false);
                    }
                    stack.push((&x.ty, &y.ty));
                }
            }
            (
                DynType::Variant {
                    owner: ao,
                    name: an,
                    arms: aa,
                },
                DynType::Variant {
                    owner: bo,
                    name: bn,
                    arms: ba,
                },
            ) => {
                if ao != bo || an != bn || aa.len() != ba.len() {
                    return Ok(false);
                }
                for (x, y) in aa.iter().zip(ba) {
                    dyn_exec_work(st, limits, cancel, started)?;
                    if x.name != y.name {
                        return Ok(false);
                    }
                    match (&x.payload, &y.payload) {
                        (Some(x), Some(y)) => stack.push((x, y)),
                        (None, None) => {}
                        _ => return Ok(false),
                    }
                }
            }
            (
                DynType::Handle {
                    owner: ao,
                    name: an,
                },
                DynType::Handle {
                    owner: bo,
                    name: bn,
                },
            ) => {
                if ao != bo || an != bn {
                    return Ok(false);
                }
            }
            (DynType::Bool, DynType::Bool)
            | (DynType::I32, DynType::I32)
            | (DynType::I64, DynType::I64)
            | (DynType::U64, DynType::U64)
            | (DynType::F32, DynType::F32)
            | (DynType::F64, DynType::F64)
            | (DynType::Char, DynType::Char)
            | (DynType::Str, DynType::Str)
            | (DynType::Nil, DynType::Nil)
            | (DynType::Object, DynType::Object)
            | (DynType::Dyn, DynType::Dyn) => {}
            _ => return Ok(false),
        }
    }
    Ok(true)
}

/// Account each allocation and unit of work before constructing the owned
/// descriptor. The temporary tree shares the execution data partition with
/// live slots, and its high water is observable even for is/take operands.
fn resolve_dyn_type<V: ModuleView>(
    v: &V,
    func: u32,
    idx: u32,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> DynTypeResolve {
    use crate::dynamic::{
        DynArm, DynField, DynType, MAX_DYN_NODES, MAX_RECURSIVE_BACK_EDGES,
        MAX_RECURSIVE_TYPE_NODES,
    };
    use crate::mir::MirType;
    struct Budget {
        nodes: u64,
        back_edges: usize,
        bytes: usize,
    }
    fn reserve(
        b: &mut Budget,
        n: usize,
        st: &mut LoopState,
        limits: &ExecLimits,
    ) -> Result<(), ExecOutcome> {
        let next = b.bytes.saturating_add(n);
        let total = st.slot_bytes.saturating_add(next);
        if next > crate::dynamic::MAX_DYN_BYTES || total > limits.max_slot_bytes {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: format!("dyn type temporary data exceeds execution byte budget ({total})"),
            });
        }
        b.bytes = next;
        st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(total as u64);
        Ok(())
    }
    fn valid_recursive_back_edge<V: ModuleView>(v: &V, func: u32, path: &[u32], idx: u32) -> bool {
        let Some(pos) = path.iter().position(|&t| t == idx) else {
            return false;
        };
        if !matches!(v.mir_type_of(func, idx), Some(MirType::Record(_))) {
            return false;
        }
        let cycle = &path[pos..];
        if cycle
            .iter()
            .any(|&t| matches!(v.mir_type_of(func, t), Some(MirType::Variant(_))))
        {
            return false;
        }
        if cycle.iter().any(|&t| {
            matches!(
                v.mir_type_of(func, t),
                Some(MirType::Object { .. } | MirType::Dyn)
            )
        }) {
            return false;
        }
        if cycle.windows(2).any(|w| {
            matches!(v.mir_type_of(func, w[0]), Some(MirType::List(_)))
                && matches!(v.mir_type_of(func, w[1]), Some(MirType::List(_)))
        }) {
            return false;
        }
        true
    }
    fn go<V: ModuleView>(
        v: &V,
        func: u32,
        idx: u32,
        depth: u32,
        path: &mut Vec<u32>,
        b: &mut Budget,
        embedded: bool,
        st: &mut LoopState,
        limits: &ExecLimits,
        cancel: &CancelFlag,
        started: Instant,
    ) -> Result<Option<DynType>, ExecOutcome> {
        if depth > crate::dynamic::MAX_DYN_DEPTH {
            return Ok(None);
        }
        if path.contains(&idx) {
            let allow_list_step = matches!(v.mir_type_of(func, idx), Some(MirType::List(l))
                if matches!(v.mir_type_of(func, l.elem), Some(MirType::Record(_)))
                    && path.contains(&l.elem)
                    && !matches!(
                        path.last().and_then(|&p| v.mir_type_of(func, p)),
                        Some(MirType::List(_))
                    ));
            if !allow_list_step {
                if !valid_recursive_back_edge(v, func, path, idx) {
                    return Ok(None);
                }
                let Some(MirType::Record(r)) = v.mir_type_of(func, idx) else {
                    return Ok(None);
                };
                b.back_edges += 1;
                if b.back_edges > MAX_RECURSIVE_BACK_EDGES {
                    return Err(ExecOutcome::Resource {
                        kind: ResourceKind::DynTypeNodes,
                        message: format!(
                            "dyn recursive type exceeds {MAX_RECURSIVE_BACK_EDGES} back-edges"
                        ),
                    });
                }
                dyn_exec_work(st, limits, cancel, started)?;
                let extra = r.owner_module.len().saturating_add(r.name.len());
                if !embedded {
                    reserve(
                        b,
                        std::mem::size_of::<DynType>().saturating_add(extra),
                        st,
                        limits,
                    )?;
                } else {
                    reserve(b, extra, st, limits)?;
                }
                return Ok(Some(DynType::Handle {
                    owner: r.owner_module.clone(),
                    name: r.name.clone(),
                }));
            }
        }
        b.nodes += 1;
        if b.nodes > MAX_DYN_NODES as u64 {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::DynTypeNodes,
                message: format!("dyn type operand expands beyond {MAX_DYN_NODES} nodes"),
            });
        }
        if b.back_edges > 0 && b.nodes > MAX_RECURSIVE_TYPE_NODES as u64 {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::DynTypeNodes,
                message: format!(
                    "dyn recursive type expands beyond {MAX_RECURSIVE_TYPE_NODES} nodes"
                ),
            });
        }
        dyn_exec_work(st, limits, cancel, started)?;
        if !embedded {
            reserve(b, std::mem::size_of::<DynType>(), st, limits)?;
        }
        let Some(ty) = v.mir_type_of(func, idx) else {
            return Ok(None);
        };
        path.push(idx);
        let out = match ty {
            MirType::Bool => Some(DynType::Bool),
            MirType::I32 => Some(DynType::I32),
            MirType::I64 => Some(DynType::I64),
            MirType::U64 => Some(DynType::U64),
            MirType::F32 => Some(DynType::F32),
            MirType::F64 => Some(DynType::F64),
            MirType::Char => Some(DynType::Char),
            MirType::Str => Some(DynType::Str),
            MirType::Nil => Some(DynType::Nil),
            MirType::Object { .. } => Some(DynType::Object),
            MirType::Dyn if depth > 1 => Some(DynType::Dyn),
            MirType::List(l) => match go(
                v,
                func,
                l.elem,
                depth + 1,
                path,
                b,
                false,
                st,
                limits,
                cancel,
                started,
            )? {
                Some(t) => Some(DynType::List(Box::new(t))),
                None => None,
            },
            MirType::Record(r) => {
                let extra = r
                    .owner_module
                    .len()
                    .saturating_add(r.name.len())
                    .saturating_add(
                        r.fields
                            .len()
                            .saturating_mul(std::mem::size_of::<DynField>()),
                    );
                reserve(b, extra, st, limits)?;
                let mut fields = Vec::with_capacity(r.fields.len());
                for f in &r.fields {
                    dyn_exec_work(st, limits, cancel, started)?;
                    reserve(b, f.name.len(), st, limits)?;
                    let Some(ty) = go(
                        v,
                        func,
                        f.ty,
                        depth + 1,
                        path,
                        b,
                        true,
                        st,
                        limits,
                        cancel,
                        started,
                    )?
                    else {
                        path.pop();
                        return Ok(None);
                    };
                    fields.push(DynField {
                        name: f.name.clone(),
                        ty,
                    });
                }
                Some(DynType::Record {
                    owner: r.owner_module.clone(),
                    name: r.name.clone(),
                    fields,
                })
            }
            MirType::Variant(vt) => {
                // Empty arms still occupy their inline Option<DynType>.
                let extra = vt
                    .owner_module
                    .len()
                    .saturating_add(vt.name.len())
                    .saturating_add(vt.arms.len().saturating_mul(std::mem::size_of::<DynArm>()));
                reserve(b, extra, st, limits)?;
                let mut arms = Vec::with_capacity(vt.arms.len());
                for a in &vt.arms {
                    dyn_exec_work(st, limits, cancel, started)?;
                    reserve(b, a.name.len(), st, limits)?;
                    let payload = if let Some(p) = a.payload {
                        match go(
                            v,
                            func,
                            p,
                            depth + 1,
                            path,
                            b,
                            true,
                            st,
                            limits,
                            cancel,
                            started,
                        )? {
                            Some(t) => Some(t),
                            None => {
                                path.pop();
                                return Ok(None);
                            }
                        }
                    } else {
                        None
                    };
                    arms.push(DynArm {
                        name: a.name.clone(),
                        payload,
                    });
                }
                Some(DynType::Variant {
                    owner: vt.owner_module.clone(),
                    name: vt.name.clone(),
                    arms,
                })
            }
            _ => None,
        };
        path.pop();
        Ok(out)
    }
    let mut b = Budget {
        nodes: 0,
        back_edges: 0,
        bytes: 0,
    };
    match go(
        v,
        func,
        idx,
        1,
        &mut Vec::new(),
        &mut b,
        false,
        st,
        limits,
        cancel,
        started,
    ) {
        Ok(Some(t)) => {
            if b.back_edges > 0 && b.nodes > MAX_RECURSIVE_TYPE_NODES as u64 {
                DynTypeResolve::Stopped(ExecOutcome::Resource {
                    kind: ResourceKind::DynTypeNodes,
                    message: format!(
                        "dyn recursive type expands beyond {MAX_RECURSIVE_TYPE_NODES} nodes"
                    ),
                })
            } else {
                DynTypeResolve::Ready(t)
            }
        }
        Ok(None) => DynTypeResolve::OutsideClosure,
        Err(out) => DynTypeResolve::Stopped(out),
    }
}

/// Commit one slot write with deep delta accounting: a positive delta is
/// checked against the live-data budget BEFORE the write lands (a resource
/// outcome — the previous value stays in place). Fuel for the traversal is
/// charged by the caller from `visited`.
fn commit_slot_write(
    st: &mut LoopState,
    slot: usize,
    val: Value,
    limits: &ExecLimits,
) -> Result<(), ExecOutcome> {
    let mut visited = 0u64;
    let fr = st.frames.last_mut().expect("frame present");
    let old = fr.slots[slot].deep_size_capped(&mut visited, limits.max_slot_bytes);
    let new = val.deep_size_capped(&mut visited, limits.max_slot_bytes);
    st.steps += visited;
    let new = new.ok_or_else(|| ExecOutcome::Resource {
        kind: ResourceKind::SlotBytes,
        message: format!(
            "value exceeds the live byte budget {}",
            limits.max_slot_bytes
        ),
    })?;
    let old = old.unwrap_or(limits.max_slot_bytes);
    fr.gens[slot] = fr.gens[slot].wrapping_add(1);
    if new > old {
        // V-07 fault seam: the Nth allocation fails WITHOUT applying the
        // write — the slot keeps its prior value and the ledger its prior
        // accounting (nothing half-committed).
        if let Some(n) = limits.fault_after_allocs {
            st.alloc_events += 1;
            if st.alloc_events == n {
                return Err(ExecOutcome::Infra(format!(
                    "fault-injected at value allocation #{}",
                    n
                )));
            }
        }
        let delta = new - old;
        if st.slot_bytes.saturating_add(delta) > limits.max_slot_bytes {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: format!(
                    "live slot data would reach {} bytes, above budget {}",
                    st.slot_bytes + delta,
                    limits.max_slot_bytes
                ),
            });
        }
        st.slot_bytes += delta;
        st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
    } else if old > new {
        st.slot_bytes = st.slot_bytes.saturating_sub(old - new);
    }
    let dying = std::mem::replace(&mut fr.slots[slot], val);
    // (the frame borrow ends at the replace above — NLL)
    // F822-R12-01: the replaced value releases through the EXPLICIT
    // reverse cleanup — VariantSwitch's old live-arm payload, FieldSet's
    // old field chain, re-assignments over owned slots — never the host
    // drop glue, which recurses through arbitrarily deep chains.
    // PLAN-919: the slot's responsibility for the dying value ends HERE
    // (a terminal `replaced` disown at the PRE-bump generation — the one
    // its `own` was recorded under — before its release walk).
    lifecycle_disown_at(st, slot, &dying, crate::lifecycle::DisownVia::Replaced, 1);
    drop_owned_reverse(st, dying);
    // PLAN-919: the slot now owns the freshly written value.
    lifecycle_own_current(st, slot);
    Ok(())
}

impl Value {
    fn as_strview(&self) -> Option<&crate::contract::StrView> {
        match self {
            Value::StrView(v) => Some(v),
            _ => None,
        }
    }
}

/// Deep-clone one owned value (782 `clone()`): every reachable owned Str
/// field gets a FRESH independent buffer; scalars/copyable fields copy by
/// value. Iterative over the record closure (no host recursion).
/// PLAN-821 V-07 precheck: reject a prospective owned allocation BEFORE
/// any attempt is recorded (预算前拒 attempt=0) — the exact deep delta is
/// new_size - old_size of the destination slot.
fn owned_alloc_precheck(
    st: &LoopState,
    new_size: usize,
    dst: usize,
    limits: &ExecLimits,
) -> Result<(), ExecOutcome> {
    let mut visited = 0u64;
    let fr = st.frames.last().expect("frame present");
    let old = fr.slots[dst].deep_size(&mut visited);
    let delta = new_size.saturating_sub(old);
    if st.slot_bytes.saturating_add(delta) > limits.max_slot_bytes {
        return Err(ExecOutcome::Resource {
            kind: ResourceKind::SlotBytes,
            message: format!(
                "live slot data would reach {} bytes, above budget {}",
                st.slot_bytes + delta,
                limits.max_slot_bytes
            ),
        });
    }
    Ok(())
}

/// Deep clone of one owned value (782 `clone()`): iterative over the full
/// supported graph (R9 — no host recursion for any kind). Fuel is charged
/// INCREMENTALLY on the shared cumulative counter as the work happens: one
/// structural unit per visited/assembled node plus the OUTPUT byte volume
/// of every fresh Str buffer, charged BEFORE its copy (R11 — a clone's
/// cost scales with its data volume; a memory precheck alone is not
/// execution fuel). Cancellation and the wall budget poll at the same
/// shared-counter cadence as dispatch (`CANCEL_CHECK_INTERVAL`), so the
/// traversal is interruptible before and during data copies with the
/// partial assembly fully unwound.
/// Wall coordinate (R11): `wall_left` is the REMAINING allowance measured
/// from THIS helper entry — the dispatch caller derives it from the
/// segment budget, and helper entry + `wall_left` reproduces the segment's
/// absolute deadline exactly. No hidden thread-local origin participates:
/// the argument is the whole contract (a ZERO allowance rejects at the
/// entry poll).
/// Internal observation seam (F822-R10-01): exposed for the bounded-
/// traversal oracle tests — NOT a public execution API.
#[doc(hidden)]
pub fn clone_owned_value(
    val: &Value,
    arena: &crate::owned_text::StrArena,
    cancel: &CancelFlag,
    wall_left: std::time::Duration,
    fuel: &mut u64,
    max_fuel: u64,
) -> Result<Value, ExecOutcome> {
    // F821-R2/F06 + F822-R9-01: EXPLICIT-STACK deep clone — no host
    // recursion for ANY supported kind and NO language depth cutoff.
    // Phase 1 flattens the value graph with an explicit DFS worklist over
    // OWNED SHALLOW SNAPSHOTS (a Value clone is an Rc/handle bump, never
    // a content copy), so RefCell borrows never ride the plan; Record
    // fields, List elements and Variant payloads (nested Variants
    // included) are all children. Phase 2 assembles leaves-first: a
    // child's parent id is always SMALLER, so REVERSE id order has every
    // child ready when its parent reads it.
    struct Node {
        src: Value,
        parent: usize, // usize::MAX for the root
    }
    // F822-R11-01/02: ONE charge/poll discipline on the shared cumulative
    // counter — a structural unit per node in BOTH phases plus the OUTPUT
    // byte volume of each fresh Str buffer charged BEFORE its copy, with
    // cancel/wall polls at the dispatch cadence (a last_poll cursor, not
    // a modulo — batch byte charges cannot skip the boundary). The wall
    // compares the helper's OWN origin against the passed REMAINING
    // allowance; helper entry + wall_left reproduces the caller segment's
    // absolute deadline exactly (no double subtraction, no thread-local
    // leftovers), and a ZERO allowance rejects at the entry poll.
    let wall_origin = Instant::now();
    let mut last_poll = *fuel;
    macro_rules! poll_cancel_wall {
        () => {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(ExecOutcome::Cancelled);
            }
            if wall_origin.elapsed() >= wall_left {
                return Err(ExecOutcome::Resource {
                    kind: ResourceKind::ExecutionWall,
                    message: "deep clone exceeded the execution wall budget".to_string(),
                });
            }
        };
    }
    macro_rules! charge {
        ($units:expr) => {{
            *fuel = fuel.saturating_add($units as u64);
            if *fuel > max_fuel {
                return Err(ExecOutcome::Resource {
                    kind: ResourceKind::InstrSteps,
                    message: "deep clone exceeded the execution step budget".to_string(),
                });
            }
            if *fuel - last_poll >= crate::contract::CANCEL_CHECK_INTERVAL {
                last_poll = *fuel;
                poll_cancel_wall!();
            }
        }};
    }
    // F822-R13-01: EVERY aborting exit (fuel/cancel/wall/allocator fault)
    // funnels through ONE epilogue: the partially assembled output — the
    // `out` entries plus any in-arm temporaries parked in `drain_extras`
    // — releases through the SAME explicit last-owner worklist as the
    // dispatcher's cleanup (release_owned_worklist), never the host drop
    // glue: an abort mid-assembly of a deep chain would otherwise recurse
    // the glue and overflow the stack before the helper returns. The
    // drain is CHARGE-FREE (a scratch counter): the historical glue-drop
    // rollback accounted no cleanup fuel, so abort-path fuel totals stay
    // exactly what the work charged.
    let mut out: Vec<Option<Value>> = Vec::new();
    let mut drain_extras: Vec<Value> = Vec::new();
    let mut build = || -> Result<(), ExecOutcome> {
        // Entry poll: a pre-exhausted allowance (or a raised cancel flag)
        // rejects before ANY planning work — deterministic at any graph
        // size and independent of prior calls on this thread.
        poll_cancel_wall!();
        let mut nodes: Vec<Node> = Vec::new();
        let mut stack: Vec<(usize, Value)> = vec![(usize::MAX, val.clone())];
        while let Some((parent, v)) = stack.pop() {
            charge!(1);
            let id = nodes.len();
            match &v {
                // Children are pushed REVERSED so the LIFO worklist pops them
                // in DECLARATION order — the child_list built below therefore
                // preserves field/element order.
                Value::Record(r) => {
                    for f in r.fields.iter().rev() {
                        stack.push((id, f.clone()));
                    }
                }
                Value::List(h) => {
                    let buf = h.rc.borrow();
                    for e in buf.elems.iter().rev() {
                        stack.push((id, e.clone()));
                    }
                }
                Value::Variant(var) => {
                    if let Some(pl) = var.payload.as_ref() {
                        stack.push((id, pl.as_ref().clone()));
                    }
                }
                _ => {}
            }
            nodes.push(Node { src: v, parent });
        }
        // Phase 2: children have LARGER ids than their parent (the DFS
        // pushes children with the just-allocated id). Assemble in reverse
        // id order; a parent consumes its children by scanning the parent
        // map. `out` lives OUTSIDE the closure so the abort epilogue owns
        // every partial entry.
        out = vec![None; nodes.len()];
        let mut child_list: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for (k, n) in nodes.iter().enumerate() {
            if n.parent != usize::MAX {
                child_list[n.parent].push(k);
            }
        }
        for id in (0..nodes.len()).rev() {
            charge!(1);
            let v = nodes[id].src.clone();
            let assembled = match &v {
                Value::Str(h) => {
                    // F822-R11-01: output-byte-scaled fuel charged BEFORE the
                    // copy — the step-budget rejection precedes the allocation
                    // attempt (nothing minted for this node on rejection).
                    charge!(h.bytes().len());
                    match arena.try_alloc(h.bytes()) {
                        Ok(nh) => Value::Str(nh),
                        Err(n) => {
                            return Err(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    }
                }
                Value::Record(r) => {
                    let fields: Vec<Value> = child_list[id]
                        .iter()
                        .map(|k| out[*k].take().expect("child cloned first"))
                        .collect();
                    Value::Record(std::rc::Rc::new(crate::contract::RecordValue {
                        ty: r.ty,
                        fields,
                    }))
                }
                Value::List(_) => {
                    let elems: Vec<Value> = child_list[id]
                        .iter()
                        .map(|k| out[*k].take().expect("child cloned first"))
                        .collect();
                    let cap = elems.len();
                    // F822-R13-01: reserve the fault ATTEMPT before the
                    // elements change hands — on the injected fault the
                    // collected children stay HERE for the explicit drain
                    // (handing them to the arena by value would drop them
                    // through the recursive glue inside its frame).
                    match arena.list_alloc_attempt() {
                        Err(n) => {
                            drain_extras.extend(elems);
                            return Err(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )));
                        }
                        Ok(()) => Value::List(arena.alloc_list_after_attempt(elems, cap)),
                    }
                }
                Value::Variant(var) => {
                    let payload = child_list[id]
                        .first()
                        .map(|k| std::rc::Rc::new(out[*k].take().expect("child cloned first")));
                    Value::Variant(crate::contract::VariantValue {
                        ty: var.ty,
                        disc: var.disc,
                        payload,
                    })
                }
                other => other.clone(),
            };
            out[id] = Some(assembled);
        }
        Ok(())
    };
    match build() {
        Ok(()) => Ok(out[0].take().expect("root cloned")),
        Err(e) => {
            // The ONE explicit rollback: partial owners drain through the
            // worklist (leaf frees fire through the handle hooks; shared
            // handles are plain transfers — the source stays untouched).
            let mut partials: Vec<Value> = out.into_iter().flatten().collect();
            partials.extend(drain_extras);
            let mut rollback_fuel = 0u64; // charge-free (see above)
            release_owned_worklist(&mut rollback_fuel, partials);
            Err(e)
        }
    }
}

/// Project a view's scalar range to its byte slice over the source bytes.
fn project_bytes<'a>(bytes: &'a [u8], view: &crate::contract::StrView) -> &'a [u8] {
    match crate::owned_text::scalar_range_to_bytes(bytes, view.start as i32, view.end as i32) {
        Ok((s, e)) => &bytes[s..e],
        // Verified programs never carry an out-of-domain stored range; the
        // empty projection keeps this total for defense in depth.
        Err(_) => &[],
    }
}

/// The scan instructions borrow the existing buffer throughout the
/// operation. Their source values keep the buffer alive across charging.
fn borrowed_text_source(value: &Value) -> Result<(&[u8], &crate::contract::StrView), ExecOutcome> {
    let view = value.as_strview().ok_or_else(|| {
        ExecOutcome::Infra("text scan operand is not a view (admission violation)".into())
    })?;
    let bytes = match &view.src {
        crate::contract::StrViewSrc::Static { buf } => buf,
        crate::contract::StrViewSrc::Share(handle) => handle.bytes(),
    };
    Ok((bytes, view))
}

// A verified view's end can equal the buffer byte length only when
// every scalar is ASCII and the view reaches the end of that buffer.
fn ascii_scan_range<'a>(bytes: &'a [u8], view: &crate::contract::StrView) -> Option<&'a [u8]> {
    (view.end as usize == bytes.len())
        .then(|| bytes.get(view.start as usize..))
        .flatten()
}

/// Bill only the bytes visited by an early-exit ASCII search. A chunk
/// never passes the remaining fuel, and the normal cancellation/wall
/// poll runs between chunks.
fn scan_ascii(
    mut bytes: impl ExactSizeIterator<Item = u8>,
    mut hit: impl FnMut(u8) -> bool,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> Result<Option<usize>, ExecOutcome> {
    let mut scanned = 0;
    while bytes.len() != 0 {
        let budget = limits.max_steps.saturating_sub(st.steps);
        let count = bytes.len().min(budget.min(CANCEL_CHECK_INTERVAL) as usize);
        if count == 0 {
            charge_exec_work(st, 1, limits, cancel, started)?;
            unreachable!("one unit beyond the limit must stop");
        }
        if let Some(index) = bytes.by_ref().take(count).position(&mut hit) {
            charge_exec_work(st, (index + 1) as u64, limits, cancel, started)?;
            return Ok(Some(scanned + index));
        }
        charge_exec_work(st, count as u64, limits, cancel, started)?;
        scanned += count;
    }
    Ok(None)
}

fn scalar_boundary(text: &str, index: u32) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    if text.is_ascii() {
        return (index <= text.len()).then_some(index);
    }
    text.char_indices()
        .map(|(offset, _)| offset)
        .chain(std::iter::once(text.len()))
        .nth(index)
}

fn text_scan_range<'a>(
    bytes: &'a [u8],
    view: &crate::contract::StrView,
) -> Result<&'a str, ExecOutcome> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| ExecOutcome::Infra("invalid UTF-8 in text scan".into()))?;
    let start = scalar_boundary(text, view.start);
    let end = scalar_boundary(text, view.end);
    match (start, end) {
        (Some(start), Some(end)) if start <= end => Ok(&text[start..end]),
        _ => Err(ExecOutcome::Infra("invalid view range in text scan".into())),
    }
}

/// Resolve one view VALUE to (source bytes, the view) for the str ops:
/// static views read the module's const bytes; frame-rooted views
/// re-validate the handle (frame alive + activations + generation) and
/// project the path to the owning Str (V-05 stale-handle rejection).
fn resolve_view_bytes<V: ModuleView>(
    _v: &V,
    _func_idx: u32,
    val: &Value,
) -> Result<(Vec<u8>, crate::contract::StrView), ExecOutcome> {
    let _unused_frames: Option<&LoopState> = None;
    let view = match val {
        // PLAN-964: an OWNED Str is a valid text operand — its bytes are
        // the full range (the View instruction materializes this exact
        // shape for owned → view coercion).
        Value::Str(h) => crate::contract::StrView {
            src: crate::contract::StrViewSrc::Share(h.clone()),
            start: 0,
            end: h.scan().scalar_len(h.bytes()).unwrap_or(0) as u32,
        },
        v => v
            .as_strview()
            .ok_or_else(|| {
                ExecOutcome::Infra(format!(
                    "str operand holds {} (admission violation)",
                    v.type_name()
                ))
            })?
            .clone(),
    };
    match &view.src {
        crate::contract::StrViewSrc::Static { buf } => {
            // F821-R1-03: the bytes were resolved in the OWNING unit at
            // mint time — a cross-unit view stays correct (per-unit const
            // index domains never mix).
            Ok((buf.to_vec(), view.clone()))
        }
        crate::contract::StrViewSrc::Share(_) => {
            let resolved = crate::place::resolve_share_view(&view).ok_or_else(|| {
                ExecOutcome::Infra("share view resolution failed (admission violation)".to_string())
            })?;
            Ok((resolved.handle.bytes().to_vec(), view.clone()))
        }
    }
}

/// PLAN-1139 T-04: a text operand's storage WITHOUT the per-instruction copy.
/// `resolve_view_bytes` materialises a `Vec<u8>` of the whole storage for
/// every operand, so each concat/owned projection copied both operands on the
/// host while charging only the joined width — that is why `parse_strict`'s
/// wall clock grew faster than its step count (D-1132-JSON-LONG-TEXT-COST).
/// The bytes are borrowed through the operand value itself: an owned `Str`
/// and a `Static` view borrow their own payload, and a share-backed view
/// borrows the `Rc` handle it already holds (the same handle
/// `resolve_share_view` would re-clone).
fn resolve_view_storage(
    val: &Value,
) -> Result<(&[u8], crate::contract::StrView), ExecOutcome> {
    match val {
        Value::Str(h) => {
            let view = crate::contract::StrView {
                src: crate::contract::StrViewSrc::Share(h.clone()),
                start: 0,
                end: h.scan().scalar_len(h.bytes()).unwrap_or(0) as u32,
            };
            Ok((h.bytes(), view))
        }
        Value::StrView(view) => {
            let bytes = match &view.src {
                crate::contract::StrViewSrc::Static { buf } => &buf[..],
                crate::contract::StrViewSrc::Share(h) => h.bytes(),
            };
            Ok((bytes, view.clone()))
        }
        other => Err(ExecOutcome::Infra(format!(
            "str operand holds {} (admission violation)",
            other.type_name()
        ))),
    }
}

/// PLAN-1132: a scalar-indexed text operand, borrowed in place — the
/// storage bytes, the storage's reusable scan state and the view's scalar
/// range. An owned Str is its own full-length view. No copy, no per-read
/// decode of the whole text.
struct IndexedText<'a> {
    bytes: &'a [u8],
    scan: &'a crate::owned_text::TextScan,
    start: u32,
    end: u32,
}

fn indexed_text_source(value: &Value) -> Result<IndexedText<'_>, ExecOutcome> {
    match value {
        Value::Str(h) => {
            // Same end as the view this operand used to be normalized to.
            let end = h.scan().scalar_len(h.bytes()).unwrap_or(0);
            Ok(IndexedText {
                bytes: h.bytes(),
                scan: h.scan(),
                start: 0,
                end,
            })
        }
        Value::StrView(view) => {
            let (bytes, scan) = match &view.src {
                crate::contract::StrViewSrc::Static { buf } => (&buf[..], buf.scan()),
                crate::contract::StrViewSrc::Share(handle) => (handle.bytes(), handle.scan()),
            };
            Ok(IndexedText {
                bytes,
                scan,
                start: view.start,
                end: view.end,
            })
        }
        other => Err(ExecOutcome::Infra(format!(
            "str operand holds {} (admission violation)",
            other.type_name()
        ))),
    }
}

/// The scalar at byte offset `offset` (a boundary `TextScan::seek` landed on).
fn scalar_at(bytes: &[u8], offset: usize) -> Option<char> {
    let width = match bytes.get(offset)? {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    };
    std::str::from_utf8(bytes.get(offset..offset + width)?)
        .ok()?
        .chars()
        .next()
}

/// The view's `[start, end)` byte range over its storage through the
/// reusable scan state; `None` hands the caller back to the legacy helper
/// for its exact diagnostic (invalid UTF-8, out-of-domain range).
fn indexed_range(text: &IndexedText<'_>, start: u32, end: u32) -> Option<(usize, usize)> {
    let byte_start = text.scan.seek(text.bytes, start)?;
    let byte_end = text.scan.seek(text.bytes, end)?;
    Some((byte_start, byte_end))
}

// A text key can be borrowed while comparing. Only upsert of a new key
// extends its lifetime by taking an owned copy through the arena.
enum ObjectKeyOperand {
    Owned(ObjectKey),
    BorrowedText(Vec<u8>),
}

impl ObjectKeyOperand {
    fn resolve<V: ModuleView>(v: &V, func: u32, value: Value) -> Result<Self, ExecOutcome> {
        if matches!(value, Value::StrView(_)) {
            let (bytes, _) = resolve_view_bytes(v, func, &value)?;
            return Ok(Self::BorrowedText(bytes));
        }
        let kind = value.type_name();
        ObjectKey::from_value(value)
            .map(Self::Owned)
            .ok_or_else(|| {
                ExecOutcome::Infra(format!("object key holds {kind} (admission violation)"))
            })
    }

    fn matches(&self, key: &ObjectKey) -> bool {
        match self {
            Self::Owned(owned) => owned == key,
            Self::BorrowedText(bytes) => key.text_bytes() == Some(bytes.as_slice()),
        }
    }

    fn text_len(&self) -> usize {
        match self {
            Self::Owned(key) => key.text_bytes().map_or(0, <[u8]>::len),
            Self::BorrowedText(bytes) => bytes.len(),
        }
    }
}

/// PLAN-964: I32 → decimal display bytes (the M2-A display domain; the
/// general format algorithms belong to 972). Manual itoa — deterministic,
/// no host-locale dependence.
fn itoa_display(n: i32) -> Vec<u8> {
    let mut buf = Vec::with_capacity(12);
    if n == i32::MIN {
        return b"-2147483648".to_vec();
    }
    let neg = n < 0;
    let mut m = if neg { -(n as i64) } else { n as i64 };
    loop {
        buf.push(b'0' + (m % 10) as u8);
        m /= 10;
        if m == 0 {
            break;
        }
    }
    if neg {
        buf.push(b'-');
    }
    buf.reverse();
    buf
}

/// PLAN-964: the kind of a `MirType` for entry re-checking (defense in
/// depth only — verification gates the admitted shapes first).
fn mir_kind_matches(value: &Value, ty: &crate::mir::MirType) -> bool {
    use crate::mir::MirType as T;
    match (value, ty) {
        (Value::I32(_), T::I32) => true,
        (Value::Bool(_), T::Bool) => true,
        (Value::I64(_), T::I64) => true,
        (Value::U64(_), T::U64) => true,
        (Value::F32(_), T::F32) => true,
        (Value::F64(_), T::F64) => true,
        (Value::I8(_), T::I8) => true,
        (Value::U8(_), T::U8) => true,
        (Value::U32(_), T::U32) => true,
        (Value::Char(_), T::Char) => true,
        (Value::Str(_), T::Str) => true,
        (Value::Nil, T::Nil) => true,
        (Value::Dyn(_), T::Dyn) => true,
        (Value::Object(_), T::Object { .. }) => true,
        (Value::Closure(_), T::Closure(_)) => true,
        (Value::Record(_), T::Record(_)) => true,
        (Value::List(_), T::List(_)) | (Value::List(_), T::Array(_)) => true,
        (Value::Variant(_), T::Variant(_)) => true,
        (Value::External(_), T::ExternHandle(_)) => true,
        _ => false,
    }
}

fn want_label(ty: &crate::mir::MirType) -> &'static str {
    use crate::mir::MirType as T;
    match ty {
        T::I32 => "i32",
        T::Bool => "bool",
        T::I64 => "i64",
        T::U64 => "u64",
        T::F32 => "f32",
        T::F64 => "f64",
        T::I8 => "i8",
        T::U8 => "u8",
        T::U32 => "u32",
        T::Char => "char",
        T::Str => "Str",
        T::Nil => "nil",
        T::Dyn => "dyn",
        T::Object { .. } => "object",
        T::Closure(_) => "closure",
        T::Record(_) => "record",
        T::List(_) => "list",
        T::Variant(_) => "variant",
        T::ExternHandle(_) => "extern_handle",
        _ => "value",
    }
}

/// PLAN-821 all-exit cleanup: drain remaining frames top-down, releasing
/// each frame's owned values in DESCENDING creation order (the 782 LIFO
/// table's cross-type rule; intra-record field order refines with T-03).
/// Fuel is the reserved cleanup accounting — never cancelled by the
/// exhaustion that triggered the unwind (contract-decision §5).
/// Release one frame's owned values in descending creation order
/// (shared by the RETURN path and the unwind path).
fn release_frame_owned_lifo(st: &mut LoopState, frame: &mut Frame) {
    let frame_seq = frame.seq;
    // (order key, value, slot index, slot generation) — the slot
    // attribution is captured in the collection pass because the slots
    // are zeroed as they are collected (PLAN-919 slot-level disowns).
    let mut owned: Vec<(u64, Value, u32, u64)> = Vec::new();
    for (idx, slot_val) in frame.slots.iter_mut().enumerate() {
        let gen = frame.gens[idx];
        match slot_val {
            Value::Str(h) => {
                owned.push((h.rc.id, Value::Str(h.clone()), idx as u32, gen));
                *slot_val = Value::I32(0);
            }
            Value::Record(_) => {
                let min_id = min_buffer_id(slot_val);
                owned.push((min_id, slot_val.clone(), idx as u32, gen));
                *slot_val = Value::I32(0);
            }
            // F822-R2-03: lists join the LIFO sweep by their creation-
            // order identity; their elements release REVERSE inside
            // drop_owned_reverse (contract §4 / V-06).
            Value::List(_) => {
                let min_id = min_buffer_id(slot_val);
                owned.push((min_id, slot_val.clone(), idx as u32, gen));
                *slot_val = Value::I32(0);
            }
            Value::Variant(_) => {
                let min_id = min_buffer_id(slot_val);
                owned.push((min_id, slot_val.clone(), idx as u32, gen));
                *slot_val = Value::I32(0);
            }
            // PLAN-823: a closure slot's env payload lives in the STORE —
            // the snapshot drop cannot reach it, so the env releases HERE
            // (reverse capture order through the explicit worklist). The
            // escaped-through-return case never reaches this sweep: the
            // Return arm zeroes the returning slot first (responsibility
            // transferred OUT in `rv`).
            Value::Closure(cref) => {
                // PLAN-919: closure slot identities release during the
                // collection pass (the actual order of the sweep).
                if st.lifecycle_on {
                    st.trace.lifecycle.push_disown(
                        crate::lifecycle::OwnerKind::ClosureEnv,
                        cref.env,
                        cref.env,
                        crate::lifecycle::DisownVia::Swept,
                        frame_seq,
                        idx as u32,
                        gen,
                    );
                }
                // A stale reference must not release another live owner.
                if closure_ref_valid(st, *cref) {
                    release_closure_env(st, cref.env);
                }
                *slot_val = Value::I32(0);
            }
            Value::External(cell) => {
                if cell.borrow().token != 0 {
                    owned.push((u64::MAX, Value::External(cell.clone()), idx as u32, gen));
                }
                *slot_val = Value::I32(0);
            }
            _ => {}
        }
    }
    owned.sort_by(|a, b| b.0.cmp(&a.0));
    // PLAN-919: the sweep's disowns record the ACTUAL release order —
    // descending creation key, the frozen LIFO cross-type rule.
    for (_, val, slot_of, gen_of) in owned {
        if st.lifecycle_on {
            if let Some((kind, id, key)) = owned_identity(&val) {
                st.trace.lifecycle.push_disown(
                    kind,
                    id,
                    key,
                    crate::lifecycle::DisownVia::Swept,
                    frame_seq,
                    slot_of,
                    gen_of,
                );
            }
        }
        st.steps += 1; // reserved cleanup fuel
        drop_owned_reverse(st, val);
    }
}

/// PLAN-823: release one closure env from the store — take it out, subtract
/// its byte share, and feed the fields (REVERSE capture order) through the
/// shared explicit cleanup worklist (F822-R12 discipline: bounded work
/// items, no host drop-glue recursion on deep chains).
fn release_closure_env(st: &mut LoopState, handle: u64) {
    if let Some(entry) = st.closure_envs.remove(&handle) {
        let mut visited = 0u64;
        let env_bytes = {
            let env = entry.env.borrow();
            env.deep_size(&mut visited)
                .saturating_add(closure_binding_bytes(
                    env.field_count(),
                    entry.borrows.len(),
                ))
        };
        st.slot_bytes = st.slot_bytes.saturating_sub(env_bytes);
        // The worklist pops from the end, so capture-order roots release
        // in reverse capture order without reversing them twice.
        if let Ok(env) = std::rc::Rc::try_unwrap(entry.env) {
            release_owned_worklist(&mut st.steps, env.into_inner().into_fields());
        }
    }
}

fn cleanup_owned_frames(st: &mut LoopState) {
    while let Some(mut frame) = st.frames.pop() {
        let frame_seq = frame.seq;
        release_frame_owned_lifo(st, &mut frame);
        // PLAN-919: unwind-path frame leaves (trap / budget / cancel).
        if st.lifecycle_on {
            st.trace.lifecycle.push_frame_leave(frame_seq, true);
        }
        drop(frame);
    }
    // A rejected stale reference cannot release a different environment.
    // Once every frame has unwound, reclaim any orphaned entries using the
    // same bounded cleanup path, in reverse creation order.
    let mut remaining: Vec<u64> = st.closure_envs.keys().copied().collect();
    remaining.sort_unstable_by(|a, b| b.cmp(a));
    for handle in remaining {
        // PLAN-919: orphaned envs terminal-disown before their release.
        if st.lifecycle_on {
            st.trace.lifecycle.push_disown(
                crate::lifecycle::OwnerKind::ClosureEnv,
                handle,
                handle,
                crate::lifecycle::DisownVia::Orphan,
                0,
                crate::lifecycle::NO_SLOT,
                0,
            );
        }
        release_closure_env(st, handle);
    }
}

/// F822-R12-01: the minimum ledger buffer id reachable from a value —
/// the LIFO release ORDER KEY for frame sweeps. EXPLICIT worklist over
/// OWNED shallow snapshots (Value clones are Rc/handle bumps for every
/// supported kind, so the plan never rides the host stack): the frozen
/// domain admits arbitrarily deep acyclic Variant/Record nesting with NO
/// language depth cap, so order discovery must not recurse (§5.1.6's
/// explicit-traversal rule reaches every value walk over the supported
/// graph, not only the clone visitor). The dropped snapshots never reach
/// the last reference (the source value still holds each one), so no
/// free event can fire here.
fn min_buffer_id(val: &Value) -> u64 {
    let mut min = u64::MAX;
    let mut stack: Vec<Value> = vec![val.clone()];
    while let Some(x) = stack.pop() {
        match &x {
            Value::Str(h) => min = min.min(h.rc.id),
            Value::List(h) => {
                let buf = h.rc.borrow();
                min = min.min(buf.id);
                for e in buf.elems.iter() {
                    stack.push(e.clone());
                }
            }
            Value::Variant(var) => {
                if let Some(p) = var.payload.as_deref() {
                    stack.push(p.clone());
                }
            }
            Value::Record(r) => {
                for f in r.fields.iter() {
                    stack.push(f.clone());
                }
            }
            _ => {}
        }
    }
    min
}

/// F822-R2-03: REVERSE-order responsibility cleanup of an owned value
/// (contract §4 / V-06): list elements release last-pushed-first (the
/// reverse of insertion order — `pop()` from the tail), each element
/// cleaning its own payload (variant payloads included); the container's
/// own buffer frees only after its elements. Scalars and non-container
/// values drop directly. Cleanup fuel is reserved per element/payload
/// (the cancel-point rule).
/// F822-R12-01: the release is a FULLY EXPLICIT worklist — every
/// supported kind (arbitrarily deep acyclic Variant chains, nested
/// records, lists) releases through bounded work items. Containers are
/// UNWRAPPED rather than dropped whole: a last-reference payload/field
/// set is taken out of its Rc and queued, so the final drops are leaves
/// and the host drop glue never recurses through a nested chain. A
/// shared handle (Rc::strong_count > 1) is a responsibility transfer
/// (F822-R3-02 MOVE/COPY/kill-after-move-in semantics): nothing drains,
/// the handle clone just releases.
/// F822-R13-01: the worklist core is SHARED — the dispatcher cleanup
/// charges reserved fuel through `st.steps`, and the clone visitor's
/// partial-output rollback drains through the same walk with a
/// charge-free scratch counter (the historical glue-drop rollback
/// accounted no cleanup fuel; abort-path fuel totals stay exactly what
/// the work charged).
fn release_owned_worklist(fuel: &mut u64, roots: Vec<Value>) {
    let mut stack: Vec<Value> = roots;
    while let Some(v) = stack.pop() {
        match v {
            Value::List(h) => {
                if std::rc::Rc::strong_count(&h.rc) == 1 {
                    let elems = std::mem::take(&mut h.rc.borrow_mut().elems);
                    if elems.is_empty() {
                        // The drained (or born-empty) buffer: its free
                        // event fires HERE — after its elements, because
                        // the marker pushed below pops last.
                        drop(h);
                    } else {
                        // Buffer marker FIRST (pops LAST, event after its
                        // elements); elements pushed in declaration order
                        // pop in REVERSE — the contracted order.
                        stack.push(Value::List(h));
                        for e in elems.into_iter() {
                            *fuel += 1; // reserved cleanup fuel (cancel point)
                            stack.push(e);
                        }
                    }
                }
                // else: shared buffer — the handle drop is a transfer.
            }
            Value::Variant(mut var) => {
                if let Some(p) = var.payload.take() {
                    *fuel += 1; // reserved cleanup fuel (cancel point)
                    if std::rc::Rc::strong_count(&p) == 1 {
                        // Last reference: take the inner value OUT so the
                        // empty variant shell drops without glue recursion
                        // and the payload processes as its own work item.
                        if let Ok(inner) = std::rc::Rc::try_unwrap(p) {
                            stack.push(inner);
                        }
                    }
                    // else: shared payload — the clone release transfers.
                }
                drop(var); // payload-less shell: plain drop, no chain
            }
            Value::Record(r) => {
                if std::rc::Rc::strong_count(&r) == 1 {
                    if let Ok(rv) = std::rc::Rc::try_unwrap(r) {
                        let mut fields = rv.fields;
                        // Fields pushed REVERSED pop in DECLARATION order
                        // — the same free-event order the previous plain
                        // Vec drop glue produced.
                        while let Some(f) = fields.pop() {
                            stack.push(f);
                        }
                    }
                }
                // else: shared record — handle drop is a transfer.
            }
            // Str/scalar/leaf: the handle drop reports the free event at
            // the last reference; nothing nests below.
            other => drop(other),
        }
    }
}

fn drop_owned_reverse(st: &mut LoopState, val: Value) {
    release_owned_worklist(&mut st.steps, vec![val]);
}

/// Kill one slot of the CURRENT frame (move-out / move-in at a call):
/// replace with the typed placeholder, bump the generation and adjust the
/// live-data ledger by the deep delta (a kill never allocates — no fault
/// seam here, V-03's attempt accounting lives in the allocating op).
fn owned_kill_slot(st: &mut LoopState, slot: usize, zero: Value) {
    let mut visited = 0u64;
    {
        let fr = st.frames.last_mut().expect("frame present");
        let old = fr.slots[slot].deep_size(&mut visited);
        let new = zero.deep_size(&mut visited);
        st.steps += visited;
        st.slot_bytes = st.slot_bytes.saturating_sub(old.saturating_sub(new));
        // Take the dying value OUT before the placeholder lands so its
        // cleanup runs the contracted REVERSE element order (lists), not
        // whatever drop order the assignment would choose.
        let dying = std::mem::replace(&mut fr.slots[slot], zero);
        fr.gens[slot] = fr.gens[slot].wrapping_add(1);
        // PLAN-919: a kill ends the slot's responsibility with the value
        // ALIVE (call argument / aggregate operand / payload move): a
        // non-terminal `moved-out` disown at the pre-bump generation.
        if st.lifecycle_on {
            if let Some((kind, id, key)) = owned_identity(&dying) {
                st.trace.lifecycle.push_disown(
                    kind,
                    id,
                    key,
                    crate::lifecycle::DisownVia::MovedOut,
                    fr.seq,
                    slot as u32,
                    fr.gens[slot].wrapping_sub(1),
                );
            }
        }
        drop_owned_reverse(st, dying);
    }
}

// -- PLAN-822 collections helpers -------------------------------------------

/// Checked list-capacity growth (0 -> 4 -> doubling), bounded by the frozen
/// element guard.
fn grow_cap(cap: u32) -> u32 {
    if cap == 0 {
        4
    } else {
        cap.saturating_mul(2)
    }
}

/// Read the i32 index operand; a negative index is the same runtime trap
/// as an out-of-range one (checked BEFORE any buffer access).
fn list_index_of(iv: &Value) -> Option<usize> {
    match iv {
        Value::I32(i) if *i >= 0 => Some(*i as usize),
        _ => None,
    }
}

fn dynamic_list_index(value: &Value, len: usize) -> Option<usize> {
    let index = i64::from(value.as_i32()?);
    let position = if index < 0 {
        i64::try_from(len).ok()? + index
    } else {
        index
    };
    usize::try_from(position)
        .ok()
        .filter(|position| *position < len)
}

fn list_index_trap(
    v: &dyn ModuleView,
    func_idx: u32,
    func: &MirFunction,
    flat: u32,
) -> ExecOutcome {
    ExecOutcome::Trap {
        kind: crate::contract::TrapKind::ListIndex,
        span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
    }
}

/// The variant arm's payload TYPE INDEX in `func`'s type space (u32::MAX
/// when unknown — typing caught those earlier; `type_is_owned` is false
/// for it).
fn variant_payload_ty(v: &dyn ModuleView, func_idx: u32, variant_slot_ty: u32, disc: u32) -> u32 {
    match v.mir_type_of(func_idx, variant_slot_ty) {
        Some(crate::mir::MirType::Variant(vr)) => vr
            .arms
            .get(disc as usize)
            .and_then(|a| a.payload)
            .unwrap_or(u32::MAX),
        _ => u32::MAX,
    }
}

/// Resolve a place to its CURRENT element reference: find the root frame
/// by activation sequence, read the root slot's list buffer, and re-
/// validate buffer identity + structural epoch + element generation + the
/// index bound. Any mismatch is the contracted `av.trap.stale-place`
/// (F822-R2-02) — checked BEFORE any buffer access.
fn resolve_place_elem(
    st: &mut LoopState,
    place: &crate::contract::ListPlaceV,
    observe: bool,
    access_first: bool,
) -> Result<Value, crate::contract::TrapKind> {
    let fr = st
        .frames
        .iter()
        .find(|f| f.seq as u32 == place.frame)
        .ok_or(crate::contract::TrapKind::InvalidHandle)?;
    let list = fr
        .slots
        .get(place.slot as usize)
        .ok_or(crate::contract::TrapKind::InvalidHandle)?;
    let h = match list {
        Value::List(h) => h,
        _ => return Err(crate::contract::TrapKind::StalePlace),
    };
    let buf = h.rc.borrow();
    let idx = place.index as usize;
    if access_first {
        // PLAN-915 TEST-ONLY wrong order: touch the element BEFORE the
        // identity/epoch/generation validation and record that touch in the
        // SAME counter the scenario reads — this is what makes the
        // "checked before any access" claim measurable (a correct executor
        // never reaches this branch).
        if observe {
            st.place_facts.buffer_reads += 1;
        }
        let _ = buf.elems.get(idx).cloned();
    }
    if buf.id != place.buf_id || buf.epoch != place.epoch {
        // A structural change (realloc / element shift) happened after
        // the mint — the OLD place may not touch the new buffer.
        return Err(crate::contract::TrapKind::StalePlace);
    }
    if idx >= buf.elems.len() || buf.elem_gens[idx] != place.elem_gen {
        // In-place replacement retired this element's places.
        return Err(crate::contract::TrapKind::StalePlace);
    }
    // PLAN-915: the access below runs only after every validation above —
    // the gated counter is incremented AT the access, so a stale use can
    // never be counted as a buffer read.
    let elem = buf.elems[idx].clone();
    drop(buf);
    if observe {
        st.place_facts.buffer_reads += 1;
    }
    Ok(elem)
}

/// Same validation, returning the current element's deep size for the
/// PLACE_SET precheck (the write path's old-value half).
fn validate_place_for_write(
    st: &mut LoopState,
    place: &crate::contract::ListPlaceV,
    observe: bool,
) -> Result<usize, crate::contract::TrapKind> {
    let fr = st
        .frames
        .iter()
        .find(|f| f.seq as u32 == place.frame)
        .ok_or(crate::contract::TrapKind::InvalidHandle)?;
    let list = fr
        .slots
        .get(place.slot as usize)
        .ok_or(crate::contract::TrapKind::InvalidHandle)?;
    let h = match list {
        Value::List(h) => h,
        _ => return Err(crate::contract::TrapKind::StalePlace),
    };
    let buf = h.rc.borrow();
    if buf.id != place.buf_id || buf.epoch != place.epoch {
        return Err(crate::contract::TrapKind::StalePlace);
    }
    let idx = place.index as usize;
    if idx >= buf.elems.len() || buf.elem_gens[idx] != place.elem_gen {
        return Err(crate::contract::TrapKind::StalePlace);
    }
    let mut visited = 0u64;
    let size = buf.elems[idx].deep_size(&mut visited);
    drop(buf);
    if observe {
        st.place_facts.buffer_reads += 1;
    }
    Ok(size)
}

/// Kill a source slot after its value transferred into a container/variant:
/// OWNED sources drop to their typed zero (deep-delta accounted); Copy
/// sources keep their value (copy-in).
/// PLAN-1355: defense in depth for the array length invariant. The
/// verifier rejects every size-changing instruction on an array-typed
/// slot; a buffer that nevertheless reached a structural op carrying the
/// fixed flag is an admission violation.
fn fixed_buffer_violation(value: &Value) -> Option<ExecOutcome> {
    match value {
        Value::List(h) if h.rc.borrow().fixed => Some(ExecOutcome::Infra(
            "array: size change on a fixed-length array (admission violation)".to_string(),
        )),
        _ => None,
    }
}

fn kill_value_slot(
    v: &dyn ModuleView,
    func_idx: u32,
    func: &MirFunction,
    st: &mut LoopState,
    slot: usize,
) {
    let ty = func.slots[slot].ty;
    if v.type_is_owned(func_idx, ty) {
        let zero = v.zero_of(func_idx, ty);
        owned_kill_slot(st, slot, zero);
    }
}

/// Field-path read: walks a record value by declaration indices, cloning
/// the addressed field out (rvalue copy). `None` = shape mismatch (an
/// admission violation — verification guarantees this never fires for an
/// admitted module).
fn field_get_val(base: &Value, path: &[u16]) -> Option<Value> {
    let mut cur = base;
    for (i, seg) in path.iter().enumerate() {
        let r = match cur {
            Value::Record(r) => r,
            _ => return None,
        };
        let f = r.fields.get(*seg as usize)?;
        cur = f;
        if i + 1 == path.len() {
            return Some(f.clone());
        }
    }
    None
}

/// Field-path write (structural rebuild, PLAN-820 §6): pure values are
/// immutable, so the addressed field is replaced by rebuilding every record
/// level along the path into fresh values. Recursion depth is bounded by
/// the verified path-length cap (64). `None` = shape mismatch (admission
/// violation for an admitted program).
fn record_set_val(root: &Value, path: &[u16], val: Value) -> Option<Value> {
    let r = match root {
        Value::Record(r) => r,
        _ => return None,
    };
    let seg = *path.first()? as usize;
    let mut fields = r.fields.clone();
    if path.len() == 1 {
        if seg >= fields.len() {
            return None;
        }
        fields[seg] = val;
    } else {
        let inner = fields.get(seg)?.clone();
        fields[seg] = record_set_val(&inner, &path[1..], val)?;
    }
    Some(Value::Record(std::rc::Rc::new(
        crate::contract::RecordValue { ty: r.ty, fields },
    )))
}

fn av_field_to_cval(
    ty: &ace_foreign_contract::resource::CFieldType,
    val: &Value,
) -> Result<crate::foreign_exec::CVal, ExecOutcome> {
    use crate::foreign_exec::CVal;
    use ace_foreign_contract::resource::CFieldType;
    match (ty, val) {
        (CFieldType::I8, Value::I8(n)) => Ok(CVal::I8(*n)),
        (CFieldType::U8, Value::U8(n)) => Ok(CVal::U8(*n)),
        (CFieldType::I16, Value::I32(n)) => Ok(CVal::I16(*n as i16)),
        (CFieldType::U16, Value::U32(n)) => Ok(CVal::U16(*n as u16)),
        (CFieldType::I32, Value::I32(n)) => Ok(CVal::I32(*n)),
        (CFieldType::U32, Value::U32(n)) => Ok(CVal::U32(*n)),
        (CFieldType::I64, Value::I64(n)) => Ok(CVal::I64(*n)),
        (CFieldType::U64 | CFieldType::RawPtr, Value::U64(n)) => Ok(CVal::U64(*n)),
        (CFieldType::CStr, Value::Str(h)) => {
            let text = std::str::from_utf8(h.bytes()).map_err(|_| {
                ExecOutcome::Infra("foreign.utf8: non-UTF8 string in CStr field".into())
            })?;
            Ok(CVal::CStr(text.to_string()))
        }
        (CFieldType::F32, Value::F32(f)) => Ok(CVal::F32(*f)),
        (CFieldType::F64, Value::F64(f)) => Ok(CVal::F64(*f)),
        (CFieldType::Bool, Value::Bool(b)) => Ok(CVal::Bool(*b)),
        (CFieldType::Char, Value::Char(c)) => Ok(CVal::Char(*c)),
        (CFieldType::CEnum { unsigned: false, .. }, Value::I32(n)) => Ok(CVal::I32(*n)),
        (CFieldType::CEnum { unsigned: true, .. }, Value::U32(n)) => Ok(CVal::U32(*n)),
        (CFieldType::Struct(sub), _) => av_record_to_cval(sub, val),
        (CFieldType::Array { elem, .. }, Value::List(h)) => {
            let b = h.rc.borrow();
            let mut items = Vec::with_capacity(b.elems.len());
            for el in &b.elems {
                items.push(av_field_to_cval(elem, el)?);
            }
            Ok(CVal::Array(items))
        }
        _ => Err(ExecOutcome::Infra(format!(
            "foreign.lane: expected {} field value, got {}",
            ty.spell(),
            val.type_name()
        ))),
    }
}

fn av_record_to_cval(
    def: &ace_foreign_contract::resource::CStructDef,
    val: &Value,
) -> Result<crate::foreign_exec::CVal, ExecOutcome> {
    let Value::Record(rec) = val else {
        return Err(ExecOutcome::Infra(format!(
            "foreign.lane: expected record `{}`, got {}",
            def.name,
            val.type_name()
        )));
    };
    if rec.fields.len() != def.fields.len() {
        return Err(ExecOutcome::Infra(format!(
            "foreign.lane: record `{}` has {} fields, expected {}",
            def.name,
            rec.fields.len(),
            def.fields.len()
        )));
    }
    let mut out = Vec::with_capacity(def.fields.len());
    for ((_, fty), fval) in def.fields.iter().zip(&rec.fields) {
        out.push(av_field_to_cval(fty, fval)?);
    }
    Ok(crate::foreign_exec::CVal::Struct(out))
}

fn av_pack_typed_slice(
    elem: &ace_foreign_contract::resource::SliceElem,
    role: ace_foreign_contract::resource::ViewRole,
    val: &Value,
    cstrs: &mut Vec<std::ffi::CString>,
) -> Result<(Vec<u8>, usize, usize), ExecOutcome> {
    use ace_foreign_contract::resource::{SliceElem, ViewRole};
    let Value::List(h) = val else {
        return Err(ExecOutcome::Infra(format!(
            "foreign.lane: expected List for typed slice, got {}",
            val.type_name()
        )));
    };
    let (elem_size, _) = elem
        .elem_layout()
        .map_err(|m| ExecOutcome::Infra(format!("foreign.layout: {m}")))?;
    let elem_size = elem_size as usize;
    let borrowed = h.rc.borrow();
    let len = borrowed.elems.len();
    let mut bytes = vec![0u8; len * elem_size];
    if role == ViewRole::Out {
        return Ok((bytes, len, elem_size));
    }
    for (idx, item) in borrowed.elems.iter().enumerate() {
        let off = idx * elem_size;
        let dst = &mut bytes[off..off + elem_size];
        match (elem, item) {
            (SliceElem::I8, Value::I8(n)) => dst[0] = *n as u8,
            (SliceElem::U8, Value::U8(n)) => dst[0] = *n,
            (SliceElem::I16, Value::I32(n)) => dst.copy_from_slice(&(*n as i16).to_le_bytes()),
            (SliceElem::U16, Value::U32(n)) => dst.copy_from_slice(&(*n as u16).to_le_bytes()),
            (SliceElem::I32, Value::I32(n)) => dst.copy_from_slice(&n.to_le_bytes()),
            (SliceElem::U32, Value::U32(n)) => dst.copy_from_slice(&n.to_le_bytes()),
            (SliceElem::I64, Value::I64(n)) => dst.copy_from_slice(&n.to_le_bytes()),
            (SliceElem::U64, Value::U64(n)) => dst.copy_from_slice(&n.to_le_bytes()),
            (SliceElem::F32, Value::F32(f)) => dst.copy_from_slice(&f.to_bits().to_le_bytes()),
            (SliceElem::F64, Value::F64(f)) => dst.copy_from_slice(&f.to_bits().to_le_bytes()),
            (SliceElem::Bool, Value::Bool(b)) => dst[0] = u8::from(*b),
            (SliceElem::Char, Value::Char(c)) => dst.copy_from_slice(&(*c as u32).to_le_bytes()),
            (SliceElem::Rec(def), _) => {
                let cv = av_record_to_cval(def, item)?;
                crate::foreign_exec::pack_c_struct_with_cstrs(def, &cv, dst, cstrs)
                    .map_err(|r| ExecOutcome::Infra(format!("{}: {}", r.code, r.message)))?;
            }
            (_, other) => {
                return Err(ExecOutcome::Infra(format!(
                    "foreign.lane: typed slice element mismatch, got {}",
                    other.type_name()
                )))
            }
        }
    }
    Ok((bytes, len, elem_size))
}

fn cval_to_av_value(
    v: &dyn ModuleView,
    func_idx: u32,
    mir_ty: u32,
    cval: &crate::foreign_exec::CVal,
    st: &mut LoopState,
) -> Result<Value, ExecOutcome> {
    use crate::foreign_exec::CVal;
    match cval {
        CVal::I8(n) => Ok(Value::I8(*n)),
        CVal::U8(n) => Ok(Value::U8(*n)),
        CVal::I16(n) => Ok(Value::I32(i32::from(*n))),
        CVal::U16(n) => Ok(Value::U32(u32::from(*n))),
        CVal::I32(n) => Ok(Value::I32(*n)),
        CVal::U32(n) => Ok(Value::U32(*n)),
        CVal::I64(n) => Ok(Value::I64(*n)),
        CVal::U64(n) => Ok(Value::U64(*n)),
        CVal::F32(f) => Ok(Value::F32(*f)),
        CVal::F64(f) => Ok(Value::F64(*f)),
        CVal::Bool(b) => Ok(Value::Bool(*b)),
        CVal::Char(c) => Ok(Value::Char(*c)),
        CVal::CStr(s) => Ok(Value::Str(st.arena.alloc(s.as_bytes()))),
        CVal::Struct(items) => {
            let field_tys: Vec<u32> = match v.mir_type_of(func_idx, mir_ty) {
                Some(MirType::Record(r) | MirType::RecordView(r)) => {
                    r.fields.iter().map(|fd| fd.ty).collect()
                }
                _ => {
                    return Err(ExecOutcome::Infra(format!(
                        "foreign.lane: MIR type {} is not a record for CStruct unpack",
                        mir_ty
                    )))
                }
            };
            if field_tys.len() != items.len() {
                return Err(ExecOutcome::Infra(format!(
                    "foreign.lane: record field count {} != unpacked count {}",
                    field_tys.len(),
                    items.len()
                )));
            }
            let mut fields = Vec::with_capacity(items.len());
            for (fty, item) in field_tys.into_iter().zip(items) {
                fields.push(cval_to_av_value(v, func_idx, fty, item, st)?);
            }
            Ok(Value::Record(std::rc::Rc::new(
                crate::contract::RecordValue { ty: mir_ty, fields },
            )))
        }
        CVal::Array(items) => {
            let elem_ty = match v.mir_type_of(func_idx, mir_ty) {
                Some(MirType::List(lref)) => lref.elem,
                _ => {
                    return Err(ExecOutcome::Infra(format!(
                        "foreign.lane: MIR type {} is not a list for C array unpack",
                        mir_ty
                    )))
                }
            };
            let mut elems = Vec::with_capacity(items.len());
            for item in items {
                elems.push(cval_to_av_value(v, func_idx, elem_ty, item, st)?);
            }
            let cap = elems.len();
            let handle = st.arena.try_alloc_list(elems, cap).map_err(|attempt| {
                ExecOutcome::Infra(format!(
                    "fault-injected at owned allocation attempt #{attempt}"
                ))
            })?;
            Ok(Value::List(handle))
        }
    }
}

fn has_invoke_handler(v: &dyn ModuleView, st: &LoopState) -> bool {
    st.frames.iter().rev().any(|frame| {
        v.fn_at(frame.func)
            .and_then(|function| function.blocks.get(frame.block as usize))
            .is_some_and(|block| {
                frame.ip == block.instrs.len() && matches!(block.term, Terminator::Invoke { .. })
            })
    })
}

/// Resolve the language-error write-back pairs for a wrapper-returning
/// callee. Lowering names each `t_MutRet` write-back field `wb_p<index>`
/// with the zero-based signature/actual position; only those fields are
/// propagated, never read-only views or ordinary by-value record params.
fn callee_mut_writebacks(
    v: &dyn ModuleView,
    callee_idx: u32,
    callee: &MirFunction,
    args: &[u32],
) -> Vec<(u32, u32)> {
    let Some(MirType::Fn(sig)) = v.mir_type_of(callee_idx, callee.sig) else {
        return Vec::new();
    };
    let Some(MirType::Record(wrapper)) = v.mir_type_of(callee_idx, sig.result) else {
        return Vec::new();
    };
    if !wrapper.name.starts_with("t_MutRet_") {
        return Vec::new();
    }
    let param_slots = callee.param_slots();
    wrapper
        .fields
        .iter()
        .filter_map(|field| {
            let pi = field.name.strip_prefix("wb_p")?.parse::<usize>().ok()?;
            Some((*param_slots.get(pi)?, *args.get(pi)?))
        })
        .collect()
}

/// Deliver a language error to the nearest suspended invoke, keeping the
/// caller activation and its locals alive. Infrastructure and resource exits
/// never call this path.
fn unwind_to_invoke(
    v: &dyn ModuleView,
    st: &mut LoopState,
    limits: &ExecLimits,
    message: &str,
    origin: crate::contract::LanguageErrorOrigin,
    from_instruction: bool,
) -> Result<bool, ExecOutcome> {
    let upper = st.frames.len() - usize::from(!from_instruction);
    let lower = st.foreign_callback.map_or(0, |(depth, _)| depth);
    let Some((depth, target, destination, result_type, result_slot)) = st.frames[..upper]
        .iter()
        .enumerate()
        .skip(lower)
        .rev()
        .find_map(|(depth, frame)| {
            let function = v.fn_at(frame.func)?;
            let block = function.blocks.get(frame.block as usize)?;
            if frame.ip != block.instrs.len() {
                return None;
            }
            let Terminator::Invoke {
                unwind, message, ..
            } = block.term
            else {
                return None;
            };
            let result = block.invoke_result_slot().expect("invoke shape verified");
            Some((
                depth,
                unwind,
                message,
                function.slots[result as usize].ty,
                result,
            ))
        })
    else {
        return Ok(false);
    };

    while st.frames.len() > depth + 1 {
        let mut frame = st.frames.pop().expect("callee frame present");
        let mut visited = 0;
        let bytes = frame_slots_bytes(&frame.slots, &mut visited);
        st.steps += visited;
        st.slot_bytes = st.slot_bytes.saturating_sub(bytes);
        // Extract each mut-record parameter before the sweep, then install it
        // in the caller's actual-argument slot BEFORE releasing the rest of
        // this frame. The caller owns the value by the time any remaining
        // local is swept.
        let mut writebacks = Vec::with_capacity(frame.mut_writebacks.len());
        for (callee_slot, caller_slot) in frame.mut_writebacks.drain(..) {
            let idx = callee_slot as usize;
            let value = std::mem::replace(&mut frame.slots[idx], Value::I32(0));
            if st.lifecycle_on {
                if let Some((kind, id, key)) = owned_identity(&value) {
                    st.trace.lifecycle.push_disown(
                        kind,
                        id,
                        key,
                        crate::lifecycle::DisownVia::MovedOut,
                        frame.seq,
                        callee_slot,
                        frame.gens[idx],
                    );
                }
            }
            writebacks.push((caller_slot, value));
        }
        let mut pending = writebacks.into_iter();
        while let Some((caller_slot, value)) = pending.next() {
            if let Err(outcome) = commit_slot_write(st, caller_slot as usize, value, limits) {
                // A resource/fault rejection happens before the caller slot
                // takes the value. Still finish this frame's cleanup and the
                // not-yet-committed write-backs before propagating the
                // terminal outcome; never leave a popped frame's owners live.
                release_frame_owned_lifo(st, &mut frame);
                if st.lifecycle_on {
                    st.trace.lifecycle.push_frame_leave(frame.seq, true);
                }
                for (_, pending_value) in pending {
                    drop_owned_reverse(st, pending_value);
                }
                return Err(outcome);
            }
        }
        release_frame_owned_lifo(st, &mut frame);
        if st.lifecycle_on {
            st.trace.lifecycle.push_frame_leave(frame.seq, true);
        }
    }

    let caller = st.frames.last().expect("handler frame present").func;
    let zero = v.zero_of(caller, result_type);
    owned_kill_slot(st, result_slot as usize, zero);
    write_language_error(st, limits, message, origin, destination as usize, target)?;
    Ok(true)
}

fn write_language_error(
    st: &mut LoopState,
    limits: &ExecLimits,
    message: &str,
    origin: crate::contract::LanguageErrorOrigin,
    destination: usize,
    target: u32,
) -> Result<(), ExecOutcome> {
    owned_alloc_precheck(
        st,
        std::mem::size_of::<Value>() + message.len(),
        destination,
        limits,
    )?;
    st.steps += message.len() as u64;
    let mut owned = st.arena.try_alloc(message.as_bytes()).map_err(|attempt| {
        ExecOutcome::Infra(format!(
            "fault-injected at owned allocation attempt #{attempt}"
        ))
    })?;
    owned.set_error_origin(origin);
    commit_slot_write(st, destination, Value::Str(owned), limits)?;
    st.trace.handled_language_errors += 1;
    st.trace.last_language_error = Some(origin);
    let frame = st.frames.last_mut().expect("handler frame present");
    frame.block = target;
    frame.ip = 0;
    Ok(())
}

fn dispatch_list_index_error(
    v: &dyn ModuleView,
    st: &mut LoopState,
    limits: &ExecLimits,
    outcome: ExecOutcome,
    index: &Value,
) -> Option<ExecOutcome> {
    use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
    let ExecOutcome::Trap { span, .. } = outcome else {
        return Some(outcome);
    };
    let Some(index) = index.as_i32() else {
        return Some(outcome);
    };
    let message = format!("IndexError: index {index} out of range");
    let origin = LanguageErrorOrigin {
        kind: LanguageErrorKind::ListIndex,
        span,
    };
    match unwind_to_invoke(v, st, limits, &message, origin, true) {
        Ok(true) => None,
        Ok(false) => Some(outcome),
        Err(outcome) => Some(outcome),
    }
}

fn unwind_object_missing_or_trap<V: ModuleView>(
    v: &V,
    st: &mut LoopState,
    limits: &ExecLimits,
    span: Option<crate::contract::SpanInfo>,
) -> Option<ExecOutcome> {
    use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
    let origin = LanguageErrorOrigin {
        kind: LanguageErrorKind::Explicit,
        span,
    };
    match unwind_to_invoke(v, st, limits, "KeyError: missing object field", origin, true) {
        Ok(true) => None,
        Ok(false) => Some(ExecOutcome::Trap {
            kind: crate::contract::TrapKind::ObjectMissing,
            span,
        }),
        Err(outcome) => Some(outcome),
    }
}

fn dispatch<V: ModuleView>(
    v: &V,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
    st: &mut LoopState,
    budget: Option<u64>,
    stop_before_call: bool,
) -> Option<ExecOutcome> {
    dispatch_with_host(
        v,
        limits,
        cancel,
        args,
        st,
        budget,
        stop_before_call,
        None,
        None,
        None,
    )
}

fn run_foreign_callback<V: ModuleView>(
    v: &V,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
    closure: crate::contract::ClosureRefV,
    args: [i32; 2],
) -> Result<i32, ExecOutcome> {
    if CancelCheck::poll(cancel) {
        return Err(ExecOutcome::Cancelled);
    }
    if started.elapsed() > limits.wall {
        return Err(ExecOutcome::Resource {
            kind: ResourceKind::ExecutionWall,
            message: "foreign callback exceeded wall budget".into(),
        });
    }
    let callee = v.fn_at(closure.func).expect("verified closure callee");
    if st.frames.len() >= limits.max_frames {
        return Err(ExecOutcome::Resource {
            kind: ResourceKind::Frames,
            message: format!("guest frames exceeded {}", limits.max_frames),
        });
    }
    let slots_exhausted = || ExecOutcome::Resource {
        kind: ResourceKind::SlotBytes,
        message: format!(
            "foreign callback frame exceeds {} slot bytes",
            limits.max_slot_bytes
        ),
    };
    if st.slot_bytes + callee.slots.len() * crate::contract::SLOT_CELL_BYTES > limits.max_slot_bytes
    {
        return Err(slots_exhausted());
    }
    let (mut slots, allocation) = crate::frame_allocation::reserve_slots(callee.slots.len())
        .map_err(|()| slots_exhausted())?;
    let mut args = args.into_iter();
    for slot in &callee.slots {
        slots.push(if slot.kind == crate::mir::SlotKind::Param {
            Value::I32(args.next().expect("verified callback arity"))
        } else {
            v.zero_of(closure.func, slot.ty)
        });
    }
    let mut visited = 0;
    let bytes = frame_slots_bytes(&slots, &mut visited);
    st.steps += visited;
    if st.slot_bytes.saturating_add(bytes) > limits.max_slot_bytes {
        return Err(slots_exhausted());
    }
    st.slot_bytes += bytes;
    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
    st.frame_seq += 1;
    if st.lifecycle_on {
        st.trace.lifecycle.push_frame_enter(st.frame_seq);
    }
    st.foreign_callback = Some((st.frames.len(), started));
    st.frames.push(Frame {
        func: closure.func,
        block: callee.entry,
        ip: 0,
        slots,
        gens: vec![0; callee.slots.len()],
        seq: st.frame_seq,
        _allocation: allocation,
        ret_dst: None,
        closure_env: Some(closure.env),
        mut_writebacks: Vec::new(),
    });
    let outcome = dispatch(v, limits, cancel, &[], st, None, false);
    st.foreign_callback = None;
    match outcome {
        Some(ExecOutcome::Success {
            value: Value::I32(value),
            ..
        }) => Ok(value),
        Some(ExecOutcome::Success { .. }) | None => Err(ExecOutcome::Infra(
            "foreign.callback: callback did not return its verified I32 result".into(),
        )),
        Some(failure) => Err(failure),
    }
}

fn extract_send_env_fields(
    st: &LoopState,
    closure: crate::contract::ClosureRefV,
) -> Option<Vec<crate::callback_bridge::SendVal>> {
    use crate::callback_bridge::SendVal;
    let entry = st.closure_envs.get(&closure.env)?;
    if !entry.borrows.is_empty() {
        return None;
    }
    let env = entry.env.borrow();
    let mut out = Vec::with_capacity(env.field_count());
    for i in 0..env.field_count() {
        let val = env.field(i)?;
        let sv = match val {
            Value::I32(v) => SendVal::I32(*v),
            Value::U32(v) => SendVal::U32(*v),
            Value::I64(v) => SendVal::I64(*v),
            Value::U64(v) => SendVal::U64(*v),
            Value::F32(v) => SendVal::F32(*v),
            Value::F64(v) => SendVal::F64(*v),
            Value::Bool(b) => SendVal::Bool(*b),
            Value::Char(c) => SendVal::Char(*c),
            Value::Str(h) => {
                let s = std::str::from_utf8(h.bytes()).ok()?;
                SendVal::Str(s.to_string())
            }
            Value::List(h) => {
                let b = h.rc.borrow();
                let mut raw = Vec::with_capacity(b.elems.len());
                for el in &b.elems {
                    match el {
                        Value::U8(byte) => raw.push(*byte),
                        _ => return None,
                    }
                }
                SendVal::Bytes(raw)
            }
            _ => return None,
        };
        out.push(sv);
    }
    Some(out)
}

fn materialize_bridged_arg(
    st: &mut LoopState,
    v: &dyn ModuleView,
    func_idx: u32,
    param_ty: u32,
    arg: &crate::callback_bridge::BridgedArg,
) -> Result<Value, (String, String)> {
    use crate::callback_bridge::BridgedArg;
    Ok(match arg {
        BridgedArg::I32(x) => Value::I32(*x),
        BridgedArg::U32(x) => Value::U32(*x),
        BridgedArg::I64(x) | BridgedArg::RawPtr(x) => Value::I64(*x),
        BridgedArg::U64(x) => Value::U64(*x),
        BridgedArg::F32(x) => Value::F32(*x),
        BridgedArg::F64(x) => Value::F64(*x),
        BridgedArg::Bool(x) => Value::Bool(*x),
        BridgedArg::Char(raw) => Value::Char(char::from_u32(*raw).ok_or_else(|| {
            (
                "foreign.char".into(),
                format!("invalid unicode scalar 0x{raw:X}"),
            )
        })?),
        BridgedArg::ViewText(bytes) => {
            let handle = st.arena.try_alloc(bytes).map_err(|attempt| {
                (
                    "foreign.callback-alloc".into(),
                    format!("fault-injected at owned allocation attempt #{attempt}"),
                )
            })?;
            if matches!(v.mir_type_of(func_idx, param_ty), Some(MirType::StrView)) {
                let end = crate::owned_text::scalar_len(bytes) as u32;
                Value::StrView(crate::contract::StrView {
                    src: crate::contract::StrViewSrc::Share(handle),
                    start: 0,
                    end,
                })
            } else {
                Value::Str(handle)
            }
        }
        BridgedArg::ViewBytes(bytes) => {
            let elems: Vec<Value> = bytes.iter().copied().map(Value::U8).collect();
            let cap = elems.len();
            let h = st.arena.try_alloc_list(elems, cap).map_err(|attempt| {
                (
                    "foreign.callback-alloc".into(),
                    format!("fault-injected at list allocation attempt #{attempt}"),
                )
            })?;
            Value::List(h)
        }
    })
}

fn run_general_foreign_callback<V: ModuleView>(
    v: &V,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
    closure: crate::contract::ClosureRefV,
    sig: &ace_foreign_contract::resource::CallbackSig,
    bridged_args: &[crate::callback_bridge::BridgedArg],
) -> Result<crate::callback_bridge::Win64RawRet, (String, String)> {
    use crate::callback_bridge::{encode_value_ret, outcome_to_err};
    if CancelCheck::poll(cancel) {
        return Err(("foreign.cancelled".into(), "callback cancelled".into()));
    }
    if started.elapsed() > limits.wall {
        return Err((
            "foreign.wall".into(),
            "foreign callback exceeded wall budget".into(),
        ));
    }
    if !closure_ref_valid(st, closure) || !closure_borrows_valid(st, closure) {
        return Err((
            "foreign.callback-expired".into(),
            "callback closure environment is no longer valid".into(),
        ));
    }
    let callee = v.fn_at(closure.func).ok_or_else(|| {
        (
            "foreign.callback".into(),
            format!("missing closure callee func #{}", closure.func),
        )
    })?;
    if st.frames.len() >= limits.max_frames {
        return Err((
            "foreign.frames".into(),
            format!("guest frames exceeded {}", limits.max_frames),
        ));
    }
    let prospective = callee.slots.len() * crate::contract::SLOT_CELL_BYTES;
    if st.slot_bytes + prospective > limits.max_slot_bytes {
        return Err((
            "foreign.slot-bytes".into(),
            format!(
                "foreign callback frame exceeds {} slot bytes",
                limits.max_slot_bytes
            ),
        ));
    }
    let (mut slots, allocation) = crate::frame_allocation::reserve_slots(callee.slots.len())
        .map_err(|()| {
            (
                "foreign.slot-bytes".into(),
                "foreign callback frame slot allocation failed".into(),
            )
        })?;
    let pslots = mir_param_slots(callee);
    if pslots.len() != bridged_args.len() {
        return Err((
            "foreign.callback-arity".into(),
            format!(
                "callback expected {} params, got {}",
                pslots.len(),
                bridged_args.len()
            ),
        ));
    }
    let mut param_vals = Vec::with_capacity(bridged_args.len());
    for (pidx, barg) in pslots.iter().zip(bridged_args.iter()) {
        let pty = callee.slots[*pidx as usize].ty;
        param_vals.push(materialize_bridged_arg(st, v, closure.func, pty, barg)?);
    }
    let mut arg_iter = param_vals.into_iter();
    for slot in &callee.slots {
        slots.push(if slot.kind == crate::mir::SlotKind::Param {
            arg_iter.next().expect("verified callback arity")
        } else {
            v.zero_of(closure.func, slot.ty)
        });
    }
    let mut visited = 0;
    let bytes = frame_slots_bytes(&slots, &mut visited);
    st.steps += visited;
    if st.slot_bytes.saturating_add(bytes) > limits.max_slot_bytes {
        return Err((
            "foreign.slot-bytes".into(),
            "foreign callback filled frame exceeds slot bytes".into(),
        ));
    }
    st.slot_bytes += bytes;
    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
    st.frame_seq += 1;
    if st.lifecycle_on {
        st.trace.lifecycle.push_frame_enter(st.frame_seq);
    }
    let frame_base = st.frames.len();
    let slot_bytes_base = st.slot_bytes;
    let prev_cb = st.foreign_callback.replace((frame_base, started));
    st.frames.push(Frame {
        func: closure.func,
        block: callee.entry,
        ip: 0,
        slots,
        gens: vec![0; callee.slots.len()],
        seq: st.frame_seq,
        _allocation: allocation,
        ret_dst: None,
        closure_env: Some(closure.env),
        mut_writebacks: Vec::new(),
    });
    let outcome = dispatch(v, limits, cancel, &[], st, None, false);
    while st.frames.len() > frame_base {
        let mut popped = st.frames.pop().expect("frame present");
        release_frame_owned_lifo(st, &mut popped);
    }
    st.slot_bytes = st.slot_bytes.min(slot_bytes_base);
    st.foreign_callback = prev_cb;
    match outcome {
        Some(ExecOutcome::Success { value, .. }) => encode_value_ret(&sig.ret, &value),
        Some(failure) => Err(outcome_to_err(failure)),
        None => Err((
            "foreign.callback".into(),
            "callback suspended unexpectedly".into(),
        )),
    }
}

fn run_storable_snapshot_callback(
    snap: &crate::callback_bridge::SendClosureSnapshot,
    sig: &ace_foreign_contract::resource::CallbackSig,
    bridged_args: &[crate::callback_bridge::BridgedArg],
) -> Result<crate::callback_bridge::Win64RawRet, (String, String)> {
    use crate::callback_bridge::SendVal;
    let mut fresh_st = LoopState::default();
    let mut fields = Vec::with_capacity(snap.env_fields.len());
    for f in &snap.env_fields {
        let v = match f {
            SendVal::I32(x) => Value::I32(*x),
            SendVal::U32(x) => Value::U32(*x),
            SendVal::I64(x) => Value::I64(*x),
            SendVal::U64(x) => Value::U64(*x),
            SendVal::F32(x) => Value::F32(*x),
            SendVal::F64(x) => Value::F64(*x),
            SendVal::Bool(x) => Value::Bool(*x),
            SendVal::Char(x) => Value::Char(*x),
            SendVal::Str(s) => Value::Str(fresh_st.arena.alloc(s.as_bytes())),
            SendVal::Bytes(b) => {
                let elems: Vec<Value> = b.iter().copied().map(Value::U8).collect();
                let cap = elems.len();
                let h = fresh_st.arena.try_alloc_list(elems, cap).map_err(|_| {
                    (
                        "foreign.callback-alloc".into(),
                        "snapshot bytes allocation failed".into(),
                    )
                })?;
                Value::List(h)
            }
        };
        fields.push(v);
    }
    let env_rc = std::rc::Rc::new(std::cell::RefCell::new(
        crate::closures::ClosureEnv::from_fields(fields),
    ));
    let handle = 1u64;
    let callee_fn = snap.module.funcs.get(snap.func as usize).ok_or_else(|| {
        (
            "foreign.callback".into(),
            "storable snapshot callee function missing".into(),
        )
    })?;
    let sig_idx = callee_fn.sig;
    fresh_st.closure_envs.insert(
        handle,
        ClosureEntry {
            env: env_rc,
            func: snap.func,
            sig: sig_idx,
            borrows: Vec::new(),
        },
    );
    let cref = crate::contract::ClosureRefV {
        func: snap.func,
        sig: sig_idx,
        env: handle,
        gen: handle,
    };
    let view = MergedView(&snap.module);
    let started = Instant::now();
    run_general_foreign_callback(
        &view,
        &mut fresh_st,
        &snap.limits,
        &snap.cancel,
        started,
        cref,
        sig,
        bridged_args,
    )
}

struct LiveGeneralCbCtx<'a, V: ModuleView> {
    v: &'a V,
    st: &'a mut LoopState,
    limits: &'a ExecLimits,
    cancel: &'a CancelFlag,
    started: Instant,
}

fn live_general_cb_trampoline<V: ModuleView>(
    ctx: *mut (),
    cref: crate::contract::ClosureRefV,
    sig: &ace_foreign_contract::resource::CallbackSig,
    args: &[crate::callback_bridge::BridgedArg],
) -> Result<crate::callback_bridge::Win64RawRet, (String, String)> {
    let live = unsafe { &mut *ctx.cast::<LiveGeneralCbCtx<'_, V>>() };
    run_general_foreign_callback(
        live.v,
        live.st,
        live.limits,
        live.cancel,
        live.started,
        cref,
        sig,
        args,
    )
}

fn foreign_error(error: crate::foreign_exec::ForeignExecError) -> ExecOutcome {
    use crate::foreign_exec::ForeignExecError;

    match error {
        ForeignExecError::Reject(reject) => {
            ExecOutcome::Infra(format!("{}: {}", reject.code, reject.message))
        }
        ForeignExecError::Panic(message) => ExecOutcome::Infra(format!(
            "foreign.panic: provider panic contained at the boundary: {message}"
        )),
        ForeignExecError::Cancelled => ExecOutcome::Cancelled,
        ForeignExecError::Wall => ExecOutcome::Resource {
            kind: ResourceKind::ExecutionWall,
            message: "foreign completion exceeded wall budget".into(),
        },
    }
}

fn dispatch_with_host<V: ModuleView>(
    v: &V,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    args: &[Value],
    st: &mut LoopState,
    budget: Option<u64>,
    stop_before_call: bool,
    mut host: Option<&mut dyn crate::host::ConsoleHost>,
    mut platform: Option<(
        &mut crate::platform_io::PlatformResourceLedger,
        &mut dyn crate::platform_io::PlatformIoBackend,
    )>,
    mut foreign: Option<&mut crate::foreign_exec::ForeignStubTable>,
) -> Option<ExecOutcome> {
    let in_callback = st.foreign_callback.is_some();
    if crate::host::inside_provider() && !in_callback {
        return Some(ExecOutcome::Infra(
            "host.reentry: guest execution from a host call is forbidden".into(),
        ));
    }
    let needs_console = v.host_imports().iter().any(|h| {
        !crate::platform_io::is_platform_symbol(&h.symbol)
            && !crate::config_document::is_config_symbol(&h.symbol)
            // PLAN-108：http import 无 console 语义（同 720 行门；缺席在
            // HttpCall 执行点具名 fail-closed）。
            && !crate::http_client::is_http_symbol(&h.symbol)
            // PLAN-117（round-45 ②）：json 原语同律（本域 PlatformCall
            // 分流；进程内执行无外部 provider 语义）。
            && !crate::json_value::is_json_symbol(&h.symbol)
            && h.symbol != crate::widget_identity::SYMBOL
            && h.symbol != crate::math_value::SYMBOL
            && !crate::widget_host::is_widget_host_symbol(&h.symbol)
            // PLAN-984 B-EDIT: widget runtime sessions with an attached
            // WidgetHostProvider route `auto.console.*` (`print(...)`) directly
            // to host stdio when no separate ConsoleHost is mounted.
            && !(st.widget_host.is_some() && h.symbol.starts_with("auto.console."))
            // PLAN-1150：Shell 宿主内建同律（本域 PlatformCall 分流）；
            // `shell_run` 的流要写进 console，所以它算 console import。
            && !(crate::shell_host::is_shell_symbol(&h.symbol)
                && h.symbol != crate::shell_host::RUN)
        });
    let needs_platform = v.host_imports().iter().any(|h| {
        crate::platform_io::is_platform_symbol(&h.symbol)
            && !h.symbol.starts_with("auto.platform.view.")
    });
    let needs_view = v
        .host_imports()
        .iter()
        .any(|h| h.symbol.starts_with("auto.platform.view."));
    let needs_config = v
        .host_imports()
        .iter()
        .any(|h| crate::config_document::is_config_symbol(&h.symbol));
    if !in_callback && needs_config && !crate::config_document::session_is_open() {
        return Some(ExecOutcome::Infra(
            "host.unauthorized: explicit configuration document session required".into(),
        ));
    }
    if !in_callback && needs_console && host.is_none() {
        return Some(ExecOutcome::Infra(
            "host.unauthorized: no console provider".into(),
        ));
    }
    if !in_callback && needs_platform && platform.is_none() {
        return Some(ExecOutcome::Infra(
            "host.unauthorized: no platform provider".into(),
        ));
    }
    if !in_callback && needs_view && foreign.is_none() {
        return Some(ExecOutcome::Infra(
            "host.unauthorized: no foreign view table".into(),
        ));
    }
    let started = st
        .foreign_callback
        .map_or_else(Instant::now, |(_, started)| started);
    // B2-C04: the step budget is PER SEGMENT (this dispatch call's own
    // budget — `resume(.., Some(n))` grants n MORE steps); the cumulative
    // hard fuel (`limits.max_steps`) below still spans the whole chain.
    let seg_start = st.steps;
    let entry_slot = v.entry();
    if st.frames.is_empty() {
        let entry_fn = match v.fn_at(entry_slot) {
            Some(f) => f,
            None => {
                return Some(ExecOutcome::Infra(format!(
                    "entry function #{} missing",
                    entry_slot
                )))
            }
        };
        let reference_params;
        let params = if let Some(params) = v.param_slots(entry_slot) {
            st.trace.loaded_param_map_queries += 1;
            params
        } else {
            reference_params = entry_fn.param_slots();
            st.trace.reference_param_map_copies += 1;
            &reference_params
        };
        if params.len() != args.len() {
            return Some(ExecOutcome::Infra(format!(
                "entry expects {} args, driver passed {}",
                params.len(),
                args.len()
            )));
        }
        // Entry-argument admission against the VERIFIED signature
        // (F798-R6-02): each Value must match its param slot's scalar shape
        // — a Bool handed to an i32 slot (or any cross-kind pair, an
        // Fn/Record-typed slot, or a record value at the entry boundary) is
        // an admission violation, never a silently executing coercion.
        for (i, arg) in args.iter().enumerate() {
            let slot_ty = entry_fn.slots[params[i] as usize].ty;
            use crate::mir::ScalarShape;
            let ok = match v.scalar_shape_of(entry_slot, slot_ty) {
                Some(ScalarShape::I32) => matches!(arg, Value::I32(_)),
                Some(ScalarShape::Bool) => matches!(arg, Value::Bool(_)),
                Some(ScalarShape::I64) => matches!(arg, Value::I64(_)),
                Some(ScalarShape::U64) => matches!(arg, Value::U64(_)),
                Some(ScalarShape::F32) => matches!(arg, Value::F32(_)),
                Some(ScalarShape::F64) => matches!(arg, Value::F64(_)),
                // PLAN-961: narrow-integer entry params admit exact-kind
                // values (same admission discipline as the wide scalars).
                Some(ScalarShape::I8) => matches!(arg, Value::I8(_)),
                Some(ScalarShape::U8) => matches!(arg, Value::U8(_)),
                Some(ScalarShape::U32) => matches!(arg, Value::U32(_)),
                // PLAN-821: char entry params admit char values (the
                // owned entry contract, contract-decision §6).
                None => match (v.mir_type_of(entry_slot, slot_ty), arg) {
                    // PLAN-821: char entry params admit char values.
                    (Some(crate::mir::MirType::Char), Value::Char(_)) => true,
                    // PLAN-982（983 文本面）：**只**在模块声明受检文本入口能力时，
                    // 借用 `StrView` 形参接受 `Value::StrView`（请求内借用）。
                    (Some(crate::mir::MirType::StrView), Value::StrView(_)) => {
                        v.has_text_entry_capability()
                    }
                    _ => false,
                },
            };
            if !ok {
                return Some(ExecOutcome::Infra(format!(
                    "entry argument #{} has kind {}, param slot type {} — admission violation",
                    i,
                    arg.type_name(),
                    slot_ty
                )));
            }
        }
        // Root-frame budgets BEFORE allocation (F798-R3-04): a zero frame or
        // slot budget must reject a program that genuinely uses slots,
        // instead of executing it and reporting peak 0.
        if limits.max_frames < 1 {
            return Some(ExecOutcome::Resource {
                kind: ResourceKind::Frames,
                message: format!(
                    "guest frames budget {} cannot hold the root frame",
                    limits.max_frames
                ),
            });
        }
        // Root frame. PLAN-827 R6: a shallow pre-gate so a budget refusal
        // PRECEDES the reserve attempt (fault-probe observable), then the
        // slot storage goes through the fallible fault-injectable reserve
        // (attempt accounting + ownership lease); PLAN-820 §6 keeps the
        // authoritative deep filled-frame budget below.
        if entry_fn.slots.len() * crate::contract::SLOT_CELL_BYTES > limits.max_slot_bytes {
            return Some(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: format!(
                    "root frame slot data would reach {} bytes, above budget {}",
                    entry_fn.slots.len() * crate::contract::SLOT_CELL_BYTES,
                    limits.max_slot_bytes
                ),
            });
        }
        let (slots, allocation) = match crate::frame_allocation::reserve_slots(entry_fn.slots.len())
        {
            Ok(v) => v,
            Err(()) => {
                return Some(ExecOutcome::Resource {
                    kind: ResourceKind::SlotBytes,
                    message: "root frame slot allocation failed".into(),
                })
            }
        };
        st.frame_seq += 1;
        let mut frame = Frame {
            func: entry_slot,
            block: entry_fn.entry,
            ip: 0,
            slots,
            gens: vec![0; entry_fn.slots.len()],
            seq: st.frame_seq,
            _allocation: allocation,
            ret_dst: None,
            closure_env: None,
            mut_writebacks: Vec::new(),
        };
        let mut arg_iter = args.iter().cloned();
        for s in &entry_fn.slots {
            frame.slots.push(if s.kind == crate::mir::SlotKind::Param {
                arg_iter.next().expect("count checked above")
            } else {
                v.zero_of(entry_slot, s.ty)
            });
        }
        // Deep live-data budget on the FILLED frame before it commits
        // (PLAN-820 §6: slots + aggregates share the one 8 MiB line).
        let mut visited = 0u64;
        let root_slot_bytes = frame_slots_bytes(&frame.slots, &mut visited);
        st.steps += visited;
        if st.slot_bytes.saturating_add(root_slot_bytes) > limits.max_slot_bytes {
            return Some(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: format!(
                    "root frame live slot data {} bytes exceeds budget {}",
                    root_slot_bytes, limits.max_slot_bytes
                ),
            });
        }
        st.slot_bytes += root_slot_bytes;
        // The peak lives ON the trace: every exit (success, trap, resource,
        // cancel) carries the real high-water (F798-R3-04).
        st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
        st.frames.push(frame);
        st.trace.root_frame_commits += 1;
        // PLAN-919: the root activation is the first lifecycle event.
        if st.lifecycle_on {
            st.trace.lifecycle.push_frame_enter(st.frame_seq);
        }
    }

    loop {
        if let Some(budget) = budget {
            if st.steps - seg_start >= budget {
                return None;
            }
        }

        // PLAN-820 fuel: every interpreter iteration charges one step
        // (restored by PLAN-1026 review F-2 — its accidental removal
        // froze scalar step/wall/cancel accounting for ALL profiles).
        st.steps += 1;
        if st.steps > limits.max_steps {
            return Some(ExecOutcome::Resource {
                kind: ResourceKind::InstrSteps,
                message: format!("execution exceeded {} instruction steps", limits.max_steps),
            });
        }
        // PLAN-919: a full lifecycle log is a NAMED refusal at the next
        // step boundary — never a silently truncated event stream.
        if st.lifecycle_on && st.trace.lifecycle.overflowed() {
            return Some(ExecOutcome::Resource {
                kind: ResourceKind::LifecycleEvents,
                message: format!(
                    "lifecycle observation exceeded {} events",
                    crate::lifecycle::MAX_EVENTS
                ),
            });
        }
        // Poll at ≥INTERVAL steps since the LAST poll (data-profile writes
        // charge fuel in batches — a plain modulo can skip the boundary;
        // unit-increment programs poll at exactly the same steps as the
        // historic modulo cadence).
        if st.steps - st.last_poll >= CANCEL_CHECK_INTERVAL {
            st.last_poll = st.steps;
            if CancelCheck::poll(cancel) {
                return Some(ExecOutcome::Cancelled);
            }
            if started.elapsed() > limits.wall {
                return Some(ExecOutcome::Resource {
                    kind: ResourceKind::ExecutionWall,
                    message: "execution exceeded wall budget".to_string(),
                });
            }
        }
        // Copy the frame cursor, then re-borrow only for writes: the call
        // arm needs to push/pop `st.frames` while the current frame is read.
        let (func_idx, block_idx, ip) = {
            let fr = match st.frames.last() {
                Some(f) => f,
                None => return Some(ExecOutcome::Infra("frame stack empty".to_string())),
            };
            (fr.func, fr.block, fr.ip)
        };
        let func = match v.fn_at(func_idx) {
            Some(f) => f,
            None => {
                return Some(ExecOutcome::Infra(format!(
                    "frame func #{} missing",
                    func_idx
                )))
            }
        };
        let block = match func.blocks.get(block_idx as usize) {
            Some(b) => b,
            None => {
                return Some(ExecOutcome::Infra(format!(
                    "frame block #{} missing",
                    block_idx
                )))
            }
        };
        if ip < block.instrs.len() {
            let instr = &block.instrs[ip];
            if in_callback
                && (is_scheduler_instruction(instr)
                    || matches!(
                        instr,
                        MirInstr::HostCall { .. } | MirInstr::ForeignCall { .. }
                    ))
            {
                return Some(ExecOutcome::Infra(
                    "foreign.callback: host calls and scheduling are forbidden during a synchronous callback".into(),
                ));
            }
            // PLAN-866 safety point: park the chain right BEFORE the next
            // guest call dispatch (direct or closure) — the frozen "one
            // completed call" boundary. Step-neutral by construction:
            // this iteration's step is rolled back and the re-entry
            // (plain or swapped resolution) re-fetches the same call.
            if stop_before_call
                && (matches!(instr, MirInstr::Call { .. })
                    || matches!(instr, MirInstr::CallClosure { .. }))
            {
                st.steps -= 1;
                return None;
            }
            {
                let fr = st.frames.last_mut().expect("frame present");
                fr.ip += 1;
            }
            let (loaded, flat) = match v.logical_pc(func_idx, block_idx, ip) {
                Some(parts) => parts,
                None => {
                    return Some(ExecOutcome::Infra(format!(
                        "logical PC missing for func #{func_idx} block #{block_idx} ip {ip}"
                    )))
                }
            };
            if loaded {
                st.trace.loaded_pc_lookups += 1;
            } else {
                st.trace.reference_pc_lookups += 1;
            }
            match instr {
                MirInstr::HttpCall { dst, host, args } => {
                    // PLAN-108（T-03c M3）：provider 缺席=具名 fail-closed（M1）；
                    // job 式 provider：首过 start+挂起（帧保留、ip 回退、会话
                    // 续跑），续跑 poll 命中即写 dst 继续——挂起期间同会话其它
                    // 派发照常提交（提交在 handler 体尾）。
                    let Some(http) = st.http.clone() else {
                        return Some(ExecOutcome::Infra(
                            "http.client: no http provider installed in this session lane (plan108 M1 fail-closed)".into(),
                        ));
                    };
                    let Some(import) = v.host_import_at(func_idx, *host) else {
                        return Some(ExecOutcome::Infra(
                            "http.client: host import index out of range".into(),
                        ));
                    };
                    let frame = st.frames.last().expect("frame present");
                    let mut texts: Vec<String> = Vec::with_capacity(args.len());
                    for a in args {
                        let view = match foreign_view(&frame.slots[*a as usize]) {
                            Ok(view) => view,
                            Err(out) => return Some(out),
                        };
                        let bytes = view.bytes();
                        match std::str::from_utf8(bytes) {
                            Ok(text) => texts.push(text.to_string()),
                            Err(_) => {
                                return Some(ExecOutcome::Error {
                                    message: "http.client: argument is not valid UTF-8".into(),
                                    span: span_of(func, flat)
                                        .map(|sp| v.map_span(func_idx, sp)),
                                });
                            }
                        }
                    }
                    let url = texts.first().cloned().unwrap_or_default();
                    let body = texts.get(1).cloned();
                    let (job, symbol) = match st.http_park.take() {
                        Some(park) => (park.job, park.symbol),
                        None => {
                            let mut provider = http.lock().expect("http provider mutex");
                            let job = provider.http_start(&import.symbol, &url, body.as_deref());
                            (job, import.symbol.clone())
                        }
                    };
                    let polled = {
                        let mut provider = http.lock().expect("http provider mutex");
                        provider.http_poll(job)
                    };
                    match polled {
                        None => {
                            st.http_park = Some(HttpPark { job, dst: *dst, symbol });
                            st.frames.last_mut().expect("frame present").ip -= 1;
                            return Some(ExecOutcome::Infra(
                                "http.client: parked awaiting completion (internal suspend)".into(),
                            ));
                        }
                        Some(Ok(body_text)) => {
                            let handle = st.arena.alloc(body_text.as_bytes());
                            // PLAN-117（round-25 ⑤，029 墙首根）：`get_json`
                            // 按动词分语义返回 **解析后的 json 值（Dyn）**——
                            // 与 VM 方言 get_json+to_value 同语义；复用 S1b
                            // 解析器（预算/深度同 json.parse 运行期臂）。
                            // 解析失败 = 具名 Error（与 json.parse 的 Io 臂
                            // 同形——非 Trap，不进 catch；post 族保持 Str）。
                            if import.symbol == "auto.http.get-json.v1" {
                                let text_val = Value::Str(handle);
                                match crate::json_value::dispatch("auto.json.parse.v1", &[text_val]) {
                                    Ok(value) => {
                                        let frame = st.frames.last_mut().expect("frame present");
                                        frame.slots[*dst as usize] = value;
                                    }
                                    Err(crate::host::HostError::Cancelled) => {
                                        return Some(ExecOutcome::Cancelled);
                                    }
                                    Err(crate::host::HostError::Resource) => {
                                        return Some(ExecOutcome::Resource {
                                            kind: ResourceKind::DynTypeNodes,
                                            message: "http.client: get-json response exceeded the json value budget".into(),
                                        });
                                    }
                                    Err(crate::host::HostError::Io(message)) => {
                                        return Some(ExecOutcome::Error {
                                            message: format!("http.client: {message}"),
                                            span: span_of(func, flat)
                                                .map(|sp| v.map_span(func_idx, sp)),
                                        });
                                    }
                                }
                            } else {
                                let frame = st.frames.last_mut().expect("frame present");
                                frame.slots[*dst as usize] = Value::Str(handle);
                            }
                        }
                        Some(Err(failure)) => {
                            use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
                            use crate::http_client::HttpFailure;

                            let span = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                            let message = match failure {
                                HttpFailure::Request(message) => {
                                    let message = format!("http.client: {message}");
                                    let origin = LanguageErrorOrigin {
                                        kind: LanguageErrorKind::Http,
                                        span,
                                    };
                                    match unwind_to_invoke(v, st, limits, &message, origin, true) {
                                        Ok(true) => continue,
                                        Ok(false) => message,
                                        Err(outcome) => return Some(outcome),
                                    }
                                }
                                HttpFailure::Rejected(message) => format!("http.client: {message}"),
                            };
                            return Some(ExecOutcome::Error { message, span });
                        }
                    }
                }
                MirInstr::ForeignCall {
                    declaration,
                    dst,
                    args,
                    callbacks,
                } => {
                    // PLAN-967 F0: admitted generic foreign dispatch through
                    // the executor's stub table. A table-less execution
                    // still fails closed exactly as before (938 invariant).
                    let Some(table) = foreign.as_deref_mut() else {
                        return Some(ExecOutcome::Infra(
                            "foreign.unsupported: AV admission invariant violated".into(),
                        ));
                    };
                    if !callbacks.is_empty() {
                        return Some(ExecOutcome::Infra(
                            "foreign.callback-unsupported: this AV lane requires a verified Rust closure slot".into(),
                        ));
                    }
                    let callable = table.callable_of(declaration);
                    let is_dynamic = matches!(
                        callable,
                        Some(crate::foreign_exec::ForeignCallable::Dynamic(_))
                    );
                    if is_dynamic {
                        if args.len() > 16 {
                            return Some(ExecOutcome::Infra(
                                "foreign.arity: dynamic foreign call admits at most 16 parameters"
                                    .into(),
                            ));
                        }
                    } else if !matches!(
                        callable,
                        Some(crate::foreign_exec::ForeignCallable::Owned(_))
                    ) && (args.is_empty() || args.len() > 4)
                    {
                        return Some(ExecOutcome::Infra(
                            "foreign.arity: the AV foreign domain admits one view plus up to three scalar lanes"
                                .into(),
                        ));
                    }
                    if CancelCheck::poll(cancel) {
                        return Some(ExecOutcome::Cancelled);
                    }
                    if started.elapsed() > limits.wall {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::ExecutionWall,
                            message: "foreign call exceeded wall budget".into(),
                        });
                    }
                    let frame = st.frames.last().expect("frame");
                    let mut dynamic_mut_updates: Vec<(usize, crate::foreign_exec::CVal)> = Vec::new();
                    let dispatched = match callable {
                        Some(crate::foreign_exec::ForeignCallable::Event { .. }) => {
                            // PLAN-1007 C01: start the job; the provider
                            // completes it from its own thread. The result
                            // slot gets the port id (an awaited future), so
                            // the chain parks at `await`, not here.
                            let Some(tables_arc) = st.sched.clone() else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.lane: an event job needs the scheduler execution lane (await its result)".into(),
                                ));
                            };
                            let mut scalars = Vec::with_capacity(args.len());
                            for arg in args.iter() {
                                let Value::I32(value) = frame.slots[*arg as usize] else {
                                    return Some(ExecOutcome::Infra(
                                        "foreign.lane: event job arguments must be I32".into(),
                                    ));
                                };
                                scalars.push(value);
                            }
                            let job = table.start_event(declaration, &scalars);
                            let mut t = tables_arc.lock().expect("sched tables");
                            if t.completion.is_none() {
                                t.completion = Some(table.completion_ports());
                            }
                            let port_id = t.ports.len() as i32 + 1;
                            let state = match &job {
                                Ok((_, status)) if *status < 0 => SchedPortState::Failed {
                                    message: format!("external job refused with status {status}"),
                                    origin: crate::contract::LanguageErrorOrigin {
                                        kind: crate::contract::LanguageErrorKind::Explicit,
                                        span: None,
                                    },
                                },
                                // The provider's start failed (the generated
                                // shim reports a panic as a positive status):
                                // nobody will complete the port.
                                Ok((_, status)) if *status > 0 => SchedPortState::Failed {
                                    message: format!(
                                        "event provider failed to start the job (status {status})"
                                    ),
                                    origin: crate::contract::LanguageErrorOrigin {
                                        kind: crate::contract::LanguageErrorKind::Explicit,
                                        span: None,
                                    },
                                },
                                Ok(_) => SchedPortState::Pending,
                                Err(error) => SchedPortState::Failed {
                                    message: match error {
                                        crate::foreign_exec::ForeignExecError::Panic(message) => {
                                            format!("event provider panicked: {message}")
                                        }
                                        // Keep the named rejection: the code
                                        // says WHY the job never started.
                                        crate::foreign_exec::ForeignExecError::Reject(rejected) => {
                                            format!(
                                                "event job was rejected before it started ({}: {})",
                                                rejected.code, rejected.message
                                            )
                                        }
                                        other => format!("event job did not start ({other:?})"),
                                    },
                                    origin: crate::contract::LanguageErrorOrigin {
                                        kind: crate::contract::LanguageErrorKind::Explicit,
                                        span: None,
                                    },
                                },
                            };
                            t.ports.push(state);
                            // Only an ACCEPTED job has a port somebody may
                            // still complete; a refused or failed start
                            // already released its registry port.
                            if let Ok((event, 0)) = &job {
                                t.ext.insert(port_id, *event);
                            }
                            drop(t);
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, Value::I32(port_id), limits)
                            {
                                return Some(out);
                            }
                            continue;
                        }
                        Some(crate::foreign_exec::ForeignCallable::Completion { .. }) => {
                            let &[input] = args.as_slice() else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.arity: expected one completion input".into(),
                                ));
                            };
                            let Value::I32(input) = frame.slots[input as usize] else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.lane: completion input must be I32".into(),
                                ));
                            };
                            table.dispatch_completion(
                                declaration,
                                input,
                                cancel,
                                started,
                                limits.wall,
                            )
                        }
                        Some(crate::foreign_exec::ForeignCallable::Callback(_)) => {
                            let &[callback, ctx, item] = args.as_slice() else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.arity: expected callback, context, and item".into(),
                                ));
                            };
                            let (Value::Closure(closure), Value::I32(ctx), Value::I32(item)) = (
                                &frame.slots[callback as usize],
                                &frame.slots[ctx as usize],
                                &frame.slots[item as usize],
                            ) else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.lane: expected closure and two I32 values".into(),
                                ));
                            };
                            let (closure, ctx, item) = (*closure, *ctx, *item);
                            if !closure_ref_valid(st, closure)
                                || !closure_borrows_valid(st, closure)
                            {
                                return Some(ExecOutcome::Trap {
                                    kind: TrapKind::InvalidHandle,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                });
                            }
                            let mut failure = None;
                            let result =
                                table.dispatch_callback(declaration, ctx, item, |ctx, item| {
                                    if failure.is_some() {
                                        return None;
                                    }
                                    match run_foreign_callback(
                                        v,
                                        st,
                                        limits,
                                        cancel,
                                        started,
                                        closure,
                                        [ctx, item],
                                    ) {
                                        Ok(value) => Some(value),
                                        Err(outcome) => {
                                            failure = Some(outcome);
                                            None
                                        }
                                    }
                                });
                            if failure.is_some() {
                                return failure;
                            }
                            result
                        }
                        Some(crate::foreign_exec::ForeignCallable::Owned(_)) => {
                            use crate::foreign_exec::OwnedArgument;

                            match args.as_slice() {
                                [] => table.dispatch_owned(declaration, OwnedArgument::Unit),
                                [arg] => {
                                    let value = &frame.slots[*arg as usize];
                                    if let Value::I32(n) = value {
                                        table.dispatch_owned(declaration, OwnedArgument::I32(*n))
                                    } else {
                                        let view = match foreign_view(value) {
                                            Ok(view) => view,
                                            Err(out) => return Some(out),
                                        };
                                        table.dispatch_owned(declaration, OwnedArgument::Text(view.bytes()))
                                    }
                                }
                                _ => return Some(ExecOutcome::Infra(
                                    "foreign.lane: owned resource operation takes at most one argument".into(),
                                )),
                            }
                        }
                        Some(crate::foreign_exec::ForeignCallable::ViewOutBytesToI32(_)) => {
                            if args.len() != 2 {
                                return Some(ExecOutcome::Infra(
                                    "foreign.arity: out-bytes view call requires (path, buf_id)"
                                        .into(),
                                ));
                            }
                            let view = match foreign_view(&frame.slots[args[0] as usize]) {
                                Ok(v) => v,
                                Err(out) => return Some(out),
                            };
                            let Value::I32(buf_id) = frame.slots[args[1] as usize] else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.lane: out-buffer handle must be I32".into(),
                                ));
                            };
                            table.dispatch_view_out_bytes(declaration, view.bytes(), buf_id, cancel)
                        }
                        Some(crate::foreign_exec::ForeignCallable::OutBytesToI32(_)) => {
                            if args.len() != 1 {
                                return Some(ExecOutcome::Infra(
                                    "foreign.arity: out-bytes call requires (buf_id)".into(),
                                ));
                            }
                            let Value::I32(buf_id) = frame.slots[args[0] as usize] else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.lane: out-buffer handle must be I32".into(),
                                ));
                            };
                            table.dispatch_view_out_bytes(declaration, &[], buf_id, cancel)
                        }
                        Some(crate::foreign_exec::ForeignCallable::Dynamic(_)) => {
                            use crate::foreign_exec::DynamicArg;
                            use ace_foreign_contract::resource::ResKind;

                            let Some(sig) = declaration.resource() else {
                                return Some(ExecOutcome::Infra(
                                    "foreign.signature: dynamic call requires ResourceSig".into(),
                                ));
                            };
                            if args.len() != sig.params.len() {
                                return Some(ExecOutcome::Infra(format!(
                                    "foreign.arity: expected {} args, got {}",
                                    sig.params.len(),
                                    args.len()
                                )));
                            }
                            enum SlotArg {
                                I32(i32),
                                U32(u32),
                                I64(i64),
                                U64(u64),
                                F32(f32),
                                F64(f64),
                                Bool(bool),
                                Char(u32),
                                View(Vec<u8>),
                                Bytes(Vec<u8>),
                                OutBytes(i32),
                                RecVal(crate::foreign_exec::CVal),
                                RecPtr(Option<crate::foreign_exec::CVal>),
                                CEnum(u32),
                                TypedHandle(i64),
                                GeneralCallback { fn_ptr: usize, userdata: Option<u64> },
                                TypedSlice {
                                    bytes: Vec<u8>,
                                    len: usize,
                                    elem_size: usize,
                                },
                                RawPtr(u64),
                            }
                            let mut sync_cb_guards: Vec<crate::callback_bridge::SyncLeaseGuard> =
                                Vec::new();
                            let mut snapshot_mod: Option<std::sync::Arc<MirModule>> = None;
                            let mut cstr_keepalive: Vec<std::ffi::CString> = Vec::new();
                            let mut held = Vec::with_capacity(args.len());
                            for (param, slot) in sig.params.iter().zip(args.iter()) {
                                let val = &frame.slots[*slot as usize];
                                match param {
                                    ResKind::I32 => match val {
                                        Value::I32(n) => held.push(SlotArg::I32(*n)),
                                        Value::Bool(b) => held.push(SlotArg::I32(*b as i32)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected I32, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::U32 => match val {
                                        Value::U32(n) => held.push(SlotArg::U32(*n)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected U32, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::I64 => match val {
                                        Value::I64(n) => held.push(SlotArg::I64(*n)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected I64, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::U64 => match val {
                                        Value::U64(n) => held.push(SlotArg::U64(*n)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected U64, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::F32 => match val {
                                        Value::F32(f) => held.push(SlotArg::F32(*f)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected F32, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::F64 => match val {
                                        Value::F64(f) => held.push(SlotArg::F64(*f)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected F64, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::Char => match val {
                                        Value::Char(c) => held.push(SlotArg::Char(*c as u32)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected Char, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::Bool => match val {
                                        Value::Bool(b) => held.push(SlotArg::Bool(*b)),
                                        Value::I32(n) => held.push(SlotArg::Bool(*n != 0)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected Bool, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::ViewText => match foreign_view(val) {
                                        Ok(v) => held.push(SlotArg::View(v.bytes().to_vec())),
                                        Err(out) => return Some(out),
                                    },
                                    ResKind::ViewBytes if sig.owned_bytes => match val {
                                        Value::List(h) => {
                                            let b = h.rc.borrow();
                                            let mut raw = Vec::with_capacity(b.elems.len());
                                            for el in &b.elems {
                                                match el {
                                                    Value::U8(byte) => raw.push(*byte),
                                                    other => {
                                                        return Some(ExecOutcome::Infra(format!(
                                                            "foreign.lane: expected List<u8> element U8, got {}",
                                                            other.type_name()
                                                        )))
                                                    }
                                                }
                                            }
                                            held.push(SlotArg::Bytes(raw));
                                        }
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected List<u8>, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::OutBytes => match val {
                                        Value::I32(buf_id) => held.push(SlotArg::OutBytes(*buf_id)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: out-buffer handle must be I32, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::RecVal(def) if sig.repr_c => {
                                        match av_record_to_cval(def, val) {
                                            Ok(cv) => held.push(SlotArg::RecVal(cv)),
                                            Err(out) => return Some(out),
                                        }
                                    }
                                    ResKind::RecPtr { def, role } if sig.repr_c => {
                                        if *role == ace_foreign_contract::resource::ViewRole::Out {
                                            held.push(SlotArg::RecPtr(None));
                                        } else {
                                            match av_record_to_cval(def, val) {
                                                Ok(cv) => held.push(SlotArg::RecPtr(Some(cv))),
                                                Err(out) => return Some(out),
                                            }
                                        }
                                    }
                                    ResKind::CEnum(def) if sig.repr_c => match (def.unsigned, val) {
                                        (true, Value::U32(n)) => held.push(SlotArg::CEnum(*n)),
                                        (false, Value::I32(n)) => {
                                            held.push(SlotArg::CEnum(*n as u32))
                                        }
                                        (_, other) => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected {} enum integer, got {}",
                                                if def.unsigned { "U32" } else { "I32" },
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    ResKind::TypedHandle { consume, .. } if sig.typed_handles => {
                                        match val {
                                            Value::External(cell) => {
                                                let mut borrowed = cell.borrow_mut();
                                                if borrowed.token == 0 {
                                                    return Some(ExecOutcome::Infra(
                                                        "foreign.null-handle: handle is null or moved".into(),
                                                    ));
                                                }
                                                let raw = borrowed.token as i64;
                                                if *consume {
                                                    borrowed.token = 0;
                                                    borrowed.drop_hook = None;
                                                }
                                                held.push(SlotArg::TypedHandle(raw));
                                            }
                                            other => {
                                                return Some(ExecOutcome::Infra(format!(
                                                    "foreign.lane: expected external handle, got {}",
                                                    other.type_name()
                                                )))
                                            }
                                        }
                                    }
                                    ResKind::GeneralCallback(cb) if sig.general_callbacks => {
                                        use ace_foreign_contract::resource::CallbackMode;
                                        let Value::Closure(closure) = val else {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected Closure, got {}",
                                                val.type_name()
                                            )));
                                        };
                                        let closure = *closure;
                                        if !closure_ref_valid(st, closure)
                                            || !closure_borrows_valid(st, closure)
                                        {
                                            return Some(ExecOutcome::Trap {
                                                kind: TrapKind::InvalidHandle,
                                                span: span_of(func, flat)
                                                    .map(|sp| v.map_span(func_idx, sp)),
                                            });
                                        }
                                        let snapshot = if cb.mode == CallbackMode::Storable {
                                            crate::callback_bridge::register_snapshot_runner(
                                                run_storable_snapshot_callback,
                                            );
                                            if snapshot_mod.is_none() {
                                                snapshot_mod = v
                                                    .mir_module()
                                                    .map(|m| std::sync::Arc::new(m.clone()));
                                            }
                                            match (&snapshot_mod, extract_send_env_fields(st, closure)) {
                                                (Some(module), Some(env_fields)) => Some(std::sync::Arc::new(
                                                    crate::callback_bridge::SendClosureSnapshot {
                                                        module: module.clone(),
                                                        func: closure.func,
                                                        env_fields,
                                                        limits: *limits,
                                                        cancel: std::sync::Arc::new(
                                                            CancelFlag::new(CancelCheck::poll(cancel)),
                                                        ),
                                                    },
                                                )),
                                                _ => None,
                                            }
                                        } else {
                                            None
                                        };
                                        let lease = match crate::callback_bridge::register_lease(
                                            table.session_id(),
                                            table.generation(),
                                            cb.clone(),
                                            closure,
                                            snapshot,
                                        ) {
                                            Ok(l) => l,
                                            Err(msg) => return Some(ExecOutcome::Infra(msg)),
                                        };
                                        if cb.mode == CallbackMode::Sync {
                                            sync_cb_guards.push(
                                                crate::callback_bridge::SyncLeaseGuard::new(
                                                    lease.token,
                                                ),
                                            );
                                        }
                                        held.push(SlotArg::GeneralCallback {
                                            fn_ptr: lease.fn_ptr,
                                            userdata: lease.userdata,
                                        });
                                    }
                                    ResKind::TypedSlice { elem, role } if sig.typed_slices => {
                                        match av_pack_typed_slice(
                                            elem,
                                            *role,
                                            val,
                                            &mut cstr_keepalive,
                                        ) {
                                            Ok((bytes, len, elem_size)) => {
                                                held.push(SlotArg::TypedSlice {
                                                    bytes,
                                                    len,
                                                    elem_size,
                                                });
                                            }
                                            Err(out) => return Some(out),
                                        }
                                    }
                                    ResKind::RawPtr { .. } if sig.typed_slices => match val {
                                        Value::U64(addr) => held.push(SlotArg::RawPtr(*addr)),
                                        other => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "foreign.lane: expected U64 RawPtr, got {}",
                                                other.type_name()
                                            )))
                                        }
                                    },
                                    other => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "foreign.lane: unsupported dynamic param {}",
                                            other.spell()
                                        )))
                                    }
                                }
                            }
                            let dyn_args: Vec<DynamicArg<'_>> = held
                                .iter()
                                .map(|h| match h {
                                    SlotArg::I32(n) => DynamicArg::I32(*n),
                                    SlotArg::U32(n) => DynamicArg::U32(*n),
                                    SlotArg::I64(n) => DynamicArg::I64(*n),
                                    SlotArg::U64(n) => DynamicArg::U64(*n),
                                    SlotArg::F32(f) => DynamicArg::F32(*f),
                                    SlotArg::F64(f) => DynamicArg::F64(*f),
                                    SlotArg::Bool(b) => DynamicArg::Bool(*b),
                                    SlotArg::Char(c) => DynamicArg::Char(*c),
                                    SlotArg::View(v) => DynamicArg::ViewText(v.as_slice()),
                                    SlotArg::Bytes(b) => DynamicArg::ViewBytes(b.as_slice()),
                                    SlotArg::OutBytes(id) => DynamicArg::OutBytes(*id),
                                    SlotArg::RecVal(cv) => DynamicArg::RecVal(cv),
                                    SlotArg::RecPtr(opt_cv) => DynamicArg::RecPtr(opt_cv.as_ref()),
                                    SlotArg::CEnum(raw) => DynamicArg::CEnum(*raw),
                                    SlotArg::TypedHandle(raw) => DynamicArg::TypedHandle(*raw),
                                    SlotArg::GeneralCallback { fn_ptr, userdata } => {
                                        DynamicArg::GeneralCallback {
                                            fn_ptr: *fn_ptr,
                                            userdata: *userdata,
                                        }
                                    }
                                    SlotArg::TypedSlice {
                                        bytes,
                                        len,
                                        elem_size,
                                    } => DynamicArg::TypedSlice {
                                        bytes: bytes.as_slice(),
                                        len: *len,
                                        elem_size: *elem_size,
                                    },
                                    SlotArg::RawPtr(addr) => DynamicArg::RawPtr(*addr),
                                })
                                .collect();
                            let need_live_hook =
                                !sync_cb_guards.is_empty() || table.has_active_callbacks();
                            let mut live_ctx = LiveGeneralCbCtx {
                                v,
                                st,
                                limits,
                                cancel,
                                started,
                            };
                            let _hook_guard = if need_live_hook {
                                Some(crate::callback_bridge::LiveAvHookGuard::push(
                                    std::ptr::from_mut(&mut live_ctx).cast(),
                                    live_general_cb_trampoline::<V>,
                                ))
                            } else {
                                None
                            };
                            let call_res = table.dispatch_dynamic_with_muts_bounded(
                                declaration,
                                &dyn_args,
                                cancel,
                                started,
                                limits.wall,
                            );
                            drop(_hook_guard);
                            drop(sync_cb_guards);
                            match call_res {
                                Ok((d, muts)) => {
                                    dynamic_mut_updates = muts;
                                    Ok(d)
                                }
                                Err(e) => Err(e),
                            }
                        }
                        _ => {
                            let input = &frame.slots[args[0] as usize];
                            let view = match foreign_view(input) {
                                Ok(view) => view,
                                Err(out) => return Some(out),
                            };
                            // PLAN-967 T-11: the lanes AFTER the view are i32
                            // scalars (bool lanes narrow to their 0/1 i32 spine —
                            // the manifest keeps the resource sig authoritative).
                            let mut scalars = [0i32; 3];
                            for (slot, out) in args[1..].iter().zip(scalars.iter_mut()) {
                                match &frame.slots[*slot as usize] {
                                    Value::I32(n) => *out = *n,
                                    Value::Bool(b) => *out = *b as i32,
                                    other => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "foreign.lane: scalar lane holds {}",
                                            other.type_name()
                                        )))
                                    }
                                }
                            }
                            table.dispatch_view_scalars(declaration, view.bytes(), &scalars)
                        }
                    };
                    for (param_idx, updated_cval) in dynamic_mut_updates {
                        let target_slot = args[param_idx] as usize;
                        let target_ty = func.slots[target_slot].ty;
                        if let (
                            crate::foreign_exec::CVal::Array(items),
                            Some(MirType::List(lref)),
                        ) = (&updated_cval, v.mir_type_of(func_idx, target_ty))
                        {
                            let elem_ty = lref.elem;
                            let mut elems = Vec::with_capacity(items.len());
                            for item in items {
                                match cval_to_av_value(v, func_idx, elem_ty, item, st) {
                                    Ok(val) => elems.push(val),
                                    Err(out) => return Some(out),
                                }
                            }
                            let existing_handle =
                                match &st.frames.last().expect("frame").slots[target_slot] {
                                    Value::List(h) => Some(h.clone()),
                                    _ => None,
                                };
                            if let Some(h) = existing_handle {
                                let mut visited = 0u64;
                                let new_bytes: usize = elems
                                    .iter()
                                    .map(|e| e.deep_size(&mut visited) as usize)
                                    .sum();
                                let old_bytes: usize = h
                                    .rc
                                    .borrow()
                                    .elems
                                    .iter()
                                    .map(|e| e.deep_size(&mut visited) as usize)
                                    .sum();
                                if new_bytes > old_bytes
                                    && st.slot_bytes.saturating_add(new_bytes - old_bytes)
                                        > limits.max_slot_bytes
                                {
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::SlotBytes,
                                        message: format!(
                                            "live slot data exceeds budget {}",
                                            limits.max_slot_bytes
                                        ),
                                    });
                                }
                                if new_bytes >= old_bytes {
                                    st.slot_bytes += new_bytes - old_bytes;
                                    st.trace.peak_slot_bytes =
                                        st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                                } else {
                                    st.slot_bytes =
                                        st.slot_bytes.saturating_sub(old_bytes - new_bytes);
                                }
                                h.rc.borrow_mut().elems = elems;
                                continue;
                            }
                        }
                        let built = match cval_to_av_value(v, func_idx, target_ty, &updated_cval, st)
                        {
                            Ok(val) => val,
                            Err(out) => return Some(out),
                        };
                        let mut visited = 0u64;
                        let deep = built.deep_size(&mut visited) as usize;
                        if let Err(out) = owned_alloc_precheck(st, deep, target_slot, limits) {
                            return Some(out);
                        }
                        if let Err(out) = commit_slot_write(st, target_slot, built, limits) {
                            return Some(out);
                        }
                    }
                    let wrap_handle_value =
                        |raw: i64, def: &ace_foreign_contract::resource::OpaqueHandleDef| -> Result<Value, ExecOutcome> {
                            if raw == 0 {
                                return Err(ExecOutcome::Infra(
                                    "foreign.null-handle: native returned null opaque handle".into(),
                                ));
                            }
                            let drop_hook = if let Some(ref drop_sym) = def.drop_symbol {
                                let Some(drop_addr) =
                                    table.symbol_addr(&declaration.provider, drop_sym)
                                else {
                                    return Err(ExecOutcome::Infra(format!(
                                        "foreign.missing-drop: drop symbol `{}` is not registered",
                                        drop_sym
                                    )));
                                };
                                let ret_i32 = def.drop_returns_i32;
                                Some(std::rc::Rc::new(move || unsafe {
                                    if ret_i32 {
                                        let drop_fn: extern "C" fn(i64) -> i32 =
                                            std::mem::transmute(drop_addr);
                                        let _ = drop_fn(raw);
                                    } else {
                                        let drop_fn: extern "C" fn(i64) =
                                            std::mem::transmute(drop_addr);
                                        drop_fn(raw);
                                    }
                                }) as std::rc::Rc<dyn Fn()>)
                            } else {
                                None
                            };
                            Ok(Value::External(std::rc::Rc::new(std::cell::RefCell::new(
                                crate::contract::ExternalCell {
                                    provider: declaration.provider.clone(),
                                    kind: 0,
                                    token: raw as u64,
                                    drop_hook,
                                },
                            ))))
                        };
                    let pack_structured_variant = |st: &mut LoopState,
                                                   limits: &ExecLimits,
                                                   variant_ty: u32,
                                                   arm_name: &str,
                                                   payload: Option<Value>|
                     -> Result<(), ExecOutcome> {
                        let disc = match v.mir_type_of(func_idx, variant_ty) {
                            Some(MirType::Variant(vt)) => vt
                                .arms
                                .iter()
                                .position(|a| a.name == arm_name)
                                .map(|i| i as u32)
                                .ok_or_else(|| {
                                    ExecOutcome::Infra(format!(
                                        "foreign.structured: variant missing arm `{arm_name}`"
                                    ))
                                })?,
                            _ => {
                                return Err(ExecOutcome::Infra(
                                    "foreign.structured: destination slot is not a Variant".into(),
                                ))
                            }
                        };
                        let packed = Value::Variant(crate::contract::VariantValue {
                            ty: variant_ty,
                            disc,
                            payload: payload.map(std::rc::Rc::new),
                        });
                        let mut visited = 0u64;
                        let deep = packed.deep_size(&mut visited) as usize;
                        owned_alloc_precheck(st, deep, *dst as usize, limits)?;
                        commit_slot_write(st, *dst as usize, packed, limits)
                    };
                    let structured_err = declaration
                        .resource()
                        .and_then(|r| r.structured_error);
                    if let (Ok(ref disp), Some(sr)) = (&dispatched, structured_err) {
                        use ace_foreign_contract::resource::{ResOut, ResourceForm, StructuredReturn};
                        use crate::foreign_exec::ForeignDispatch as FD;
                        let dst_ty = func.slots[*dst as usize].ty;
                        let ok_arm = match sr {
                            StructuredReturn::ResultI32 => "Ok",
                            StructuredReturn::Option => "Some",
                        };
                        let handle_def = declaration.resource().and_then(|r| match &r.form {
                            ResourceForm::Pure {
                                ret: ResOut::TypedHandle(def),
                            }
                            | ResourceForm::Fallible {
                                out: Some(ResOut::TypedHandle(def)),
                                ..
                            } => Some(def),
                            _ => None,
                        });
                        let built: Result<Option<(bool, Option<Value>)>, ExecOutcome> = match disp {
                            FD::PureTypedHandle(raw) => {
                                if sr == StructuredReturn::Option && *raw == 0 {
                                    Ok(Some((false, None)))
                                } else {
                                    let def = handle_def.expect("TypedHandle def");
                                    wrap_handle_value(*raw, def).map(|val| Some((true, Some(val))))
                                }
                            }
                            FD::FallibleTypedHandle(0, raw) => {
                                if sr == StructuredReturn::Option && *raw == 0 {
                                    Ok(Some((false, None)))
                                } else {
                                    let def = handle_def.expect("TypedHandle def");
                                    wrap_handle_value(*raw, def).map(|val| Some((true, Some(val))))
                                }
                            }
                            FD::FallibleTypedHandle(status, _)
                            | FD::FallibleVoid(status)
                            | FD::Fallible(status, _)
                            | FD::FallibleWide(status, _)
                            | FD::FallibleOwnedStr(status, _)
                            | FD::FallibleOwnedBytes(status, _)
                            | FD::FallibleRecVal(status, _)
                                if *status != 0 =>
                            {
                                match sr {
                                    StructuredReturn::ResultI32 => {
                                        Ok(Some((false, Some(Value::I32(*status)))))
                                    }
                                    StructuredReturn::Option => Ok(Some((false, None))),
                                }
                            }
                            FD::FallibleVoid(0) => Ok(Some((true, Some(Value::I32(0))))),
                            FD::Fallible(0, n) | FD::PureI32(n) => {
                                Ok(Some((true, Some(Value::I32(*n)))))
                            }
                            FD::FallibleWide(0, w) | FD::PureWide(w) => {
                                Ok(Some((true, Some(w.clone().into_value()))))
                            }
                            FD::PureBool(b) => Ok(Some((true, Some(Value::Bool(*b))))),
                            FD::FallibleRecVal(0, cval) | FD::PureRecVal(cval) => {
                                let ok_payload_ty = match v.mir_type_of(func_idx, dst_ty) {
                                    Some(MirType::Variant(vt)) => match vt
                                        .arms
                                        .iter()
                                        .find(|a| a.name == ok_arm)
                                        .and_then(|a| a.payload)
                                    {
                                        Some(p) => p,
                                        None => {
                                            return Some(ExecOutcome::Infra(
                                                "foreign.structured: variant missing Ok/Some payload"
                                                    .into(),
                                            ))
                                        }
                                    },
                                    _ => {
                                        return Some(ExecOutcome::Infra(
                                            "foreign.structured: dst is not Variant".into(),
                                        ))
                                    }
                                };
                                cval_to_av_value(v, func_idx, ok_payload_ty, cval, st)
                                    .map(|val| Some((true, Some(val))))
                            }
                            FD::FallibleOwnedStr(0, bytes) | FD::PureOwnedStr(bytes) => {
                                match st.arena.try_alloc(bytes) {
                                    Ok(h) => Ok(Some((true, Some(Value::Str(h))))),
                                    Err(attempt) => Err(ExecOutcome::Infra(format!(
                                        "fault-injected at owned allocation attempt #{attempt}"
                                    ))),
                                }
                            }
                            FD::FallibleOwnedBytes(0, bytes) | FD::PureOwnedBytes(bytes) => {
                                let elems: Vec<Value> =
                                    bytes.iter().copied().map(Value::U8).collect();
                                let cap = elems.len();
                                match st.arena.try_alloc_list(elems, cap) {
                                    Ok(h) => Ok(Some((true, Some(Value::List(h))))),
                                    Err(attempt) => Err(ExecOutcome::Infra(format!(
                                        "fault-injected at owned allocation attempt #{attempt}"
                                    ))),
                                }
                            }
                            _ => Ok(None),
                        };
                        match built {
                            Ok(Some((is_ok, payload))) => {
                                let arm_name = match (sr, is_ok) {
                                    (StructuredReturn::ResultI32, true) => "Ok",
                                    (StructuredReturn::ResultI32, false) => "Err",
                                    (StructuredReturn::Option, true) => "Some",
                                    (StructuredReturn::Option, false) => "None",
                                };
                                if let Err(out) =
                                    pack_structured_variant(st, limits, dst_ty, arm_name, payload)
                                {
                                    return Some(out);
                                }
                                continue;
                            }
                            Ok(None) => {}
                            Err(out) => return Some(out),
                        }
                    }
                    match dispatched {
                        Ok(
                            crate::foreign_exec::ForeignDispatch::PureTypedHandle(raw)
                            | crate::foreign_exec::ForeignDispatch::FallibleTypedHandle(0, raw),
                        ) => {
                            let def = declaration
                                .resource()
                                .and_then(|r| match &r.form {
                                    ace_foreign_contract::resource::ResourceForm::Pure {
                                        ret: ace_foreign_contract::resource::ResOut::TypedHandle(d),
                                    }
                                    | ace_foreign_contract::resource::ResourceForm::Fallible {
                                        out:
                                            Some(ace_foreign_contract::resource::ResOut::TypedHandle(
                                                d,
                                            )),
                                        ..
                                    } => Some(d),
                                    _ => None,
                                })
                                .expect("TypedHandle def");
                            let built = match wrap_handle_value(raw, def) {
                                Ok(val) => val,
                                Err(out) => return Some(out),
                            };
                            if let Err(out) = commit_slot_write(st, *dst as usize, built, limits) {
                                return Some(out);
                            }
                        }
                        Ok(
                            crate::foreign_exec::ForeignDispatch::PureRecVal(cval)
                            | crate::foreign_exec::ForeignDispatch::FallibleRecVal(0, cval),
                        ) => {
                            let dst_ty = func.slots[*dst as usize].ty;
                            let built = match cval_to_av_value(v, func_idx, dst_ty, &cval, st) {
                                Ok(val) => val,
                                Err(out) => return Some(out),
                            };
                            let mut visited = 0u64;
                            let deep = built.deep_size(&mut visited) as usize;
                            if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits)
                            {
                                return Some(out);
                            }
                            if let Err(out) = commit_slot_write(st, *dst as usize, built, limits) {
                                return Some(out);
                            }
                        }
                        Ok(crate::foreign_exec::ForeignDispatch::PureI32(n)) => {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, Value::I32(n), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(crate::foreign_exec::ForeignDispatch::PureBool(b)) => {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, Value::Bool(b), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(crate::foreign_exec::ForeignDispatch::PureWide(w)) => {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, w.into_value(), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(crate::foreign_exec::ForeignDispatch::Fallible(0, value)) => {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, Value::I32(value), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(crate::foreign_exec::ForeignDispatch::FallibleWide(0, w)) => {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, w.into_value(), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(
                            crate::foreign_exec::ForeignDispatch::PureOwnedStr(bytes)
                            | crate::foreign_exec::ForeignDispatch::FallibleOwnedStr(0, bytes),
                        ) => {
                            if let Err(out) = owned_alloc_precheck(st, bytes.len(), *dst as usize, limits) {
                                return Some(out);
                            }
                            let owned = match st.arena.try_alloc(&bytes) {
                                Ok(handle) => Value::Str(handle),
                                Err(attempt) => {
                                    return Some(ExecOutcome::Infra(format!(
                                        "fault-injected at owned allocation attempt #{attempt}"
                                    )))
                                }
                            };
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, owned, limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(
                            crate::foreign_exec::ForeignDispatch::PureOwnedBytes(bytes)
                            | crate::foreign_exec::ForeignDispatch::FallibleOwnedBytes(0, bytes),
                        ) => {
                            let elems: Vec<Value> = bytes.into_iter().map(Value::U8).collect();
                            let cap = elems.len();
                            let deep = crate::contract::SLOT_CELL_BYTES.saturating_mul(cap);
                            if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                                return Some(out);
                            }
                            let handle = match st.arena.try_alloc_list(elems, cap) {
                                Ok(h) => h,
                                Err(attempt) => {
                                    return Some(ExecOutcome::Infra(format!(
                                        "fault-injected at owned allocation attempt #{attempt}"
                                    )))
                                }
                            };
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, Value::List(handle), limits)
                            {
                                return Some(out);
                            }
                        }
                        Ok(
                            crate::foreign_exec::ForeignDispatch::Fallible(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleWide(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleOwnedStr(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleOwnedBytes(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleRecVal(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleTypedHandle(_status, _)
                            | crate::foreign_exec::ForeignDispatch::FallibleVoid(_status),
                        ) => {
                            // Structured failure: a checked guest failure
                            // for the named status (the error-model table
                            // stays the naming authority); never a normal
                            // i32 result.
                            let span = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                            if has_invoke_handler(v, st) {
                                match table.python_exception(declaration, cancel) {
                                    Ok(Some((class, message))) => {
                                        let origin = crate::contract::LanguageErrorOrigin {
                                            kind: crate::contract::LanguageErrorKind::Python(class),
                                            span,
                                        };
                                        match unwind_to_invoke(
                                            v, st, limits, &message, origin, true,
                                        ) {
                                            Ok(true) => continue,
                                            Ok(false) => {}
                                            Err(outcome) => return Some(outcome),
                                        }
                                    }
                                    Ok(None) => {}
                                    Err(crate::foreign_exec::ForeignExecError::Reject(r)) => {
                                        if CancelCheck::poll(cancel) {
                                            return Some(ExecOutcome::Cancelled);
                                        }
                                        return Some(ExecOutcome::Infra(format!(
                                            "{}: {}",
                                            r.code, r.message
                                        )));
                                    }
                                    Err(crate::foreign_exec::ForeignExecError::Panic(message)) => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "foreign.panic: {message}"
                                        )));
                                    }
                                    Err(error) => return Some(foreign_error(error)),
                                }
                            } else if let Ok(Some((class, message))) =
                                table.python_exception(declaration, cancel)
                            {
                                // PLAN-1094: an UNCAUGHT Python exception is a
                                // language-error terminal state with the same
                                // classification as the handled arm — the
                                // ordinary AV worker reports `python.{class}`
                                // and the failing operation's source span,
                                // never a silent foreign-status trap.
                                let origin = crate::contract::LanguageErrorOrigin {
                                    kind: crate::contract::LanguageErrorKind::Python(class),
                                    span,
                                };
                                st.trace.last_language_error = Some(origin);
                                return Some(ExecOutcome::Error {
                                    message,
                                    span,
                                });
                            }
                            return Some(ExecOutcome::Trap {
                                kind: crate::contract::TrapKind::ForeignStatus,
                                span,
                            });
                        }
                        Err(error) => return Some(foreign_error(error)),
                    }
                }
                MirInstr::Const { dst, value } => {
                    let cv = match v.const_at(func_idx, *value) {
                        Some(cv) => cv,
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "const #{} of func #{} missing",
                                value, func_idx
                            )))
                        }
                    };
                    let dst_ty = func.slots[*dst as usize].ty;
                    let val = match cv {
                        crate::mir::MirConst::I32(x) => Value::I32(x),
                        crate::mir::MirConst::Bool(b) => Value::Bool(b),
                        crate::mir::MirConst::I64(x) => Value::I64(x),
                        crate::mir::MirConst::U64(x) => Value::U64(x),
                        // PLAN-961: narrow integers materialize exactly.
                        crate::mir::MirConst::I8(x) => Value::I8(x),
                        crate::mir::MirConst::U8(x) => Value::U8(x),
                        crate::mir::MirConst::U32(x) => Value::U32(x),
                        // Bit-exact re-materialization: NaN payloads and
                        // signed zeros survive the const round trip.
                        crate::mir::MirConst::F32Bits(bits) => Value::F32(f32::from_bits(bits)),
                        crate::mir::MirConst::F64Bits(bits) => Value::F64(f64::from_bits(bits)),
                        // PLAN-821: a char const is its scalar; a Str const
                        // materializes by DESTINATION kind — an owned Str
                        // slot gets a FRESH arena allocation, a StrView
                        // slot the immortal static view (770 literal rule).
                        crate::mir::MirConst::Char(c) => Value::Char(c),
                        crate::mir::MirConst::Nil => Value::Nil,
                        crate::mir::MirConst::Str(bytes) => {
                            if v.is_strview_type(func_idx, dst_ty) {
                                // F821-R1-03: bind the OWNING unit's
                                // resolved literal bytes — the view may
                                // cross unit boundaries (its const index
                                // must not).
                                let buf = std::rc::Rc::new(crate::contract::StaticText::new(
                                    bytes.clone(),
                                ));
                                let n = buf.scan().scalar_len(&buf).unwrap_or(0);
                                Value::StrView(crate::contract::StrView {
                                    src: crate::contract::StrViewSrc::Static { buf },
                                    start: 0,
                                    end: n,
                                })
                            } else {
                                // The prospective value's DEEP size (the
                                // slot overhead rides every write).
                                let deep = std::mem::size_of::<Value>() + bytes.len();
                                if let Err(out) =
                                    owned_alloc_precheck(st, deep, *dst as usize, limits)
                                {
                                    return Some(out);
                                }
                                // F821-R1-06: materialization copies the
                                // literal — byte-scaled fuel.
                                st.steps += bytes.len() as u64;
                                match st.arena.try_alloc(&bytes) {
                                    Ok(h) => Value::Str(h),
                                    Err(n) => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "fault-injected at owned allocation attempt #{n}"
                                        )))
                                    }
                                }
                            }
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, val, limits) {
                        return Some(out);
                    }
                }
                MirInstr::Copy { dst, src } => {
                    let val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, val, limits) {
                        return Some(out);
                    }
                }
                MirInstr::GlobalGet { dst, global } | MirInstr::GlobalTake { dst, global } => {
                    let take = matches!(instr, MirInstr::GlobalTake { .. });
                    let val = match v.global_read(*global) {
                        Some(Some(value)) => value,
                        Some(None) => {
                            return Some(ExecOutcome::Trap {
                                kind: TrapKind::GlobalMoved,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            })
                        }
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "global.reference: cell #{global} missing"
                            )))
                        }
                    };
                    if take && !v.global_can_take(*global) {
                        return Some(ExecOutcome::Infra(format!(
                            "global.immutable: cell #{global} cannot be moved"
                        )));
                    }
                    if let Err(out) = val.load(st, *dst as usize, limits) {
                        return Some(out);
                    }
                    if take {
                        v.clear_global(*global);
                    }
                }
                MirInstr::GlobalSet { dst, global, src } => {
                    let val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let stored = match GlobalValue::for_store(st, val) {
                        Ok(stored) => stored,
                        Err(kind) => {
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            })
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, Value::I32(0), limits) {
                        return Some(out);
                    }
                    if let Err(e) = v.global_write(*global, stored) {
                        return Some(ExecOutcome::Infra(e));
                    }
                }
                MirInstr::Bin { op, dst, lhs, rhs } => {
                    let (l, r) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*lhs as usize].clone(),
                            fr.slots[*rhs as usize].clone(),
                        )
                    };
                    match eval_bin(*op, l, r) {
                        Ok(res) => {
                            if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                                return Some(out);
                            }
                        }
                        Err(EvalErr::Trap(kind)) => {
                            // B2-C03: the span maps through the view of
                            // the EXECUTING frame's code slot — payload
                            // func numbers are per-producer coordinates
                            // and may collide across real same-owner
                            // units; the frame's slot never does.
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                        Err(EvalErr::Infra(msg)) => return Some(ExecOutcome::Infra(msg)),
                    }
                }
                MirInstr::Un { op, dst, operand } => {
                    // (do not shadow `v` — the ModuleView — with the
                    // operand value; the trap arm needs the view for the
                    // per-frame span projection.)
                    let operand_val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*operand as usize].clone()
                    };
                    match eval_un(*op, operand_val) {
                        Ok(res) => {
                            if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                                return Some(out);
                            }
                        }
                        Err(EvalErr::Trap(kind)) => {
                            // B2-C03: the span maps through the view of
                            // the EXECUTING frame's code slot — payload
                            // func numbers are per-producer coordinates
                            // and may collide across real same-owner
                            // units; the frame's slot never does.
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                        Err(EvalErr::Infra(msg)) => return Some(ExecOutcome::Infra(msg)),
                    }
                }
                MirInstr::Conv { dst, src } => {
                    // PLAN-961: the frozen conversion matrix, keyed by the
                    // VERIFIED slot shapes (widening never traps; narrowing
                    // and float->int are checked; f64->f32 traps on range).
                    let src_val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let src_ty = func.slots[*src as usize].ty;
                    let dst_ty = func.slots[*dst as usize].ty;
                    let (Some(src_num), Some(dst_num)) = (
                        v.scalar_shape_of(func_idx, src_ty).and_then(|s| s.num_ty()),
                        v.scalar_shape_of(func_idx, dst_ty).and_then(|s| s.num_ty()),
                    ) else {
                        return Some(ExecOutcome::Infra(format!(
                            "conv slot types ({},{}) are not both numeric — admission violation",
                            src_ty, dst_ty
                        )));
                    };
                    match eval_conv(src_num, dst_num, src_val) {
                        Ok(res) => {
                            if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                                return Some(out);
                            }
                        }
                        Err(EvalErr::Trap(kind)) => {
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                        Err(EvalErr::Infra(msg)) => return Some(ExecOutcome::Infra(msg)),
                    }
                }
                MirInstr::Call { callee, dst, args } => {
                    // PLAN-1480: Intercept canonical `std.cancel` async-scope bridge
                    // functions when a ForeignStubTable is attached so Auto CancelScope
                    // deadlines and cancellation propagate into AV async FFI waits
                    // without exposing mutable Auto List<int> addresses.
                    if let Some(table) = foreign.as_deref() {
                        let callee_name: Option<&str> = match callee {
                            CalleeRef::Func(fid) => v.fn_at(*fid).map(|f| f.name.as_str()),
                            CalleeRef::Import(idx) => v.import_symbol_at(func_idx, *idx),
                        };
                        if let Some(raw_name) = callee_name {
                            let bare = raw_name.strip_prefix("fn:").unwrap_or(raw_name);
                            let tail = bare.rsplit("__").next().unwrap_or(bare);
                            let name = tail.strip_prefix("d_").unwrap_or(tail);
                            let scopes = table.async_scopes();
                            let intercepted: Option<i32> = {
                                let fr = st.frames.last().expect("frame");
                                match (name, args.as_slice()) {
                                    ("async_scope_enter", [a0, a1, a2, a3]) => {
                                        if let (
                                            Value::I32(p),
                                            Value::I32(s),
                                            Value::I32(r),
                                            Value::I32(rem),
                                        ) = (
                                            &fr.slots[*a0 as usize],
                                            &fr.slots[*a1 as usize],
                                            &fr.slots[*a2 as usize],
                                            &fr.slots[*a3 as usize],
                                        ) {
                                            Some(scopes.enter(*p, *s, *r, *rem))
                                        } else {
                                            None
                                        }
                                    }
                                    ("async_scope_exit", [a0]) => {
                                        if let Value::I32(h) = &fr.slots[*a0 as usize] {
                                            Some(scopes.exit(*h))
                                        } else {
                                            None
                                        }
                                    }
                                    ("async_scope_cancel", [a0, a1]) => {
                                        if let (Value::I32(h), Value::I32(r)) =
                                            (&fr.slots[*a0 as usize], &fr.slots[*a1 as usize])
                                        {
                                            Some(scopes.cancel(*h, *r))
                                        } else {
                                            None
                                        }
                                    }
                                    ("async_scope_last_status", []) => Some(scopes.last_status()),
                                    _ => None,
                                }
                            };
                            if let Some(rc) = intercepted {
                                if let Err(out) =
                                    commit_slot_write(st, *dst as usize, Value::I32(rc), limits)
                                {
                                    return Some(out);
                                }
                                continue;
                            }
                        }
                    }
                    // PLAN-981（IF-981-GFX-HOST-PORT）：AGE 图形服务的**宿主派发**。
                    // 语言侧把 13 个标量结果 op（input/tick/row/render2d）降到普通
                    // import 调用；这里在 callee 解析之前按 symbol 分流到注册
                    // provider——未注册具名拒；provider fault 以 `age-gfx.<code>`
                    // 终止本次运行（不写结果槽 → 零效果）；结果类型与调用槽
                    // `MirType` 不符同样具名拒。
                    if let CalleeRef::Import(idx) = callee {
                        if let Some(sym) = v.import_symbol_at(func_idx, *idx) {
                            if crate::age_gfx::is_host_symbol(sym) {
                                if st.frames.len() >= limits.max_frames {
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::Frames,
                                        message: "age-gfx call exceeds call depth".into(),
                                    });
                                }
                                if CancelCheck::poll(cancel) {
                                    return Some(ExecOutcome::Cancelled);
                                }
                                let arg_vals: Vec<Value> = {
                                    let fr = st.frames.last().expect("frame");
                                    args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                                };
                                let ret = match crate::age_gfx::dispatch_current(sym, &arg_vals) {
                                    Some(Ok(r)) => r,
                                    Some(Err(f)) => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "age-gfx.{}: {}",
                                            f.code, f.message
                                        )))
                                    }
                                    None => {
                                        return Some(ExecOutcome::Infra(
                                            "age-gfx.host-unavailable: no AGE graphics host \
                                             provider is registered for this run"
                                                .into(),
                                        ))
                                    }
                                };
                                let want_ty = v
                                    .fn_at(func_idx)
                                    .and_then(|f| f.slots.get(*dst as usize))
                                    .map(|s| s.ty);
                                // 一次宿主调用返回**完整 typed record**（用户裁定
                                // 2026-11-18）：字段按 AGE_PORT_FIELDS 声明序，这里按
                                // 调用槽的 nominal record 类型逐字段复核后组装一次发布
                                // ——字段读 0 credit，不拆成 N 次收费调用。
                                let value = match ret {
                                    crate::age_gfx::AgeGfxReturn::Scalar(val) => {
                                        let want =
                                            want_ty.and_then(|ty| v.mir_type_of(func_idx, ty));
                                        if !crate::age_gfx::value_matches_type(&val, want) {
                                            return Some(ExecOutcome::Infra(format!(
                                                "age-gfx.result-type: provider returned {val:?} for \
                                                 `{sym}`; the call slot expects {want:?}"
                                            )));
                                        }
                                        val
                                    }
                                    crate::age_gfx::AgeGfxReturn::Record(fields) => {
                                        let Some(ty) = want_ty else {
                                            return Some(ExecOutcome::Infra(
                                                "age-gfx.result-type: record result without a call \
                                                 slot type"
                                                    .into(),
                                            ));
                                        };
                                        let Some(crate::mir::MirType::Record(rt)) =
                                            v.mir_type_of(func_idx, ty)
                                        else {
                                            return Some(ExecOutcome::Infra(format!(
                                                "age-gfx.result-type: `{sym}` returns a record but \
                                                 the call slot is not a record"
                                            )));
                                        };
                                        if fields.len() != rt.fields.len() {
                                            return Some(ExecOutcome::Infra(format!(
                                                "age-gfx.result-shape: `{sym}` returned {} field(s); \
                                                 `{}` has {}",
                                                fields.len(),
                                                rt.name,
                                                rt.fields.len()
                                            )));
                                        }
                                        for (i, (field, def)) in
                                            fields.iter().zip(rt.fields.iter()).enumerate()
                                        {
                                            let want = v.mir_type_of(func_idx, def.ty);
                                            if !crate::age_gfx::value_matches_type(field, want) {
                                                return Some(ExecOutcome::Infra(format!(
                                                    "age-gfx.result-type: `{sym}` field #{i} \
                                                     ({}) is {field:?}; expected {want:?}",
                                                    def.name
                                                )));
                                            }
                                        }
                                        Value::Record(std::rc::Rc::new(
                                            crate::contract::RecordValue { ty, fields },
                                        ))
                                    }
                                };
                                if matches!(value, Value::Record(_)) {
                                    if let Err(out) =
                                        commit_slot_write(st, *dst as usize, value, limits)
                                    {
                                        return Some(out);
                                    }
                                } else {
                                    let fr = st.frames.last_mut().expect("frame");
                                    fr.slots[*dst as usize] = value;
                                }
                                if started.elapsed() > limits.wall {
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::ExecutionWall,
                                        message: "age-gfx call exceeded wall budget".into(),
                                    });
                                }
                                continue;
                            }
                        }
                    }
                    // v1 executable closures lower test-mark imports to
                    // TRACE instructions at closure assembly; an
                    // unresolved callee (import or foreign index space) is
                    // an admission violation in every view.
                    let target = match v.resolve_callee_checked(func_idx, callee) {
                        Ok(t) => t,
                        Err(msg) => return Some(ExecOutcome::Infra(msg)),
                    };
                    if st.frames.len() >= limits.max_frames {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::Frames,
                            message: format!("guest frames exceeded {}", limits.max_frames),
                        });
                    }
                    let callee_fn = v
                        .fn_at(target)
                        .expect("resolve_callee only returns slots with a payload");
                    // Slot budget BEFORE the callee frame is allocated
                    // (F798-R3-04): the check used to run after the push.
                    // PLAN-827 R6 keeps a shallow pre-gate so a budget
                    // refusal still PRECEDES the allocation attempt; the
                    // authoritative PLAN-820 §6 check is the deep size of
                    // the FILLED callee frame (params + typed placeholders)
                    // after the reserve below.
                    let prospective =
                        st.slot_bytes + callee_fn.slots.len() * crate::contract::SLOT_CELL_BYTES;
                    if prospective > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                prospective, limits.max_slot_bytes
                            ),
                        });
                    }
                    let (slots, allocation) =
                        match crate::frame_allocation::reserve_slots(callee_fn.slots.len()) {
                            Ok(v) => v,
                            Err(()) => {
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::SlotBytes,
                                    message: "callee frame slot allocation failed".into(),
                                })
                            }
                        };
                    st.frame_seq += 1;
                    let seq = st.frame_seq;
                    let mut_writebacks = callee_mut_writebacks(v, target, callee_fn, args);
                    let mut nf = Frame {
                        func: target,
                        block: callee_fn.entry,
                        ip: 0,
                        slots,
                        gens: vec![0; callee_fn.slots.len()],
                        seq,
                        _allocation: allocation,
                        ret_dst: Some(*dst),
                        closure_env: None,
                        mut_writebacks,
                    };
                    let caller = st.frames.last().expect("frame present");
                    let mut ai = args.iter().map(|a| caller.slots[*a as usize].clone());
                    for s in &callee_fn.slots {
                        nf.slots.push(if s.kind == crate::mir::SlotKind::Param {
                            ai.next().expect("arity verified at admission")
                        } else {
                            v.zero_of(target, s.ty)
                        });
                    }
                    // PLAN-821 move-in: owned-typed arguments transfer to
                    // the callee — the CALLER slot dies at the call (killed
                    // in the ownership dataflow; here the reference and the
                    // generation both move on). R1-F08: the kill is
                    // SIG-DRIVEN — a borrowed (view-kind) callee param
                    // keeps the caller's ownership (782 ABI-D `*const`).
                    // PLAN-919: the callee activation enters BEFORE its
                    // parameters' transfer events (moved-out → received).
                    if st.lifecycle_on {
                        st.trace.lifecycle.push_frame_enter(seq);
                    }
                    let mut moved_params: Vec<usize> = Vec::new();
                    {
                        let callee_sig_ty = v.mir_type_of(target, callee_fn.sig);
                        for (ai, a) in args.iter().enumerate() {
                            let ty = func.slots[*a as usize].ty;
                            // PLAN-964: on the collections/closures surface
                            // a List/Variant param receives a SHARED handle
                            // (Rc alias — callee mutations are visible in
                            // the caller), so the arg does not move in.
                            let shared_param = v.shares_collection_arguments();
                            let param_borrows = callee_sig_ty
                                .and_then(|t| match t {
                                    crate::mir::MirType::Fn(sig) => sig.params.get(ai).copied(),
                                    _ => None,
                                })
                                .map(|pt| {
                                    !v.type_is_owned(target, pt)
                                        || (shared_param
                                            && matches!(
                                                v.mir_type_of(target, pt),
                                                Some(crate::mir::MirType::List(_))
                                                    | Some(crate::mir::MirType::Variant(_))
                                            ))
                                })
                                .unwrap_or(false);
                            if v.type_is_owned(func_idx, ty) && !param_borrows {
                                let zero = v.zero_of(func_idx, ty);
                                owned_kill_slot(st, *a as usize, zero);
                                moved_params.push(ai);
                            }
                        }
                    }
                    // PLAN-919: the callee's owned parameter slots receive
                    // the moved identities (slot-level `own(received)`).
                    if st.lifecycle_on {
                        let param_slots: Vec<usize> = callee_fn
                            .slots
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| s.kind == crate::mir::SlotKind::Param)
                            .map(|(i, _)| i)
                            .collect();
                        for ai in moved_params {
                            if let Some(&slot_idx) = param_slots.get(ai) {
                                if let Some((kind, id, key)) = owned_identity(&nf.slots[slot_idx]) {
                                    st.trace.lifecycle.push_own(
                                        kind,
                                        id,
                                        key,
                                        seq,
                                        slot_idx as u32,
                                        nf.gens[slot_idx],
                                    );
                                }
                            }
                        }
                    }
                    let mut visited = 0u64;
                    let callee_bytes = frame_slots_bytes(&nf.slots, &mut visited);
                    st.steps += visited;
                    let prospective = st.slot_bytes + callee_bytes;
                    if prospective > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                prospective, limits.max_slot_bytes
                            ),
                        });
                    }
                    st.slot_bytes = prospective;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    st.frames.push(nf);
                    st.trace.call_frame_commits += 1;
                    // An active test probe can signal cancellation here. The
                    // normal interpreter poll still decides when to stop.
                    if let Some(probe) = st.frames.last().and_then(|f| f._allocation.as_ref()) {
                        probe.on_call_commit(st.trace.call_frame_commits, cancel);
                    }
                }
                // -- PLAN-823 closure surface (av.closures/1) ----------------
                MirInstr::CreateClosure {
                    dst,
                    callee,
                    captures,
                } => {
                    let target = match v.resolve_callee_checked(func_idx, callee) {
                        Ok(t) => t,
                        Err(msg) => return Some(ExecOutcome::Infra(msg)),
                    };
                    // Reserve a process-unique handle before capture commit.
                    // Live environments never cross process boundaries.
                    let Some(handle) = reserve_closure_handle() else {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::TableEntries,
                            message: "closure handle space exhausted".into(),
                        });
                    };
                    let borrow_count = captures
                        .iter()
                        .filter(|c| c.kind == crate::mir::CaptureKind::Borrow)
                        .count();
                    // Phase 1 (prepare) over BORROWED slots: every fallible
                    // clone allocation happens BEFORE any source transfer
                    // (§5.5 prepare/commit law). The clone walk rides the
                    // shared visitor's cancel/wall/fuel discipline. BORROW
                    // captures stage caller-minted share views (no
                    // allocation, no drop right).
                    let wall_left = limits.wall.saturating_sub(started.elapsed());
                    let (plan, _prep) = {
                        let fr = st.frames.last().expect("frame present");
                        let parent_env = fr
                            .closure_env
                            .and_then(|handle| st.closure_envs.get(&handle))
                            .map(|entry| entry.env.borrow());
                        let mut specs: Vec<crate::closures::CaptureSpec> =
                            Vec::with_capacity(captures.len());
                        for c in captures.iter() {
                            let mode = match c.kind {
                                crate::mir::CaptureKind::Move => crate::closures::CaptureMode::Move,
                                crate::mir::CaptureKind::Clone => {
                                    crate::closures::CaptureMode::Clone
                                }
                                crate::mir::CaptureKind::Borrow => {
                                    crate::closures::CaptureMode::Borrow
                                }
                                // R1-F01: the DEDICATED env-field transfer —
                                // prepare borrows the PARENT env's live
                                // field value (the take happens at commit).
                                crate::mir::CaptureKind::MoveFromEnv => {
                                    crate::closures::CaptureMode::Move
                                }
                                // PLAN-909: a handle share of the creator's
                                // cell slot — the slot stays live; prepare
                                // stages the share, nothing transfers.
                                crate::mir::CaptureKind::Shared => {
                                    crate::closures::CaptureMode::Shared
                                }
                            };
                            let src: &Value = if c.kind == crate::mir::CaptureKind::MoveFromEnv {
                                match parent_env
                                    .as_ref()
                                    .and_then(|env| env.field(c.src as usize))
                                {
                                    Some(v) => v,
                                    None => {
                                        return Some(ExecOutcome::Trap {
                                            kind: TrapKind::InvalidHandle,
                                            span: span_of(func, flat)
                                                .map(|sp| v.map_span(func_idx, sp)),
                                        })
                                    }
                                }
                            } else {
                                &fr.slots[c.src as usize]
                            };
                            specs.push(crate::closures::CaptureSpec { mode, src });
                        }
                        // Reserve the combined live-data budget before any
                        // clone allocation or ownership transfer. Move slots
                        // are replaced with their typed zero; parent env
                        // fields become scalar placeholders on transfer.
                        let mut visited = 0u64;
                        let mut after_moves = st.slot_bytes;
                        let mut env_bytes = closure_binding_bytes(captures.len(), borrow_count);
                        let mut dst_after_moves = fr.slots[*dst as usize].deep_size(&mut visited);
                        for (capture, spec) in captures.iter().zip(&specs) {
                            let bytes = if capture.kind == crate::mir::CaptureKind::Borrow {
                                std::mem::size_of::<Value>()
                            } else {
                                spec.src.deep_size(&mut visited)
                            };
                            env_bytes = env_bytes.saturating_add(bytes);
                            if capture.kind == crate::mir::CaptureKind::Move {
                                let old = fr.slots[capture.src as usize].deep_size(&mut visited);
                                let zero = v
                                    .zero_of(func_idx, func.slots[capture.src as usize].ty)
                                    .deep_size(&mut visited);
                                after_moves = after_moves.saturating_sub(old.saturating_sub(zero));
                                if capture.src == *dst {
                                    dst_after_moves = zero;
                                }
                            } else if capture.kind == crate::mir::CaptureKind::MoveFromEnv {
                                // The parent field becomes an i32 placeholder
                                // when its ownership moves to the child.
                                after_moves = after_moves.saturating_sub(
                                    bytes.saturating_sub(std::mem::size_of::<Value>()),
                                );
                            }
                        }
                        st.steps = st.steps.saturating_add(visited);
                        let after_write = after_moves.saturating_add(
                            std::mem::size_of::<Value>().saturating_sub(dst_after_moves),
                        );
                        let peak = after_moves.max(after_write).saturating_add(env_bytes);
                        if peak > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: format!(
                                    "closure env reservation would reach {} bytes, above budget {}",
                                    peak, limits.max_slot_bytes
                                ),
                            });
                        }
                        // Mint the borrow views over the creator's slots
                        // (the SHARE keeps the bytes readable — snapshot
                        // semantics; the static pin analysis guarantees the
                        // source outlives the synchronous use).
                        let staged_borrows: Vec<Value> = captures
                            .iter()
                            .filter(|c| c.kind == crate::mir::CaptureKind::Borrow)
                            .map(|c| {
                                let fr = st.frames.last().expect("frame present");
                                match &fr.slots[c.src as usize] {
                                    Value::Str(h) => {
                                        let n = h.scan().scalar_len(h.bytes()).unwrap_or(0) as u32;
                                        Value::StrView(crate::contract::StrView {
                                            src: crate::contract::StrViewSrc::Share(h.clone()),
                                            start: 0,
                                            end: n,
                                        })
                                    }
                                    // Unreachable for admitted programs (the
                                    // typing pass restricts Borrow sources to
                                    // Str slots; prepare re-rejects the kind)
                                    // — the empty static view keeps this
                                    // total instead of panicking mid-dispatch.
                                    _ => Value::StrView(crate::contract::StrView {
                                        src: crate::contract::StrViewSrc::Static {
                                            buf: std::rc::Rc::new(crate::contract::StaticText::new(
                                                Box::from(&b""[..]),
                                            )),
                                        },
                                        start: 0,
                                        end: 0,
                                    }),
                                }
                            })
                            .collect();
                        let mut ctx = crate::closures::CloneContext {
                            cancel,
                            wall_left,
                            fuel: &mut st.steps,
                            max_fuel: limits.max_steps,
                        };
                        match crate::closures::EnvPlan::prepare(
                            &st.arena,
                            &specs,
                            &crate::closures::EnvLimits::default(),
                            &mut ctx,
                            staged_borrows,
                        ) {
                            Ok(x) => x,
                            Err(e) => {
                                return Some(match e {
                                    crate::closures::EnvPrepareError::FaultedClone {
                                        message,
                                        ..
                                    } => ExecOutcome::Infra(message),
                                    crate::closures::EnvPrepareError::Allocation { what } => {
                                        ExecOutcome::Resource {
                                            kind: ResourceKind::SlotBytes,
                                            message: format!("could not reserve {what}"),
                                        }
                                    }
                                    crate::closures::EnvPrepareError::Cancelled => {
                                        ExecOutcome::Cancelled
                                    }
                                    crate::closures::EnvPrepareError::CloneBudget {
                                        code,
                                        message,
                                    } => {
                                        if code == ResourceKind::InstrSteps.code() {
                                            ExecOutcome::Resource {
                                                kind: ResourceKind::InstrSteps,
                                                message,
                                            }
                                        } else if code == ResourceKind::ExecutionWall.code() {
                                            ExecOutcome::Resource {
                                                kind: ResourceKind::ExecutionWall,
                                                message,
                                            }
                                        } else {
                                            ExecOutcome::Infra(format!(
                                                "capture clone budget {}: {}",
                                                code, message
                                            ))
                                        }
                                    }
                                    crate::closures::EnvPrepareError::EnvBytesBudget {
                                        would,
                                        max,
                                    } => ExecOutcome::Resource {
                                        kind: ResourceKind::SlotBytes,
                                        message: format!(
                                            "closure env data {} bytes would exceed budget {}",
                                            would, max
                                        ),
                                    },
                                    crate::closures::EnvPrepareError::TooManyFields {
                                        got,
                                        max,
                                    } => ExecOutcome::Resource {
                                        kind: ResourceKind::TableEntries,
                                        message: format!(
                                            "closure env has {} captures, above the frozen {}",
                                            got, max
                                        ),
                                    },
                                    crate::closures::EnvPrepareError::UnsupportedKind { kind } => {
                                        ExecOutcome::Infra(format!(
                                            "capture of a {} (admission violation)",
                                            kind
                                        ))
                                    }
                                    crate::closures::EnvPrepareError::BorrowStaging(msg) => {
                                        ExecOutcome::Infra(msg)
                                    }
                                })
                            }
                        }
                    };
                    // Reserve the store entry and move-source list before
                    // touching ownership. A failed reservation unwinds the
                    // staged plan and leaves all capture sources intact.
                    if st.closure_envs.try_reserve(1).is_err() {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: "could not reserve closure store entry".into(),
                        });
                    }
                    let borrows: Vec<ClosureBorrow> = {
                        let fr = st.frames.last().expect("frame present");
                        captures
                            .iter()
                            .filter(|c| c.kind == crate::mir::CaptureKind::Borrow)
                            .map(|c| ClosureBorrow {
                                frame: fr.seq,
                                slot: c.src,
                                generation: fr.gens[c.src as usize],
                            })
                            .collect()
                    };
                    // Phase 2 (commit): take the MOVE sources out of their
                    // slots — whole-root transfer, typed zero lands, the
                    // generation bump retires stale rooted views (mirror of
                    // MOVE's transfer bookkeeping; clone sources keep their
                    // slots untouched). The env's materialization is one
                    // VALUE allocation on the fault seam (V-07: a fault
                    // here reports the attempt and consumes NO source —
                    // the kill loop below never runs).
                    if let Some(n) = limits.fault_after_allocs {
                        st.alloc_events += 1;
                        if st.alloc_events == n {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at value allocation #{} (closure env)",
                                n
                            )));
                        }
                    }
                    let parent_env_handle = st.frames.last().expect("frame present").closure_env;
                    let mut move_sources: Vec<Value> = Vec::new();
                    if move_sources.try_reserve_exact(captures.len()).is_err() {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: "could not reserve capture sources".into(),
                        });
                    }
                    // R1-F01: move sources are collected in CAPTURE order —
                    // commit binds the k-th source to the k-th Move spec.
                    // MoveFromEnv takes the PARENT env's field out
                    // (moved-out state + placeholder): the child env alone
                    // owns the value from commit on; plain Move takes the
                    // whole slot (typed zero + generation bump).
                    for c in captures.iter() {
                        match c.kind {
                            crate::mir::CaptureKind::MoveFromEnv => {
                                let h =
                                    parent_env_handle.expect("MoveFromEnv requires an env binding");
                                let taken = st
                                    .closure_envs
                                    .get_mut(&h)
                                    .and_then(|e| e.env.borrow_mut().take_field(c.src as usize));
                                match taken {
                                    Some(v) => {
                                        let mut visited = 0u64;
                                        let old = v.deep_size(&mut visited);
                                        st.steps = st.steps.saturating_add(visited);
                                        st.slot_bytes = st.slot_bytes.saturating_sub(
                                            old.saturating_sub(std::mem::size_of::<Value>()),
                                        );
                                        move_sources.push(v);
                                    }
                                    None => {
                                        return Some(ExecOutcome::Trap {
                                            kind: TrapKind::InvalidHandle,
                                            span: span_of(func, flat)
                                                .map(|sp| v.map_span(func_idx, sp)),
                                        })
                                    }
                                }
                            }
                            crate::mir::CaptureKind::Move => {
                                // PLAN-964: an Object capture is the Rc share
                                // itself — the creator slot stays live (the
                                // resolver's moved=false), the env field gets
                                // a copy of the handle.
                                let is_object = matches!(
                                    v.mir_type_of(func_idx, func.slots[c.src as usize].ty),
                                    Some(crate::mir::MirType::Object { .. })
                                );
                                let taken = if is_object {
                                    let fr = st.frames.last().expect("frame present");
                                    fr.slots[c.src as usize].clone()
                                } else {
                                    let mut visited = 0u64;
                                    let fr = st.frames.last_mut().expect("frame present");
                                    let old = fr.slots[c.src as usize].deep_size(&mut visited);
                                    let zero = v.zero_of(func_idx, func.slots[c.src as usize].ty);
                                    let new = zero.deep_size(&mut visited);
                                    st.steps += visited;
                                    st.slot_bytes =
                                        st.slot_bytes.saturating_sub(old.saturating_sub(new));
                                    fr.gens[c.src as usize] =
                                        fr.gens[c.src as usize].wrapping_add(1);
                                    std::mem::replace(&mut fr.slots[c.src as usize], zero)
                                };
                                move_sources.push(taken);
                            }
                            _ => {}
                        }
                    }
                    let (env, commit_acc) = match plan.commit(move_sources) {
                        Ok(x) => x,
                        // Unreachable for executor-handed sources (the very
                        // values prepare admitted); stays Infra, never a
                        // silent pass.
                        Err((e, _sources)) => {
                            return Some(ExecOutcome::Infra(format!(
                                "closure commit rejected: {}",
                                e.code()
                            )))
                        }
                    };
                    st.steps += commit_acc.fields;
                    // The env joins the ONE value-data line (§5.2:
                    // 槽+聚合+buffer+环境).
                    let mut visited = 0u64;
                    let env_bytes = env
                        .deep_size(&mut visited)
                        .saturating_add(closure_binding_bytes(env.field_count(), borrows.len()));
                    st.steps += visited;
                    if st.slot_bytes.saturating_add(env_bytes) > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live data incl. closure env would reach {} bytes, above budget {}",
                                st.slot_bytes + env_bytes,
                                limits.max_slot_bytes
                            ),
                        });
                    }
                    let sig_ty = func.slots[*dst as usize].ty;
                    st.closure_envs.insert(
                        handle,
                        ClosureEntry {
                            env: std::rc::Rc::new(std::cell::RefCell::new(env)),
                            func: target,
                            sig: sig_ty,
                            borrows,
                        },
                    );
                    let cref = Value::Closure(crate::contract::ClosureRefV {
                        func: target,
                        sig: sig_ty,
                        env: handle,
                        gen: handle,
                    });
                    if let Err(out) = commit_slot_write(st, *dst as usize, cref, limits) {
                        return Some(out);
                    }
                    st.slot_bytes += env_bytes;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                }
                MirInstr::CallClosure { dst, closure, args } => {
                    let cv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*closure as usize].clone()
                    };
                    let cref = match cv {
                        Value::Closure(c) => c,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "call-closure operand holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    // V-04 runtime defense in depth: the store re-check (a
                    // stale handle traps before any callee side effect).
                    if !closure_ref_valid(st, cref) || !closure_borrows_valid(st, cref) {
                        return Some(ExecOutcome::Trap {
                            kind: TrapKind::InvalidHandle,
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    if st.frames.len() >= limits.max_frames {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::Frames,
                            message: format!("guest frames exceeded {}", limits.max_frames),
                        });
                    }
                    let callee_fn = v.fn_at(cref.func).expect("verify bound the closure callee");
                    // Shallow pre-gate, then the authoritative deep check on
                    // the FILLED frame (mirror of CALL's discipline).
                    let prospective =
                        st.slot_bytes + callee_fn.slots.len() * crate::contract::SLOT_CELL_BYTES;
                    if prospective > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                prospective, limits.max_slot_bytes
                            ),
                        });
                    }
                    let (slots, allocation) =
                        match crate::frame_allocation::reserve_slots(callee_fn.slots.len()) {
                            Ok(v) => v,
                            Err(()) => {
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::SlotBytes,
                                    message: "callee frame slot allocation failed".into(),
                                })
                            }
                        };
                    st.frame_seq += 1;
                    let mut nf = Frame {
                        func: cref.func,
                        block: callee_fn.entry,
                        ip: 0,
                        slots,
                        gens: vec![0; callee_fn.slots.len()],
                        seq: st.frame_seq,
                        _allocation: allocation,
                        ret_dst: Some(*dst),
                        closure_env: Some(cref.env),
                        mut_writebacks: Vec::new(),
                    };
                    let caller = st.frames.last().expect("frame present");
                    let mut ai = args.iter().map(|a| caller.slots[*a as usize].clone());
                    for s in &callee_fn.slots {
                        nf.slots.push(if s.kind == crate::mir::SlotKind::Param {
                            ai.next().expect("arity verified at admission")
                        } else {
                            v.zero_of(cref.func, s.ty)
                        });
                    }
                    // Sig-driven move-in kills (mirror CALL; the signature
                    // comes from the Closure type, never an Fn slot).
                    // PLAN-919: mirror CALL's lifecycle events too.
                    if st.lifecycle_on {
                        st.trace.lifecycle.push_frame_enter(nf.seq);
                    }
                    let mut moved_params: Vec<usize> = Vec::new();
                    {
                        let closure_type = v.mir_type_of(func_idx, func.slots[*closure as usize].ty);
                        for (ai, a) in args.iter().enumerate() {
                            let ty = func.slots[*a as usize].ty;
                            let param_borrows = closure_type
                                .and_then(|t| match t {
                                    crate::mir::MirType::Closure(sig) => {
                                        sig.params.get(ai).copied()
                                    }
                                    _ => None,
                                })
                                .map(|pt| !v.type_is_owned(func_idx, pt))
                                .unwrap_or(false);
                            if v.type_is_owned(func_idx, ty) && !param_borrows {
                                let zero = v.zero_of(func_idx, ty);
                                owned_kill_slot(st, *a as usize, zero);
                                moved_params.push(ai);
                            }
                        }
                    }
                    if st.lifecycle_on {
                        let param_slots: Vec<usize> = callee_fn
                            .slots
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| s.kind == crate::mir::SlotKind::Param)
                            .map(|(i, _)| i)
                            .collect();
                        for ai in moved_params {
                            if let Some(&slot_idx) = param_slots.get(ai) {
                                if let Some((kind, id, key)) = owned_identity(&nf.slots[slot_idx]) {
                                    st.trace.lifecycle.push_own(
                                        kind,
                                        id,
                                        key,
                                        nf.seq,
                                        slot_idx as u32,
                                        nf.gens[slot_idx],
                                    );
                                }
                            }
                        }
                    }
                    let mut visited = 0u64;
                    let callee_bytes = frame_slots_bytes(&nf.slots, &mut visited);
                    st.steps += visited;
                    let prospective = st.slot_bytes + callee_bytes;
                    if prospective > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                prospective, limits.max_slot_bytes
                            ),
                        });
                    }
                    st.slot_bytes = prospective;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    st.frames.push(nf);
                }
                MirInstr::EnvGet { dst, field } => {
                    let handle = {
                        let fr = st.frames.last().expect("frame present");
                        match fr.closure_env {
                            Some(h) => h,
                            None => {
                                return Some(ExecOutcome::Infra(
                                    "env-get in a frame with no closure binding \
                                     (admission violation)"
                                        .to_string(),
                                ))
                            }
                        }
                    };
                    // Handle-share read: the env retains ownership; the
                    // budget is commit_slot_write's deep delta (the frozen
                    // conservative rule charges the shared deep size).
                    let share = match st
                        .closure_envs
                        .get(&handle)
                        .and_then(|e| e.env.borrow().field(*field as usize).cloned())
                    {
                        Some(v) => v,
                        None => {
                            return Some(ExecOutcome::Trap {
                                kind: TrapKind::InvalidHandle,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                    };
                    let mut visited = 0u64;
                    let deep = share.deep_size(&mut visited);
                    st.steps += visited;
                    if st.slot_bytes.saturating_add(deep) > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "env field share {} bytes would reach {} bytes, above budget {}",
                                deep,
                                st.slot_bytes + deep,
                                limits.max_slot_bytes
                            ),
                        });
                    }
                    if let Err(out) = commit_slot_write(st, *dst as usize, share, limits) {
                        return Some(out);
                    }
                }
                MirInstr::Clone { dst, src } => {
                    // Explicit deep clone (782): per-field independent
                    // buffers, scalars by value, empty Str zero-alloc.
                    let sv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    // PLAN-823 (§5.1.2): cloning a CLOSURE deep-clones its
                    // ENV — the copy owns independent resources under a
                    // fresh store handle (V-06: 副本资源独立). A stale
                    // source handle traps before any copy (defense in
                    // depth, mirroring CALL_CLOSURE).
                    if let Value::Closure(cref) = sv {
                        if !closure_ref_valid(st, cref)
                            || st
                                .closure_envs
                                .get(&cref.env)
                                .map(|e| !e.borrows.is_empty())
                                .unwrap_or(true)
                        {
                            return Some(ExecOutcome::Trap {
                                kind: TrapKind::InvalidHandle,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                        if st.closure_envs.try_reserve(1).is_err() {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "could not reserve cloned closure store entry".into(),
                            });
                        }
                        let env = match st.closure_envs.get(&cref.env) {
                            Some(e) => e.env.borrow(),
                            None => {
                                return Some(ExecOutcome::Trap {
                                    kind: TrapKind::InvalidHandle,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                })
                            }
                        };
                        let Some(handle) = reserve_closure_handle() else {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::TableEntries,
                                message: "closure handle space exhausted".into(),
                            });
                        };
                        let mut visited = 0u64;
                        let env_bytes = env
                            .deep_size(&mut visited)
                            .saturating_add(closure_binding_bytes(env.field_count(), 0));
                        st.steps += visited;
                        if st.slot_bytes.saturating_add(env_bytes) > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: format!(
                                    "closure env clone {} bytes would reach {} bytes, above budget {}",
                                    env_bytes,
                                    st.slot_bytes + env_bytes,
                                    limits.max_slot_bytes
                                ),
                            });
                        }
                        let wall_left = limits.wall.saturating_sub(started.elapsed());
                        let mut new_fields = Vec::new();
                        if new_fields.try_reserve_exact(env.field_count()).is_err() {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "could not reserve cloned environment fields".into(),
                            });
                        }
                        // PLAN-909 clone memo (§5.2.3): fields that alias
                        // ONE cell (same buffer id) inside this clone root
                        // map to ONE fresh buffer — the copy re-shares it,
                        // so the original graph's internal sharing shape
                        // survives a closure clone (both copied fields keep
                        // observing each other's writes; nothing reconnects
                        // to the source graph).
                        let mut cell_memo: std::collections::BTreeMap<u64, Value> =
                            std::collections::BTreeMap::new();
                        for i in 0..env.field_count() {
                            let f = env.field(i).expect("field_count bounds i");
                            let cloned_field = match f {
                                Value::List(handle) => {
                                    match cell_memo.get(&handle.buf_id()) {
                                        Some(shared) => shared.clone(),
                                        None => {
                                            let fresh = match clone_owned_value(
                                                f,
                                                &st.arena,
                                                &cancel,
                                                wall_left,
                                                &mut st.steps,
                                                limits.max_steps,
                                            ) {
                                                Ok(v) => v,
                                                Err(out) => {
                                                    // Partial output unwinds through the
                                                    // fields' own handle drops (the visitor
                                                    // fully unwound each single clone).
                                                    return Some(out);
                                                }
                                            };
                                            if let Value::List(new_handle) = &fresh {
                                                cell_memo.insert(
                                                    handle.buf_id(),
                                                    Value::List(new_handle.clone()),
                                                );
                                            }
                                            fresh
                                        }
                                    }
                                }
                                _ => match clone_owned_value(
                                    f,
                                    &st.arena,
                                    &cancel,
                                    wall_left,
                                    &mut st.steps,
                                    limits.max_steps,
                                ) {
                                    Ok(v) => v,
                                    Err(out) => {
                                        // Partial output unwinds through the
                                        // fields' own handle drops (the visitor
                                        // fully unwound each single clone).
                                        return Some(out);
                                    }
                                },
                            };
                            new_fields.push(cloned_field);
                        }
                        drop(env);
                        let new_env = crate::closures::ClosureEnv::from_fields(new_fields);
                        st.closure_envs.insert(
                            handle,
                            ClosureEntry {
                                env: std::rc::Rc::new(std::cell::RefCell::new(new_env)),
                                func: cref.func,
                                sig: cref.sig,
                                borrows: Vec::new(),
                            },
                        );
                        st.slot_bytes += env_bytes;
                        st.trace.peak_slot_bytes =
                            st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                        let new_ref = Value::Closure(crate::contract::ClosureRefV {
                            func: cref.func,
                            sig: cref.sig,
                            env: handle,
                            gen: handle,
                        });
                        if let Err(out) = commit_slot_write(st, *dst as usize, new_ref, limits) {
                            return Some(out);
                        }
                        continue;
                    }
                    let mut visited = 0u64;
                    let new_size = sv.deep_size(&mut visited);
                    if let Err(out) = owned_alloc_precheck(st, new_size, *dst as usize, limits) {
                        return Some(out);
                    }
                    // F822-R11-01: no precharge and no memory-check
                    // substitute — the visitor charges the shared
                    // cumulative fuel INCREMENTALLY: one structural unit
                    // per node plus the OUTPUT bytes of every fresh Str
                    // buffer, so the clone's cost scales with its data
                    // volume and is exhaustible mid-clone (InstrSteps).
                    // F822-R11-02: wall_left is the segment's remaining
                    // allowance AT THIS POINT; the helper measures elapsed
                    // against ITS OWN entry origin, so helper entry +
                    // wall_left reproduces the segment's absolute deadline
                    // exactly (one coordinate system, explicitly passed —
                    // no thread-local segment state participates).
                    // Cancelled, wall and fuel outcomes surface mid-clone
                    // with the partial assembly fully unwound.
                    let wall_left = limits.wall.saturating_sub(started.elapsed());
                    let cloned = match clone_owned_value(
                        &sv,
                        &st.arena,
                        &cancel,
                        wall_left,
                        &mut st.steps,
                        limits.max_steps,
                    ) {
                        Ok(v) => v,
                        Err(out) => return Some(out),
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, cloned, limits) {
                        return Some(out);
                    }
                }
                MirInstr::Move { dst, src } => {
                    // Whole-root transfer: the source slot dies HERE (V-05
                    // generation bump makes stale rooted views unusable).
                    let (mut sv, zero) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*src as usize].clone(),
                            v.zero_of(func_idx, func.slots[*src as usize].ty),
                        )
                    };
                    // PLAN-110（Q7）：动态列表槽接收 JSON 值域（Dyn 包裹的 JSON 数组）
                    // 时解包成列表句柄——否则后续 len/迭代报 `list operand holds dyn`。
                    if matches!(
                        v.mir_type_of(func_idx, func.slots[*dst as usize].ty),
                        Some(crate::mir::MirType::List(_))
                    ) {
                        if let Value::Dyn(dynamic) = &sv {
                            if let Value::List(handle) = dynamic.as_value() {
                                sv = Value::List(handle.clone());
                            }
                        }
                    }
                    if let Err(out) = commit_slot_write(st, *dst as usize, sv, limits) {
                        return Some(out);
                    }
                    owned_kill_slot(st, *src as usize, zero);
                }
                MirInstr::View { dst, src } => {
                    let (share, n) = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*src as usize] {
                            Value::Str(h) => (
                                h.clone(),
                                h.scan().scalar_len(h.bytes()).unwrap_or(0) as u32,
                            ),
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "VIEW source holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let view = Value::StrView(crate::contract::StrView {
                        src: crate::contract::StrViewSrc::Share(share),
                        start: 0,
                        end: n,
                    });
                    if let Err(out) = commit_slot_write(st, *dst as usize, view, limits) {
                        return Some(out);
                    }
                }
                MirInstr::MutRef { dst, src } => {
                    // The exclusive write token: a (frame, slot,
                    // generation) handle over the ROOT slot. Writes never
                    // go through the token (the static analysis gates the
                    // root while any token is live) — the handle IS the
                    // exclusivity lock (V-05 generation domain).
                    let tok = {
                        let fr = st.frames.last().expect("frame present");
                        Value::MutRef(crate::contract::MutRefV {
                            frame: fr.seq as u32,
                            slot: *src as u32,
                            gen: fr.gens[*src as usize],
                        })
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, tok, limits) {
                        return Some(out);
                    }
                }
                MirInstr::FieldMove { dst, root, path } => {
                    // R3-F08 per-field consumption: `dst` receives the
                    // field VALUE (an Rc share for records, the handle for
                    // Str — the share IS the transfer); the leaf's slot in
                    // the root becomes its typed ZERO and the root slot's
                    // generation bumps (stale views over the moved field
                    // retire). The root stays live for its remaining
                    // fields — the write-back wrapper is consumed field by
                    // field (f0 result + one wb per mut param).
                    let field_zero = v.zero_of(func_idx, func.slots[*dst as usize].ty);
                    let taken = {
                        let fr = st.frames.last_mut().expect("frame present");
                        let root_val = &mut fr.slots[*root as usize];
                        let mut visited = 0u64;
                        let before = root_val.deep_size(&mut visited);
                        let taken = match crate::place::field_take(root_val, path, field_zero) {
                            Some(f) => f,
                            None => {
                                return Some(ExecOutcome::Infra(format!(
                                    "field-move path {:?} does not resolve on the root (admission violation)",
                                    path
                                )))
                            }
                        };
                        let after = root_val.deep_size(&mut visited);
                        st.steps += visited;
                        st.slot_bytes = st.slot_bytes.saturating_sub(before.saturating_sub(after));
                        fr.gens[*root as usize] = fr.gens[*root as usize].wrapping_add(1);
                        taken
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, taken, limits) {
                        return Some(out);
                    }
                }
                MirInstr::Drop { slot } => {
                    // PLAN-823: dropping a CLOSURE releases its env from
                    // the store FIRST (reverse capture order); the metadata
                    // cell then dies through the ordinary kill path.
                    {
                        let fr = st.frames.last().expect("frame present");
                        if let Value::Closure(cref) = fr.slots[*slot as usize] {
                            if !closure_ref_valid(st, cref) {
                                return Some(ExecOutcome::Trap {
                                    kind: TrapKind::InvalidHandle,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                });
                            }
                            release_closure_env(st, cref.env);
                        }
                    }
                    // Explicit drop: take the owned value out; its
                    // StrHandle drops report the frees to the arena
                    // (exactly-once, reverse-creation order inside the
                    // value), the generation bump retires stale rooted
                    // views, and the slot returns to the uninit zero.
                    let zero = v.zero_of(func_idx, func.slots[*slot as usize].ty);
                    owned_kill_slot(st, *slot as usize, zero);
                }
                MirInstr::BorrowEnd { .. } => {
                    // The token is a plain value: release is a no-op at
                    // runtime (the static analysis gates conflicts).
                }
                MirInstr::StrLen { dst, view } | MirInstr::StrLenBytes { dst, view } => {
                    let vv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*view as usize].clone()
                    };
                    let text = match indexed_text_source(&vv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let res = match instr {
                        MirInstr::StrLen { .. } => (text.end - text.start) as i32,
                        _ => {
                            // `None` (invalid UTF-8 storage, out-of-domain
                            // stored range) and a reversed range keep the
                            // legacy rule and its diagnostic.
                            let (bs, be) = match indexed_range(&text, text.start, text.end) {
                                Some(range @ (bs, be)) if bs <= be => range,
                                _ => match crate::owned_text::scalar_range_to_bytes(
                                    text.bytes,
                                    text.start as i32,
                                    text.end as i32,
                                ) {
                                    Ok(r) => r,
                                    Err(kind) => {
                                        return Some(ExecOutcome::Trap {
                                            kind,
                                            span: span_of(func, flat)
                                                .map(|sp| v.map_span(func_idx, sp)),
                                        })
                                    }
                                }
                            };
                            (be - bs) as i32
                        }
                    };
                    let res = Value::I32(res);
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::StrFind {
                    dst,
                    text,
                    pattern,
                    start,
                } => {
                    let (text, pattern, start) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*text as usize].clone(),
                            fr.slots[*pattern as usize].clone(),
                            fr.slots[*start as usize].as_i32(),
                        )
                    };
                    let (text, text_view) = match borrowed_text_source(&text) {
                        Ok(source) => source,
                        Err(out) => return Some(out),
                    };
                    let (pattern, pattern_view) = match borrowed_text_source(&pattern) {
                        Ok(source) => source,
                        Err(out) => return Some(out),
                    };
                    let Some(start) = start else {
                        return Some(ExecOutcome::Infra("STR_FIND start is not I32".into()));
                    };
                    let found = if let (Some(text), Some([needle])) = (
                        ascii_scan_range(text, text_view),
                        ascii_scan_range(pattern, pattern_view),
                    ) {
                        if let Err(out) = charge_exec_work(st, 1, limits, cancel, started) {
                            return Some(out);
                        }
                        match usize::try_from(start)
                            .ok()
                            .and_then(|start| text.get(start..))
                        {
                            Some(tail) => match scan_ascii(
                                tail.iter().copied(),
                                |byte| byte == *needle,
                                st,
                                limits,
                                cancel,
                                started,
                            ) {
                                Ok(Some(index)) => start + index as i32,
                                Ok(None) => -1,
                                Err(out) => return Some(out),
                            },
                            None => -1,
                        }
                    } else {
                        let units = (text.len() as u64).saturating_add(pattern.len() as u64);
                        if let Err(out) = charge_exec_work(st, units, limits, cancel, started) {
                            return Some(out);
                        }
                        let text = match text_scan_range(text, text_view) {
                            Ok(text) => text,
                            Err(out) => return Some(out),
                        };
                        let pattern = match text_scan_range(pattern, pattern_view) {
                            Ok(pattern) => pattern,
                            Err(out) => return Some(out),
                        };
                        u32::try_from(start)
                            .ok()
                            .and_then(|index| scalar_boundary(text, index))
                            .and_then(|offset| {
                                let tail = &text[offset..];
                                tail.find(pattern)
                                    .map(|byte| start + tail[..byte].chars().count() as i32)
                            })
                            .unwrap_or(-1)
                    };
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::I32(found), limits)
                    {
                        return Some(out);
                    }
                }
                MirInstr::StrTrim { dst, view } => {
                    let value =
                        st.frames.last().expect("frame present").slots[*view as usize].clone();
                    let (bytes, view) = match borrowed_text_source(&value) {
                        Ok(source) => source,
                        Err(out) => return Some(out),
                    };
                    let trimmed = if let Some(text) = ascii_scan_range(bytes, view) {
                        let non_space = |byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
                        let first = match scan_ascii(
                            text.iter().copied(),
                            non_space,
                            st,
                            limits,
                            cancel,
                            started,
                        ) {
                            Ok(found) => found,
                            Err(out) => return Some(out),
                        };
                        if let Some(first) = first {
                            let last = match scan_ascii(
                                text[first..].iter().rev().copied(),
                                non_space,
                                st,
                                limits,
                                cancel,
                                started,
                            ) {
                                Ok(Some(end)) => text.len() - end,
                                Ok(None) => unreachable!("first non-space is in reverse scan"),
                                Err(out) => return Some(out),
                            };
                            &text[first..last]
                        } else {
                            &text[..0]
                        }
                    } else {
                        if let Err(out) =
                            charge_exec_work(st, bytes.len() as u64, limits, cancel, started)
                        {
                            return Some(out);
                        }
                        let text = match text_scan_range(bytes, view) {
                            Ok(text) => text,
                            Err(out) => return Some(out),
                        };
                        text.trim_matches([' ', '\t', '\n', '\r']).as_bytes()
                    };
                    if matches!(
                        v.mir_type_of(func_idx, func.slots[*dst as usize].ty),
                        Some(MirType::I32)
                    ) {
                        let length = std::str::from_utf8(trimmed)
                            .expect("trim preserves verified UTF-8")
                            .chars()
                            .count() as i32;
                        if let Err(out) =
                            commit_slot_write(st, *dst as usize, Value::I32(length), limits)
                        {
                            return Some(out);
                        }
                    } else {
                        let deep = std::mem::size_of::<Value>() + trimmed.len();
                        if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                            return Some(out);
                        }
                        if let Err(out) =
                            charge_exec_work(st, trimmed.len() as u64, limits, cancel, started)
                        {
                            return Some(out);
                        }
                        let owned = match st.arena.try_alloc(trimmed) {
                            Ok(handle) => Value::Str(handle),
                            Err(attempt) => {
                                return Some(ExecOutcome::Infra(format!(
                                    "fault-injected at owned allocation attempt #{attempt}"
                                )))
                            }
                        };
                        if let Err(out) = commit_slot_write(st, *dst as usize, owned, limits) {
                            return Some(out);
                        }
                    }
                }
                MirInstr::StrUpper { dst, view } => {
                    let value =
                        st.frames.last().expect("frame present").slots[*view as usize].clone();
                    let (bytes, view) = match borrowed_text_source(&value) {
                        Ok(source) => source,
                        Err(out) => return Some(out),
                    };
                    let result = (|| {
                        charge_exec_work(st, bytes.len() as u64, limits, cancel, started)?;
                        let text = text_scan_range(bytes, view)?;
                        let mut length = 0usize;
                        for ch in text.chars().flat_map(char::to_uppercase) {
                            let width = ch.len_utf8();
                            charge_exec_work(st, width as u64, limits, cancel, started)?;
                            length = length.saturating_add(width);
                        }
                        let deep = std::mem::size_of::<Value>().saturating_add(length);
                        owned_alloc_precheck(st, deep, *dst as usize, limits)?;
                        let mut converted = Vec::new();
                        converted.try_reserve_exact(length).map_err(|_| ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: "unable to allocate uppercase text".into(),
                        })?;
                        for ch in text.chars().flat_map(char::to_uppercase) {
                            let mut encoded = [0; 4];
                            let bytes = ch.encode_utf8(&mut encoded).as_bytes();
                            charge_exec_work(st, bytes.len() as u64, limits, cancel, started)?;
                            converted.extend_from_slice(bytes);
                        }
                        let owned = st.arena.try_alloc_boxed(converted.into_boxed_slice())
                            .map_err(|attempt| ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{attempt}"
                            )))?;
                        commit_slot_write(st, *dst as usize, Value::Str(owned), limits)
                    })();
                    if let Err(out) = result {
                        return Some(out);
                    }
                }
                MirInstr::StrLower { dst, view } => {
                    let value =
                        st.frames.last().expect("frame present").slots[*view as usize].clone();
                    let result = (|| {
                        let (bytes, view) = borrowed_text_source(&value)?;
                        charge_exec_work(st, bytes.len() as u64, limits, cancel, started)?;
                        let text = text_scan_range(bytes, view)?;
                        let mut length = 0usize;
                        for ch in text.chars().flat_map(char::to_lowercase) {
                            let width = ch.len_utf8();
                            charge_exec_work(st, width as u64, limits, cancel, started)?;
                            length = length.saturating_add(width);
                        }
                        let deep = std::mem::size_of::<Value>().saturating_add(length);
                        owned_alloc_precheck(st, deep, *dst as usize, limits)?;
                        charge_exec_work(
                            st,
                            text.len().saturating_add(length) as u64,
                            limits,
                            cancel,
                            started,
                        )?;
                        // Full-string casing resolves final sigma. Both sigma forms have
                        // the same UTF-8 width, so scalar casing yields the exact byte budget.
                        let converted = text.to_lowercase().into_bytes().into_boxed_slice();
                        let owned = st.arena.try_alloc_boxed(converted)
                            .map_err(|attempt| ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{attempt}"
                            )))?;
                        commit_slot_write(st, *dst as usize, Value::Str(owned), limits)
                    })();
                    if let Err(out) = result {
                        return Some(out);
                    }
                }
                MirInstr::StrCharAt { dst, view, index } => {
                    let (vv, iv) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*view as usize].clone(),
                            fr.slots[*index as usize].clone(),
                        )
                    };
                    let text = match indexed_text_source(&vv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let idx = match iv {
                        Value::I32(i) => i,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "char_at index holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    // PLAN-1139 T-03 (SD-01): the index domain is THIS view's
                    // scalar range — the same domain `slice` validates against,
                    // and the one the native/mn legs already have
                    // (`ac_rt_char_at` / `mn_coll_str_char_at` decode over the
                    // view's own byte range). Before this, a view index could
                    // step past the view's end and land on storage the view
                    // does not cover (D-1132-CHARAT-VIEW-BOUND).
                    let view_scalars = text.end.saturating_sub(text.start);
                    let in_view = idx >= 0 && (idx as u32) < view_scalars;
                    let found = if in_view {
                        i64::try_from(text.start)
                            .ok()
                            .and_then(|start| Some(start + idx as i64))
                            .and_then(|absolute| u32::try_from(absolute).ok())
                            .and_then(|absolute| text.scan.seek(text.bytes, absolute))
                            .and_then(|offset| scalar_at(text.bytes, offset))
                    } else {
                        None
                    };
                    let scalar = match found {
                        Some(c) => Ok(c),
                        // In-domain position the scan state declined (invalid
                        // UTF-8, defensive): the legacy helper keeps the exact
                        // diagnostic for that same in-view position.
                        None if in_view => {
                            crate::owned_text::char_at(text.bytes, text.start as i32 + idx)
                        }
                        None => Err(crate::contract::TrapKind::StrIndex),
                    };
                    match scalar {
                        Ok(c) => {
                            let res = Value::Char(c);
                            if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                                return Some(out);
                            }
                        }
                        Err(kind) => {
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            })
                        }
                    }
                }
                MirInstr::StrSlice {
                    dst,
                    view,
                    start,
                    end,
                } => {
                    let (vv, s_v, e_v) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*view as usize].clone(),
                            fr.slots[*start as usize].clone(),
                            fr.slots[*end as usize].clone(),
                        )
                    };
                    let text = match indexed_text_source(&vv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let (s_i, e_i) = match (s_v, e_v) {
                        (Value::I32(a), Value::I32(b)) => (a, b),
                        _ => {
                            return Some(ExecOutcome::Infra(
                                "slice bounds hold a non-i32 (admission violation)".to_string(),
                            ))
                        }
                    };
                    // Validate against THIS view's range, then rebases.
                    if s_i < 0
                        || e_i < 0
                        || s_i > e_i
                        || text.start as i32 + e_i > text.end as i32
                    {
                        return Some(ExecOutcome::Trap {
                            kind: crate::contract::TrapKind::StrIndex,
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let sliced = Value::StrView(crate::contract::StrView {
                        src: vv.as_strview().unwrap().src.clone(),
                        start: text.start + s_i as u32,
                        end: text.start + e_i as u32,
                    });
                    if let Err(out) = commit_slot_write(st, *dst as usize, sliced, limits) {
                        return Some(out);
                    }
                }
                MirInstr::StrConcat { dst, lhs, rhs } => {
                    let (lv, rv_) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*lhs as usize].clone(),
                            fr.slots[*rhs as usize].clone(),
                        )
                    };
                    let (lb, ls) = match resolve_view_storage(&lv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let (rb, rs) = match resolve_view_storage(&rv_) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let l = project_bytes(lb, &ls);
                    let r = project_bytes(rb, &rs);
                    let mut joined = Vec::with_capacity(l.len() + r.len());
                    joined.extend_from_slice(l);
                    joined.extend_from_slice(r);
                    let deep = std::mem::size_of::<Value>() + joined.len();
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    // F821-R1-06: concat copies both operands — byte fuel.
                    st.steps += joined.len() as u64;
                    let res = match st.arena.try_alloc(&joined) {
                        Ok(h) => Value::Str(h),
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::StrToOwned { dst, view } => {
                    let vv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*view as usize].clone()
                    };
                    let (bytes, sv) = match resolve_view_storage(&vv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let projected = project_bytes(bytes, &sv).to_vec();
                    let deep = std::mem::size_of::<Value>() + projected.len();
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    // F821-R1-06: byte-scaled fuel for the range copy.
                    st.steps += projected.len() as u64;
                    let owned = match st.arena.try_alloc(&projected) {
                        Ok(h) => Value::Str(h),
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, owned, limits) {
                        return Some(out);
                    }
                }
                MirInstr::StrFromChar { dst, ch } => {
                    let cv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*ch as usize].clone()
                    };
                    let scalar = match cv {
                        Value::Char(c) => c,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "str_from_char holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    // PLAN-975 B1: materialize the scalar as a fresh owned
                    // 1-scalar Str buffer (UTF-8, 1..=4 bytes).
                    let mut buf = [0u8; 4];
                    let encoded = scalar.encode_utf8(&mut buf).as_bytes().to_vec();
                    let deep = std::mem::size_of::<Value>() + encoded.len();
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    // F821-R1-06: byte-scaled fuel for the materialization.
                    st.steps += encoded.len() as u64;
                    let owned = match st.arena.try_alloc(&encoded) {
                        Ok(h) => Value::Str(h),
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, owned, limits) {
                        return Some(out);
                    }
                }
                MirInstr::StrCmp { eq, dst, lhs, rhs } => {
                    let (lv, rv_) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*lhs as usize].clone(),
                            fr.slots[*rhs as usize].clone(),
                        )
                    };
                    let (lb, ls) = match resolve_view_bytes(v, func_idx, &lv) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let (rb, rs) = match resolve_view_bytes(v, func_idx, &rv_) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let same = project_bytes(&lb, &ls) == project_bytes(&rb, &rs);
                    let res = Value::Bool(if *eq { same } else { !same });
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::CharToCodepoint { dst, ch } => {
                    let cv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*ch as usize].clone()
                    };
                    let res = match cv {
                        Value::Char(c) => Value::I32(c as i32),
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "to_codepoint holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::CharFromCodepoint { dst, code } => {
                    let cv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*code as usize].clone()
                    };
                    let res = match cv {
                        Value::I32(n) => match char::from_u32(n as u32) {
                            Some(c) => Value::Char(c),
                            None => {
                                return Some(ExecOutcome::Trap {
                                    kind: crate::contract::TrapKind::CharInvalid,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                })
                            }
                        },
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "from_codepoint holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                // -- PLAN-822 collections surface (execution) -------------
                // PLAN-1355: ARRAY_NEW — one ledgered buffer whose capacity
                // equals its length, holding exactly the operand elements in
                // order. The buffer is marked fixed; an owned element
                // transfers in (its slot is killed), a Copy element is read.
                MirInstr::ArrayNew {
                    dst,
                    array_ty,
                    elems,
                } => {
                    let len = match v.mir_type_of(func_idx, *array_ty) {
                        Some(MirType::Array(a)) => a.len as usize,
                        _ => {
                            return Some(ExecOutcome::Infra(format!(
                                "array-new: MIR type {} is not an array (admission violation)",
                                array_ty
                            )))
                        }
                    };
                    if elems.len() != len {
                        return Some(ExecOutcome::Infra(format!(
                            "array-new: {} element(s) for a {}-element array (admission violation)",
                            elems.len(),
                            len
                        )));
                    }
                    let deep =
                        crate::contract::SLOT_CELL_BYTES.saturating_mul(len);
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    let values: Vec<Value> = {
                        let fr = st.frames.last().expect("frame present");
                        elems.iter().map(|e| fr.slots[*e as usize].clone()).collect()
                    };
                    let handle = match st.arena.try_alloc_list(values, len) {
                        Ok(h) => h,
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    handle.rc.borrow_mut().fixed = true;
                    st.steps += 1;
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::List(handle), limits)
                    {
                        return Some(out);
                    }
                    for e in elems {
                        if v.type_is_owned(func_idx, func.slots[*e as usize].ty) {
                            kill_value_slot(v, func_idx, func, st, *e as usize);
                        }
                    }
                }
                MirInstr::ListNew { dst, list_ty, cap } => {
                    let _ = list_ty;
                    let deep = crate::contract::SLOT_CELL_BYTES
                        .saturating_mul((*cap as usize).min(crate::contract::MAX_LIST_ELEMS));
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    let handle = match st.arena.try_alloc_list(Vec::new(), *cap as usize) {
                        Ok(h) => h,
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    st.steps += 1;
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::List(handle), limits)
                    {
                        return Some(out);
                    }
                }
                MirInstr::ListLen { dst, src } | MirInstr::ListCap { dst, src } => {
                    let n = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*src as usize] {
                            Value::List(h) => match instr {
                                MirInstr::ListLen { .. } => h.rc.borrow().elems.len() as i32,
                                _ => h.rc.borrow().cap as i32,
                            },
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, Value::I32(n), limits) {
                        return Some(out);
                    }
                }
                MirInstr::ListGet { dst, base, index } => {
                    let iv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*index as usize].clone()
                    };
                    let index = list_index_of(&iv);
                    let elem = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*base as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                index.and_then(|idx| buf.elems.get(idx).cloned())
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let Some(elem) = elem else {
                        let outcome = list_index_trap(v, func_idx, func, flat);
                        if let Some(outcome) =
                            dispatch_list_index_error(v, st, limits, outcome, &iv)
                        {
                            return Some(outcome);
                        }
                        continue;
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, elem, limits) {
                        return Some(out);
                    }
                }
                MirInstr::ListPush { root, value } => {
                    if let Some(out) = fixed_buffer_violation(
                        &st.frames.last().expect("frame present").slots[*root as usize],
                    ) {
                        return Some(out);
                    }
                    let val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*value as usize].clone()
                    };
                    let root_value =
                        st.frames.last().expect("frame present").slots[*root as usize].clone();
                    if let Err(out) = check_container_cycle(
                        &root_value,
                        &val,
                        st,
                        limits,
                        cancel,
                        started,
                        || span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                    ) {
                        return Some(out);
                    }
                    // Per-element fuel + budget BEFORE any mutation (a
                    // failure leaves the list and source untouched).
                    let mut visited = 0u64;
                    let elem_deep = val.deep_size(&mut visited);
                    st.steps += visited;
                    if st.slot_bytes.saturating_add(elem_deep) > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                st.slot_bytes + elem_deep,
                                limits.max_slot_bytes
                            ),
                        });
                    }
                    // PLAN-915 R02: a capacity growth is a REAL allocation
                    // attempt (the backing reallocation). The value seam
                    // counts it so the per-point sweep covers construction,
                    // clone and growth alike; it is checked BEFORE the
                    // mutation and only while a fault seam is armed (no
                    // production cost otherwise).
                    if limits.fault_after_allocs.is_some() {
                        let grows = {
                            let fr = st.frames.last().expect("frame present");
                            match &fr.slots[*root as usize] {
                                Value::List(h) => {
                                    let buf = h.rc.borrow();
                                    buf.elems.len() as u32 == buf.cap
                                        && buf.elems.len() < crate::contract::MAX_LIST_ELEMS
                                }
                                _ => false,
                            }
                        };
                        if grows {
                            if let Some(n) = limits.fault_after_allocs {
                                st.alloc_events += 1;
                                if st.alloc_events == n {
                                    return Some(ExecOutcome::Infra(format!(
                                        "fault-injected at value allocation #{} (list growth)",
                                        n
                                    )));
                                }
                            }
                        }
                    }
                    let push = {
                        let fr = st.frames.last_mut().expect("frame present");
                        match fr.slots[*root as usize].clone() {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                if buf.elems.len() >= crate::contract::MAX_LIST_ELEMS {
                                    drop(buf);
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::ListElems,
                                        message: format!(
                                            "list length would exceed {}",
                                            crate::contract::MAX_LIST_ELEMS
                                        ),
                                    });
                                }
                                if buf.elems.len() as u32 == buf.cap {
                                    let new_cap = grow_cap(buf.cap);
                                    if new_cap as usize > crate::contract::MAX_LIST_ELEMS {
                                        drop(buf);
                                        return Some(ExecOutcome::Resource {
                                            kind: ResourceKind::ListElems,
                                            message: format!(
                                                "list capacity would exceed {}",
                                                crate::contract::MAX_LIST_ELEMS
                                            ),
                                        });
                                    }
                                    buf.cap = new_cap;
                                }
                                buf.elems.push(val.clone());
                                buf.elem_gens.push(0);
                                buf.epoch = buf.epoch.wrapping_add(1);
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                        true
                    };
                    let _ = push;
                    st.slot_bytes += elem_deep;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    // The source transfers: kill an owned value slot.
                    kill_value_slot(v, func_idx, func, st, *value as usize);
                }
                MirInstr::ListInsert { root, index, value } => {
                    if let Some(out) = fixed_buffer_violation(
                        &st.frames.last().expect("frame present").slots[*root as usize],
                    ) {
                        return Some(out);
                    }
                    let (iv, val) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*index as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let root_value =
                        st.frames.last().expect("frame present").slots[*root as usize].clone();
                    if let Err(out) = check_container_cycle(
                        &root_value,
                        &val,
                        st,
                        limits,
                        cancel,
                        started,
                        || span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                    ) {
                        return Some(out);
                    }
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    let mut visited = 0u64;
                    let elem_deep = val.deep_size(&mut visited);
                    st.steps += visited;
                    if st.slot_bytes.saturating_add(elem_deep) > limits.max_slot_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::SlotBytes,
                            message: format!(
                                "live slot data would reach {} bytes, above budget {}",
                                st.slot_bytes + elem_deep,
                                limits.max_slot_bytes
                            ),
                        });
                    }
                    // PLAN-915 R02: insert capacity growth is the same real
                    // allocation attempt as push growth — counted on the
                    // value seam (before any mutation, only while a seam is
                    // armed).
                    if limits.fault_after_allocs.is_some() {
                        let grows = {
                            let fr = st.frames.last().expect("frame present");
                            match &fr.slots[*root as usize] {
                                Value::List(h) => {
                                    let buf = h.rc.borrow();
                                    buf.elems.len() as u32 == buf.cap
                                        && buf.elems.len() < crate::contract::MAX_LIST_ELEMS
                                }
                                _ => false,
                            }
                        };
                        if grows {
                            if let Some(n) = limits.fault_after_allocs {
                                st.alloc_events += 1;
                                if st.alloc_events == n {
                                    return Some(ExecOutcome::Infra(format!(
                                        "fault-injected at value allocation #{} (list growth)",
                                        n
                                    )));
                                }
                            }
                        }
                    }
                    let shifted = {
                        let fr = st.frames.last_mut().expect("frame present");
                        match fr.slots[*root as usize].clone() {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                if idx > buf.elems.len()
                                    || buf.elems.len() >= crate::contract::MAX_LIST_ELEMS
                                {
                                    drop(buf);
                                    return Some(list_index_trap(v, func_idx, func, flat));
                                }
                                if buf.elems.len() as u32 == buf.cap {
                                    let new_cap = grow_cap(buf.cap);
                                    if new_cap as usize > crate::contract::MAX_LIST_ELEMS {
                                        drop(buf);
                                        return Some(ExecOutcome::Resource {
                                            kind: ResourceKind::ListElems,
                                            message: format!(
                                                "list capacity would exceed {}",
                                                crate::contract::MAX_LIST_ELEMS
                                            ),
                                        });
                                    }
                                    buf.cap = new_cap;
                                }
                                // The tail shift is billed per moved element.
                                st.steps += (buf.elems.len() - idx) as u64;
                                buf.elems.insert(idx, val.clone());
                                buf.elem_gens.insert(idx, 0);
                                buf.epoch = buf.epoch.wrapping_add(1);
                                buf.elems.len() - idx - 1
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let _ = shifted;
                    st.slot_bytes += elem_deep;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    kill_value_slot(v, func_idx, func, st, *value as usize);
                }
                MirInstr::ListSet { root, index, value } => {
                    let (iv, val) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*index as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let root_value =
                        st.frames.last().expect("frame present").slots[*root as usize].clone();
                    if let Err(out) = check_container_cycle(
                        &root_value,
                        &val,
                        st,
                        limits,
                        cancel,
                        started,
                        || span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                    ) {
                        return Some(out);
                    }
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    // F822-R1-01: PRECHECK before any mutation — a budget
                    // rejection leaves the element, the source slot and
                    // the ledger untouched (§5.1.2 失败旧列表/源不变).
                    let mut visited = 0u64;
                    let new_deep = val.deep_size(&mut visited);
                    st.steps += visited;
                    let old_deep = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*root as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                match buf.elems.get(idx) {
                                    Some(old) => {
                                        let mut v2 = 0u64;
                                        let d = old.deep_size(&mut v2);
                                        st.steps += v2;
                                        d
                                    }
                                    None => {
                                        drop(buf);
                                        return Some(list_index_trap(v, func_idx, func, flat));
                                    }
                                }
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if new_deep > old_deep {
                        let delta = new_deep - old_deep;
                        if st.slot_bytes.saturating_add(delta) > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: format!(
                                    "live slot data would reach {} bytes, above budget {}",
                                    st.slot_bytes + delta,
                                    limits.max_slot_bytes
                                ),
                            });
                        }
                    }
                    // COMMIT: the swap-in and the old element's single
                    // release happen only after the budget admitted them.
                    let old_elem = {
                        let fr = st.frames.last_mut().expect("frame present");
                        match fr.slots[*root as usize].clone() {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                let old = std::mem::replace(&mut buf.elems[idx], val.clone());
                                buf.elem_gens[idx] = buf.elem_gens[idx].wrapping_add(1);
                                old
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    // F822-R12-01: the replaced element (any supported
                    // nested shape) releases through the explicit reverse
                    // cleanup, not the host drop glue.
                    drop_owned_reverse(st, old_elem);
                    if new_deep > old_deep {
                        st.slot_bytes += new_deep - old_deep;
                    } else {
                        st.slot_bytes = st.slot_bytes.saturating_sub(old_deep - new_deep);
                    }
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    kill_value_slot(v, func_idx, func, st, *value as usize);
                }
                MirInstr::ListRemove { dst, root, index } => {
                    if let Some(out) = fixed_buffer_violation(
                        &st.frames.last().expect("frame present").slots[*root as usize],
                    ) {
                        return Some(out);
                    }
                    let iv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*index as usize].clone()
                    };
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    // F822-R1-01 (same-cause sibling): precheck the
                    // destination's budget BEFORE the element moves out —
                    // a rejection leaves the list (contents AND epoch)
                    // untouched; the tail shift is billed per element.
                    let removed_deep = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*root as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                match buf.elems.get(idx) {
                                    Some(e) => {
                                        st.steps += (buf.elems.len() - 1 - idx) as u64;
                                        let mut v2 = 0u64;
                                        let d = e.deep_size(&mut v2);
                                        st.steps += v2;
                                        d
                                    }
                                    None => {
                                        drop(buf);
                                        return Some(list_index_trap(v, func_idx, func, flat));
                                    }
                                }
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if let Err(out) = owned_alloc_precheck(st, removed_deep, *dst as usize, limits)
                    {
                        return Some(out);
                    }
                    // COMMIT: the transfer-out and the epoch bump happen
                    // only after the budget admitted the destination.
                    let removed = {
                        let fr = st.frames.last_mut().expect("frame present");
                        match fr.slots[*root as usize].clone() {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                let out = buf.elems.remove(idx);
                                buf.elem_gens.remove(idx);
                                buf.epoch = buf.epoch.wrapping_add(1);
                                out
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    // The root shed the element; the destination gains it.
                    st.slot_bytes = st.slot_bytes.saturating_sub(removed_deep);
                    if let Err(out) = commit_slot_write(st, *dst as usize, removed, limits) {
                        return Some(out);
                    }
                }
                MirInstr::ListFieldGet {
                    dst,
                    base,
                    index,
                    path,
                } => {
                    let iv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*index as usize].clone()
                    };
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    let got = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*base as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                match buf.elems.get(idx) {
                                    Some(e) => field_get_val(e, path),
                                    None => {
                                        drop(buf);
                                        return Some(list_index_trap(v, func_idx, func, flat));
                                    }
                                }
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let mut res = match got {
                        Some(x) => x,
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "list-field-get path {:?} does not resolve (admission violation)",
                                path
                            )))
                        }
                    };
                    if v.is_strview_type(func_idx, func.slots[*dst as usize].ty) {
                        let Value::Str(text) = res else {
                            return Some(ExecOutcome::Infra("list text field is not Str".into()));
                        };
                        let bytes = text.bytes();
                        if let Err(out) =
                            charge_exec_work(st, bytes.len() as u64, limits, cancel, started)
                        {
                            return Some(out);
                        }
                        let Ok(value) = std::str::from_utf8(bytes) else {
                            return Some(ExecOutcome::Infra("list text field is not UTF-8".into()));
                        };
                        let end = value.chars().count() as u32;
                        res = Value::StrView(crate::contract::StrView {
                            src: crate::contract::StrViewSrc::Share(text),
                            start: 0,
                            end,
                        });
                    }
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::ListFieldView {
                    dst,
                    base,
                    index,
                    path,
                } => {
                    // PLAN-105 W105: NON-destructive element text view. The
                    // list is read-only here (no epoch bump, no element
                    // generation change); the view shares the field's text
                    // buffer — the standard borrowed-read guard (buffer
                    // identity + epoch at every view use) covers staleness.
                    let iv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*index as usize].clone()
                    };
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    let got = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*base as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                match buf.elems.get(idx) {
                                    // W108: empty path = the element itself
                                    // (a whole owned TEXT element view).
                                    Some(e) if path.is_empty() => Some(e.clone()),
                                    Some(e) => field_get_val(e, path),
                                    None => {
                                        drop(buf);
                                        return Some(list_index_trap(v, func_idx, func, flat));
                                    }
                                }
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let view = match got {
                        Some(Value::Str(h)) => {
                            let n = h.scan().scalar_len(h.bytes()).unwrap_or(0) as u32;
                            Value::StrView(crate::contract::StrView {
                                src: crate::contract::StrViewSrc::Share(h),
                                start: 0,
                                end: n,
                            })
                        }
                        Some(other) => {
                            return Some(ExecOutcome::Infra(format!(
                                "list-field-view path {:?} holds {} (admission violation: owned Str only)",
                                path,
                                other.type_name()
                            )))
                        }
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "list-field-view path {:?} does not resolve (admission violation)",
                                path
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, view, limits) {
                        return Some(out);
                    }
                }
                MirInstr::ListFieldSet {
                    root,
                    index,
                    path,
                    value,
                } => {
                    let (iv, val) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*index as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let idx = match list_index_of(&iv) {
                        Some(i) => i,
                        None => return Some(list_index_trap(v, func_idx, func, flat)),
                    };
                    // F822-R1-01 (same-cause sibling): PRECHECK the rebuilt
                    // element's deep delta BEFORE committing — a budget
                    // rejection leaves the field, the list and the source
                    // untouched; the old field chain drops once at commit.
                    let mut visited = 0u64;
                    let _val_deep = val.deep_size(&mut visited);
                    st.steps += visited;
                    let new_elem = {
                        let fr = st.frames.last().expect("frame present");
                        let handle = match fr.slots[*root as usize].clone() {
                            Value::List(h) => h,
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        };
                        let buf = handle.rc.borrow();
                        match buf.elems.get(idx) {
                            None => {
                                drop(buf);
                                return Some(list_index_trap(v, func_idx, func, flat));
                            }
                            Some(elem) => {
                                match crate::place::record_set_path(elem, path, val.clone()) {
                                    Some(ne) => {
                                        let mut v2 = 0u64;
                                        let nd = ne.deep_size(&mut v2);
                                        st.steps += v2;
                                        let mut v3 = 0u64;
                                        let od = elem.deep_size(&mut v3);
                                        st.steps += v3;
                                        if nd > od {
                                            let delta = nd - od;
                                            if st.slot_bytes.saturating_add(delta)
                                                > limits.max_slot_bytes
                                            {
                                                return Some(ExecOutcome::Resource {
                                                    kind: ResourceKind::SlotBytes,
                                                    message: format!(
                                                        "live slot data would reach {} bytes, above budget {}",
                                                        st.slot_bytes + delta,
                                                        limits.max_slot_bytes
                                                    ),
                                                });
                                            }
                                        }
                                        (ne, nd, od)
                                    }
                                    None => {
                                        return Some(ExecOutcome::Infra(format!(
                                            "list-field-set path {:?} does not resolve (admission violation)",
                                            path
                                        )))
                                    }
                                }
                            }
                        }
                    };
                    // COMMIT: swap the rebuilt element in; the old
                    // element's replaced field chain releases here, once.
                    let old_elem = {
                        let fr = st.frames.last_mut().expect("frame present");
                        match fr.slots[*root as usize].clone() {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                let old = std::mem::replace(&mut buf.elems[idx], new_elem.0);
                                buf.elem_gens[idx] = buf.elem_gens[idx].wrapping_add(1);
                                old
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    // F822-R12-01: explicit reverse cleanup for the
                    // replaced chain (no host drop-glue recursion).
                    drop_owned_reverse(st, old_elem);
                    if new_elem.1 > new_elem.2 {
                        st.slot_bytes += new_elem.1 - new_elem.2;
                    } else {
                        st.slot_bytes = st.slot_bytes.saturating_sub(new_elem.2 - new_elem.1);
                    }
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    kill_value_slot(v, func_idx, func, st, *value as usize);
                }
                MirInstr::VariantPack {
                    dst,
                    variant_ty,
                    disc,
                    payload,
                } => {
                    let payload_val = match payload {
                        Some(p) => {
                            let fr = st.frames.last().expect("frame present");
                            Some(fr.slots[*p as usize].clone())
                        }
                        None => None,
                    };
                    let res = Value::Variant(crate::contract::VariantValue {
                        ty: *variant_ty,
                        disc: *disc,
                        payload: payload_val.map(std::rc::Rc::new),
                    });
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                    if let Some(p) = payload {
                        kill_value_slot(v, func_idx, func, st, *p as usize);
                    }
                }
                MirInstr::VariantDisc { dst, src } => {
                    let d = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*src as usize] {
                            Value::Variant(var) => var.disc as i32,
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "variant operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, Value::I32(d), limits) {
                        return Some(out);
                    }
                }
                MirInstr::VariantGuard { dst, src, disc } => {
                    let b = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*src as usize] {
                            Value::Variant(var) => var.disc == *disc,
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "variant operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, Value::Bool(b), limits) {
                        return Some(out);
                    }
                }
                MirInstr::VariantProject { dst, root, disc } => {
                    // Runtime defense in depth: the wrong arm or an
                    // already-moved payload traps BEFORE any read.
                    let current = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*root as usize] {
                            Value::Variant(var) => (var.disc, var.payload.is_some()),
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "variant operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    if current.0 != *disc || !current.1 {
                        return Some(ExecOutcome::Trap {
                            kind: crate::contract::TrapKind::VariantBranch,
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let root_slot_ty = func.slots[*root as usize].ty;
                    let payload_owned = v.type_is_owned(
                        func_idx,
                        variant_payload_ty(v, func_idx, root_slot_ty, *disc),
                    );
                    if payload_owned {
                        // F822-R1-01 (same-cause sibling): precheck the
                        // destination BEFORE the payload moves out — a
                        // budget rejection leaves the variant's arm intact.
                        let mut visited = 0u64;
                        let deep = {
                            let fr = st.frames.last().expect("frame present");
                            match &fr.slots[*root as usize] {
                                Value::Variant(var) => var
                                    .payload
                                    .as_ref()
                                    .expect("checked above")
                                    .deep_size(&mut visited),
                                _ => unreachable!("checked above"),
                            }
                        };
                        st.steps += visited;
                        if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                            return Some(out);
                        }
                        // COMMIT: take the payload, shrink the root's
                        // live-data accounting, grow the destination.
                        let taken = {
                            let fr = st.frames.last_mut().expect("frame present");
                            match &mut fr.slots[*root as usize] {
                                Value::Variant(var) => var
                                    .payload
                                    .take()
                                    .map(|rc| (*rc).clone())
                                    .expect("checked above"),
                                _ => unreachable!("checked above"),
                            }
                        };
                        st.slot_bytes = st.slot_bytes.saturating_sub(deep);
                        if let Err(out) = commit_slot_write(st, *dst as usize, taken, limits) {
                            return Some(out);
                        }
                    } else {
                        let taken = {
                            let fr = st.frames.last_mut().expect("frame present");
                            match &mut fr.slots[*root as usize] {
                                Value::Variant(var) => var.payload.take().expect("checked above"),
                                _ => unreachable!("checked above"),
                            }
                        };
                        // Copy payload: the arm keeps its value.
                        let copy = taken.as_ref().clone();
                        {
                            let fr = st.frames.last_mut().expect("frame present");
                            match &mut fr.slots[*root as usize] {
                                Value::Variant(var) => {
                                    var.payload = Some(taken);
                                }
                                _ => unreachable!("checked above"),
                            }
                        }
                        if let Err(out) = commit_slot_write(st, *dst as usize, copy, limits) {
                            return Some(out);
                        }
                    }
                }
                MirInstr::VariantSwitch {
                    root,
                    disc,
                    payload,
                } => {
                    let payload_val = match payload {
                        Some(p) => {
                            let fr = st.frames.last().expect("frame present");
                            Some(fr.slots[*p as usize].clone())
                        }
                        None => None,
                    };
                    // The old live arm's payload drops exactly once inside
                    // commit_slot_write's old-value replacement.
                    let res = Value::Variant(crate::contract::VariantValue {
                        ty: {
                            let fr = st.frames.last().expect("frame present");
                            match &fr.slots[*root as usize] {
                                Value::Variant(var) => var.ty,
                                other => {
                                    return Some(ExecOutcome::Infra(format!(
                                        "variant operand holds {} (admission violation)",
                                        other.type_name()
                                    )))
                                }
                            }
                        },
                        disc: *disc,
                        payload: payload_val.map(std::rc::Rc::new),
                    });
                    if let Err(out) = commit_slot_write(st, *root as usize, res, limits) {
                        return Some(out);
                    }
                    if let Some(p) = payload {
                        kill_value_slot(v, func_idx, func, st, *p as usize);
                    }
                }
                // -- PLAN-822 R2 index-place surface (execution) ---------
                MirInstr::ListPlace { dst, base, index } => {
                    let iv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*index as usize].clone()
                    };
                    let index = list_index_of(&iv);
                    let place = {
                        let fr = st.frames.last().expect("frame present");
                        match &fr.slots[*base as usize] {
                            Value::List(h) => {
                                let buf = h.rc.borrow();
                                index.filter(|idx| *idx < buf.elems.len()).map(|idx| {
                                    crate::contract::ListPlaceV {
                                        frame: fr.seq as u32,
                                        slot: *base as u32,
                                        buf_id: buf.id,
                                        epoch: buf.epoch,
                                        index: idx as u32,
                                        elem_gen: buf.elem_gens[idx],
                                    }
                                })
                            }
                            other => {
                                return Some(ExecOutcome::Infra(format!(
                                    "list operand holds {} (admission violation)",
                                    other.type_name()
                                )))
                            }
                        }
                    };
                    let Some(place) = place else {
                        let outcome = list_index_trap(v, func_idx, func, flat);
                        if let Some(outcome) =
                            dispatch_list_index_error(v, st, limits, outcome, &iv)
                        {
                            return Some(outcome);
                        }
                        continue;
                    };
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::Place(place), limits)
                    {
                        return Some(out);
                    }
                    if limits.observe_places {
                        st.place_facts.mints += 1;
                    }
                }
                MirInstr::PlaceGet { dst, src } => {
                    let pv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let place = match pv {
                        Value::Place(p) => p,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "place operand holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    // Root resolution + stale validation BEFORE any access.
                    let elem = match resolve_place_elem(
                        st,
                        &place,
                        limits.observe_places,
                        limits.place_access_before_validate,
                    ) {
                        Ok(e) => {
                            if limits.observe_places {
                                st.place_facts.get_ok += 1;
                            }
                            e
                        }
                        Err(kind) => {
                            if limits.observe_places {
                                st.place_facts.get_stale += 1;
                            }
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, elem, limits) {
                        return Some(out);
                    }
                }
                MirInstr::PlaceSet { place, value } => {
                    let (pv, val) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*place as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let place = match pv {
                        Value::Place(p) => p,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "place operand holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    // PRECHECK (F822-R1-01 discipline): stale validation and
                    // budget before any mutation.
                    let mut visited = 0u64;
                    let new_deep = val.deep_size(&mut visited);
                    st.steps += visited;
                    let old_deep = match validate_place_for_write(st, &place, limits.observe_places)
                    {
                        Ok(d) => {
                            if limits.observe_places {
                                st.place_facts.set_ok += 1;
                            }
                            d
                        }
                        Err(kind) => {
                            if limits.observe_places {
                                st.place_facts.set_stale += 1;
                            }
                            return Some(ExecOutcome::Trap {
                                kind,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                    };
                    if new_deep > old_deep {
                        let delta = new_deep - old_deep;
                        if st.slot_bytes.saturating_add(delta) > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: format!(
                                    "live slot data would reach {} bytes, above budget {}",
                                    st.slot_bytes + delta,
                                    limits.max_slot_bytes
                                ),
                            });
                        }
                    }
                    // COMMIT: replace the element, bump its generation
                    // (retiring THIS place and every sibling minted before
                    // the replacement), release the old element once.
                    // F822-R5-01: the OWNER frame (by activation sequence)
                    // carries the root — the same frame the precheck just
                    // validated — never the CURRENT frame's same-numbered
                    // slot.
                    let old_elem = {
                        let fr = st
                            .frames
                            .iter_mut()
                            .find(|f| f.seq as u32 == place.frame)
                            .expect("precheck located the owner frame");
                        match &fr.slots[place.slot as usize] {
                            Value::List(h) => {
                                let mut buf = h.rc.borrow_mut();
                                let idx = place.index as usize;
                                let old = std::mem::replace(&mut buf.elems[idx], val.clone());
                                buf.elem_gens[idx] = buf.elem_gens[idx].wrapping_add(1);
                                old
                            }
                            _ => unreachable!("precheck validated the owner slot holds the list"),
                        }
                    };
                    // F822-R12-01: explicit reverse cleanup for the
                    // replaced element (no host drop-glue recursion).
                    drop_owned_reverse(st, old_elem);
                    if new_deep > old_deep {
                        st.slot_bytes += new_deep - old_deep;
                    } else {
                        st.slot_bytes = st.slot_bytes.saturating_sub(old_deep - new_deep);
                    }
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    kill_value_slot(v, func_idx, func, st, *value as usize);
                }
                // -- PLAN-824 dynamic surface (execution) ---------------
                MirInstr::DynPack { dst, src } => {
                    let val = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let src_ty = func.slots[*src as usize].ty;
                    let dyn_ty =
                        match resolve_dyn_type(v, func_idx, src_ty, st, limits, cancel, started) {
                            DynTypeResolve::Ready(t) => t,
                            DynTypeResolve::Stopped(out) => return Some(out),
                            DynTypeResolve::OutsideClosure => {
                                return Some(ExecOutcome::Infra(
                                    "dyn-pack source type is outside the erasable closure \
                                 (admission violation)"
                                        .to_string(),
                                ))
                            }
                        };
                    // The executor re-checks the admission the verifier
                    // gated (defense in depth): a mismatch here is an
                    // admission violation, never a silent degrade.
                    let mut admission_stop = None;
                    let packed = crate::dynamic::DynValue::pack_with_work(val, dyn_ty, &mut || {
                        match dyn_exec_work(st, limits, cancel, started) {
                            Ok(()) => true,
                            Err(out) => {
                                admission_stop = Some(out);
                                false
                            }
                        }
                    });
                    let packed = match packed {
                        Ok(p) => std::rc::Rc::new(p),
                        Err(e) => {
                            if let Some(out) = admission_stop {
                                return Some(out);
                            }
                            return Some(ExecOutcome::Infra(format!(
                                "dyn-pack admission rejected the value ({})",
                                e.code()
                            )));
                        }
                    };
                    st.steps += 1;
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::Dyn(packed), limits)
                    {
                        return Some(out);
                    }
                }
                MirInstr::DynIs { dst, src, ty } => {
                    let sv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let want = match resolve_dyn_type(v, func_idx, *ty, st, limits, cancel, started)
                    {
                        DynTypeResolve::Ready(t) => t,
                        DynTypeResolve::Stopped(out) => return Some(out),
                        DynTypeResolve::OutsideClosure => {
                            return Some(ExecOutcome::Infra(
                                "dyn-is type operand is outside the erasable closure \
                                 (admission violation)"
                                    .to_string(),
                            ))
                        }
                    };
                    let hits = match &sv {
                        Value::Dyn(d) => {
                            match dyn_type_equal(d.ty(), &want, st, limits, cancel, started) {
                                Ok(same) => same,
                                Err(out) => return Some(out),
                            }
                        }
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "dyn-is operand holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    };
                    st.steps += 1;
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::Bool(hits), limits)
                    {
                        return Some(out);
                    }
                }
                MirInstr::DynTake { dst, src, ty } => {
                    let sv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let want = match resolve_dyn_type(v, func_idx, *ty, st, limits, cancel, started)
                    {
                        DynTypeResolve::Ready(t) => t,
                        DynTypeResolve::Stopped(out) => return Some(out),
                        DynTypeResolve::OutsideClosure => {
                            return Some(ExecOutcome::Infra(
                                "dyn-take type operand is outside the erasable closure \
                                 (admission violation)"
                                    .to_string(),
                            ))
                        }
                    };
                    st.steps += 1;
                    match &sv {
                        Value::Dyn(d) => {
                            let same =
                                match dyn_type_equal(d.ty(), &want, st, limits, cancel, started) {
                                    Ok(same) => same,
                                    Err(out) => return Some(out),
                                };
                            if same {
                                // v1 take materializes a SHARE of the inner
                                // value (Value::clone — the Value model's
                                // own semantics): the Dyn keeps its share,
                                // Rc ownership releases at the last owner.
                                let out = d.as_value().clone();
                                if let Err(out) = commit_slot_write(st, *dst as usize, out, limits)
                                {
                                    return Some(out);
                                }
                            } else {
                                // A record read as an object (a dynamic row
                                // whose field is taken by name) presents its
                                // fields under the descriptor's names; the
                                // packed record itself stays a record.
                                let materialized =
                                    match record_as_object(d.as_value(), d.ty(), &want) {
                                        Some(m) => Some(m),
                                        None => match dyn_materialize_to(
                                            v,
                                            func_idx,
                                            d.as_value(),
                                            &want,
                                            st,
                                            limits,
                                            cancel,
                                            started,
                                        ) {
                                            Ok(m) => m,
                                            Err(out) => return Some(out),
                                        },
                                    };
                                match materialized {
                                    Some(m) => {
                                        if let Err(out) =
                                            commit_slot_write(st, *dst as usize, m, limits)
                                        {
                                            return Some(out);
                                        }
                                    }
                                    None => {
                                        // A RUNTIME CHECKED failure: the
                                        // source stays intact in its slot,
                                        // nothing dropped or half-moved.
                                        return Some(ExecOutcome::Trap {
                                            kind: crate::contract::TrapKind::DynTypeMismatch,
                                            span: span_of(func, flat)
                                                .map(|sp| v.map_span(func_idx, sp)),
                                        });
                                    }
                                }
                            }
                        }
                        // A `List` slot carries its rows as bare objects
                        // (model state, object literals); only rows copied
                        // out of a record list are boxed. Taking a bare
                        // object as an object is the same tolerance
                        // `ObjectGet` grants below - either form is a row.
                        inner @ Value::Object(_)
                            if matches!(want, crate::dynamic::DynType::Object) =>
                        {
                            if let Err(out) =
                                commit_slot_write(st, *dst as usize, inner.clone(), limits)
                            {
                                return Some(out);
                            }
                        }
                        inner @ Value::Object(_)
                            if matches!(want, crate::dynamic::DynType::Record { .. }) =>
                        {
                            match dyn_materialize_to(
                                v,
                                func_idx,
                                inner,
                                &want,
                                st,
                                limits,
                                cancel,
                                started,
                            ) {
                                Ok(Some(m)) => {
                                    if let Err(out) =
                                        commit_slot_write(st, *dst as usize, m, limits)
                                    {
                                        return Some(out);
                                    }
                                }
                                Ok(None) => {
                                    return Some(ExecOutcome::Trap {
                                        kind: crate::contract::TrapKind::DynTypeMismatch,
                                        span: span_of(func, flat)
                                            .map(|sp| v.map_span(func_idx, sp)),
                                    });
                                }
                                Err(out) => return Some(out),
                            }
                        }
                        // PLAN-1190 (026): a bare `Value::Record` taken as an
                        // `Object` (or matching `Record`) follows the same
                        // checked conversion as a boxed `Value::Dyn(Record)`.
                        inner @ Value::Record(r) => {
                            let rec_ty = match resolve_dyn_type(
                                v, func_idx, r.ty, st, limits, cancel, started,
                            ) {
                                DynTypeResolve::Ready(t) => t,
                                DynTypeResolve::Stopped(out) => return Some(out),
                                DynTypeResolve::OutsideClosure => {
                                    return Some(ExecOutcome::Trap {
                                        kind: crate::contract::TrapKind::DynTypeMismatch,
                                        span: span_of(func, flat)
                                            .map(|sp| v.map_span(func_idx, sp)),
                                    });
                                }
                            };
                            let same = match dyn_type_equal(
                                &rec_ty, &want, st, limits, cancel, started,
                            ) {
                                Ok(same) => same,
                                Err(out) => return Some(out),
                            };
                            let converted = if same {
                                Some(inner.clone())
                            } else {
                                record_as_object(inner, &rec_ty, &want)
                            };
                            match converted {
                                Some(m) => {
                                    if let Err(out) =
                                        commit_slot_write(st, *dst as usize, m, limits)
                                    {
                                        return Some(out);
                                    }
                                }
                                None => {
                                    return Some(ExecOutcome::Trap {
                                        kind: crate::contract::TrapKind::DynTypeMismatch,
                                        span: span_of(func, flat)
                                            .map(|sp| v.map_span(func_idx, sp)),
                                    });
                                }
                            }
                        }
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "dyn-take operand holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    }
                }
                // -- PLAN-964 object/dynamic surface -----------------------
                MirInstr::ObjectNew { dst, keys, vals } => {
                    let (kvs, vls) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            keys.iter()
                                .map(|k| fr.slots[*k as usize].clone())
                                .collect::<Vec<_>>(),
                            vals.iter()
                                .map(|x| fr.slots[*x as usize].clone())
                                .collect::<Vec<_>>(),
                        )
                    };
                    let mut entries = Vec::with_capacity(kvs.len());
                    let mut seen = std::collections::HashSet::with_capacity(kvs.len());
                    for (key, value) in kvs.into_iter().zip(vls) {
                        let kind = key.type_name();
                        let Some(key) = ObjectKey::from_value(key) else {
                            return Some(ExecOutcome::Infra(format!(
                                "object-new key holds {kind} (admission violation)"
                            )));
                        };
                        if !seen.insert(key.clone()) {
                            return Some(ExecOutcome::Trap {
                                kind: TrapKind::ObjectDuplicate,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            });
                        }
                        entries.push((key, value));
                    }
                    st.steps += keys.len() as u64;
                    let cell = std::rc::Rc::new(std::cell::RefCell::new(ObjectData { entries }));
                    if let Err(out) =
                        commit_slot_write(st, *dst as usize, Value::Object(cell), limits)
                    {
                        return Some(out);
                    }
                }
                MirInstr::ObjectGet {
                    dst,
                    obj,
                    key,
                    elem,
                } => {
                    let (ov, kv) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*obj as usize].clone(),
                            fr.slots[*key as usize].clone(),
                        )
                    };
                    let base = match &ov {
                        Value::Dyn(d) => match (d.as_value(), d.ty()) {
                            (Value::List(list), crate::dynamic::DynType::List(element_type)) => {
                                let buf = list.rc.borrow();
                                let index = match dynamic_list_index(&kv, buf.elems.len()) {
                                    Some(index) => index,
                                    None => return Some(list_index_trap(v, func_idx, func, flat)),
                                };
                                let value = buf.elems[index].clone();
                                drop(buf);
                                let value = if **element_type == crate::dynamic::DynType::Dyn {
                                    value
                                } else {
                                    Value::Dyn(std::rc::Rc::new(
                                        crate::dynamic::DynValue::from_parts(
                                            value,
                                            (**element_type).clone(),
                                        ),
                                    ))
                                };
                                if let Err(out) =
                                    commit_slot_write(st, *dst as usize, value, limits)
                                {
                                    return Some(out);
                                }
                                st.steps += 1;
                                continue;
                            }
                            (Value::Record(record), crate::dynamic::DynType::Record { fields, .. }) => {
                                let key = match ObjectKeyOperand::resolve(v, func_idx, kv) {
                                    Ok(key) => key,
                                    Err(out) => return Some(out),
                                };
                                let key_bytes: &[u8] = match &key {
                                    ObjectKeyOperand::Owned(ObjectKey::Text(h)) => h.bytes(),
                                    ObjectKeyOperand::BorrowedText(bytes) => bytes.as_slice(),
                                    _ => {
                                        let sp = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                                        if let Some(out) = unwind_object_missing_or_trap(v, st, limits, sp) {
                                            return Some(out);
                                        }
                                        continue;
                                    }
                                };
                                let found = fields
                                    .iter()
                                    .zip(&record.fields)
                                    .find(|(field, _)| field.name.as_bytes() == key_bytes);
                                let Some((field, raw_val)) = found else {
                                    let sp = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                                    if let Some(out) = unwind_object_missing_or_trap(v, st, limits, sp) {
                                        return Some(out);
                                    }
                                    continue;
                                };
                                let field_ty = field.ty.reify_subtype(d.ty());
                                let Ok(packed) = crate::dynamic::DynValue::pack(
                                    own_text_deep(raw_val.clone()),
                                    field_ty,
                                ) else {
                                    return Some(ExecOutcome::Trap {
                                        kind: TrapKind::DynTypeMismatch,
                                        span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                    });
                                };
                                let value = Value::Dyn(std::rc::Rc::new(packed));
                                let want = match v.mir_type_of(func_idx, *elem) {
                                    Some(t) => t,
                                    None => {
                                        return Some(ExecOutcome::Infra(
                                            "object-get elem type index out of range".into(),
                                        ))
                                    }
                                };
                                if !mir_kind_matches(&value, want) {
                                    return Some(ExecOutcome::Infra(format!(
                                        "object-get entry holds {} where {} was declared (admission violation)",
                                        value.type_name(),
                                        want_label(want)
                                    )));
                                }
                                st.steps += 1;
                                if let Err(out) = commit_slot_write(st, *dst as usize, value, limits) {
                                    return Some(out);
                                }
                                continue;
                            }
                            (inner @ Value::Object(_), _) => inner,
                            _ => {
                                return Some(ExecOutcome::Trap {
                                    kind: TrapKind::DynTypeMismatch,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                })
                            }
                        },
                        other => other,
                    };
                    let Value::Object(cell) = base else {
                        return Some(ExecOutcome::Infra(format!(
                            "object-get operand holds {} (admission violation)",
                            base.type_name()
                        )));
                    };
                    let key = match ObjectKeyOperand::resolve(v, func_idx, kv) {
                        Ok(key) => key,
                        Err(out) => return Some(out),
                    };
                    let found = {
                        let c = cell.borrow();
                        c.entries
                            .iter()
                            .find(|(k, _)| key.matches(k))
                            .map(|(_, e)| e.clone())
                    };
                    let Some(value) = found else {
                        let sp = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                        if let Some(out) = unwind_object_missing_or_trap(v, st, limits, sp) {
                            return Some(out);
                        }
                        continue;
                    };
                    // Defense in depth: the entry kind must match the
                    // declared elem (the verifier gates the admitted
                    // shapes; this re-check never trusts a stored value).
                    let want = match v.mir_type_of(func_idx, *elem) {
                        Some(t) => t,
                        None => {
                            return Some(ExecOutcome::Infra(
                                "object-get elem type index out of range".into(),
                            ))
                        }
                    };
                    if !mir_kind_matches(&value, want) {
                        return Some(ExecOutcome::Infra(format!(
                            "object-get entry holds {} where {} was declared (admission violation)",
                            value.type_name(),
                            want_label(want)
                        )));
                    }
                    st.steps += 1;
                    if let Err(out) = commit_slot_write(st, *dst as usize, value, limits) {
                        return Some(out);
                    }
                }
                MirInstr::ObjectSet { obj, key, value } => {
                    let (ov, kv, vv) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*obj as usize].clone(),
                            fr.slots[*key as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let at = || span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                    let base = match &ov {
                        Value::Dyn(d) => match (d.as_value(), d.ty()) {
                            (
                                list_value @ Value::List(list),
                                crate::dynamic::DynType::List(element_type),
                            ) => {
                                let index =
                                    match dynamic_list_index(&kv, list.rc.borrow().elems.len()) {
                                        Some(index) => index,
                                        None => {
                                            return Some(list_index_trap(v, func_idx, func, flat))
                                        }
                                    };
                                let Value::Dyn(boxed) = &vv else {
                                    return Some(ExecOutcome::Infra(
                                        "dynamic index write expected a packed value".into(),
                                    ));
                                };
                                let value = if **element_type == crate::dynamic::DynType::Dyn {
                                    vv.clone()
                                } else {
                                    match dyn_type_equal(
                                        boxed.ty(),
                                        element_type,
                                        st,
                                        limits,
                                        cancel,
                                        started,
                                    ) {
                                        Ok(true) => boxed.as_value().clone(),
                                        Ok(false) => {
                                            return Some(ExecOutcome::Trap {
                                                kind: TrapKind::DynTypeMismatch,
                                                span: at(),
                                            })
                                        }
                                        Err(out) => return Some(out),
                                    }
                                };
                                if let Err(out) = check_container_cycle(
                                    list_value, &value, st, limits, cancel, started, at,
                                ) {
                                    return Some(out);
                                }
                                let old = list.rc.borrow().elems[index].clone();
                                let mut visited = 0;
                                let new_bytes =
                                    value.deep_size_capped(&mut visited, limits.max_slot_bytes);
                                let old_bytes =
                                    old.deep_size_capped(&mut visited, limits.max_slot_bytes);
                                st.steps = st.steps.saturating_add(visited);
                                if let Err(out) = dyn_exec_work(st, limits, cancel, started) {
                                    return Some(out);
                                }
                                let (Some(new_bytes), Some(old_bytes)) = (new_bytes, old_bytes)
                                else {
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::SlotBytes,
                                        message: "list entry exceeds the live byte budget".into(),
                                    });
                                };
                                let candidate = st
                                    .slot_bytes
                                    .saturating_sub(old_bytes)
                                    .saturating_add(new_bytes);
                                if candidate > limits.max_slot_bytes {
                                    return Some(ExecOutcome::Resource {
                                        kind: ResourceKind::SlotBytes,
                                        message: format!("list replacement would use {candidate} bytes, above budget {}", limits.max_slot_bytes),
                                    });
                                }
                                let mut buffer = list.rc.borrow_mut();
                                let removed = std::mem::replace(&mut buffer.elems[index], value);
                                buffer.elem_gens[index] = buffer.elem_gens[index].wrapping_add(1);
                                drop(buffer);
                                drop(old);
                                drop_owned_reverse(st, removed);
                                st.slot_bytes = candidate;
                                st.trace.peak_slot_bytes =
                                    st.trace.peak_slot_bytes.max(candidate as u64);
                                st.steps += 1;
                                continue;
                            }
                            (inner @ Value::Object(_), _) => inner,
                            _ => {
                                return Some(ExecOutcome::Trap {
                                    kind: TrapKind::DynTypeMismatch,
                                    span: at(),
                                })
                            }
                        },
                        other => other,
                    };
                    let Value::Object(cell) = base else {
                        return Some(ExecOutcome::Infra(format!(
                            "object-set operand holds {} (admission violation)",
                            base.type_name()
                        )));
                    };
                    if let Err(out) =
                        check_container_cycle(base, &vv, st, limits, cancel, started, || {
                            span_of(func, flat).map(|sp| v.map_span(func_idx, sp))
                        })
                    {
                        return Some(out);
                    }
                    let key = match ObjectKeyOperand::resolve(v, func_idx, kv) {
                        Ok(key) => key,
                        Err(out) => return Some(out),
                    };
                    let prior = cell
                        .borrow()
                        .entries
                        .iter()
                        .position(|(k, _)| key.matches(k));
                    let growth = if matches!(&vv, Value::Dyn(_)) {
                        let mut visited = 0;
                        let new = vv.deep_size_capped(&mut visited, limits.max_slot_bytes);
                        let old = prior.map_or(Some(0), |index| {
                            cell.borrow().entries[index]
                                .1
                                .deep_size_capped(&mut visited, limits.max_slot_bytes)
                        });
                        let key_bytes = if prior.is_none() { key.text_len() } else { 0 };
                        st.steps = st.steps.saturating_add(visited);
                        if let Err(out) = dyn_exec_work(st, limits, cancel, started) {
                            return Some(out);
                        }
                        let (Some(new), Some(old)) = (new, old) else {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "object entry exceeds the live byte budget".into(),
                            });
                        };
                        let growth = new.saturating_add(key_bytes).saturating_sub(old);
                        if st.slot_bytes.saturating_add(growth) > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "object write would exceed the live byte budget".into(),
                            });
                        }
                        growth
                    } else {
                        0
                    };
                    match prior {
                        Some(index) => {
                            let dying =
                                std::mem::replace(&mut cell.borrow_mut().entries[index].1, vv);
                            drop_owned_reverse(st, dying);
                        }
                        None => {
                            // The cell owns its keys: a borrow view key is
                            // cloned to owned so the entry outlives the view.
                            // The precheck walks the object slot (deep size),
                            // which borrows the cell — hence the re-borrow
                            // after the allocation.
                            let owned = match key {
                                ObjectKeyOperand::Owned(owned) => owned,
                                ObjectKeyOperand::BorrowedText(bytes) => {
                                    let deep = std::mem::size_of::<Value>() + bytes.len();
                                    if let Err(out) =
                                        owned_alloc_precheck(st, deep, *obj as usize, limits)
                                    {
                                        return Some(out);
                                    }
                                    st.steps += bytes.len() as u64;
                                    match st.arena.try_alloc(&bytes) {
                                        Ok(handle) => ObjectKey::Text(handle),
                                        Err(n) => {
                                            return Some(ExecOutcome::Infra(format!(
                                                "fault-injected at owned allocation attempt #{n}"
                                            )))
                                        }
                                    }
                                }
                            };
                            cell.borrow_mut().entries.push((owned, vv));
                        }
                    }
                    st.slot_bytes += growth;
                    st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(st.slot_bytes as u64);
                    st.steps += 1;
                }
                MirInstr::TextDisplay { dst, src } => {
                    let sv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*src as usize].clone()
                    };
                    let rendered = match sv {
                        Value::I32(value) => itoa_display(value),
                        Value::I8(value) => itoa_display(i32::from(value)),
                        Value::U8(value) => itoa_display(i32::from(value)),
                        Value::U32(value) => value.to_string().into_bytes(),
                        Value::I64(value) => value.to_string().into_bytes(),
                        Value::U64(value) => value.to_string().into_bytes(),
                        Value::F32(value) => value.to_string().into_bytes(),
                        Value::F64(value) => fmt_console_f64(value).into_bytes(),
                        // PLAN-131：bool 参与文本插值（`f"show = ${.flag}"`）。
                        Value::Bool(value) => {
                            if value { b"true".to_vec() } else { b"false".to_vec() }
                        }
                        // PLAN-117（round-36 ②）：json 值链的 Dyn 标量显示
                        //（`p.sort_key.str()`——成员读的 Dyn 标量落文本）。
                        Value::Dyn(d) => match d.as_value() {
                            Value::I32(v) => itoa_display(*v),
                            Value::I8(v) => itoa_display(i32::from(*v)),
                            Value::U32(v) => v.to_string().into_bytes(),
                            Value::I64(v) => v.to_string().into_bytes(),
                            Value::F32(v) => v.to_string().into_bytes(),
                            // PLAN-1149（Q2=A）：装箱的 f64/bool 按各自类型的规则显示
                            //（f64 与具体 f64 同走控制台格式；bool 为 `true`/`false`）。
                            Value::F64(v) => fmt_console_f64(*v).into_bytes(),
                            Value::U64(v) => v.to_string().into_bytes(),
                            Value::Bool(v) => {
                                if *v { b"true".to_vec() } else { b"false".to_vec() }
                            }
                            Value::Str(h) => h.bytes().to_vec(),
                            // 装箱的是不能直接显示的载荷（列表、记录……）：语言陷阱，
                            // 不是基础设施故障。
                            other => {
                                return Some(ExecOutcome::Trap {
                                    kind: crate::contract::TrapKind::DynTypeMismatch,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                })
                            }
                        },
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "text-display operand holds {} (admission violation)",
                                other.type_name(),
                            )))
                        }
                    };
                    let deep = std::mem::size_of::<Value>() + rendered.len();
                    if let Err(out) = owned_alloc_precheck(st, deep, *dst as usize, limits) {
                        return Some(out);
                    }
                    st.steps += rendered.len() as u64;
                    let res = match st.arena.try_alloc(&rendered) {
                        Ok(h) => Value::Str(h),
                        Err(n) => {
                            return Some(ExecOutcome::Infra(format!(
                                "fault-injected at owned allocation attempt #{n}"
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::SchedSpawn {
                    callee,
                    capacity,
                    args,
                    dst,
                    singleton,
                } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.spawn outside the scheduler execution lane".into(),
                        ));
                    };
                    if *singleton {
                        let existing = tables_arc
                            .lock()
                            .expect("sched tables")
                            .singletons
                            .get(callee)
                            .copied();
                        if let Some(task_idx) = existing {
                            if let Err(out) = commit_slot_write(
                                st,
                                *dst as usize,
                                Value::I32(task_idx as i32 + 1),
                                limits,
                            ) {
                                return Some(out);
                            }
                            continue;
                        }
                    }
                    let caller = st.frames.last().expect("frame present");
                    // PLAN-1067 review R-1067-3: one slot is the minimum a
                    // bounded mailbox can offer — capacity 0 used to park every
                    // sender forever (the same rule the native and a2r lanes
                    // now enforce, one named outcome for one input).
                    let cap = match caller.slots[*capacity as usize] {
                        Value::I32(c) if c >= 1 => c as usize,
                        _ => {
                            return Some(ExecOutcome::Error {
                                message: "task mailbox capacity must be at least 1".into(),
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            })
                        }
                    };
                    let raws: Vec<Value> = args
                        .iter()
                        .map(|a| caller.slots[*a as usize].clone())
                        .collect();
                    let mut argv: Vec<Value> = Vec::with_capacity(raws.len());
                    for raw in raws {
                        argv.push(match sched_materialize(v, func_idx, st, raw) {
                            Ok(x) => x,
                            Err(out) => return Some(out),
                        });
                    }
                    let task_idx;
                    {
                        let mut t = tables_arc.lock().expect("sched tables");
                        task_idx = t.tasks.len();
                        t.tasks.push(SchedTaskSlot {
                            capacity: cap,
                            queue: std::collections::VecDeque::new(),
                            stopped: false,
                            closed: false,
                            recv_real: false,
                        });
                        if *singleton {
                            t.singletons.insert(*callee, task_idx);
                        }
                    }
                    st.sched_spawned.push(SchedSpawnReq {
                        fn_idx: *callee,
                        args: argv,
                        task: Some(task_idx),
                        closure: None,
                        completion: None,
                    });
                    let res = Value::I32(task_idx as i32 + 1);
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::SchedGo { callee, args } => {
                    let caller = st.frames.last().expect("frame present");
                    let argv: Vec<Value> = args
                        .iter()
                        .map(|a| caller.slots[*a as usize].clone())
                        .collect();
                    st.sched_spawned.push(SchedSpawnReq {
                        fn_idx: *callee,
                        args: argv,
                        task: None,
                        closure: None,
                        completion: None,
                    });
                }
                MirInstr::SchedSend { handle, msg } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.send outside the scheduler execution lane".into(),
                        ));
                    };
                    let (h, raw_m) = {
                        let caller = st.frames.last().expect("frame present");
                        (
                            caller.slots[*handle as usize].clone(),
                            caller.slots[*msg as usize].clone(),
                        )
                    };
                    let m = match sched_materialize(v, func_idx, st, raw_m) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let Value::I32(hv) = h else {
                        return Some(ExecOutcome::Error {
                            message: "send requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    if hv <= 0 {
                        return Some(ExecOutcome::Error {
                            message: "send requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let ti = (hv - 1) as usize;
                    let mut t = tables_arc.lock().expect("sched tables");
                    if ti >= t.tasks.len() {
                        return Some(ExecOutcome::Error {
                            message: "send on an unknown task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    if t.tasks[ti].closed || t.tasks[ti].stopped {
                        return Some(ExecOutcome::Error {
                            message: "send on a closed task".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    if t.tasks[ti].queue.len() >= t.tasks[ti].capacity {
                        // Bounded backpressure: park the sender; the
                        // instruction re-executes once space frees.
                        st.sched_park = Some(SchedPark::SendFull(ti));
                        if let Some(fr) = st.frames.last_mut() {
                            fr.ip -= 1;
                        }
                        return None;
                    }
                    t.tasks[ti].queue.push_back((m, 0));
                }
                MirInstr::SchedAsk { handle, msg, dst } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.ask outside the scheduler execution lane".into(),
                        ));
                    };
                    let (h, raw_m) = {
                        let caller = st.frames.last().expect("frame present");
                        (
                            caller.slots[*handle as usize].clone(),
                            caller.slots[*msg as usize].clone(),
                        )
                    };
                    let m = match sched_materialize(v, func_idx, st, raw_m) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let Value::I32(hv) = h else {
                        return Some(ExecOutcome::Error {
                            message: "ask requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    if hv <= 0 {
                        return Some(ExecOutcome::Error {
                            message: "ask requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let ti = (hv - 1) as usize;
                    let port_id;
                    let mut t = tables_arc.lock().expect("sched tables");
                    if ti >= t.tasks.len() {
                        return Some(ExecOutcome::Error {
                            message: "ask on an unknown task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    if t.tasks[ti].closed || t.tasks[ti].stopped {
                        return Some(ExecOutcome::Error {
                            message: "ask on a closed task".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    if t.tasks[ti].queue.len() >= t.tasks[ti].capacity {
                        st.sched_park = Some(SchedPark::SendFull(ti));
                        if let Some(fr) = st.frames.last_mut() {
                            fr.ip -= 1;
                        }
                        return None;
                    }
                    // Port ids are 1-based: 0 is the send-mode sentinel.
                    port_id = t.ports.len() as i32 + 1;
                    t.ports.push(SchedPortState::Pending);
                    t.tasks[ti].queue.push_back((m, port_id));
                    drop(t);
                    let res = Value::I32(port_id);
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::SchedReply { value } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.reply outside the scheduler execution lane".into(),
                        ));
                    };
                    let port = st.sched_reply_port;
                    if port <= 0 {
                        return Some(ExecOutcome::Error {
                            message: "reply is only legal while handling an ask message".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let raw_v =
                        st.frames.last().expect("frame present").slots[*value as usize].clone();
                    let reply_v = match sched_materialize(v, func_idx, st, raw_v) {
                        Ok(x) => x,
                        Err(out) => return Some(out),
                    };
                    let mut t = tables_arc.lock().expect("sched tables");
                    // PLAN-1067 review R-1067-2: publish ONLY from Pending. A
                    // late/duplicate reply must not overwrite a consumed port
                    // (that resurrected the future: a second `await` returned
                    // the second value instead of the named already-consumed
                    // error the native and a2r lanes report).
                    if port > 0 && (port as usize) <= t.ports.len() {
                        if matches!(t.ports[port as usize - 1], SchedPortState::Pending) {
                            t.ports[port as usize - 1] = SchedPortState::Published(reply_v);
                        }
                    }
                }
                MirInstr::SchedStop { handle } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.stop outside the scheduler execution lane".into(),
                        ));
                    };
                    let caller = st.frames.last().expect("frame present");
                    let Value::I32(hv) = caller.slots[*handle as usize] else {
                        return Some(ExecOutcome::Error {
                            message: "stop requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    if hv <= 0 {
                        return Some(ExecOutcome::Error {
                            message: "stop requires a task handle".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let mut t = tables_arc.lock().expect("sched tables");
                    let ti = (hv - 1) as usize;
                    if ti < t.tasks.len() {
                        t.tasks[ti].stopped = true;
                    }
                }
                MirInstr::SchedSleep { ms } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.sleep outside the scheduler execution lane".into(),
                        ));
                    };
                    let caller = st.frames.last().expect("frame present");
                    let Value::I32(mv) = caller.slots[*ms as usize] else {
                        return Some(ExecOutcome::Error {
                            message: "sleep requires an int duration".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    let chain = st.sched_chain_id;
                    if st.sched_sleep_fired {
                        st.sched_sleep_fired = false;
                        return None;
                    }
                    let mut t = tables_arc.lock().expect("sched tables");
                    if t.draining {
                        // Orderly drain: sleeps complete immediately.
                        return None;
                    }
                    let deadline = t.clock_ms + mv.max(0) as u64;
                    t.timers.push((deadline, chain));
                    st.sched_park = Some(SchedPark::Sleep(deadline));
                    if let Some(fr) = st.frames.last_mut() {
                        fr.ip -= 1;
                    }
                    return None;
                }
                MirInstr::SchedFuture { closure, dst } => {
                    let Some(tables) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "future creation outside the scheduler".into(),
                        ));
                    };
                    let caller = st.frames.last().expect("frame present");
                    let Value::Closure(reference) = caller.slots[*closure as usize] else {
                        return Some(ExecOutcome::Infra(
                            "future constructor requires a closure".into(),
                        ));
                    };
                    let entry = st.closure_envs.get(&reference.env).filter(|entry| {
                        entry.borrows.is_empty() && closure_ref_valid(st, reference)
                    });
                    let Some(entry) = entry.cloned() else {
                        return Some(ExecOutcome::Trap {
                            kind: TrapKind::InvalidHandle,
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    let bytes = {
                        let mut visited = 0;
                        let env = entry.env.borrow();
                        let bytes = env.deep_size(&mut visited)
                            .saturating_add(closure_binding_bytes(env.field_count(), 0));
                        st.steps = st.steps.saturating_add(visited);
                        bytes
                    };
                    let id = {
                        let mut tables = tables.lock().expect("sched tables");
                        let reserved = tables.deferred_bytes.saturating_add(bytes);
                        if reserved > limits.max_slot_bytes {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "deferred future environments exceed the slot budget".into(),
                            });
                        }
                        let Ok(id) = i32::try_from(tables.ports.len() + 1) else {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::TableEntries,
                                message: "future table exhausted".into(),
                            });
                        };
                        tables.deferred_bytes = reserved;
                        tables.ports.push(SchedPortState::Deferred { entry, bytes });
                        id
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, Value::I32(id), limits) {
                        return Some(out);
                    }
                }
                MirInstr::SchedDetach { future } => {
                    let Some(tables) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "future detach outside the scheduler".into(),
                        ));
                    };
                    let caller = st.frames.last().expect("frame present");
                    let Value::I32(id) = caller.slots[*future as usize] else {
                        return Some(ExecOutcome::Infra("detach requires a future handle".into()));
                    };
                    let mut tables = tables.lock().expect("sched tables");
                    let port = id
                        .checked_sub(1)
                        .and_then(|i| usize::try_from(i).ok());
                    match port.and_then(|index| tables.take_completion(index)) {
                        Some(SchedPortState::Deferred { entry, .. }) => {
                            st.sched_spawned.push(SchedSpawnReq::deferred(entry, None));
                        }
                        Some(
                            SchedPortState::Pending
                            | SchedPortState::Published(_)
                            | SchedPortState::Failed { .. },
                        ) => {}
                        _ => {
                            return Some(ExecOutcome::Error {
                                message: "detach on an unavailable future".into(),
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            })
                        }
                    }
                }
                MirInstr::SchedAwait { future, dst } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.await outside the scheduler execution lane".into(),
                        ));
                    };
                    let caller = st.frames.last().expect("frame present");
                    let Value::I32(pv) = caller.slots[*future as usize] else {
                        return Some(ExecOutcome::Error {
                            message: "await requires an ask future".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    };
                    if pv <= 0
                        || pv as usize > {
                            let t = tables_arc.lock().expect("sched tables");
                            t.ports.len()
                        }
                    {
                        return Some(ExecOutcome::Error {
                            message: "await on an unknown future".into(),
                            span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                        });
                    }
                    let mut t = tables_arc.lock().expect("sched tables");
                    // PLAN-1007 C01: a completion that arrived before this
                    // park is observed here — the chain never suspends.
                    if let Some(registry) = t.completion.clone() {
                        t.pull_event(pv, &registry);
                    }
                    let state = t.take_completion(pv as usize - 1).expect("checked reply port");
                    match state {
                        SchedPortState::Deferred { .. } | SchedPortState::Pending => {
                            if let SchedPortState::Deferred { entry, .. } = state {
                                st.sched_spawned
                                    .push(SchedSpawnReq::deferred(entry, Some(pv)));
                            }
                            t.ports[pv as usize - 1] = SchedPortState::Pending;
                            if t.ext.contains_key(&pv) {
                                t.ext_awaiting.insert(pv);
                            }
                            drop(t);
                            st.sched_park = Some(SchedPark::AwaitPort(pv));
                            st.frames.last_mut().expect("frame present").ip -= 1;
                            return None;
                        }
                        SchedPortState::Published(v) => {
                            if let Err(out) = commit_slot_write(st, *dst as usize, v, limits) {
                                return Some(out);
                            }
                        }
                        failure => {
                            drop(t);
                            use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
                            let fallback = LanguageErrorOrigin {
                                kind: LanguageErrorKind::Explicit,
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            };
                            let (message, origin) = match failure {
                                SchedPortState::Failed { message, origin } => (message, origin),
                                SchedPortState::Taken => {
                                    ("await on an already-consumed future".into(), fallback)
                                }
                                SchedPortState::Closed => {
                                    ("task closed without replying".into(), fallback)
                                }
                                _ => unreachable!("only completion failures remain"),
                            };
                            st.trace.last_language_error = Some(origin);
                            match unwind_to_invoke(v, st, limits, &message, origin, true) {
                                Ok(true) => continue,
                                Ok(false) => {
                                    return Some(ExecOutcome::Error {
                                        message,
                                        span: origin.span,
                                    })
                                }
                                Err(outcome) => return Some(outcome),
                            }
                        }
                    }
                }
                MirInstr::SchedRecv { dst } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.recv outside the scheduler execution lane".into(),
                        ));
                    };
                    let Some(ti) = st.sched_task_id else {
                        return Some(ExecOutcome::Infra(
                            "sched.recv outside a task driver function".into(),
                        ));
                    };
                    let mut t = tables_arc.lock().expect("sched tables");
                    if ti >= t.tasks.len() {
                        return Some(ExecOutcome::Infra("sched.recv on an unknown task".into()));
                    }
                    if let Some((m, port)) = t.tasks[ti].queue.pop_front() {
                        st.sched_reply_port = port;
                        t.tasks[ti].recv_real = true;
                        drop(t);
                        if let Err(out) = commit_slot_write(st, *dst as usize, m, limits) {
                            return Some(out);
                        }
                    } else if t.tasks[ti].stopped {
                        // Orderly stop with an empty mailbox: hand the
                        // zero value of the destination; the driver's
                        // stopping() check then leaves the loop.
                        drop(t);
                        let zero = v.zero_of(
                            func_idx,
                            v.fn_at(func_idx)
                                .and_then(|f| f.slots.get(*dst as usize))
                                .map(|s| s.ty)
                                .unwrap_or(0),
                        );
                        if let Err(out) = commit_slot_write(st, *dst as usize, zero, limits) {
                            return Some(out);
                        }
                    } else {
                        st.sched_park = Some(SchedPark::Recv(ti));
                        if let Some(fr) = st.frames.last_mut() {
                            fr.ip -= 1;
                        }
                        return None;
                    }
                }
                MirInstr::SchedPort { dst } => {
                    let res = Value::I32(st.sched_reply_port);
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::SchedStopping { dst } => {
                    let Some(tables_arc) = st.sched.clone() else {
                        return Some(ExecOutcome::Infra(
                            "sched.stopping outside the scheduler execution lane".into(),
                        ));
                    };
                    let Some(ti) = st.sched_task_id else {
                        return Some(ExecOutcome::Infra(
                            "sched.stopping outside a task driver function".into(),
                        ));
                    };
                    // PLAN-1067 review2 N-1067-3: a stop request never
                    // discards buffered deliveries. `stopping()` reports true
                    // only when the mailbox is EMPTY; otherwise the driver
                    // keeps receiving (the frozen "buffered messages deliver
                    // first, the stop hook runs after the drain" rule that the
                    // native and a2r lanes implement).
                    let mut t = tables_arc.lock().expect("sched tables");
                    // A just-delivered REAL message masks stopping for exactly
                    // one check, then the closing handoff reports it.
                    if ti < t.tasks.len() && t.tasks[ti].recv_real {
                        t.tasks[ti].recv_real = false;
                        drop(t);
                        let res = Value::Bool(false);
                        if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                            return Some(out);
                        }
                        continue;
                    }
                    // Once a handler has returned to the loop, it can no
                    // longer reply to the message it consumed.
                    if st.sched_reply_port > 0 {
                        let completed = std::mem::take(&mut st.sched_reply_port);
                        if let Some(port @ SchedPortState::Pending) =
                            t.ports.get_mut(completed as usize - 1)
                        {
                            *port = SchedPortState::Closed;
                        }
                    }
                    let stopped =
                        ti < t.tasks.len() && t.tasks[ti].stopped && t.tasks[ti].queue.is_empty();
                    drop(t);
                    let res = Value::Bool(stopped);
                    if let Err(out) = commit_slot_write(st, *dst as usize, res, limits) {
                        return Some(out);
                    }
                }
                MirInstr::HostCall { host: index, arg } => {
                    // PLAN-982 (Q-982-2 step 2): func-aware host-import
                    // resolution — the split-unit link path keeps host
                    // indices UNIT-LOCAL (same discipline PlatformCall got
                    // in PLAN-973); the merged view ignores the func.
                    let cur_func = st.frames.last().expect("frame present").func;
                    let Some(h) = v.host_import_at(cur_func, *index) else {
                        return Some(ExecOutcome::Infra(
                            "host.reference: missing declaration".into(),
                        ));
                    };
                    let Some((_, stream)) = crate::host::signature(&h.symbol) else {
                        return Some(ExecOutcome::Infra("host.unknown-symbol".into()));
                    };
                    if st.frames.len() >= limits.max_frames {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::Frames,
                            message: "host call exceeds call depth".into(),
                        });
                    }
                    if CancelCheck::poll(cancel) {
                        return Some(ExecOutcome::Cancelled);
                    }
                    let input = st.frames.last().expect("frame").slots[*arg as usize].clone();
                    let result = with_console_input(&input, |bytes| {
                        let len = bytes
                            .len()
                            .checked_add(1)
                            .ok_or_else(|| console_output_limit("call length overflow"))?;
                        let total = st
                            .output_bytes
                            .checked_add(len)
                            .ok_or_else(|| console_output_limit("run length overflow"))?;
                        if len > limits.max_console_call_bytes || total > limits.max_console_run_bytes {
                            return Err(console_output_limit(
                                "console output byte budget exceeded",
                            ));
                        }
                        let peak = st
                            .slot_bytes
                            .checked_add(len.saturating_mul(2))
                            .ok_or_else(|| console_output_limit("output memory overflow"))?;
                        if peak > limits.max_slot_bytes {
                            return Err(ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "console staging + retained output exceeds memory budget"
                                    .into(),
                            });
                        }
                        let steps = st
                            .steps
                            .checked_add(len as u64)
                            .ok_or_else(|| console_output_limit("fuel overflow"))?;
                        if steps > limits.max_steps {
                            return Err(ExecOutcome::Resource {
                                kind: ResourceKind::InstrSteps,
                                message: "console byte work exceeds fuel".into(),
                            });
                        }
                        st.steps = steps;
                        let mut line = Vec::new();
                        line.try_reserve_exact(len)
                            .map_err(|_| ExecOutcome::Resource {
                                kind: ResourceKind::SlotBytes,
                                message: "cannot reserve console staging".into(),
                            })?;
                        line.extend_from_slice(bytes);
                        line.push(b'\n');
                        if CancelCheck::poll(cancel) {
                            return Err(ExecOutcome::Cancelled);
                        }
                        if started.elapsed() > limits.wall {
                            return Err(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "console preparation exceeded wall budget".into(),
                            });
                        }
                        st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(peak as u64);
                        if host.is_none() && st.widget_host.is_some() {
                            use std::io::Write;
                            let write_res = match stream {
                                crate::host::Stream::Stdout => std::io::stdout().write_all(&line),
                                crate::host::Stream::Stderr => std::io::stderr().write_all(&line),
                            };
                            write_res.map_err(|e| {
                                ExecOutcome::Infra(format!("host.io: widget console write failed: {e}"))
                            })?;
                        } else {
                            let provider = host.as_deref_mut().ok_or_else(|| {
                                ExecOutcome::Infra("host.unauthorized: no provider".into())
                            })?;
                            let provider_result = {
                                let _scope = crate::host::ProviderScope::enter()
                                    .ok_or_else(|| ExecOutcome::Infra("host.reentry".into()))?;
                                provider.write(stream, &line, cancel)
                            };
                            provider_result.map_err(|e| match e {
                                crate::host::HostError::Resource => {
                                    console_output_limit("provider output resource failure")
                                }
                                crate::host::HostError::Cancelled => ExecOutcome::Cancelled,
                                crate::host::HostError::Io(message) => {
                                    ExecOutcome::Infra(format!("host.io: {message}"))
                                }
                            })?;
                        }
                        st.output_bytes = total;
                        st.slot_bytes += len;
                        if CancelCheck::poll(cancel) {
                            return Err(ExecOutcome::Cancelled);
                        }
                        if started.elapsed() > limits.wall {
                            return Err(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "host call exceeded wall budget".into(),
                            });
                        }
                        Ok(())
                    });
                    if let Err(out) = result {
                        return Some(out);
                    }
                }
                MirInstr::PlatformCall {
                    dst,
                    host: index,
                    args,
                } => {
                    let cur_func = st.frames.last().expect("frame present").func;
                    let Some(h) = v.host_import_at(cur_func, *index) else {
                        return Some(ExecOutcome::Infra(
                            "host.reference: missing platform declaration".into(),
                        ));
                    };
                    if h.symbol == crate::widget_identity::SYMBOL {
                        match crate::widget_identity::generate_uuid() {
                            Ok(bytes) => {
                                let frame = st.frames.last_mut().expect("frame present");
                                frame.slots[*dst as usize] = Value::Str(crate::contract::StrHandle::detached(bytes));
                            }
                            Err(error) => return Some(ExecOutcome::Error {
                                message: format!("widget.identity: {error:?}"),
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            }),
                        }
                        continue;
                    }
                    if h.symbol == crate::math_value::SYMBOL {
                        let arg_vals: Vec<Value> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                        };
                        match crate::math_value::eval_round(&arg_vals) {
                            Ok(value) => {
                                let frame = st.frames.last_mut().expect("frame present");
                                frame.slots[*dst as usize] = value;
                            }
                            Err(error) => return Some(ExecOutcome::Error {
                                message: format!("math.value: {error:?}"),
                                span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                            }),
                        }
                        continue;
                    }
                    if crate::widget_host::is_widget_host_symbol(&h.symbol) {
                        if st.frames.len() >= limits.max_frames {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::Frames,
                                message: "widget host call exceeds call depth".into(),
                            });
                        }
                        if CancelCheck::poll(cancel) {
                            return Some(ExecOutcome::Cancelled);
                        }
                        let arg_vals: Vec<Value> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                        };
                        match crate::widget_host::dispatch(&h.symbol, &arg_vals, st.widget_host.as_ref()) {
                            Ok(value) => {
                                let fr = st.frames.last_mut().expect("frame");
                                fr.slots[*dst as usize] = value;
                            }
                            Err(crate::host::HostError::Cancelled) => {
                                return Some(ExecOutcome::Cancelled);
                            }
                            Err(crate::host::HostError::Resource) => {
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::DynTypeNodes,
                                    message: "widget host call exceeded its budget".into(),
                                });
                            }
                            Err(crate::host::HostError::Io(message)) => {
                                return Some(ExecOutcome::Error {
                                    message,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                });
                            }
                        }
                        if started.elapsed() > limits.wall {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "widget host call exceeded wall budget".into(),
                            });
                        }
                        continue;
                    }
                    // PLAN-1150：Shell 宿主内建复用同一 PlatformCall 指令——
                    // 执行 = shell_host::dispatch（按次运行挂载的宿主），返回
                    // 真实 Value（Str / Dyn 记录列表 / I32）写回槽位；宿主拒绝
                    // 带消息成为 ExecOutcome::Error，`exit` 直接终止求值。
                    // `shell_run` 捕获的两条流是本次运行的 console 输出：经
                    // 同一个 console 宿主、同一套字节预算写出，再写回退出码。
                    if crate::shell_host::is_shell_symbol(&h.symbol) {
                        if st.frames.len() >= limits.max_frames {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::Frames,
                                message: "shell host call exceeds call depth".into(),
                            });
                        }
                        // 取消先于宿主调用：标志已置位则宿主不被调用。
                        if CancelCheck::poll(cancel) {
                            return Some(ExecOutcome::Cancelled);
                        }
                        let arg_vals: Vec<Value> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                        };
                        match crate::shell_host::dispatch(&h.symbol, &arg_vals) {
                            Ok(crate::shell_host::ShellOutcome::Exit(code)) => {
                                return Some(ExecOutcome::Exit { code });
                            }
                            Ok(crate::shell_host::ShellOutcome::Value(value)) => {
                                let fr = st.frames.last_mut().expect("frame");
                                fr.slots[*dst as usize] = value;
                            }
                            Ok(crate::shell_host::ShellOutcome::Through { status, stdout, stderr }) => {
                                let Some(provider) = host.as_deref_mut() else {
                                    return Some(ExecOutcome::Infra(
                                        "host.unauthorized: shell_run needs a console host".into(),
                                    ));
                                };
                                // stdout before stderr, the order a run's
                                // console report keeps.
                                for (stream, bytes) in [
                                    (crate::host::Stream::Stdout, stdout.as_bytes()),
                                    (crate::host::Stream::Stderr, stderr.as_bytes()),
                                ] {
                                    if let Err(out) = write_console_output(
                                        provider, st, limits, cancel, started, stream, bytes,
                                    ) {
                                        return Some(out);
                                    }
                                }
                                let fr = st.frames.last_mut().expect("frame");
                                fr.slots[*dst as usize] = Value::I32(status);
                            }
                            Err(crate::host::HostError::Cancelled) => {
                                return Some(ExecOutcome::Cancelled);
                            }
                            Err(crate::host::HostError::Resource) => {
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::DynTypeNodes,
                                    message: "shell host call exceeded its budget".into(),
                                });
                            }
                            Err(crate::host::HostError::Io(message)) => {
                                return Some(ExecOutcome::Error {
                                    message,
                                    span: span_of(func, flat).map(|sp| v.map_span(func_idx, sp)),
                                });
                            }
                        }
                        if started.elapsed() > limits.wall {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "shell host call exceeded wall budget".into(),
                            });
                        }
                        continue;
                    }
                    // PLAN-117（B-05 S1b）：json 值原语复用同一 PlatformCall
                    // 指令——执行=本文件内解析器（返回真实 Value：Object/
                    // List/Str/标量/Nil）。必须在平台 op 表查询之前分流。
                    if crate::json_value::is_json_symbol(&h.symbol) {
                        if st.frames.len() >= limits.max_frames {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::Frames,
                                message: "json call exceeds call depth".into(),
                            });
                        }
                        if CancelCheck::poll(cancel) {
                            return Some(ExecOutcome::Cancelled);
                        }
                        let arg_vals: Vec<Value> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                        };
                        match crate::json_value::dispatch(&h.symbol, &arg_vals) {
                            Ok(value) => {
                                let fr = st.frames.last_mut().expect("frame");
                                fr.slots[*dst as usize] = value;
                            }
                            Err(crate::host::HostError::Cancelled) => {
                                return Some(ExecOutcome::Cancelled);
                            }
                            Err(crate::host::HostError::Resource) => {
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::DynTypeNodes,
                                    message: "json value primitive exceeded its budget".into(),
                                });
                            }
                            Err(crate::host::HostError::Io(message)) => {
                                use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
                                let span = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                                let full_message = format!("json.value: {message}");
                                let origin = LanguageErrorOrigin {
                                    kind: LanguageErrorKind::Explicit,
                                    span,
                                };
                                match unwind_to_invoke(v, st, limits, &full_message, origin, true) {
                                    Ok(true) => continue,
                                    Ok(false) => {
                                        return Some(ExecOutcome::Error {
                                            message: full_message,
                                            span,
                                        });
                                    }
                                    Err(outcome) => return Some(outcome),
                                }
                            }
                        }
                        if started.elapsed() > limits.wall {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "json call exceeded wall budget".into(),
                            });
                        }
                        continue;
                    }
                    // PLAN-982（B-CONFIG-I）：配置文档原语复用同一 PlatformCall
                    // 指令，但执行的是**宿主侧配置会话**（不是 OS provider）——
                    // 必须在平台 op 表查询之前分流，否则会落到 unknown-symbol。
                    if crate::config_document::is_config_symbol(&h.symbol) {
                        if st.frames.len() >= limits.max_frames {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::Frames,
                                message: "configuration call exceeds call depth".into(),
                            });
                        }
                        if CancelCheck::poll(cancel) {
                            return Some(ExecOutcome::Cancelled);
                        }
                        let arg_vals: Vec<Value> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                        };
                        match crate::config_document::dispatch(&h.symbol, &arg_vals, cancel) {
                            Ok(code) => {
                                let fr = st.frames.last_mut().expect("frame");
                                fr.slots[*dst as usize] = Value::I32(code);
                            }
                            Err(crate::host::HostError::Cancelled) => {
                                return Some(ExecOutcome::Cancelled);
                            }
                            Err(crate::host::HostError::Resource) => {
                                // 配置文档的预算（值节点/字节）不是 console 预算：
                                // 用 `DynTypeNodes`（同为"值树节点预算"族）而不是
                                // `ConsoleOutput`（B-CONFIG-R F-982B-12）。
                                return Some(ExecOutcome::Resource {
                                    kind: ResourceKind::DynTypeNodes,
                                    message: "configuration document primitive exceeded its budget"
                                        .into(),
                                });
                            }
                            Err(crate::host::HostError::Io(message)) => {
                                return Some(ExecOutcome::Infra(format!("config.io: {message}")));
                            }
                        }
                        if started.elapsed() > limits.wall {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "configuration call exceeded wall budget".into(),
                            });
                        }
                        continue;
                    }
                    if h.symbol.starts_with("auto.platform.view.") {
                        if st.frames.len() >= limits.max_frames {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::Frames,
                                message: "view call exceeds call depth".into(),
                            });
                        }
                        if CancelCheck::poll(cancel) {
                            return Some(ExecOutcome::Cancelled);
                        }
                        let Some(table) = foreign.as_deref_mut() else {
                            return Some(ExecOutcome::Infra(
                                "view.host: no foreign view table attached".into(),
                            ));
                        };
                        let views = table.views();
                        let arg_i32s: Result<Vec<i32>, ExecOutcome> = {
                            let fr = st.frames.last().expect("frame");
                            args.iter()
                                .map(|s| match &fr.slots[*s as usize] {
                                    Value::I32(n) => Ok(*n),
                                    other => Err(ExecOutcome::Infra(format!(
                                        "view.host: expected i32 argument, got {}",
                                        other.type_name()
                                    ))),
                                })
                                .collect()
                        };
                        let arg_i32s = match arg_i32s {
                            Ok(v) => v,
                            Err(out) => return Some(out),
                        };
                        let span = span_of(func, flat).map(|sp| v.map_span(func_idx, sp));
                        let non_neg = |n: i32| -> Result<u64, ExecOutcome> {
                            u64::try_from(n).map_err(|_| ExecOutcome::Error {
                                message: format!("view.out-of-bounds: negative argument {n}"),
                                span,
                            })
                        };
                        let view_err = |e: crate::foreign_exec::ViewError| ExecOutcome::Error {
                            message: e.to_string(),
                            span,
                        };
                        let result_i32: i32 = match h.symbol.as_str() {
                            "auto.platform.view.len.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.len(vid) {
                                    Ok(n) => i32::try_from(n).unwrap_or(i32::MAX),
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.at.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                let idx = match non_neg(arg_i32s[1]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.at(vid, idx) {
                                    Ok(b) => b as i32,
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.slice.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                let off = match non_neg(arg_i32s[1]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                let len = match non_neg(arg_i32s[2]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.slice(vid, off, len) {
                                    Ok(child) => child as i32,
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.share.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.share(vid) {
                                    Ok(shared) => shared as i32,
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.materialize.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.materialize_handle(vid) {
                                    Ok((buf_id, bytes)) => {
                                        let next = st.slot_bytes.saturating_add(bytes as usize);
                                        if next > limits.max_slot_bytes {
                                            let _ = views.buf_free(buf_id);
                                            return Some(ExecOutcome::Resource {
                                                kind: ResourceKind::SlotBytes,
                                                message: "view materialization exceeds execution memory budget".into(),
                                            });
                                        }
                                        st.slot_bytes = next;
                                        buf_id
                                    }
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.buf_at.v1" => {
                                let idx = match non_neg(arg_i32s[1]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.buf_at(arg_i32s[0], idx) {
                                    Ok(b) => b as i32,
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.buf_free.v1" => {
                                let freed_bytes = views.buf_len(arg_i32s[0]).unwrap_or(0) as usize;
                                match views.buf_free(arg_i32s[0]) {
                                    Ok(()) => {
                                        st.slot_bytes = st.slot_bytes.saturating_sub(freed_bytes);
                                        0
                                    }
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            "auto.platform.view.close.v1" => {
                                let vid = match non_neg(arg_i32s[0]) {
                                    Ok(v) => v,
                                    Err(out) => return Some(out),
                                };
                                match views.close(vid) {
                                    Ok(()) => 0,
                                    Err(e) => return Some(view_err(e)),
                                }
                            }
                            _ => {
                                return Some(ExecOutcome::Infra("host.unknown-symbol".into()));
                            }
                        };
                        if let Err(out) =
                            commit_slot_write(st, *dst as usize, Value::I32(result_i32), limits)
                        {
                            return Some(out);
                        }
                        if started.elapsed() > limits.wall {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ExecutionWall,
                                message: "view call exceeded wall budget".into(),
                            });
                        }
                        continue;
                    }
                    let Some(spec) = crate::platform_io::lookup_symbol(&h.symbol) else {
                        return Some(ExecOutcome::Infra("host.unknown-symbol".into()));
                    };
                    if st.frames.len() >= limits.max_frames {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::Frames,
                            message: "platform call exceeds call depth".into(),
                        });
                    }
                    if CancelCheck::poll(cancel) {
                        return Some(ExecOutcome::Cancelled);
                    }
                    let arg_vals: Vec<Value> = {
                        let fr = st.frames.last().expect("frame");
                        args.iter().map(|s| fr.slots[*s as usize].clone()).collect()
                    };
                    let Some((ref mut ledger, ref mut backend)) = platform else {
                        return Some(ExecOutcome::Infra(
                            "host.unauthorized: no platform provider".into(),
                        ));
                    };
                    match ledger.dispatch(*backend, spec, &arg_vals, cancel) {
                        Ok(code) => {
                            // PLAN-973: `proc_exit` is a terminal control
                            // action — the code never lands in a slot; the
                            // ledger cleans up owner handles on drop.
                            if spec.kind == crate::platform_io::PlatformOpKind::ProcExit {
                                return Some(ExecOutcome::Exit { code });
                            }
                            let fr = st.frames.last_mut().expect("frame");
                            fr.slots[*dst as usize] = Value::I32(code);
                        }
                        Err(crate::host::HostError::Cancelled) => {
                            return Some(ExecOutcome::Cancelled);
                        }
                        Err(crate::host::HostError::Resource) => {
                            return Some(ExecOutcome::Resource {
                                kind: ResourceKind::ConsoleOutput,
                                message: "platform operation resource budget exceeded".into(),
                            });
                        }
                        Err(crate::host::HostError::Io(message)) => {
                            return Some(ExecOutcome::Infra(format!("host.io: {message}")));
                        }
                    }
                    if started.elapsed() > limits.wall {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::ExecutionWall,
                            message: "platform call exceeded wall budget".into(),
                        });
                    }
                }
                MirInstr::Trace { event } => {
                    st.trace.events.push(*event);
                    if st.trace.events.len() > limits.max_trace_bytes {
                        return Some(ExecOutcome::Resource {
                            kind: ResourceKind::TraceBytes,
                            message: format!(
                                "test trace exceeded {} bytes",
                                limits.max_trace_bytes
                            ),
                        });
                    }
                }
                MirInstr::FieldGet { dst, base, path } => {
                    let bv = {
                        let fr = st.frames.last().expect("frame present");
                        fr.slots[*base as usize].clone()
                    };
                    let dst_ty = func.slots[*dst as usize].ty;
                    if v.is_strview_type(func_idx, dst_ty) {
                        // PLAN-821: a Str-field read is a BORROW VIEW rooted
                        // at the base slot's place (782: 字段读取=视图) —
                        // the owned value never leaves its root.
                        let field = match crate::place::field_project(&bv, path) {
                            Some(f) => f.clone(),
                            None => {
                                return Some(ExecOutcome::Infra(format!(
                                    "field-get path {:?} does not resolve on the base value (admission violation)",
                                    path
                                )))
                            }
                        };
                        let share = match &field {
                            Value::Str(h) => h.clone(),
                            _ => {
                                return Some(ExecOutcome::Infra(
                                    "field-get view of a non-Str field (admission violation)"
                                        .to_string(),
                                ))
                            }
                        };
                        let n = share.scan().scalar_len(share.bytes()).unwrap_or(0) as u32;
                        // 774 snapshot: the view shares the FIELD's buffer —
                        // a later replace leaves it reading the old bytes.
                        let view = Value::StrView(crate::contract::StrView {
                            src: crate::contract::StrViewSrc::Share(share),
                            start: 0,
                            end: n,
                        });
                        if let Err(out) = commit_slot_write(st, *dst as usize, view, limits) {
                            return Some(out);
                        }
                        continue;
                    }
                    let picked = match field_get_val(&bv, path) {
                        Some(x) => x,
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "field-get path {:?} does not resolve on the base value (admission violation)",
                                path
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *dst as usize, picked, limits) {
                        return Some(out);
                    }
                }
                MirInstr::FieldSet { root, path, value } => {
                    // RHS-first materialization: both operands are read
                    // from already-materialized slots, then the root is
                    // rebuilt — the overlap invariant holds by shape.
                    let (root_val, new_val) = {
                        let fr = st.frames.last().expect("frame present");
                        (
                            fr.slots[*root as usize].clone(),
                            fr.slots[*value as usize].clone(),
                        )
                    };
                    let rebuilt = match record_set_val(&root_val, path, new_val) {
                        Some(x) => x,
                        None => {
                            return Some(ExecOutcome::Infra(format!(
                                "field-set path {:?} does not resolve on the root value (admission violation)",
                                path
                            )))
                        }
                    };
                    if let Err(out) = commit_slot_write(st, *root as usize, rebuilt, limits) {
                        return Some(out);
                    }
                    // F821-R1-04: the analysis marks an owned VALUE slot
                    // moved at a field replace — the runtime must match
                    // (the source's Rc must not ghost-own the buffer past
                    // the commit; failure paths above return BEFORE this).
                    if v.type_is_owned(func_idx, func.slots[*value as usize].ty) {
                        let zero = v.zero_of(func_idx, func.slots[*value as usize].ty);
                        owned_kill_slot(st, *value as usize, zero);
                    }
                }
                MirInstr::Aggregate {
                    dst,
                    record_ty,
                    operands,
                } => {
                    let fields: Vec<Value> = {
                        let fr = st.frames.last().expect("frame present");
                        operands
                            .iter()
                            .map(|s| fr.slots[*s as usize].clone())
                            .collect()
                    };
                    let rv = Value::Record(std::rc::Rc::new(crate::contract::RecordValue {
                        ty: *record_ty,
                        fields,
                    }));
                    if let Err(out) = commit_slot_write(st, *dst as usize, rv, limits) {
                        return Some(out);
                    }
                    // F821-R1-04: owned operands TRANSFER into the record —
                    // the source slots die at the commit (matching the
                    // analysis's kill), so the buffers release with the
                    // record, not with ghost owners at frame end.
                    for s in operands {
                        let ty = func.slots[*s as usize].ty;
                        if v.type_is_owned(func_idx, ty) {
                            let zero = v.zero_of(func_idx, ty);
                            owned_kill_slot(st, *s as usize, zero);
                        }
                    }
                }
            }
            continue;
        }
        // Terminator.
        match &block.term {
            Terminator::Jump { target } => {
                let fr = st.frames.last_mut().expect("frame present");
                fr.block = *target;
                fr.ip = 0;
            }
            Terminator::Branch { cond, then, else_ } => {
                let go = {
                    let fr = st.frames.last().expect("frame present");
                    match &fr.slots[*cond as usize] {
                        Value::Bool(b) => *b,
                        other => {
                            return Some(ExecOutcome::Infra(format!(
                                "branch condition holds {} (admission violation)",
                                other.type_name()
                            )))
                        }
                    }
                };
                let fr = st.frames.last_mut().expect("frame present");
                fr.block = if go { *then } else { *else_ };
                fr.ip = 0;
            }
            Terminator::Return { value } => {
                let (rv, ret_dst) = {
                    let fr = st.frames.last().expect("frame present");
                    (fr.slots[*value as usize].clone(), fr.ret_dst)
                };
                // PLAN-823: a returned Closure is Copy METADATA — the env
                // responsibility leaves with `rv`; zero the slot BEFORE the
                // frame sweep so the sweep cannot release the escaped env
                // (shared-kind values need no such step: their handle
                // clones keep the buffers alive through the sweep).
                {
                    let fr = st.frames.last_mut().expect("frame present");
                    if matches!(fr.slots[*value as usize], Value::Closure(_)) {
                        fr.slots[*value as usize] = Value::I32(0);
                    }
                }
                // Deep live-data of the popped frame leaves the ledger.
                let mut visited = 0u64;
                let frame_bytes = {
                    let fr = st.frames.last().expect("frame present");
                    frame_slots_bytes(&fr.slots, &mut visited)
                };
                st.steps += visited;
                st.slot_bytes = st.slot_bytes.saturating_sub(frame_bytes);
                // PLAN-821: the popped frame's remaining owned values
                // release in reverse creation order (result responsibility
                // already transferred OUT in `rv`).
                let mut frame = st.frames.pop().expect("frame present");
                let left_seq = frame.seq;
                release_frame_owned_lifo(st, &mut frame);
                drop(frame);
                // PLAN-919: the Return-path frame leave (after its sweep).
                if st.lifecycle_on {
                    st.trace.lifecycle.push_frame_leave(left_seq, false);
                }
                if st
                    .foreign_callback
                    .is_some_and(|(depth, _)| depth == st.frames.len())
                {
                    return Some(ExecOutcome::Success {
                        value: rv,
                        steps: st.steps,
                    });
                }
                match (st.frames.last_mut(), ret_dst) {
                    (Some(_), Some(dst)) => {
                        if let Err(out) = commit_slot_write(st, dst as usize, rv, limits) {
                            return Some(out);
                        }
                    }
                    (Some(_), None) => {}
                    (None, _) => {
                        return Some(ExecOutcome::Success {
                            value: rv,
                            steps: st.steps,
                        })
                    }
                }
            }
            Terminator::Invoke { normal, .. } => {
                let frame = st.frames.last_mut().expect("frame present");
                frame.block = *normal;
                frame.ip = 0;
            }
            Terminator::Raise {
                message,
                source: (start, end),
                target,
                destination,
            } => {
                let value =
                    st.frames.last().expect("handler frame").slots[*message as usize].clone();
                let Value::Str(message) = &value else {
                    return Some(ExecOutcome::Infra(
                        "verified raise message is not owned Str".into(),
                    ));
                };
                let origin =
                    message
                        .error_origin()
                        .unwrap_or(crate::contract::LanguageErrorOrigin {
                            kind: crate::contract::LanguageErrorKind::Explicit,
                            span: Some(v.map_span(
                                func_idx,
                                SpanInfo {
                                    func: func_idx,
                                    start: *start,
                                    end: *end,
                                },
                            )),
                        });
                let text = std::str::from_utf8(message.bytes()).expect("Str invariant");
                if let Err(outcome) =
                    write_language_error(st, limits, text, origin, *destination as usize, *target)
                {
                    return Some(outcome);
                }
            }
            Terminator::LangFail { message, source } => {
                let msg_val = {
                    let fr = st.frames.last().expect("frame present");
                    fr.slots[*message as usize].clone()
                };
                let msg_text = match resolve_view_bytes(v, func_idx, &msg_val) {
                    Ok((bytes, _)) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(_) => match &msg_val {
                        Value::I32(code) => format!("error code {code}"),
                        other => format!("{}", other.type_name()),
                    },
                };
                let sp = source
                    .map(|(start, end)| SpanInfo {
                        func: func_idx,
                        start,
                        end,
                    })
                    .or_else(|| {
                        ip.checked_sub(1)
                            .and_then(|last_ip| v.logical_pc(func_idx, block_idx, last_ip))
                            .and_then(|(_, fl)| span_of(func, fl))
                    })
                    .map(|s| v.map_span(func_idx, s));
                use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
                let origin = match &msg_val {
                    Value::Str(owned) => owned.error_origin(),
                    _ => None,
                }
                .unwrap_or(LanguageErrorOrigin {
                    kind: LanguageErrorKind::Explicit,
                    span: sp,
                });
                st.trace.last_language_error = Some(origin);
                match unwind_to_invoke(v, st, limits, &msg_text, origin, false) {
                    Ok(true) => continue,
                    Ok(false) => cleanup_owned_frames(st),
                    Err(outcome) => return Some(outcome),
                }
                return Some(ExecOutcome::Error {
                    message: msg_text,
                    span: origin.span,
                });
            }
        }
    }
}

fn span_of(f: &MirFunction, flat: u32) -> Option<SpanInfo> {
    let mut lo = 0usize;
    let mut hi = f.spans.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        match f.spans[mid].0.cmp(&flat) {
            std::cmp::Ordering::Less => lo = mid + 1,
            _ => hi = mid,
        }
    }
    if lo < f.spans.len() && f.spans[lo].0 == flat {
        Some(f.spans[lo].1)
    } else {
        None
    }
}

impl MirFunction {
    /// Param slots in signature order (admission guarantees they lead).
    pub fn param_slots(&self) -> Vec<u32> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == crate::mir::SlotKind::Param)
            .map(|(i, _)| i as u32)
            .collect()
    }
}

fn eval_bin(op: BinOp, l: Value, r: Value) -> Result<Value, EvalErr> {
    use BinOp::*;
    // PLAN-961: the typed numeric surface executes through the frozen
    // (op, ty) matrix before the legacy i32/bool shape match.
    if let BinOp::Num { op: nop, ty } = op {
        return eval_num(nop, ty, l, r);
    }
    match (l, r) {
        (Value::I32(a), Value::I32(b)) => Ok(match op {
            AddI32 => Value::I32(
                a.checked_add(b)
                    .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
            ),
            SubI32 => Value::I32(
                a.checked_sub(b)
                    .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
            ),
            MulI32 => Value::I32(
                a.checked_mul(b)
                    .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
            ),
            DivI32 => {
                if b == 0 {
                    return Err(EvalErr::Trap(TrapKind::DivByZero));
                }
                if a == i32::MIN && b == -1 {
                    return Err(EvalErr::Trap(TrapKind::DivOverflow));
                }
                Value::I32(a / b)
            }
            RemI32 => {
                if b == 0 {
                    return Err(EvalErr::Trap(TrapKind::DivByZero));
                }
                if a == i32::MIN && b == -1 {
                    return Err(EvalErr::Trap(TrapKind::RemOverflow));
                }
                Value::I32(a % b)
            }
            LtI32 => Value::Bool(a < b),
            LeI32 => Value::Bool(a <= b),
            GtI32 => Value::Bool(a > b),
            GeI32 => Value::Bool(a >= b),
            EqI32 => Value::Bool(a == b),
            NeI32 => Value::Bool(a != b),
            // Unreachable through the Num early-return above; kept as a
            // defense-in-depth admission violation, never a panic.
            Num { .. } => {
                return Err(EvalErr::Infra(
                    "numeric op dispatched to the legacy i32 arm (admission violation)".into(),
                ))
            }
        }),
        (Value::Bool(a), Value::Bool(b)) => match op {
            EqI32 => Ok(Value::Bool(a == b)),
            NeI32 => Ok(Value::Bool(a != b)),
            other => Err(EvalErr::Infra(format!(
                "binary {:?} on bool operands (admission violation)",
                other
            ))),
        },
        _ => Err(EvalErr::Infra(format!(
            "binary {:?} on mixed-type operands (admission violation)",
            op
        ))),
    }
}

fn eval_un(op: UnOp, v: Value) -> Result<Value, EvalErr> {
    match (op, v) {
        (UnOp::NegI32, Value::I32(a)) => Ok(Value::I32(
            a.checked_neg()
                .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
        )),
        (UnOp::NotBool, Value::Bool(b)) => Ok(Value::Bool(!b)),
        // PLAN-961: checked negation for the wider signed integers and the
        // float sign-flip (0.0 -> -0.0; NaN sign bit flips — never traps).
        (UnOp::NegT { ty: NumTy::I8 }, Value::I8(a)) => Ok(Value::I8(
            a.checked_neg()
                .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
        )),
        (UnOp::NegT { ty: NumTy::I64 }, Value::I64(a)) => Ok(Value::I64(
            a.checked_neg()
                .ok_or(EvalErr::Trap(TrapKind::IntOverflow))?,
        )),
        (UnOp::NegT { ty: NumTy::F32 }, Value::F32(a)) => Ok(Value::F32(-a)),
        (UnOp::NegT { ty: NumTy::F64 }, Value::F64(a)) => Ok(Value::F64(-a)),
        _ => Err(EvalErr::Infra(format!(
            "unary {:?} on wrong-shaped operand (admission violation)",
            op
        ))),
    }
}

// ---- PLAN-961 numeric execution (frozen contract, T-01 §2/§3) ----------

/// The inclusive i128 range of an integer NumTy.
fn int_range(ty: NumTy) -> (i128, i128) {
    match ty {
        NumTy::I8 => (i8::MIN as i128, i8::MAX as i128),
        NumTy::I32 => (i32::MIN as i128, i32::MAX as i128),
        NumTy::U8 => (0, u8::MAX as i128),
        NumTy::U32 => (0, u32::MAX as i128),
        NumTy::I64 => (i64::MIN as i128, i64::MAX as i128),
        NumTy::U64 => (0, u64::MAX as i128),
        NumTy::F32 | NumTy::F64 => (0, 0),
    }
}

/// Bit width of an integer NumTy.
fn int_width(ty: NumTy) -> u32 {
    match ty {
        NumTy::I8 | NumTy::U8 => 8,
        NumTy::I32 | NumTy::U32 => 32,
        NumTy::I64 | NumTy::U64 => 64,
        NumTy::F32 | NumTy::F64 => 0,
    }
}

fn is_signed(ty: NumTy) -> bool {
    matches!(ty, NumTy::I8 | NumTy::I32 | NumTy::I64)
}

/// Read a numeric Value on the integer domain (sign/zero-extended per the
/// VALUE's own variant; the verifier guarantees variant == slot type).
fn as_i128(ty: NumTy, v: &Value) -> Result<i128, EvalErr> {
    Ok(match (ty, v) {
        (NumTy::I8, Value::I8(x)) => *x as i128,
        (NumTy::I32, Value::I32(x)) => *x as i128,
        (NumTy::U8, Value::U8(x)) => *x as i128,
        (NumTy::U32, Value::U32(x)) => *x as i128,
        (NumTy::I64, Value::I64(x)) => *x as i128,
        (NumTy::U64, Value::U64(x)) => *x as i128,
        _ => {
            return Err(EvalErr::Infra(format!(
                "numeric {:?} on wrong-shaped operand {:?} (admission violation)",
                ty, v
            )))
        }
    })
}

/// Wrap an i128 back into the integer NumTy's width, DISCARDING bits that
/// leave the width (only shifts reach here — checked ops trap instead).
fn wrap_int(ty: NumTy, v: i128) -> Value {
    let w = int_width(ty);
    match ty {
        NumTy::I8 => Value::I8(v as i8),
        NumTy::I32 => Value::I32(v as i32),
        NumTy::U8 => Value::U8((v as u128 & ((1u128 << w) - 1)) as u8),
        NumTy::U32 => Value::U32((v as u128 & ((1u128 << w) - 1)) as u32),
        NumTy::I64 => Value::I64(v as i64),
        NumTy::U64 => Value::U64((v as u128 & ((1u128 << w) - 1)) as u64),
        NumTy::F32 | NumTy::F64 => unreachable!("wrap_int on float"),
    }
}

fn eval_num(op: NumOp, ty: NumTy, l: Value, r: Value) -> Result<Value, EvalErr> {
    use NumOp::*;
    if ty.is_float() {
        return eval_num_float(op, ty, l, r);
    }
    let a = as_i128(ty, &l)?;
    let b = as_i128(ty, &r)?;
    let (lo, hi) = int_range(ty);
    let overflow = || EvalErr::Trap(TrapKind::IntOverflow);
    Ok(match op {
        Add => {
            let v = a + b;
            if v < lo || v > hi {
                return Err(overflow());
            }
            wrap_int(ty, v)
        }
        Sub => {
            let v = a - b;
            if v < lo || v > hi {
                return Err(overflow());
            }
            wrap_int(ty, v)
        }
        Mul => {
            let v = a.checked_mul(b).ok_or(overflow())?;
            if v < lo || v > hi {
                return Err(overflow());
            }
            wrap_int(ty, v)
        }
        Div => {
            if b == 0 {
                return Err(EvalErr::Trap(TrapKind::DivByZero));
            }
            if is_signed(ty) && a == lo && b == -1 {
                return Err(EvalErr::Trap(TrapKind::DivOverflow));
            }
            wrap_int(ty, a / b)
        }
        Rem => {
            if b == 0 {
                return Err(EvalErr::Trap(TrapKind::DivByZero));
            }
            if is_signed(ty) && a == lo && b == -1 {
                return Err(EvalErr::Trap(TrapKind::RemOverflow));
            }
            wrap_int(ty, a % b)
        }
        And => wrap_int(ty, a & b),
        Or => wrap_int(ty, a | b),
        Xor => wrap_int(ty, a ^ b),
        Shl | Shr => {
            // Frozen shift policy: the AMOUNT is checked (negative or
            // >= width traps ShiftOutOfRange); bits leaving the width are
            // discarded (the VALUE is not checked).
            let w = int_width(ty);
            if b < 0 || b >= w as i128 {
                return Err(EvalErr::Trap(TrapKind::ShiftOutOfRange));
            }
            let amount = b as u32;
            if op == Shl {
                wrap_int(ty, a << amount)
            } else if is_signed(ty) {
                // Arithmetic shift: the i128 operand is sign-extended, so
                // Rust's >> on i128 IS the per-width arithmetic shift.
                wrap_int(ty, a >> amount)
            } else {
                // Logical shift on the zero-extended pattern.
                wrap_int(ty, ((a as u128) >> amount) as i128)
            }
        }
        Lt => Value::Bool(a < b),
        Le => Value::Bool(a <= b),
        Gt => Value::Bool(a > b),
        Ge => Value::Bool(a >= b),
        Eq => Value::Bool(a == b),
        Ne => Value::Bool(a != b),
    })
}

fn eval_num_float(op: NumOp, ty: NumTy, l: Value, r: Value) -> Result<Value, EvalErr> {
    use NumOp::*;
    // IEEE semantics in the operand's own precision (never lifted through
    // f64 — double rounding would diverge from the other ends); the frozen
    // divergences: `/` by ±0.0 TRAPS DivByZero (legacy engine parity)
    // while `%` by ±0.0 yields NaN (legacy fmod parity). NaN compares
    // unequal to everything; -0.0 == +0.0.
    macro_rules! float_arm {
        ($vt:ident, $st:ty) => {{
            let (Value::$vt(a), Value::$vt(b)) = (&l, &r) else {
                return Err(EvalErr::Infra(format!(
                    "numeric {:?} on wrong-shaped float operands (admission violation)",
                    ty
                )));
            };
            Ok(match op {
                Add => Value::$vt(*a + *b),
                Sub => Value::$vt(*a - *b),
                Mul => Value::$vt(*a * *b),
                Div => {
                    if *b == 0.0 {
                        return Err(EvalErr::Trap(TrapKind::DivByZero));
                    }
                    Value::$vt(*a / *b)
                }
                Rem => Value::$vt(*a % *b),
                Lt => Value::Bool(a < b),
                Le => Value::Bool(a <= b),
                Gt => Value::Bool(a > b),
                Ge => Value::Bool(a >= b),
                Eq => Value::Bool(a == b),
                Ne => Value::Bool(a != b),
                And | Or | Xor | Shl | Shr => {
                    return Err(EvalErr::Infra(format!(
                        "bit op {:?} on float operands (admission violation)",
                        op
                    )))
                }
            })
        }};
    }
    match ty {
        NumTy::F32 => float_arm!(F32, f32),
        NumTy::F64 => float_arm!(F64, f64),
        _ => unreachable!("eval_num_float on int"),
    }
}

/// The frozen conversion matrix (T-01 §3). Identity pairs never reach the
/// instruction from lowering, but execute as a plain copy here.
fn eval_conv(src: NumTy, dst: NumTy, v: Value) -> Result<Value, EvalErr> {
    if src == dst {
        return Ok(v);
    }
    if !src.is_float() && !dst.is_float() {
        // int -> int: widen by sign/zero extension, narrow (or re-sign the
        // same width) CHECKED against the destination range.
        let a = as_i128(src, &v)?;
        let (lo, hi) = int_range(dst);
        if a < lo || a > hi {
            return Err(EvalErr::Trap(TrapKind::IntOverflow));
        }
        return Ok(wrap_int(dst, a));
    }
    if !src.is_float() && dst.is_float() {
        // int -> float: exact when representable, else round-to-nearest
        // (Rust `as`); never traps.
        let a = as_i128(src, &v)?;
        return Ok(match dst {
            NumTy::F32 => Value::F32(a as f32),
            NumTy::F64 => Value::F64(a as f64),
            _ => unreachable!(),
        });
    }
    // float -> int: CHECKED (NaN / ±Inf / out-of-range after truncation
    // trap FloatToInt; truncation is toward zero).
    let f = match (&v, src) {
        (Value::F32(x), NumTy::F32) => *x as f64,
        (Value::F64(x), NumTy::F64) => *x,
        _ => {
            return Err(EvalErr::Infra(format!(
                "conv from {:?} on wrong-shaped operand {:?} (admission violation)",
                src, v
            )))
        }
    };
    if !dst.is_float() {
        if f.is_nan() || f.is_infinite() {
            return Err(EvalErr::Trap(TrapKind::FloatToInt));
        }
        let (lo, hi) = int_range(dst);
        let t = f.trunc();
        if t < lo as f64 || t > hi as f64 {
            return Err(EvalErr::Trap(TrapKind::FloatToInt));
        }
        return Ok(wrap_int(dst, t as i128));
    }
    // float -> float: f32 -> f64 exact; f64 -> f32 round-to-nearest, a
    // finite value that rounds past the f32 range traps FloatOverflow
    // (never silent ±Inf); NaN quiets (payload not preserved through the
    // conversion — frozen, T-01 §8.7); ±Inf stays ±Inf.
    match (src, dst) {
        (NumTy::F32, NumTy::F64) => match v {
            Value::F32(x) => Ok(Value::F64(x as f64)),
            _ => Err(EvalErr::Infra("conv f32->f64 wrong shape".into())),
        },
        (NumTy::F64, NumTy::F32) => match v {
            Value::F64(x) => {
                if x.is_finite() {
                    let narrowed = x as f32;
                    if narrowed.is_infinite() {
                        return Err(EvalErr::Trap(TrapKind::FloatOverflow));
                    }
                    Ok(Value::F32(narrowed))
                } else {
                    Ok(Value::F32(x as f32))
                }
            }
            _ => Err(EvalErr::Infra("conv f64->f32 wrong shape".into())),
        },
        _ => unreachable!("same-width float conv"),
    }
}

// ===========================================================================
// PLAN-968: the deterministic cooperative scheduler.
//
// One `execute_sched` run multiplexes N task chains over the ONE frozen
// step executor: every chain owns its `LoopState` (frames, locals, fuel
// spent), the mailboxes/reply ports/virtual clock live in one shared
// `SchedTables`, and a parking instruction (mailbox empty/full, pending
// reply port, sleep deadline) rewinds its ip and re-executes on wake —
// the same idempotent-op discipline as the resident-online pauses. No
// host threads, no wall clock: the correctness lane is deterministic.
// ===========================================================================

/// PLAN-968: materialize a scheduler handoff value into the sending
/// chain's arena — a borrowed StrView becomes an arena-owned Str so the
/// receiving chain never depends on the sender's frame lifetime.
fn sched_materialize<V: ModuleView>(
    v: &V,
    func_idx: u32,
    st: &mut LoopState,
    val: Value,
) -> Result<Value, ExecOutcome> {
    if matches!(val, Value::StrView(_)) {
        let (bytes, sv) = match resolve_view_bytes(v, func_idx, &val) {
            Ok(x) => x,
            Err(out) => return Err(out),
        };
        let projected = project_bytes(&bytes, &sv).to_vec();
        st.steps += projected.len() as u64;
        match st.arena.try_alloc(&projected) {
            Ok(h) => Ok(Value::Str(h)),
            Err(_) => Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "scheduler text handoff allocation failed".into(),
            }),
        }
    } else {
        Ok(val)
    }
}

/// One task's mailbox state (shared across chains).
struct SchedTaskSlot {
    capacity: usize,
    queue: std::collections::VecDeque<(Value, i32)>,
    stopped: bool,
    closed: bool,
    /// PLAN-1067 review2 N-1067-3: a REAL delivery masks `stopping()` for
    /// exactly one check (the a2r/native handoff order: the message
    /// dispatches first, the closing handoff reports stopping next).
    recv_real: bool,
}

/// One ask reply port.
#[derive(Clone, Debug)]
enum SchedPortState {
    Deferred { entry: ClosureEntry, bytes: usize },
    Pending,
    Published(Value),
    Failed {
        message: String,
        origin: crate::contract::LanguageErrorOrigin,
    },
    /// Consumed by its single await.
    Taken,
    /// PLAN-1067 T-05: the producing task closed WITHOUT publishing. The
    /// awaiting chain ends with the named language error instead of parking
    /// until the fuel budget runs out (the pre-T-05 behaviour).
    Closed,
}

/// The shared scheduler tables.
#[derive(Default)]
struct SchedTables {
    /// PLAN-968: set during the post-main orderly drain — sleeps return
    /// immediately and chains run to completion.
    draining: bool,
    tasks: Vec<SchedTaskSlot>,
    singletons: std::collections::BTreeMap<u32, usize>,
    ports: Vec<SchedPortState>,
    facts: SchedulerFacts,
    text_arenas: Vec<crate::owned_text::StrArena>,
    deferred_bytes: usize,
    /// Virtual milliseconds; only advances when every chain is parked on
    /// timers or message waits (earliest-deadline-first).
    clock_ms: u64,
    /// (deadline, chain id) sleep timers.
    timers: Vec<(u64, usize)>,
    /// PLAN-1007 C01: externally completed ports — scheduler port id →
    /// the session completion registry's event port.
    ext: std::collections::BTreeMap<i32, u64>,
    /// Event ports a chain is currently parked on.
    ext_awaiting: std::collections::BTreeSet<i32>,
    /// The session's completion registry, bound by the first event job.
    completion: Option<std::sync::Arc<crate::foreign_exec::CompletionPorts>>,
}

/// PLAN-1007 C01: the bound on a host cancel that does not wake the
/// completion registry. A host that cancels an execution parked on an
/// event port calls [`crate::foreign_exec::CompletionPorts::wake`]; this
/// timeout is only the fallback for one that does not.
const EVENT_CANCEL_FALLBACK: std::time::Duration = std::time::Duration::from_millis(250);

impl SchedTables {
    /// PLAN-1007 C01: move a published completion of event port `port`
    /// into its slot, so the ordinary await/wake logic resumes the chain.
    fn pull_event(&mut self, port: i32, registry: &crate::foreign_exec::CompletionPorts) {
        let Some(event) = self.ext.get(&port).copied() else {
            return;
        };
        if !matches!(
            self.ports.get(port as usize - 1),
            Some(SchedPortState::Pending)
        ) {
            return;
        }
        let Some(value) = registry.take_event(event) else {
            return;
        };
        self.ext_awaiting.remove(&port);
        self.ports[port as usize - 1] = match value {
            ace_foreign_contract::PortValue::I32(v) => SchedPortState::Published(Value::I32(v)),
            ace_foreign_contract::PortValue::Unit => SchedPortState::Published(Value::Unit),
            ace_foreign_contract::PortValue::View(id) => match i32::try_from(id) {
                Ok(v) => SchedPortState::Published(Value::I32(v)),
                Err(_) => SchedPortState::Failed {
                    message: "view handle exceeds i32 range".into(),
                    origin: crate::contract::LanguageErrorOrigin {
                        kind: crate::contract::LanguageErrorKind::Explicit,
                        span: None,
                    },
                },
            },
            ace_foreign_contract::PortValue::Status(status) => SchedPortState::Failed {
                message: format!("external job failed with status {status}"),
                origin: crate::contract::LanguageErrorOrigin {
                    kind: crate::contract::LanguageErrorKind::Explicit,
                    span: None,
                },
            },
        };
    }

    fn take_completion(&mut self, index: usize) -> Option<SchedPortState> {
        let state = std::mem::replace(self.ports.get_mut(index)?, SchedPortState::Taken);
        if let SchedPortState::Deferred { bytes, .. } = &state {
            self.deferred_bytes -= *bytes;
        }
        Some(state)
    }
}

/// Why a chain parked (mirrored between LoopState and the scheduler).
#[derive(Clone, Debug)]
/// PLAN-108（T-03c M3）：HttpCall 挂起点（job 式 provider 续跑簿记）。
struct HttpPark {
    job: u64,
    dst: u32,
    #[allow(dead_code)]
    symbol: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SchedPark {
    Recv(usize),
    SendFull(usize),
    AwaitPort(i32),
    Sleep(u64),
}

/// A spawn request recorded by SCHED_SPAWN / SCHED_GO.
struct SchedSpawnReq {
    fn_idx: u32,
    args: Vec<Value>,
    task: Option<usize>,
    closure: Option<ClosureEntry>,
    completion: Option<i32>,
}

impl SchedSpawnReq {
    fn deferred(closure: ClosureEntry, completion: Option<i32>) -> Self {
        Self {
            fn_idx: closure.func,
            args: Vec::new(),
            task: None,
            closure: Some(closure),
            completion,
        }
    }
}

/// One multiplexed chain.
struct SchedChain {
    st: LoopState,
    task: Option<usize>,
    main: bool,
    completion: Option<i32>,
    done: Option<ExecOutcome>,
    park: Option<SchedPark>,
}

/// Build a fresh chain state rooted at `fn_idx` with positional `args`
/// (the same slot filling the guest `Call` arm performs).
fn sched_new_chain<V: ModuleView>(
    v: &V,
    fn_idx: u32,
    args: &[Value],
    tables: &std::sync::Arc<std::sync::Mutex<SchedTables>>,
    chain_id: usize,
    task: Option<usize>,
) -> Result<LoopState, ExecOutcome> {
    let Some(f) = v.fn_at(fn_idx) else {
        return Err(ExecOutcome::Infra(format!(
            "sched chain fn #{fn_idx} missing"
        )));
    };
    let (slots, allocation) = match crate::frame_allocation::reserve_slots(f.slots.len()) {
        Ok(x) => x,
        Err(()) => {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "sched chain frame slot allocation failed".into(),
            })
        }
    };
    let mut st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    st.trace.arena = Some(st.arena.clone());
    st.trace.execution_seq = EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    st.sched = Some(tables.clone());
    st.sched_chain_id = chain_id;
    st.sched_task_id = task;
    st.frame_seq += 1;
    let seq = st.frame_seq;
    let mut frame = Frame {
        func: fn_idx,
        block: f.entry,
        ip: 0,
        slots,
        gens: vec![0; f.slots.len()],
        seq,
        _allocation: allocation,
        ret_dst: None,
        closure_env: None,
        mut_writebacks: Vec::new(),
    };
    let mut ai = args.iter();
    for sl in &f.slots {
        frame.slots.push(if sl.kind == crate::mir::SlotKind::Param {
            ai.next()
                .cloned()
                .unwrap_or_else(|| v.zero_of(fn_idx, sl.ty))
        } else {
            v.zero_of(fn_idx, sl.ty)
        });
    }
    st.frames.push(frame);
    Ok(st)
}

/// PLAN-968: execute a scheduler-surface module — the module entry runs as
/// the MAIN chain; `Task.spawn`/`go` chains multiplex cooperatively until
/// quiescence, then parked task chains receive their stop signal (stop
/// hooks run) and the program ends with the main chain's outcome.
/// Deterministic: round-robin scheduling, virtual clock, zero host threads.
pub fn execute_sched(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    host: &mut dyn crate::host::ConsoleHost,
) -> (ExecOutcome, ExecTrace) {
    execute_sched_with_providers(module, limits, cancel, Some(host), None)
}

fn has_scheduler_instructions(module: &LoadedModule) -> bool {
    module
        .module()
        .funcs
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instrs)
        .any(is_scheduler_instruction)
}

fn is_scheduler_instruction(instruction: &MirInstr) -> bool {
    matches!(
        instruction,
        MirInstr::SchedSpawn { .. }
            | MirInstr::SchedSend { .. }
            | MirInstr::SchedAsk { .. }
            | MirInstr::SchedReply { .. }
            | MirInstr::SchedStop { .. }
            | MirInstr::SchedSleep { .. }
            | MirInstr::SchedAwait { .. }
            | MirInstr::SchedFuture { .. }
            | MirInstr::SchedDetach { .. }
            | MirInstr::SchedGo { .. }
            | MirInstr::SchedRecv { .. }
            | MirInstr::SchedPort { .. }
            | MirInstr::SchedStopping { .. }
    )
}

fn execute_sched_with_providers(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    host: Option<&mut dyn crate::host::ConsoleHost>,
    foreign: Option<&mut crate::foreign_exec::ForeignStubTable>,
) -> (ExecOutcome, ExecTrace) {
    let tables = std::sync::Arc::new(std::sync::Mutex::new(SchedTables::default()));
    let (outcome, mut trace) =
        execute_scheduled(module, limits, cancel, host, foreign, tables.clone());
    let mut tables = tables.lock().expect("sched tables");
    // PLAN-1007 C01: event ports nobody consumed (cancel, drain, error)
    // are released here — the registry releases a port exactly once.
    let events: Vec<u64> = tables.ext.values().copied().collect();
    if let Some(registry) = tables.completion.clone() {
        for event in events {
            registry.cancel(event);
        }
    }
    tables.ext.clear();
    tables.ext_awaiting.clear();
    tables.tasks.clear();
    tables.ports.clear();
    let mut facts = tables.facts;
    for arena in &tables.text_arenas {
        facts.text_allocations += arena.successful_allocs();
        facts.live_text_after_cleanup += arena.live();
    }
    trace.scheduler = Some(facts);
    (outcome, trace)
}

fn execute_scheduled(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    mut host: Option<&mut dyn crate::host::ConsoleHost>,
    mut foreign: Option<&mut crate::foreign_exec::ForeignStubTable>,
    tables: std::sync::Arc<std::sync::Mutex<SchedTables>>,
) -> (ExecOutcome, ExecTrace) {
    let m = module.module();
    let view = MergedView(m);
    let mut chains: Vec<SchedChain> = Vec::new();
    // The main chain: park at the entry with a zero-step dispatch.
    let mut main_st = LoopState {
        arena: crate::owned_text::StrArena::new(),
        ..Default::default()
    };
    main_st.trace.arena = Some(main_st.arena.clone());
    main_st.trace.execution_seq =
        EXECUTION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    main_st.sched = Some(tables.clone());
    main_st.sched_chain_id = 0;
    tables
        .lock()
        .expect("sched tables")
        .text_arenas
        .push(main_st.arena.clone());
    if let Some(out) = dispatch_with_host(
        &view,
        limits,
        cancel,
        &[],
        &mut main_st,
        Some(0),
        false,
        host.as_mut()
            .map(|provider| &mut **provider as &mut dyn crate::host::ConsoleHost),
        None,
        foreign.as_deref_mut(),
    ) {
        let trace = std::mem::replace(&mut main_st.trace, ExecTrace::default());
        return (out, trace);
    }
    chains.push(SchedChain {
        st: main_st,
        task: None,
        main: true,
        completion: None,
        done: None,
        park: None,
    });

    let mut rr = 0usize;
    let mut main_outcome: Option<ExecOutcome> = None;
    let mut main_trace: Option<ExecTrace> = None;
    let mut guard: u64 = 0;

    loop {
        if CancelCheck::poll(cancel) {
            let trace = take_trace(&mut chains);
            return (ExecOutcome::Cancelled, trace);
        }
        guard += 1;
        if guard > 100_000_000 {
            let trace = take_trace(&mut chains);
            return (
                ExecOutcome::Resource {
                    kind: ResourceKind::InstrSteps,
                    message: "scheduler multiplex guard exceeded".into(),
                },
                trace,
            );
        }

        // 1) materialize spawn requests (chain order = spawn order).
        let mut new_reqs: Vec<(usize, SchedSpawnReq)> = Vec::new();
        for (ci, ch) in chains.iter_mut().enumerate() {
            if ch.done.is_some() {
                continue;
            }
            for r in ch.st.sched_spawned.drain(..) {
                new_reqs.push((ci, r));
            }
        }
        for (ci, req) in new_reqs {
            let id = chains.len();
            match sched_new_chain(&view, req.fn_idx, &req.args, &tables, id, req.task) {
                Ok(mut st) => {
                    if let Some(entry) = req.closure {
                        let Some(handle) = reserve_closure_handle() else {
                            return (
                                ExecOutcome::Resource {
                                    kind: ResourceKind::TableEntries,
                                    message: "closure handle space exhausted".into(),
                                },
                                take_trace(&mut chains),
                            );
                        };
                        let env = entry.env.borrow();
                        let mut visited = 0;
                        let bytes = env
                            .deep_size(&mut visited)
                            .saturating_add(closure_binding_bytes(env.field_count(), 0));
                        drop(env);
                        if bytes > limits.max_slot_bytes {
                            return (
                                ExecOutcome::Resource {
                                    kind: ResourceKind::SlotBytes,
                                    message: "future environment exceeds the slot budget".into(),
                                },
                                take_trace(&mut chains),
                            );
                        }
                        st.steps = st.steps.saturating_add(visited);
                        st.slot_bytes = st.slot_bytes.saturating_add(bytes);
                        st.closure_envs.insert(handle, entry);
                        st.frames.last_mut().expect("future frame").closure_env = Some(handle);
                    }
                    tables
                        .lock()
                        .expect("sched tables")
                        .text_arenas
                        .push(st.arena.clone());
                    chains.push(SchedChain {
                        st,
                        task: req.task,
                        main: false,
                        completion: req.completion,
                        done: None,
                        park: None,
                    });
                }
                Err(out) => {
                    // A failed chain start fails the program (named).
                    let _ = ci;
                    let trace = take_trace(&mut chains);
                    return (out, trace);
                }
            }
        }

        // 2) close finished driver chains' tasks.
        for ch in chains.iter() {
            if !ch.main {
                if let (Some(out), Some(ti)) = (&ch.done, ch.task) {
                    if matches!(out, ExecOutcome::Success { .. }) {
                        let mut t = tables.lock().expect("sched tables");
                        if let Some(slot) = t.tasks.get_mut(ti) {
                            slot.closed = true;
                            slot.stopped = true;
                        }
                        // PLAN-1067 T-05: an ask the driver latched but never
                        // answered is a CLOSED future — the waiter reports the
                        // named error instead of spinning to the fuel guard.
                        let port = ch.st.sched_reply_port;
                        if port > 0 {
                            if let Some(state) = t.ports.get_mut(port as usize - 1) {
                                if matches!(state, SchedPortState::Pending) {
                                    *state = SchedPortState::Closed;
                                }
                            }
                        }
                        // Ask messages the finished driver never received can
                        // never be answered either — their futures close too
                        // (otherwise the waiter parks forever).
                        let queued: Vec<i32> = t
                            .tasks
                            .get(ti)
                            .map(|slot| {
                                slot.queue
                                    .iter()
                                    .map(|(_, port)| *port)
                                    .filter(|port| *port > 0)
                                    .collect()
                            })
                            .unwrap_or_default();
                        for port in queued {
                            if let Some(state) = t.ports.get_mut(port as usize - 1) {
                                if matches!(state, SchedPortState::Pending) {
                                    *state = SchedPortState::Closed;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3) wake pass: parked chains whose condition is now met run again.
        // PLAN-1007 C01: completions the provider published since the
        // last pass land in their ports; the wake pass below resumes them.
        {
            let mut t = tables.lock().expect("sched tables");
            if let Some(registry) = t.completion.clone() {
                let waiting: Vec<i32> = t.ext_awaiting.iter().copied().collect();
                for p in waiting {
                    t.pull_event(p, &registry);
                }
            }
        }
        let mut woke = false;
        for ch in chains.iter_mut() {
            if ch.done.is_some() {
                continue;
            }
            let Some(park) = ch.park else { continue };
            let ready = {
                let t = tables.lock().expect("sched tables");
                match park {
                    SchedPark::Recv(ti) => !t.tasks[ti].queue.is_empty() || t.tasks[ti].stopped,
                    SchedPark::SendFull(ti) => {
                        let task = &t.tasks[ti];
                        task.closed || task.stopped || task.queue.len() < task.capacity
                    }
                    SchedPark::AwaitPort(p) => {
                        !matches!(t.ports.get(p as usize - 1), Some(SchedPortState::Pending))
                    }
                    SchedPark::Sleep(deadline) => t.clock_ms >= deadline,
                }
            };
            if ready {
                match park {
                    SchedPark::Sleep(_) => ch.st.sched_sleep_fired = true,
                    SchedPark::SendFull(_) => {
                        tables.lock().expect("sched tables").facts.woken_senders += 1
                    }
                    SchedPark::AwaitPort(_) => {
                        tables.lock().expect("sched tables").facts.woken_awaits += 1
                    }
                    SchedPark::Recv(_) => {}
                }
                ch.park = None;
                ch.st.sched_park = None;
                woke = true;
            }
        }
        let _ = woke;

        // 4) pick the next runnable chain (round-robin).
        let runnable: Vec<usize> = (0..chains.len())
            .filter(|&i| chains[i].done.is_none() && chains[i].park.is_none())
            .collect();
        if runnable.is_empty() {
            // PLAN-1007 C01a probe: a chain suspended on an external port
            // (main still running) blocks on the completion registry BEFORE
            // the virtual clock is advanced — external waiting never moves
            // virtual time.
            // PLAN-1007 C01: a chain parked on an event port (main still
            // running) SUSPENDS the executor on the completion registry
            // instead of stalling its thread. Nothing of the guest runs
            // while it waits; the provider only signals.
            if main_outcome.is_none() {
                let parked = {
                    let t = tables.lock().expect("sched tables");
                    let waiting: Vec<u64> = t
                        .ext_awaiting
                        .iter()
                        .filter(|p| {
                            matches!(t.ports.get(**p as usize - 1), Some(SchedPortState::Pending))
                        })
                        .filter_map(|p| t.ext.get(p).copied())
                        .collect();
                    (t.completion.clone(), waiting)
                };
                if let (Some(registry), waiting) = parked {
                    if !waiting.is_empty() {
                        // Returns as soon as one of them is published (or
                        // the host wakes the registry for a cancel).
                        match registry.wait_events(&waiting, EVENT_CANCEL_FALLBACK) {
                            crate::foreign_exec::EventWait::ReplayExhausted => {
                                let trace = take_trace(&mut chains);
                                return (
                                    ExecOutcome::Infra(
                                        "event replay exhausted: a chain still awaits an event port"
                                            .into(),
                                    ),
                                    trace,
                                );
                            }
                            _ => continue,
                        }
                    }
                }
            }
            // Everyone is parked or done. Advance the virtual clock to the
            // earliest pending timer; if none can fire, this is quiescence.
            let now = { tables.lock().expect("sched tables").clock_ms };
            let next = tables
                .lock()
                .expect("sched tables")
                .timers
                .iter()
                .filter(|(d, ci)| *d > now && chains.get(*ci).is_some_and(|c| c.done.is_none()))
                .map(|(d, _)| *d)
                .min();
            match next {
                Some(d) => {
                    tables.lock().expect("sched tables").clock_ms = d;
                    continue;
                }
                None => {
                    // Quiescent. If the main chain already finished, run the
                    // orderly drain: signal stop to every live task, wake
                    // every parked chain once more, and let them run out.
                    if main_outcome.is_some() {
                        let any_live = chains.iter().any(|c| {
                            c.done.is_none() && !matches!(c.park, Some(SchedPark::Sleep(_)))
                        }) || {
                            let t = tables.lock().expect("sched tables");
                            t.tasks.iter().any(|s| !s.closed)
                        };
                        if any_live {
                            let mut t = tables.lock().expect("sched tables");
                            if !t.draining {
                                t.draining = true;
                                for task in &mut t.tasks {
                                    task.stopped = true;
                                }
                                // Buffered messages can still produce replies.
                                // First give their drivers the ordinary wake pass.
                                continue;
                            }
                            let mut closed = false;
                            let closed_ports: Vec<i32> = t
                                .ports
                                .iter()
                                .enumerate()
                                .filter(|(_, state)| matches!(state, SchedPortState::Pending))
                                .map(|(index, _)| index as i32 + 1)
                                .collect();
                            for port in &closed_ports {
                                // PLAN-1007 C01: an event job that outlived
                                // main gets the SAME drain as an unanswered
                                // ask — `Closed`, and the waiter sees the
                                // ordinary "closed without replying" error.
                                // Its registry port is released here, so a
                                // completion arriving after the drain is a
                                // late drop from this point on.
                                if let Some(event) = t.ext.get(port).copied() {
                                    t.ext_awaiting.remove(port);
                                    if let Some(registry) = t.completion.clone() {
                                        registry.cancel(event);
                                    }
                                }
                                t.ports[*port as usize - 1] = SchedPortState::Closed;
                                closed = true;
                            }
                            if closed {
                                continue;
                            }
                            drop(t);
                            return (
                                ExecOutcome::Resource {
                                    kind: ResourceKind::InstrSteps,
                                    message: "scheduler drain cannot make progress".into(),
                                },
                                take_trace(&mut chains),
                            );
                        }
                        break;
                    }
                    // Main never finished and nothing can run: deadlock.
                    let trace = take_trace(&mut chains);
                    return (
                        ExecOutcome::Resource {
                            kind: ResourceKind::InstrSteps,
                            message: "scheduler deadlock: every chain waits and no timer can fire"
                                .into(),
                        },
                        trace,
                    );
                }
            }
        }

        // 5) step one runnable chain by one instruction (round-robin).
        let mut stepped = false;
        for k in 0..runnable.len() {
            let ci = runnable[(rr + k) % runnable.len()];
            if chains[ci].done.is_some() || chains[ci].park.is_some() {
                continue;
            }
            rr = (rr + k + 1) % runnable.len().max(1);
            let out = dispatch_with_host(
                &view,
                limits,
                cancel,
                &[],
                &mut chains[ci].st,
                Some(1),
                false,
                host.as_mut()
                    .map(|provider| &mut **provider as &mut dyn crate::host::ConsoleHost),
                None,
                foreign.as_deref_mut(),
            );
            stepped = true;
            match out {
                Some(mut o) => {
                    let mut published = false;
                    if let Some(port) = chains[ci].completion {
                        use crate::contract::{LanguageErrorKind, LanguageErrorOrigin};
                        let completion = match &mut o {
                            ExecOutcome::Success { value, .. } => Some(SchedPortState::Published(
                                std::mem::replace(value, Value::Unit),
                            )),
                            ExecOutcome::Error { message, span } => Some(SchedPortState::Failed {
                                message: std::mem::take(message),
                                origin: chains[ci].st.trace.last_language_error.unwrap_or(
                                    LanguageErrorOrigin {
                                        kind: LanguageErrorKind::Explicit,
                                        span: *span,
                                    },
                                ),
                            }),
                            _ => None,
                        };
                        if let Some(completion) = completion {
                            let mut tables = tables.lock().expect("sched tables");
                            let state = &mut tables.ports[port as usize - 1];
                            if matches!(state, SchedPortState::Pending) {
                                *state = completion;
                            }
                            published = true;
                        }
                    }
                    if chains[ci].main {
                        main_outcome = Some(o.clone());
                    } else if !published && !matches!(o, ExecOutcome::Success { .. }) {
                        // A task/go chain failure fails the program (the
                        // frozen M2-A propagation rule).
                        let trace = take_trace(&mut chains);
                        return (o, trace);
                    }
                    if chains[ci].main && main_trace.is_none() {
                        main_trace = Some(std::mem::replace(
                            &mut chains[ci].st.trace,
                            ExecTrace::default(),
                        ));
                    }
                    chains[ci].done = Some(o);
                }
                None => {
                    if let Some(p) = chains[ci].st.sched_park {
                        match p {
                            SchedPark::SendFull(_) => {
                                tables.lock().expect("sched tables").facts.parked_senders += 1
                            }
                            SchedPark::AwaitPort(_) => {
                                tables.lock().expect("sched tables").facts.parked_awaits += 1
                            }
                            _ => {}
                        }
                        chains[ci].park = Some(p);
                    }
                }
            }
            break;
        }
        if !stepped {
            // runnable list was stale (all got parked/done in pass 3's
            // snapshot) — loop again to recompute.
        }

        // 6) global fuel accounting.
        let total_steps: u64 = chains.iter().map(|c| c.st.steps).sum();
        if total_steps > limits.max_steps {
            let trace = take_trace(&mut chains);
            return (
                ExecOutcome::Resource {
                    kind: ResourceKind::InstrSteps,
                    message: "scheduler multiplex exceeded the fuel budget".into(),
                },
                trace,
            );
        }

        // Termination: main done and every chain done or park-only.
        if main_outcome.is_some() {
            let quiescent = chains.iter().all(|c| {
                c.done.is_some()
                    || matches!(c.park, Some(SchedPark::Recv(_)) | Some(SchedPark::Sleep(_)))
            });
            if quiescent {
                // Drain phase (stop hooks) happens above on the next
                // runnable-empty iteration; reaching here with all-done
                // means the drain already completed.
                if chains.iter().all(|c| c.done.is_some()) {
                    break;
                }
            }
        }
    }

    let trace = main_trace.take().unwrap_or_else(|| take_trace(&mut chains));
    let out = main_outcome.unwrap_or(ExecOutcome::Infra(
        "scheduler ended without the main chain finishing".into(),
    ));
    (out, trace)
}

fn take_trace(chains: &mut Vec<SchedChain>) -> ExecTrace {
    chains
        .iter_mut()
        .find(|c| c.main)
        .map(|c| std::mem::replace(&mut c.st.trace, ExecTrace::default()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{MIR_SCHEMA, SLOT_CELL_BYTES};
    use crate::mir::*;

    fn owner() -> OwnerScope {
        OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: "m".to_string(),
        }
    }

    /// `fn main() -> i32 { let r = 7; return r }` — one local slot.
    fn loaded() -> LoadedModule {
        let mut m = MirModule::new(owner());
        let ti = m.intern_type(MirType::I32);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let c7 = m.intern_const(MirConst::I32(7));
        m.funcs.push(MirFunction {
            owner: owner(),
            name: "main".into(),
            sig,
            slots: vec![MirSlot {
                kind: SlotKind::Local,
                ty: ti,
                name: Some("r".into()),
            }],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: c7 }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.entry = 0;
        let bytes = crate::abc::encode_abc(&m).expect("encode");
        crate::abc_verify::verify_abc_bytes(&bytes.to_flat(), &owner()).expect("admit")
    }

    #[test]
    fn global_value_releases_deep_owned_payload() {
        let arena = crate::owned_text::StrArena::new();
        let mut value = Value::Str(arena.alloc(b"global"));
        for _ in 0..20_000 {
            value = Value::Variant(crate::contract::VariantValue {
                ty: 0,
                disc: 0,
                payload: Some(std::rc::Rc::new(value)),
            });
        }
        let global = GlobalValue::plain(value);
        assert_eq!(arena.live(), 1);
        drop(global);
        assert_eq!(arena.live(), 0);
    }

    #[test]
    fn av_zero_frame_budget_rejects_root_frame() {
        let m = loaded();
        let cancel = CancelFlag::new(false);
        let limits = ExecLimits {
            max_frames: 0,
            ..ExecLimits::default()
        };
        let (out, trace) = execute(&m, &limits, &cancel);
        assert!(
            matches!(
                out,
                ExecOutcome::Resource {
                    kind: ResourceKind::Frames,
                    ..
                }
            ),
            "got {out:?}"
        );
        assert_eq!(trace.peak_slot_bytes, 0);
    }

    #[test]
    fn av_zero_slot_budget_rejects_root_frame() {
        let m = loaded();
        let cancel = CancelFlag::new(false);
        let limits = ExecLimits {
            max_slot_bytes: 0,
            ..ExecLimits::default()
        };
        let (out, trace) = execute(&m, &limits, &cancel);
        assert!(
            matches!(
                out,
                ExecOutcome::Resource {
                    kind: ResourceKind::SlotBytes,
                    ..
                }
            ),
            "got {out:?}"
        );
        assert_eq!(trace.peak_slot_bytes, 0);
    }

    /// F798-R12-02 (replaces the R6 oracle "typed-param unit executes"):
    /// a UNIT-kind credential — even one that would satisfy every other
    /// closure rule (no imports, trivial body) — is never executable
    /// through the entry seam. The unit→closure conversion is driver
    /// closure assembly; a param entry is only VALID on units, so the
    /// entry-args kind admission below is defense-in-depth for credentials
    /// that should no longer exist, and this test pins the front gate.
    #[test]
    fn av_unit_kind_param_credential_not_executable() {
        let mut m = MirModule::unit(owner());
        let ti = m.intern_type(MirType::I32);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![ti],
            result: ti,
        }));
        m.funcs.push(MirFunction {
            owner: owner(),
            name: "main".into(),
            sig,
            slots: vec![MirSlot {
                kind: SlotKind::Param,
                ty: ti,
                name: None,
            }],
            blocks: vec![MirBlock {
                instrs: vec![],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.entry = 0;
        let bytes = crate::abc::encode_abc(&m).expect("encode");
        let l = crate::abc_verify::verify_abc_bytes(&bytes.to_flat(), &owner()).expect("admit");
        assert!(!l.executable(), "unit kind is a re-verifiable credential");
        let cancel = CancelFlag::new(false);
        // Correct-kind args still never dispatch: the KIND gate fires first.
        let (out, _) = execute_entry(&l, &ExecLimits::default(), &cancel, &[Value::I32(5)]);
        assert!(
            matches!(&out, ExecOutcome::Infra(msg) if msg.contains("unit kind")),
            "got {out:?}"
        );
    }

    /// F798-R12-02: a zero-param i32 unit — a payload that would satisfy
    /// every COMPLETE-module entry rule — is still not executable; the
    /// deciding axis is the KIND declaration, proven by the identical
    /// body declared as a complete module executing successfully.
    #[test]
    fn av_unit_kind_zero_param_credential_not_executable() {
        let build = |is_unit: bool| {
            let mut m = if is_unit {
                MirModule::unit(owner())
            } else {
                MirModule::new(owner())
            };
            let ti = m.intern_type(MirType::I32);
            let sig = m.intern_type(MirType::Fn(FnSig {
                params: vec![],
                result: ti,
            }));
            let c = m.intern_const(MirConst::I32(7));
            m.funcs.push(MirFunction {
                owner: owner(),
                name: "main".into(),
                sig,
                slots: vec![MirSlot {
                    kind: SlotKind::Local,
                    ty: ti,
                    name: Some("r".into()),
                }],
                blocks: vec![MirBlock {
                    instrs: vec![MirInstr::Const { dst: 0, value: c }],
                    term: Terminator::Return { value: 0 },
                }],
                entry: 0,
                source_snapshot: 0,
                spans: vec![],
                env: None,
            });
            m.entry = 0;
            let bytes = crate::abc::encode_abc(&m).expect("encode");
            crate::abc_verify::verify_abc_bytes(&bytes.to_flat(), &owner()).expect("admit")
        };
        let cancel = CancelFlag::new(false);
        let unit = build(true);
        assert!(!unit.executable());
        let (out, _) = execute(&unit, &ExecLimits::default(), &cancel);
        assert!(
            matches!(&out, ExecOutcome::Infra(msg) if msg.contains("unit kind")),
            "unit kind refused before dispatch: {out:?}"
        );
        // Positive control: the IDENTICAL body declared a complete module
        // is an executable closure (K14-04: a legal kind declaration is
        // judged by the complete-module rules — not rejected for the flip).
        let whole = build(false);
        assert!(whole.executable());
        let (out, _) = execute(&whole, &ExecLimits::default(), &cancel);
        assert!(
            matches!(
                out,
                ExecOutcome::Success {
                    value: crate::contract::Value::I32(7),
                    ..
                }
            ),
            "complete-module control executes: {out:?}"
        );
    }

    /// F798-R6-02: a Call on ANY import yields a RE-VERIFIABLE UNIT
    /// credential — the executor refuses it up front instead of running
    /// into "unresolved import" infra mid-dispatch.
    #[test]
    fn av_unit_with_import_call_is_not_executable() {
        let mut m = MirModule::new(owner());
        let ti = m.intern_type(MirType::I32);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let fi_t = m.intern_type(MirType::I32);
        let _ = fi_t;
        let imp_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        m.imports.push(MirImport {
            symbol: "hir.test.mark_a".to_string(),
            effect: Effect::Observable,
            sig: imp_sig,
            env: None,
        });
        m.capabilities = vec![crate::contract::TRACE_CAPABILITY.to_string()];
        m.funcs.push(MirFunction {
            owner: owner(),
            name: "main".into(),
            sig,
            slots: vec![MirSlot {
                kind: SlotKind::Local,
                ty: ti,
                name: Some("r".into()),
            }],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Call {
                    callee: CalleeRef::Import(0),
                    dst: 0,
                    args: vec![],
                }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.entry = 0;
        let bytes = crate::abc::encode_abc(&m).expect("encode");
        let l = crate::abc_verify::verify_abc_bytes(&bytes.to_flat(), &owner()).expect("admit");
        assert!(
            !l.executable(),
            "an import-calling module admits only as a unit"
        );
        let (out, _) = execute(&l, &ExecLimits::default(), &CancelFlag::new(false));
        assert!(
            matches!(&out, ExecOutcome::Infra(msg) if msg.contains("re-verifiable unit")),
            "credential gate fires before any dispatch: {out:?}"
        );
    }

    #[test]
    fn av_success_reports_real_peak_slot_bytes() {
        let m = loaded();
        let cancel = CancelFlag::new(false);
        let (out, trace) = execute(&m, &ExecLimits::default(), &cancel);
        assert!(matches!(out, ExecOutcome::Success { .. }), "got {out:?}");
        // One live local slot — the reported high-water must be its real
        // byte size, not the historic always-zero (F798-R3-04).
        assert_eq!(
            trace.peak_slot_bytes,
            1 * SLOT_CELL_BYTES as u64,
            "peak must cover the root frame's live slot"
        );
    }

    /// Fault injection into a live frame: stale generation and absent store
    /// handles must trap at the real call instruction before callee entry.
    #[test]
    fn av_stale_closure_identity_traps_before_callee() {
        let closure_owner = OwnerScope {
            schema: crate::contract::MIR_CLOSURES_SCHEMA.into(),
            module: "m".into(),
        };
        let mut m = MirModule::new_closures(closure_owner.clone());
        let ti = m.intern_type(MirType::I32);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let cl = m.intern_type(MirType::Closure(FnSig {
            params: vec![],
            result: ti,
        }));
        let n = m.intern_const(MirConst::I32(29));
        let slot = |ty| MirSlot {
            kind: SlotKind::Local,
            ty,
            name: None,
        };
        m.funcs.push(MirFunction {
            owner: closure_owner.clone(),
            name: "main".into(),
            sig,
            slots: vec![slot(cl), slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::CreateClosure {
                        dst: 0,
                        callee: CalleeRef::Func(1),
                        captures: vec![],
                    },
                    MirInstr::CallClosure {
                        dst: 1,
                        closure: 0,
                        args: vec![],
                    },
                    MirInstr::Drop { slot: 0 },
                ],
                term: Terminator::Return { value: 1 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.funcs.push(MirFunction {
            owner: closure_owner.clone(),
            name: "body".into(),
            sig,
            slots: vec![slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: n }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: Some(vec![]),
        });
        m.entry = 0;
        let limits = ExecLimits::default();
        let cancel = CancelFlag::new(false);
        for operation in ["call", "clone", "drop"] {
            let mut variant = m.clone();
            match operation {
                "clone" => {
                    variant.funcs[0].slots.push(slot(cl));
                    variant.funcs[0].blocks[0]
                        .instrs
                        .insert(1, MirInstr::Clone { dst: 2, src: 0 });
                    variant.funcs[0].blocks[0]
                        .instrs
                        .insert(2, MirInstr::Drop { slot: 2 });
                }
                "drop" => {
                    variant.funcs[0].blocks[0].instrs = vec![
                        MirInstr::CreateClosure {
                            dst: 0,
                            callee: CalleeRef::Func(1),
                            captures: vec![],
                        },
                        MirInstr::Drop { slot: 0 },
                        MirInstr::Const { dst: 1, value: n },
                    ];
                }
                _ => {}
            }
            let wire = crate::abc::encode_abc(&variant).unwrap();
            let loaded =
                crate::abc_verify::verify_abc_bytes(&wire.to_flat(), &closure_owner).unwrap();
            let (control, _) = execute(&loaded, &limits, &cancel);
            assert!(
                matches!(
                    control,
                    ExecOutcome::Success {
                        value: Value::I32(29),
                        ..
                    }
                ),
                "{operation}: {control:?}"
            );
            for fault in [
                "generation",
                "handle",
                "function",
                "signature",
                "foreign-store",
            ] {
                let mut st = LoopState::default();
                let view = MergedView(loaded.module());
                loop {
                    let out = dispatch(&view, &limits, &cancel, &[], &mut st, Some(1), false);
                    assert!(out.is_none(), "must pause before {operation}");
                    if matches!(
                        st.frames.last().and_then(|f| f.slots.first()),
                        Some(Value::Closure(_))
                    ) {
                        break;
                    }
                    assert!(st.steps < 100, "closure creation was not reached");
                }
                let mut foreign = LoopState::default();
                let foreign_reference = if fault == "foreign-store" {
                    loop {
                        let out =
                            dispatch(&view, &limits, &cancel, &[], &mut foreign, Some(1), false);
                        assert!(out.is_none(), "foreign execution must pause after creation");
                        if let Some(Value::Closure(reference)) =
                            foreign.frames.last().and_then(|f| f.slots.first())
                        {
                            break Some(*reference);
                        }
                        assert!(foreign.steps < 100);
                    }
                } else {
                    None
                };
                let Value::Closure(reference) = &mut st.frames.last_mut().unwrap().slots[0] else {
                    unreachable!()
                };
                let protected_handle = reference.env;
                match fault {
                    "generation" => reference.gen = reference.gen.wrapping_add(1),
                    "handle" => reference.env = reference.env.wrapping_add(1),
                    "function" => reference.func = 0,
                    "signature" => reference.sig = reference.sig.wrapping_add(1),
                    "foreign-store" => {
                        let other = foreign_reference.unwrap();
                        assert_ne!(
                            other.env, protected_handle,
                            "live stores need distinct handles"
                        );
                        *reference = other;
                    }
                    _ => unreachable!(),
                }
                let out = dispatch(&view, &limits, &cancel, &[], &mut st, None, false).unwrap();
                assert!(
                    matches!(
                        out,
                        ExecOutcome::Trap {
                            kind: TrapKind::InvalidHandle,
                            ..
                        }
                    ),
                    "{operation}: {out:?}"
                );
                assert_eq!(st.frames.len(), 1, "target callee was never entered");
                assert!(
                    st.closure_envs.contains_key(&protected_handle),
                    "{operation} must not release the protected environment"
                );
                cleanup_owned_frames(&mut st);
                cleanup_owned_frames(&mut foreign);
                assert!(
                    st.closure_envs.is_empty(),
                    "all-exit cleanup releases orphaned environments after frames unwind"
                );
            }
        }
    }

    #[test]
    fn av_env_budget_refusal_preserves_move_source() {
        let own = OwnerScope {
            schema: crate::contract::MIR_CLOSURES_SCHEMA.into(),
            module: "budget".into(),
        };
        let mut m = MirModule::new_closures(own.clone());
        let ti = m.intern_type(MirType::I32);
        let ts = m.intern_type(MirType::Str);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let cl = m.intern_type(MirType::Closure(FnSig {
            params: vec![],
            result: ti,
        }));
        let text = m.intern_const(MirConst::Str(Box::from(*b"owned")));
        let ret = m.intern_const(MirConst::I32(1));
        let slot = |ty| MirSlot {
            kind: SlotKind::Local,
            ty,
            name: None,
        };
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "main".into(),
            sig,
            slots: vec![slot(ts), slot(cl), slot(ti), slot(ts)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: text,
                    },
                    MirInstr::Const {
                        dst: 3,
                        value: text,
                    },
                    MirInstr::CreateClosure {
                        dst: 1,
                        callee: CalleeRef::Func(1),
                        captures: vec![
                            CaptureOperand {
                                kind: CaptureKind::Move,
                                src: 0,
                            },
                            CaptureOperand {
                                kind: CaptureKind::Clone,
                                src: 3,
                            },
                        ],
                    },
                    MirInstr::Drop { slot: 1 },
                    MirInstr::Const { dst: 2, value: ret },
                ],
                term: Terminator::Return { value: 2 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "body".into(),
            sig,
            slots: vec![slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: ret }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: Some(vec![ts, ts]),
        });
        m.entry = 0;
        let wire = crate::abc::encode_abc(&m).unwrap();
        let loaded = crate::abc_verify::verify_abc_bytes(&wire.to_flat(), &own).unwrap();
        let view = MergedView(loaded.module());
        let mut st = LoopState::default();
        let cancel = CancelFlag::new(false);
        let limits = ExecLimits::default();
        loop {
            let out = dispatch(&view, &limits, &cancel, &[], &mut st, Some(1), false);
            assert!(out.is_none(), "must pause before capture");
            if st.frames.last().map(|f| f.ip == 2).unwrap_or(false) {
                break;
            }
            assert!(st.steps < 100);
        }
        let Value::Str(original) = &st.frames.last().unwrap().slots[0] else {
            panic!("source must be initialized")
        };
        let id = original.rc.id;
        let allocs_before = st.arena.alloc_events();
        let mut visited = 0;
        let old = st.frames.last().unwrap().slots[0].deep_size(&mut visited);
        let zero = view.zero_of(0, ts).deep_size(&mut visited);
        let clone_bytes = st.frames.last().unwrap().slots[3].deep_size(&mut visited);
        let projected = st.slot_bytes.saturating_sub(old.saturating_sub(zero))
            + old
            + clone_bytes
            + closure_binding_bytes(2, 0);
        assert!(projected > st.slot_bytes);
        let mut limited = limits;
        limited.max_slot_bytes = projected - 1;
        let outcome = dispatch(&view, &limited, &cancel, &[], &mut st, None, false).unwrap();
        assert!(
            matches!(
                outcome,
                ExecOutcome::Resource {
                    kind: ResourceKind::SlotBytes,
                    ..
                }
            ),
            "{outcome:?}"
        );
        assert!(
            matches!(&st.frames.last().unwrap().slots[0], Value::Str(h) if h.rc.id == id && h.bytes() == b"owned"),
            "budget refusal must preserve the uncommitted source"
        );
        assert_eq!(
            st.arena.alloc_events(),
            allocs_before,
            "budget failure must precede clone allocation"
        );
        assert!(
            matches!(&st.frames.last().unwrap().slots[3], Value::Str(h) if h.bytes() == b"owned")
        );
        assert!(
            st.closure_envs.is_empty(),
            "failure must not publish an environment"
        );
        cleanup_owned_frames(&mut st);
        limited.max_slot_bytes = projected;
        let (control, trace) = execute(&loaded, &limited, &cancel);
        assert!(
            matches!(
                control,
                ExecOutcome::Success {
                    value: Value::I32(1),
                    ..
                }
            ),
            "the exact boundary must remain admissible: {control:?}"
        );
        assert_eq!(trace.arena.unwrap().live(), 0);
    }

    #[test]
    fn av_borrow_rejects_expired_frame_and_slot_generation() {
        let own = OwnerScope {
            schema: crate::contract::MIR_CLOSURES_SCHEMA.into(),
            module: "borrow".into(),
        };
        let mut m = MirModule::new_closures(own.clone());
        let ti = m.intern_type(MirType::I32);
        let ts = m.intern_type(MirType::Str);
        let tv = m.intern_type(MirType::StrView);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let cl = m.intern_type(MirType::Closure(FnSig {
            params: vec![],
            result: ti,
        }));
        let text = m.intern_const(MirConst::Str(Box::from(*b"owned")));
        let slot = |ty| MirSlot {
            kind: SlotKind::Local,
            ty,
            name: None,
        };
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "main".into(),
            sig,
            slots: vec![slot(ts), slot(cl), slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: text,
                    },
                    MirInstr::CreateClosure {
                        dst: 1,
                        callee: CalleeRef::Func(1),
                        captures: vec![CaptureOperand {
                            kind: CaptureKind::Borrow,
                            src: 0,
                        }],
                    },
                    MirInstr::CallClosure {
                        dst: 2,
                        closure: 1,
                        args: vec![],
                    },
                    MirInstr::Drop { slot: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "body".into(),
            sig,
            slots: vec![slot(tv), slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::EnvGet { dst: 0, field: 0 },
                    MirInstr::StrLen { dst: 1, view: 0 },
                ],
                term: Terminator::Return { value: 1 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: Some(vec![tv]),
        });
        m.entry = 0;
        let wire = crate::abc::encode_abc(&m).unwrap();
        let loaded = crate::abc_verify::verify_abc_bytes(&wire.to_flat(), &own).unwrap();
        let limits = ExecLimits::default();
        let cancel = CancelFlag::new(false);
        let (control, trace) = execute(&loaded, &limits, &cancel);
        assert!(
            matches!(
                control,
                ExecOutcome::Success {
                    value: Value::I32(5),
                    ..
                }
            ),
            "{control:?}"
        );
        assert_eq!(trace.arena.unwrap().live(), 0);
        for stale_frame in [true, false] {
            let mut st = LoopState::default();
            let view = MergedView(loaded.module());
            loop {
                let out = dispatch(&view, &limits, &cancel, &[], &mut st, Some(1), false);
                assert!(out.is_none(), "must pause before the closure call");
                if matches!(
                    st.frames.last().and_then(|f| f.slots.get(1)),
                    Some(Value::Closure(_))
                ) {
                    break;
                }
                assert!(st.steps < 100);
            }
            let frame = st.frames.last_mut().unwrap();
            if stale_frame {
                frame.seq = frame.seq.wrapping_add(1);
            } else {
                frame.gens[0] = frame.gens[0].wrapping_add(1);
            }
            let out = dispatch(&view, &limits, &cancel, &[], &mut st, None, false).unwrap();
            assert!(
                matches!(
                    out,
                    ExecOutcome::Trap {
                        kind: TrapKind::InvalidHandle,
                        ..
                    }
                ),
                "{out:?}"
            );
            assert_eq!(
                st.frames.len(),
                1,
                "invalid borrow must not enter the target callee"
            );
            cleanup_owned_frames(&mut st);
            assert!(
                st.closure_envs.is_empty(),
                "owned closure environment is released"
            );
            assert_eq!(st.arena.live(), 0);
        }
    }

    #[test]
    fn av_nested_env_budget_refusal_preserves_parent_field() {
        let own = OwnerScope {
            schema: crate::contract::MIR_CLOSURES_SCHEMA.into(),
            module: "nested-budget".into(),
        };
        let mut m = MirModule::new_closures(own.clone());
        let ti = m.intern_type(MirType::I32);
        let ts = m.intern_type(MirType::Str);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        let cl = m.intern_type(MirType::Closure(FnSig {
            params: vec![],
            result: ti,
        }));
        let text = m.intern_const(MirConst::Str(Box::from(*b"owned")));
        let ret = m.intern_const(MirConst::I32(1));
        let slot = |ty| MirSlot {
            kind: SlotKind::Local,
            ty,
            name: None,
        };
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "main".into(),
            sig,
            slots: vec![slot(ts), slot(cl), slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: text,
                    },
                    MirInstr::CreateClosure {
                        dst: 1,
                        callee: CalleeRef::Func(1),
                        captures: vec![CaptureOperand {
                            kind: CaptureKind::Move,
                            src: 0,
                        }],
                    },
                    MirInstr::CallClosure {
                        dst: 2,
                        closure: 1,
                        args: vec![],
                    },
                    MirInstr::Drop { slot: 1 },
                ],
                term: Terminator::Return { value: 2 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "parent".into(),
            sig,
            slots: vec![slot(cl), slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::CreateClosure {
                        dst: 0,
                        callee: CalleeRef::Func(2),
                        captures: vec![CaptureOperand {
                            kind: CaptureKind::MoveFromEnv,
                            src: 0,
                        }],
                    },
                    MirInstr::Drop { slot: 0 },
                    MirInstr::Const { dst: 1, value: ret },
                ],
                term: Terminator::Return { value: 1 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: Some(vec![ts]),
        });
        m.funcs.push(MirFunction {
            owner: own.clone(),
            name: "child".into(),
            sig,
            slots: vec![slot(ti)],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: ret }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: Some(vec![ts]),
        });
        m.entry = 0;
        let wire = crate::abc::encode_abc(&m).unwrap();
        let loaded = crate::abc_verify::verify_abc_bytes(&wire.to_flat(), &own).unwrap();
        let view = MergedView(loaded.module());
        let mut st = LoopState::default();
        let cancel = CancelFlag::new(false);
        let limits = ExecLimits::default();
        loop {
            let out = dispatch(&view, &limits, &cancel, &[], &mut st, Some(1), false);
            assert!(out.is_none(), "must pause in parent before nested capture");
            if st
                .frames
                .last()
                .map(|f| f.func == 1 && f.ip == 0)
                .unwrap_or(false)
            {
                break;
            }
            assert!(st.steps < 200);
        }
        let handle = st.frames.last().unwrap().closure_env.unwrap();
        let field_bytes = {
            let env = st.closure_envs.get(&handle).unwrap().env.borrow();
            let field = env.field(0).unwrap();
            assert!(matches!(field, Value::Str(h) if h.bytes() == b"owned"));
            let mut visited = 0;
            field.deep_size(&mut visited)
        };
        let projected = st
            .slot_bytes
            .saturating_sub(field_bytes.saturating_sub(std::mem::size_of::<Value>()))
            + field_bytes
            + closure_binding_bytes(1, 0);
        let mut limited = limits;
        limited.max_slot_bytes = projected - 1;
        let outcome = dispatch(&view, &limited, &cancel, &[], &mut st, None, false).unwrap();
        assert!(
            matches!(
                outcome,
                ExecOutcome::Resource {
                    kind: ResourceKind::SlotBytes,
                    ..
                }
            ),
            "{outcome:?}"
        );
        assert!(
            matches!(st.closure_envs.get(&handle).unwrap().env.borrow().field(0), Some(Value::Str(h)) if h.bytes() == b"owned"),
            "parent field must remain owned on pre-commit refusal"
        );
        assert_eq!(
            st.closure_envs.len(),
            1,
            "no child environment is published"
        );
        cleanup_owned_frames(&mut st);
        assert_eq!(st.arena.live(), 0);
        limited.max_slot_bytes = projected;
        let (control, trace) = execute(&loaded, &limited, &cancel);
        assert!(
            matches!(
                control,
                ExecOutcome::Success {
                    value: Value::I32(1),
                    ..
                }
            ),
            "{control:?}"
        );
        assert_eq!(trace.arena.unwrap().live(), 0);
    }

    #[test]
    fn av_orphaned_env_cleanup_releases_in_reverse_order() {
        let mut st = LoopState::default();
        let arena = st.arena.clone();
        let first = reserve_closure_handle().unwrap();
        let second = reserve_closure_handle().unwrap();
        st.closure_envs.insert(
            first,
            ClosureEntry {
                env: std::rc::Rc::new(std::cell::RefCell::new(
                    crate::closures::ClosureEnv::from_fields(vec![
                        Value::Str(arena.alloc(b"a")),
                        Value::Str(arena.alloc(b"b")),
                    ]),
                )),
                func: 1,
                sig: 0,
                borrows: Vec::new(),
            },
        );
        st.closure_envs.insert(
            second,
            ClosureEntry {
                env: std::rc::Rc::new(std::cell::RefCell::new(
                    crate::closures::ClosureEnv::from_fields(vec![Value::Str(arena.alloc(b"c"))]),
                )),
                func: 1,
                sig: 0,
                borrows: Vec::new(),
            },
        );
        assert_eq!(arena.live(), 3);
        cleanup_owned_frames(&mut st);
        assert!(st.closure_envs.is_empty());
        assert_eq!(arena.live(), 0);
        assert_eq!(
            arena.free_events().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![2, 1, 0]
        );
    }

    /// D-981-GLOBAL-CLONE-GAP closure（PLAN-981）执行腿：视图→拥有 CLONE
    /// 是**深拷贝**——被调方克隆借用 record 后改写自己那份的 Str 字段，
    /// 调用方的原件 Str 长度不受影响（浅别名/共享会让长度变成克隆值）。
    #[test]
    fn av_clone_view_to_owned_deep_copies_resource_record() {
        let owned_owner = || OwnerScope {
            schema: crate::contract::MIR_OWNED_SCHEMA.to_string(),
            module: "m".to_string(),
        };
        let mut m = MirModule::new(owned_owner());
        m.profile = crate::contract::AV_OWNED_PROFILE.to_string();
        let ti = m.intern_type(MirType::I32);
        let tstr = m.intern_type(MirType::Str);
        let tview = m.intern_type(MirType::StrView);
        let rec_ref = RecordTypeRef {
            owner_module: "m".to_string(),
            name: "Img".to_string(),
            fields: vec![MirFieldDef {
                name: "s".to_string(),
                ty: tstr,
            }],
        };
        let rec_ti = m.intern_type(MirType::Record(rec_ref.clone()));
        let view_ti = m.intern_type(MirType::RecordView(rec_ref));
        // mutate(p: RecordView<Img>) -> i32: CLONE the view, then rewrite
        // the CLONE's Str field to a 12-char buffer.
        let takes_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![view_ti],
            result: ti,
        }));
        let c_zero = m.intern_const(MirConst::I32(0));
        let c_zzz = m.intern_const(MirConst::Str(b"zzzzzzzzzzzz".to_vec().into()));
        let c_abcd = m.intern_const(MirConst::Str(b"abcd".to_vec().into()));
        m.funcs.push(MirFunction {
            owner: owned_owner(),
            name: "mutate".into(),
            sig: takes_sig,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Param,
                    ty: view_ti,
                    name: Some("p".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: rec_ti,
                    name: Some("clone".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: tstr,
                    name: Some("zz".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: ti,
                    name: Some("r".into()),
                },
            ],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Clone { dst: 1, src: 0 },
                    MirInstr::Const {
                        dst: 2,
                        value: c_zzz,
                    },
                    MirInstr::FieldSet {
                        root: 1,
                        path: vec![0],
                        value: 2,
                    },
                    MirInstr::Const {
                        dst: 3,
                        value: c_zero,
                    },
                ],
                term: Terminator::Return { value: 3 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        let mutate_idx = (m.funcs.len() - 1) as u32;
        // main() -> i32: build an owned Img over a 4-char Str, pass it to
        // mutate (view param), then read the ORIGINAL's Str length.
        let main_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        m.funcs.push(MirFunction {
            owner: owned_owner(),
            name: "main".into(),
            sig: main_sig,
            slots: vec![
                MirSlot {
                    kind: SlotKind::Local,
                    ty: tstr,
                    name: Some("s".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: rec_ti,
                    name: Some("rec".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: ti,
                    name: Some("out".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: tview,
                    name: Some("back".into()),
                },
                MirSlot {
                    kind: SlotKind::Local,
                    ty: ti,
                    name: Some("len".into()),
                },
            ],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const {
                        dst: 0,
                        value: c_abcd,
                    },
                    MirInstr::Aggregate {
                        dst: 1,
                        record_ty: rec_ti,
                        operands: vec![0],
                    },
                    MirInstr::Call {
                        callee: CalleeRef::Func(mutate_idx),
                        dst: 2,
                        args: vec![1],
                    },
                    MirInstr::FieldGet {
                        dst: 3,
                        base: 1,
                        path: vec![0],
                    },
                    MirInstr::StrLen { dst: 4, view: 3 },
                ],
                term: Terminator::Return { value: 4 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.entry = mutate_idx + 1;
        let bytes = crate::abc::encode_abc(&m).expect("encode");
        let l =
            crate::abc_verify::verify_abc_bytes(&bytes.to_flat(), &owned_owner()).expect("admit");
        let cancel = CancelFlag::new(false);
        let (out, _) = execute(&l, &ExecLimits::default(), &cancel);
        match out {
            ExecOutcome::Success {
                value: Value::I32(n),
                ..
            } => {
                assert_eq!(
                    n, 4,
                    "the original's Str length survives the clone's rewrite"
                );
            }
            other => panic!("deep-copy clone execution failed: {other:?}"),
        }
    }
}

fn console_output_limit(message: &str) -> ExecOutcome {
    ExecOutcome::Resource {
        kind: ResourceKind::ConsoleOutput,
        message: message.into(),
    }
}

/// PLAN-1150: `shell_run`'s captured streams are console output. They go
/// through the same provider and the same budgets as a `print` line — the
/// per-call and per-run byte caps, fuel, cancel and the wall clock — one
/// call per chunk, without adding a line break.
fn write_console_output(
    provider: &mut dyn crate::host::ConsoleHost,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
    stream: crate::host::Stream,
    bytes: &[u8],
) -> Result<(), ExecOutcome> {
    let chunk_cap = limits.max_console_call_bytes.max(1);
    for chunk in bytes.chunks(chunk_cap) {
        let len = chunk.len();
        let total = st
            .output_bytes
            .checked_add(len)
            .ok_or_else(|| console_output_limit("run length overflow"))?;
        if total > limits.max_console_run_bytes {
            return Err(console_output_limit(
                "console output byte budget exceeded",
            ));
        }
        let peak = st
            .slot_bytes
            .checked_add(len.saturating_mul(2))
            .ok_or_else(|| console_output_limit("output memory overflow"))?;
        if peak > limits.max_slot_bytes {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::SlotBytes,
                message: "console staging + retained output exceeds memory budget".into(),
            });
        }
        let steps = st
            .steps
            .checked_add(len as u64)
            .ok_or_else(|| console_output_limit("fuel overflow"))?;
        if steps > limits.max_steps {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::InstrSteps,
                message: "console byte work exceeds fuel".into(),
            });
        }
        st.steps = steps;
        if CancelCheck::poll(cancel) {
            return Err(ExecOutcome::Cancelled);
        }
        if started.elapsed() > limits.wall {
            return Err(ExecOutcome::Resource {
                kind: ResourceKind::ExecutionWall,
                message: "console preparation exceeded wall budget".into(),
            });
        }
        st.trace.peak_slot_bytes = st.trace.peak_slot_bytes.max(peak as u64);
        let result = {
            let _scope = crate::host::ProviderScope::enter()
                .ok_or_else(|| ExecOutcome::Infra("host.reentry".into()))?;
            provider.write(stream, chunk, cancel)
        };
        result.map_err(|e| match e {
            crate::host::HostError::Resource => {
                console_output_limit("provider output resource failure")
            }
            crate::host::HostError::Cancelled => ExecOutcome::Cancelled,
            crate::host::HostError::Io(message) => {
                ExecOutcome::Infra(format!("host.io: {message}"))
            }
        })?;
        st.output_bytes = total;
        st.slot_bytes += len;
    }
    Ok(())
}
/// Borrow/projection happens before formatting; never clone an unbounded text root.
/// PLAN-967 F0: materialize the borrowed bytes of a ViewText lane from
/// the guest slot — an owned `Str` root or a `StrView` (static or
/// share-rooted). The borrow ends when the foreign call returns; the
/// callee never receives anything it may retain (noescape contract).
enum ForeignView<'a> {
    /// Bytes lent directly by the guest slot (owned Str root / static view).
    Bytes(&'a [u8]),
    /// A share-rooted view: keep the resolved handle (an Rc share) alive
    /// across the call; it releases after the dispatch returns.
    Handle(crate::contract::StrHandle, std::ops::Range<usize>),
}

impl ForeignView<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            ForeignView::Bytes(bytes) => bytes,
            ForeignView::Handle(handle, range) => &handle.bytes()[range.clone()],
        }
    }
}

/// PLAN-117（B-05 S1b）：dyn 容器→typed 槽的**物化**——DYN_TAKE 的类型相等
/// 之外，允许 `List(Dyn)` 逐元素物化到 `List(elem)`（每个元素自身的描述符
/// 必须与目标 elem 相容；不可物化 = None → 调用侧维持既有 trap）。纯 share
/// 语义：不改动源 Dyn 值，新铸目标容器。
/// A packed record taken as an object: one entry per declared field, keyed by
/// the descriptor's field names. Only the object target applies - any other
/// mismatch keeps the ordinary type trap.
/// PLAN-1190 (W2 041 dock-layout): a dynamic object's entries are
/// self-contained boxes, so a borrowed text view has to be materialized as an
/// owned `Str` before packing. A helper's `str` parameters (and lists/records
/// built from them) otherwise fail the shape check — `StrView` is not
/// `DynType::Str` — and the checked conversion reports a dyn-type trap even
/// though the value is a perfectly readable text.
fn own_text_deep(value: Value) -> Value {
    match value {
        Value::StrView(view) => {
            let bytes: Option<Vec<u8>> = match &view.src {
                crate::contract::StrViewSrc::Static { buf } => {
                    crate::owned_text::view_bytes(buf, &view).ok().map(<[u8]>::to_vec)
                }
                crate::contract::StrViewSrc::Share(_) => crate::place::resolve_share_view(&view)
                    .and_then(|resolved| {
                        crate::owned_text::view_bytes(resolved.handle.bytes(), &view)
                            .ok()
                            .map(<[u8]>::to_vec)
                    }),
            };
            Value::Str(crate::contract::StrHandle::detached(
                bytes.unwrap_or_default().into_boxed_slice(),
            ))
        }
        Value::List(handle) => {
            let elems: Option<Vec<Value>> = match handle.rc.try_borrow() {
                Ok(buf) => Some(buf.elems.iter().cloned().map(own_text_deep).collect()),
                Err(_) => None,
            };
            match elems {
                Some(elems) => Value::List(crate::contract::ListHandle::detached(elems)),
                // A list under an active borrow keeps its identity; text views
                // inside it are already materialized by the producing slot copy.
                None => Value::List(handle),
            }
        }
        Value::Record(record) => Value::Record(std::rc::Rc::new(crate::contract::RecordValue {
            ty: record.ty,
            fields: record.fields.iter().cloned().map(own_text_deep).collect(),
        })),
        other => other,
    }
}

fn record_as_object(
    value: &Value,
    descriptor: &crate::dynamic::DynType,
    want: &crate::dynamic::DynType,
) -> Option<Value> {
    if !matches!(want, crate::dynamic::DynType::Object) {
        return None;
    }
    let crate::dynamic::DynType::Record { fields, .. } = descriptor else {
        return None;
    };
    let Value::Record(record) = value else {
        return None;
    };
    if fields.len() != record.fields.len() {
        return None;
    }
    let entries = fields
        .iter()
        .zip(&record.fields)
        .map(|(field, value)| {
            // Object entries hold boxed values, as every object literal does.
            // Reify sub-descriptors containing `Handle` so each entry carries a
            // self-contained descriptor (Design 69 r2). A borrowed text view is
            // materialized first (PLAN-1190 041: helper `str` parameters).
            let field_ty = field.ty.reify_subtype(descriptor);
            crate::dynamic::DynValue::pack(own_text_deep(value.clone()), field_ty)
                .ok()
                .map(|packed| {
                    (
                        ObjectKey::Text(crate::contract::StrHandle::detached(
                            field.name.as_bytes().to_vec().into(),
                        )),
                        Value::Dyn(std::rc::Rc::new(packed)),
                    )
                })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Value::Object(std::rc::Rc::new(std::cell::RefCell::new(
        ObjectData { entries },
    ))))
}

fn dyn_materialize_to<V: ModuleView>(
    v: &V,
    func_idx: u32,
    value: &Value,
    want: &crate::dynamic::DynType,
    st: &mut LoopState,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    started: Instant,
) -> Result<Option<Value>, ExecOutcome> {
    match (value, want) {
        (Value::Dyn(d), want) => {
            dyn_materialize_to(v, func_idx, d.as_value(), want, st, limits, cancel, started)
        }
        (Value::List(h), crate::dynamic::DynType::List(elem)) => {
            let elems = {
                let Ok(buf) = h.rc.try_borrow() else {
                    return Ok(None);
                };
                buf.elems.clone()
            };
            let mut out = Vec::with_capacity(elems.len());
            for e in &elems {
                let Some(item) =
                    dyn_materialize_to(v, func_idx, e, elem, st, limits, cancel, started)?
                else {
                    return Ok(None);
                };
                out.push(item);
            }
            Ok(Some(Value::List(crate::contract::ListHandle::detached(out))))
        }
        (
            Value::Object(obj),
            crate::dynamic::DynType::Record {
                owner,
                name,
                fields,
            },
        ) => {
            let Some(ty_idx) = v.find_record_type(func_idx, owner, name) else {
                return Ok(None);
            };
            let entries = {
                let Ok(data) = obj.try_borrow() else {
                    return Ok(None);
                };
                data.entries.clone()
            };
            let mut out_fields = Vec::with_capacity(fields.len());
            for field in fields {
                let Some(raw) = entries.iter().rev().find_map(|(k, val)| match k {
                    crate::contract::ObjectKey::Text(h) if h.bytes() == field.name.as_bytes() => {
                        Some(val)
                    }
                    _ => None,
                }) else {
                    return Ok(None);
                };
                let Some(field_val) =
                    dyn_materialize_to(v, func_idx, raw, &field.ty, st, limits, cancel, started)?
                else {
                    return Ok(None);
                };
                out_fields.push(field_val);
            }
            Ok(Some(Value::Record(std::rc::Rc::new(
                crate::contract::RecordValue {
                    ty: ty_idx,
                    fields: out_fields,
                },
            ))))
        }
        (Value::Record(r), crate::dynamic::DynType::Object) => {
            let rec_ty = match resolve_dyn_type(v, func_idx, r.ty, st, limits, cancel, started) {
                DynTypeResolve::Ready(t) => t,
                DynTypeResolve::Stopped(out) => return Err(out),
                DynTypeResolve::OutsideClosure => return Ok(None),
            };
            Ok(record_as_object(value, &rec_ty, want))
        }
        (Value::Record(r), crate::dynamic::DynType::Dyn) => {
            let rec_ty = match resolve_dyn_type(v, func_idx, r.ty, st, limits, cancel, started) {
                DynTypeResolve::Ready(t) => t,
                DynTypeResolve::Stopped(out) => return Err(out),
                DynTypeResolve::OutsideClosure => return Ok(None),
            };
            let Some(obj) = record_as_object(value, &rec_ty, &crate::dynamic::DynType::Object)
            else {
                return Ok(None);
            };
            Ok(
                crate::dynamic::DynValue::pack(obj, crate::dynamic::DynType::Object)
                    .ok()
                    .map(|d| Value::Dyn(std::rc::Rc::new(d))),
            )
        }
        (Value::Object(_), crate::dynamic::DynType::Object) => Ok(Some(value.clone())),
        // A row's bare object meets an opaque dynamic element (a nested
        // `children` list handed to a `List` parameter): box it as an
        // object, the form every dynamic-list element otherwise takes.
        (value @ Value::Object(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::Object)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::Str(_), crate::dynamic::DynType::Str) => Ok(Some(value.clone())),
        // PLAN-1190 (W2 041): a borrowed text element taken as dynamic text
        // materializes an owned copy (the box owns its bytes).
        (Value::StrView(_), crate::dynamic::DynType::Str) => Ok(Some(own_text_deep(value.clone()))),
        // PLAN-1190 (W2 041 dock-layout): a concrete `List<Str>`/`List<int>`
        // taken as a `List` (dynamic elements) boxes each element — the
        // direction `check_shape` needs for `panels: [panel_id]` handed to an
        // untyped list cell. Scalars and text only; records keep their
        // descriptor-carrying paths above.
        (Value::Str(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::Str)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::Bool(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::Bool)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::I32(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::I32)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::I64(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::I64)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::F32(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::F32)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::F64(_), crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(value.clone(), crate::dynamic::DynType::F64)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::Nil, crate::dynamic::DynType::Dyn) => Ok(
            crate::dynamic::DynValue::pack(Value::Nil, crate::dynamic::DynType::Nil)
                .ok()
                .map(|d| Value::Dyn(std::rc::Rc::new(d))),
        ),
        (Value::I32(_), crate::dynamic::DynType::I32) => Ok(Some(value.clone())),
        (Value::I64(_), crate::dynamic::DynType::I64) => Ok(Some(value.clone())),
        (Value::U64(_), crate::dynamic::DynType::U64) => Ok(Some(value.clone())),
        (Value::F32(_), crate::dynamic::DynType::F32) => Ok(Some(value.clone())),
        (Value::F64(_), crate::dynamic::DynType::F64) => Ok(Some(value.clone())),
        (Value::Bool(_), crate::dynamic::DynType::Bool) => Ok(Some(value.clone())),
        (Value::Char(_), crate::dynamic::DynType::Char) => Ok(Some(value.clone())),
        (Value::Nil, crate::dynamic::DynType::Nil) => Ok(Some(Value::Nil)),
        // A dynamic number taken as a wider numeric type widens (a row's
        // integer handed to a float parameter). Lossless directions only:
        // narrowing keeps the type trap.
        (Value::I32(value), crate::dynamic::DynType::F32) => Ok(Some(Value::F32(*value as f32))),
        (Value::I32(value), crate::dynamic::DynType::F64) => Ok(Some(Value::F64(*value as f64))),
        (Value::F32(value), crate::dynamic::DynType::F64) => Ok(Some(Value::F64(*value as f64))),
        (Value::F64(value), crate::dynamic::DynType::F32) => Ok(Some(Value::F32(*value as f32))),
        (Value::I64(value), crate::dynamic::DynType::I32) => {
            Ok(i32::try_from(*value).ok().map(Value::I32))
        }
        (Value::I64(value), crate::dynamic::DynType::F64) => Ok(Some(Value::F64(*value as f64))),
        _ => Ok(None),
    }
}

fn foreign_view(input: &Value) -> Result<ForeignView<'_>, ExecOutcome> {
    fn project(bytes: &[u8], start: i32, end: i32) -> Result<std::ops::Range<usize>, ExecOutcome> {
        let (s, e) = crate::owned_text::scalar_range_to_bytes(bytes, start, end)
            .map_err(|_| ExecOutcome::Infra("foreign.lane: invalid text range".into()))?;
        Ok(s..e)
    }
    match input {
        Value::Str(handle) => Ok(ForeignView::Bytes(handle.bytes())),
        Value::StrView(view) => match &view.src {
            crate::contract::StrViewSrc::Static { buf } => Ok(ForeignView::Bytes(
                &buf[project(buf, view.start as i32, view.end as i32)?],
            )),
            crate::contract::StrViewSrc::Share(_) => {
                let resolved = crate::place::resolve_share_view(view)
                    .ok_or_else(|| ExecOutcome::Infra("foreign.lane: stale text view".into()))?;
                let handle = resolved.handle;
                let range = project(handle.bytes(), view.start as i32, view.end as i32)?;
                Ok(ForeignView::Handle(handle, range))
            }
        },
        other => Err(ExecOutcome::Infra(format!(
            "foreign.lane: wrong runtime argument {} for a ViewText lane",
            other.type_name()
        ))),
    }
}

/// PLAN-1026 G-2: display formatting for the f64 console lane — Plan 403
/// parity with the old stack's `fmt_f64` (NaN/Infinity spellings, whole
/// numbers within 1e-9 render as integers, else Rust Display).
fn fmt_console_f64(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let rounded = f.round();
    if (f - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
        return format!("{}", rounded as i64);
    }
    format!("{f}")
}

fn with_console_input<T>(
    input: &Value,
    f: impl FnOnce(&[u8]) -> Result<T, ExecOutcome>,
) -> Result<T, ExecOutcome> {
    match input {
        Value::I32(n) => {
            let mut buf = [0u8; 11];
            let mut cursor = buf.len();
            let mut v = n.unsigned_abs();
            loop {
                cursor -= 1;
                buf[cursor] = b'0' + (v % 10) as u8;
                v /= 10;
                if v == 0 {
                    break;
                }
            }
            if *n < 0 {
                cursor -= 1;
                buf[cursor] = b'-';
            }
            f(&buf[cursor..])
        }
        Value::Bool(v) => f(if *v { b"true" } else { b"false" }),
        // PLAN-1026 G-2: the general Auto float console lanes (Plan 403
        // formatting parity from the old stack — NaN/Infinity spellings,
        // whole numbers render without a decimal part, otherwise Rust's
        // shortest-round-trip Display).
        Value::F64(v) => {
            let text = fmt_console_f64(*v);
            f(text.as_bytes())
        }
        Value::F32(v) => {
            let text = if v.is_nan() {
                "NaN".to_string()
            } else if v.is_infinite() {
                if *v > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
            } else {
                let rounded = v.round();
                if (*v - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
                    format!("{}", rounded as i64)
                } else {
                    format!("{v}")
                }
            };
            f(text.as_bytes())
        }
        Value::Char(c) => {
            let mut buf = [0u8; 4];
            f(c.encode_utf8(&mut buf).as_bytes())
        }
        Value::StrView(view) => {
            let project = |bytes: &[u8]| -> Result<T, ExecOutcome> {
                let (s, e) = crate::owned_text::scalar_range_to_bytes(
                    bytes,
                    view.start as i32,
                    view.end as i32,
                )
                .map_err(|_| ExecOutcome::Infra("host.signature: invalid text range".into()))?;
                f(&bytes[s..e])
            };
            match &view.src {
                crate::contract::StrViewSrc::Static { buf } => project(buf),
                crate::contract::StrViewSrc::Share(_) => {
                    let resolved = crate::place::resolve_share_view(view).ok_or_else(|| {
                        ExecOutcome::Infra("host.signature: stale text view".into())
                    })?;
                    project(resolved.handle.bytes())
                }
            }
        }
        _ => Err(ExecOutcome::Infra(
            "host.signature: wrong runtime argument".into(),
        )),
    }
}
