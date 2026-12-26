//! PLAN-1309 (`FFI-3A`): General Foreign Callback Trampoline Pool &
//! Generation-Guarded Lease Registry (`AV` Host).
//!
//! Replaces the single `thread_local! SYNC_CALLBACK` `(i32, i32) -> i32` slot
//! for `ResKind::GeneralCallback(CallbackSig)` while keeping legacy
//! `ResKind::Callback` 100% intact.

use crate::av::{CancelFlag, ExecLimits};
use crate::contract::{ClosureRefV, ExecOutcome, Value};
use crate::mir::MirModule;
use ace_foreign_contract::resource::{CallbackMode, CallbackSig, CallbackVal};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::ThreadId;

pub const POOL_SIZE: usize = 64;
pub const UD_TRAMP_SLOTS: usize = 12;
const UD_TRAMP_BASE: u32 = 0x1000;
const MAX_CB_VIEW_BYTES: usize = 16 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Win64RawArgs {
    pub gp: [u64; 4],
    pub xmm: [u64; 4],
    pub stack: *const u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Win64RawRet {
    pub gp: u64,
    pub xmm: u64,
}

/// Decoded cross-thread-safe foreign argument fed to the AV closure runner.
#[derive(Clone, Debug)]
pub enum BridgedArg {
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Char(u32),
    ViewText(Vec<u8>),
    ViewBytes(Vec<u8>),
    RawPtr(i64),
}

/// Cross-thread-safe captured value extracted from an AV `ClosureEnv`.
#[derive(Clone, Debug)]
pub enum SendVal {
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Char(char),
    Str(String),
    Bytes(Vec<u8>),
}

/// Self-contained closure snapshot for `CallbackMode::Storable` execution on
/// worker OS threads.
#[derive(Clone)]
pub struct SendClosureSnapshot {
    pub module: Arc<MirModule>,
    pub func: u32,
    pub env_fields: Vec<SendVal>,
    pub limits: ExecLimits,
    pub cancel: Arc<CancelFlag>,
}

/// Dispatch decision emitted by the registry before releasing its lock.
pub type LiveCallbackFn =
    fn(*mut (), ClosureRefV, &CallbackSig, &[BridgedArg]) -> Result<Win64RawRet, (String, String)>;

pub type SnapshotCallbackFn =
    fn(&SendClosureSnapshot, &CallbackSig, &[BridgedArg]) -> Result<Win64RawRet, (String, String)>;

#[derive(Clone, Copy)]
struct LiveAvHook {
    ctx: *mut (),
    call: LiveCallbackFn,
}

thread_local! {
    static LIVE_HOOK_STACK: RefCell<Vec<LiveAvHook>> = const { RefCell::new(Vec::new()) };
}

static SNAPSHOT_RUNNER: OnceLock<SnapshotCallbackFn> = OnceLock::new();

pub fn register_snapshot_runner(runner: SnapshotCallbackFn) {
    let _ = SNAPSHOT_RUNNER.set(runner);
}

pub struct LiveAvHookGuard;

impl LiveAvHookGuard {
    pub fn push(ctx: *mut (), call: LiveCallbackFn) -> Self {
        LIVE_HOOK_STACK.with(|s| s.borrow_mut().push(LiveAvHook { ctx, call }));
        Self
    }
}

impl Drop for LiveAvHookGuard {
    fn drop(&mut self) {
        LIVE_HOOK_STACK.with(|s| {
            let _ = s.borrow_mut().pop();
        });
    }
}

#[derive(Clone)]
struct LeaseSlot {
    generation: u32,
    active: bool,
    session_id: u64,
    session_gen: u64,
    sig: CallbackSig,
    owner_thread: ThreadId,
    closure_ref: ClosureRefV,
    send_snapshot: Option<Arc<SendClosureSnapshot>>,
    pool_idx: Option<usize>,
    in_flight: usize,
}

struct SessionMeta {
    current_gen: u64,
    rejected_calls: u64,
    last_rejection: Option<(String, String)>,
    last_lease_token: Option<u64>,
}

struct RegistryState {
    slots: Vec<LeaseSlot>,
    pool_tokens: [u64; POOL_SIZE],
    pool_sessions: [u64; POOL_SIZE],
    pool_in_flight: [usize; POOL_SIZE],
    sessions: BTreeMap<u64, SessionMeta>,
}

impl RegistryState {
    fn new() -> Self {
        Self {
            slots: Vec::new(),
            pool_tokens: [0; POOL_SIZE],
            pool_sessions: [0; POOL_SIZE],
            pool_in_flight: [0; POOL_SIZE],
            sessions: BTreeMap::new(),
        }
    }
}

/// PLAN-1480: Explicit per-session callback lease accounting, kept strictly
/// separate from process-resident provider code images (`pin_background`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CallbackLeaseAccounting {
    pub active_leases: usize,
    pub active_pool_slots: usize,
    pub in_flight_calls: usize,
    pub live_snapshots: usize,
}

static REGISTRY: OnceLock<Mutex<RegistryState>> = OnceLock::new();
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

fn registry() -> &'static Mutex<RegistryState> {
    REGISTRY.get_or_init(|| Mutex::new(RegistryState::new()))
}

pub fn allocate_session_id(initial_gen: u64) -> u64 {
    let id = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    reg.sessions.insert(
        id,
        SessionMeta {
            current_gen: initial_gen,
            rejected_calls: 0,
            last_rejection: None,
            last_lease_token: None,
        },
    );
    id
}

pub fn set_session_generation(session_id: u64, gen: u64) {
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    let previous = reg.sessions.get(&session_id).map(|meta| meta.current_gen);
    if let Some(meta) = reg.sessions.get_mut(&session_id) {
        meta.current_gen = gen;
    } else {
        reg.sessions.insert(
            session_id,
            SessionMeta {
                current_gen: gen,
                rejected_calls: 0,
                last_rejection: None,
                last_lease_token: None,
            },
        );
    }
    // PLAN-1373: a generation change retires the old session's leases just
    // like the AC runtime's `ace_cb_lease_advance_gen` already does. Otherwise
    // their slots/snapshots and userdata-less pool tokens stay live forever,
    // even though dispatch already treats them as expired.
    if previous != Some(gen) {
        revoke_session_leases_locked(&mut reg, session_id);
    }
}

pub fn drop_session(session_id: u64) {
    revoke_session_leases(session_id);
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    reg.sessions.remove(&session_id);
}

#[inline]
pub fn encode_lease_token(slot_idx: usize, gen: u32) -> u64 {
    ((gen as u64) << 32) | ((slot_idx as u64) + 1)
}

#[inline]
pub fn decode_lease_token(token: u64) -> Option<(usize, u32)> {
    let low = (token & 0xFFFF_FFFF) as u32;
    if low == 0 {
        return None;
    }
    let gen = (token >> 32) as u32;
    if gen == 0 {
        return None;
    }
    Some(((low - 1) as usize, gen))
}

pub fn fail_closed_ret(ret: &CallbackVal) -> Win64RawRet {
    match ret {
        CallbackVal::I32 => Win64RawRet {
            gp: (i32::MIN as u32) as u64,
            xmm: 0,
        },
        CallbackVal::I64 => Win64RawRet {
            gp: i64::MIN as u64,
            xmm: 0,
        },
        CallbackVal::F32 => Win64RawRet {
            gp: 0,
            xmm: f32::NAN.to_bits() as u64,
        },
        CallbackVal::F64 => Win64RawRet {
            gp: 0,
            xmm: f64::NAN.to_bits(),
        },
        CallbackVal::U32
        | CallbackVal::U64
        | CallbackVal::Bool
        | CallbackVal::Char
        | CallbackVal::RawPtr
        | CallbackVal::Void
        | CallbackVal::ViewText
        | CallbackVal::ViewBytes => Win64RawRet::default(),
    }
}

pub fn encode_value_ret(ret: &CallbackVal, val: &Value) -> Result<Win64RawRet, (String, String)> {
    match (ret, val) {
        (CallbackVal::Void, Value::Unit) => Ok(Win64RawRet::default()),
        (CallbackVal::I32, Value::I32(v)) => Ok(Win64RawRet {
            gp: (*v as u32) as u64,
            xmm: 0,
        }),
        (CallbackVal::U32, Value::U32(v)) => Ok(Win64RawRet {
            gp: *v as u64,
            xmm: 0,
        }),
        (CallbackVal::I64 | CallbackVal::RawPtr, Value::I64(v)) => Ok(Win64RawRet {
            gp: *v as u64,
            xmm: 0,
        }),
        (CallbackVal::U64, Value::U64(v)) => Ok(Win64RawRet { gp: *v, xmm: 0 }),
        (CallbackVal::F32, Value::F32(v)) => Ok(Win64RawRet {
            gp: 0,
            xmm: v.to_bits() as u64,
        }),
        (CallbackVal::F64, Value::F64(v)) => Ok(Win64RawRet {
            gp: 0,
            xmm: v.to_bits(),
        }),
        (CallbackVal::Bool, Value::Bool(b)) => Ok(Win64RawRet {
            gp: u64::from(*b),
            xmm: 0,
        }),
        (CallbackVal::Char, Value::Char(c)) => Ok(Win64RawRet {
            gp: *c as u32 as u64,
            xmm: 0,
        }),
        _ => Err((
            "foreign.callback-ret".into(),
            format!(
                "callback returned incompatible value `{}` for `{}`",
                val.type_name(),
                ret.spell()
            ),
        )),
    }
}

pub struct RegisteredLease {
    pub fn_ptr: usize,
    pub userdata: Option<u64>,
    pub token: u64,
}

pub struct SyncLeaseGuard {
    token: Option<u64>,
}

impl SyncLeaseGuard {
    pub fn none() -> Self {
        Self { token: None }
    }

    pub fn new(token: u64) -> Self {
        Self { token: Some(token) }
    }
}

impl Drop for SyncLeaseGuard {
    fn drop(&mut self) {
        if let Some(tok) = self.token.take() {
            let _ = revoke_lease(tok);
        }
    }
}

pub fn register_lease(
    session_id: u64,
    session_gen: u64,
    sig: CallbackSig,
    closure_ref: ClosureRefV,
    send_snapshot: Option<Arc<SendClosureSnapshot>>,
) -> Result<RegisteredLease, String> {
    sig.validate()?;
    let ud_phys = userdata_slot(&sig);
    // Resolve the trampoline before mutating the registry: a rejected
    // registration must not publish a token or leave a live slot behind.
    let ud_trampoline = match ud_phys {
        Some(pos) => Some(trampoline_addr_for_ud(pos)?),
        None => None,
    };
    let needs_pool = ud_phys.is_none();

    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    // PLAN-1480: Verify session identity and current generation BEFORE
    // allocating any lease slot or userdata-less trampoline pool entry.
    let Some(sess_gen_live) = reg.sessions.get(&session_id).map(|s| s.current_gen) else {
        return Err("foreign.callback-session: unknown or closed callback session".into());
    };
    if session_gen == 0 || sess_gen_live != session_gen {
        return Err(format!(
            "foreign.callback-generation: stale session generation {session_gen} != {sess_gen_live}"
        ));
    }
    let pool_idx = if needs_pool {
        // Never reuse a userdata-less trampoline slot while an earlier
        // provider invocation is still in flight on that slot.
        let Some(pi) =
            (0..POOL_SIZE).position(|i| reg.pool_tokens[i] == 0 && reg.pool_in_flight[i] == 0)
        else {
            return Err(
                "foreign.callback-pool: all 64 userdata-less callback trampolines are busy".into(),
            );
        };
        Some(pi)
    } else {
        None
    };

    let slot_idx = if let Some(idx) = reg.slots.iter().position(|s| !s.active && s.in_flight == 0) {
        idx
    } else {
        let idx = reg.slots.len();
        reg.slots.push(LeaseSlot {
            generation: 1,
            active: false,
            session_id: 0,
            session_gen: 0,
            sig: sig.clone(),
            owner_thread: std::thread::current().id(),
            closure_ref,
            send_snapshot: None,
            pool_idx: None,
            in_flight: 0,
        });
        idx
    };

    let gen = {
        let s = &mut reg.slots[slot_idx];
        s.generation = s.generation.max(1);
        s.active = true;
        s.session_id = session_id;
        s.session_gen = session_gen;
        s.sig = sig;
        s.owner_thread = std::thread::current().id();
        s.closure_ref = closure_ref;
        s.send_snapshot = send_snapshot;
        s.pool_idx = pool_idx;
        s.generation
    };

    let token = encode_lease_token(slot_idx, gen);
    if let Some(pi) = pool_idx {
        reg.pool_tokens[pi] = token;
        reg.pool_sessions[pi] = session_id;
    }
    if let Some(sess) = reg.sessions.get_mut(&session_id) {
        sess.last_lease_token = Some(token);
    }

    let (fn_ptr, userdata) = match ud_trampoline {
        Some(addr) => (addr, Some(token)),
        None => (
            trampoline_addr_for_pool(pool_idx.expect("pool callback reserved a trampoline")),
            None,
        ),
    };

    Ok(RegisteredLease {
        fn_ptr,
        userdata,
        token,
    })
}

pub fn revoke_lease(token: u64) -> bool {
    revoke_lease_impl(None, token)
}

/// PLAN-1480: Session-scoped lease revocation; refuses cross-session revocation
/// attempts so session B cannot revoke a token belonging to session A.
pub fn revoke_lease_for_session(session_id: u64, token: u64) -> bool {
    revoke_lease_impl(Some(session_id), token)
}

fn revoke_lease_impl(expected_session: Option<u64>, token: u64) -> bool {
    let Some((idx, gen)) = decode_lease_token(token) else {
        return false;
    };
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    let pool_to_clear = {
        let Some(slot) = reg.slots.get_mut(idx) else {
            return false;
        };
        if !slot.active || slot.generation != gen {
            return false;
        }
        if let Some(sid) = expected_session {
            if slot.session_id != sid {
                return false;
            }
        }
        slot.active = false;
        slot.generation = slot.generation.wrapping_add(1).max(1);
        slot.send_snapshot = None;
        slot.pool_idx.take()
    };
    if let Some(pi) = pool_to_clear {
        if reg.pool_tokens[pi] == token {
            reg.pool_tokens[pi] = 0;
        }
    }
    true
}

fn revoke_session_leases_locked(reg: &mut RegistryState, session_id: u64) {
    let mut pools = Vec::new();
    for slot in &mut reg.slots {
        if slot.session_id == session_id && slot.active {
            slot.active = false;
            slot.generation = slot.generation.wrapping_add(1).max(1);
            slot.send_snapshot = None;
            if let Some(pi) = slot.pool_idx.take() {
                pools.push(pi);
            }
        }
    }
    for pi in pools {
        reg.pool_tokens[pi] = 0;
    }
}

pub fn revoke_session_leases(session_id: u64) {
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    revoke_session_leases_locked(&mut reg, session_id);
}

pub fn session_has_active_callbacks(session_id: u64) -> bool {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    let cur_gen = reg.sessions.get(&session_id).map(|m| m.current_gen);
    reg.slots.iter().any(|s| {
        s.active
            && s.session_id == session_id
            && cur_gen.map_or(true, |g| s.session_gen == g)
    })
}

pub fn session_accounting(session_id: u64) -> CallbackLeaseAccounting {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    let mut out = CallbackLeaseAccounting::default();
    for s in &reg.slots {
        if s.session_id != session_id {
            continue;
        }
        if s.active {
            out.active_leases += 1;
            if s.pool_idx.is_some() {
                out.active_pool_slots += 1;
            }
            if s.send_snapshot.is_some() {
                out.live_snapshots += 1;
            }
        }
        out.in_flight_calls += s.in_flight;
    }
    out
}

pub fn global_pool_in_use() -> usize {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    (0..POOL_SIZE)
        .filter(|&i| reg.pool_tokens[i] != 0 || reg.pool_in_flight[i] != 0)
        .count()
}

pub fn last_lease_token(session_id: u64) -> Option<u64> {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    reg.sessions
        .get(&session_id)
        .and_then(|s| s.last_lease_token)
}

pub fn rejected_calls(session_id: u64) -> u64 {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    reg.sessions
        .get(&session_id)
        .map_or(0, |s| s.rejected_calls)
}

pub fn last_rejection(session_id: u64) -> Option<(String, String)> {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    reg.sessions
        .get(&session_id)
        .and_then(|s| s.last_rejection.clone())
}

fn record_rejection(session_id: Option<u64>, code: &str, msg: String) {
    let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(sid) = session_id {
        if let Some(s) = reg.sessions.get_mut(&sid) {
            s.rejected_calls = s.rejected_calls.saturating_add(1);
            s.last_rejection = Some((code.to_string(), msg));
            return;
        }
    }
    if let Some((_, s)) = reg.sessions.iter_mut().next_back() {
        s.rejected_calls = s.rejected_calls.saturating_add(1);
        s.last_rejection = Some((code.to_string(), msg));
    }
}

#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux;
#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use linux::{read_slot, userdata_slot, RawArgs};

#[cfg(not(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
type RawArgs = Win64RawArgs;
#[cfg(not(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
fn userdata_slot(sig: &CallbackSig) -> Option<usize> {
    sig.userdata_phys_slot()
}

#[cfg(not(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
#[inline]
unsafe fn read_slot(args: &RawArgs, phys_idx: usize, _fp_before: usize, is_fp: bool) -> u64 {
    if phys_idx < 4 {
        if is_fp {
            args.xmm[phys_idx]
        } else {
            args.gp[phys_idx]
        }
    } else {
        unsafe { *args.stack.add(phys_idx - 4) }
    }
}

unsafe fn decode_bridged_args(
    raw: &RawArgs,
    sig: &CallbackSig,
) -> Result<Vec<BridgedArg>, (String, String)> {
    let ud_param_idx = sig.userdata_pos;
    let mut phys = 0usize;
    let mut fp = 0usize;
    let mut out = Vec::with_capacity(sig.params.len());
    for (idx, p) in sig.params.iter().enumerate() {
        if ud_param_idx == Some(idx) {
            phys += 1;
        }
        match p {
            CallbackVal::I32 => {
                let v = unsafe { read_slot(raw, phys, fp, false) } as u32 as i32;
                out.push(BridgedArg::I32(v));
                phys += 1;
            }
            CallbackVal::U32 => {
                let v = unsafe { read_slot(raw, phys, fp, false) } as u32;
                out.push(BridgedArg::U32(v));
                phys += 1;
            }
            CallbackVal::I64 => {
                let v = unsafe { read_slot(raw, phys, fp, false) } as i64;
                out.push(BridgedArg::I64(v));
                phys += 1;
            }
            CallbackVal::U64 => {
                let v = unsafe { read_slot(raw, phys, fp, false) };
                out.push(BridgedArg::U64(v));
                phys += 1;
            }
            CallbackVal::RawPtr => {
                let v = unsafe { read_slot(raw, phys, fp, false) } as i64;
                out.push(BridgedArg::RawPtr(v));
                phys += 1;
            }
            CallbackVal::F32 => {
                let bits = unsafe { read_slot(raw, phys, fp, true) } as u32;
                out.push(BridgedArg::F32(f32::from_bits(bits)));
                phys += 1;
            }
            CallbackVal::F64 => {
                let bits = unsafe { read_slot(raw, phys, fp, true) };
                out.push(BridgedArg::F64(f64::from_bits(bits)));
                phys += 1;
            }
            CallbackVal::Bool => {
                let v = (unsafe { read_slot(raw, phys, fp, false) } & 0xFF) != 0;
                out.push(BridgedArg::Bool(v));
                phys += 1;
            }
            CallbackVal::Char => {
                let v = unsafe { read_slot(raw, phys, fp, false) } as u32;
                if char::from_u32(v).is_none() {
                    return Err((
                        "foreign.char".into(),
                        format!("callback char argument 0x{v:X} is not a valid Unicode scalar"),
                    ));
                }
                out.push(BridgedArg::Char(v));
                phys += 1;
            }
            CallbackVal::ViewText | CallbackVal::ViewBytes => {
                let ptr = unsafe { read_slot(raw, phys, fp, false) } as usize as *const u8;
                let len = unsafe { read_slot(raw, phys + 1, fp, false) } as usize;
                phys += 2;
                if len > MAX_CB_VIEW_BYTES {
                    return Err((
                        "foreign.call-bytes".into(),
                        format!("callback view length {len} exceeds limit {MAX_CB_VIEW_BYTES}"),
                    ));
                }
                let slice = if len == 0 {
                    &[][..]
                } else {
                    if ptr.is_null() {
                        return Err((
                            "foreign.null-view".into(),
                            "callback view pointer is null for non-zero length".into(),
                        ));
                    }
                    unsafe { std::slice::from_raw_parts(ptr, len) }
                };
                if matches!(p, CallbackVal::ViewText) {
                    if std::str::from_utf8(slice).is_err() {
                        return Err((
                            "foreign.utf8".into(),
                            "callback str argument is not valid UTF-8".into(),
                        ));
                    }
                    out.push(BridgedArg::ViewText(slice.to_vec()));
                } else {
                    out.push(BridgedArg::ViewBytes(slice.to_vec()));
                }
            }
            CallbackVal::Void => {
                return Err(("foreign.callback".into(), "unexpected void param".into()));
            }
        }
        fp += usize::from(matches!(p, CallbackVal::F32 | CallbackVal::F64));
    }
    Ok(out)
}

fn run_snapshot_callback(
    snapshot: &SendClosureSnapshot,
    sig: &CallbackSig,
    args: &[BridgedArg],
) -> Result<Win64RawRet, (String, String)> {
    let Some(runner) = SNAPSHOT_RUNNER.get().copied() else {
        return Err((
            "foreign.callback-infra".into(),
            "AV snapshot callback runner not initialized".into(),
        ));
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runner(snapshot, sig, args)))
        .unwrap_or_else(|_| {
            Err((
                "foreign.callback-panic".into(),
                "storable callback panicked on worker thread".into(),
            ))
        })
}

#[no_mangle]
pub unsafe extern "C" fn ace_av_cb_tramp_dispatch(
    tramp_id: u32,
    raw_args: *const RawArgs,
    raw_ret: *mut Win64RawRet,
) {
    if raw_args.is_null() || raw_ret.is_null() {
        return;
    }
    let raw = unsafe { &*raw_args };

    let mut lease_slot_idx: Option<usize> = None;
    let mut active_pool_idx: Option<usize> = None;

    struct InFlightGuard(Option<usize>, Option<usize>);
    impl Drop for InFlightGuard {
        fn drop(&mut self) {
            if self.0.is_some() || self.1.is_some() {
                if let Ok(mut reg) = registry().lock() {
                    if let Some(idx) = self.0 {
                        if let Some(s) = reg.slots.get_mut(idx) {
                            s.in_flight = s.in_flight.saturating_sub(1);
                        }
                    }
                    if let Some(pi) = self.1 {
                        if pi < POOL_SIZE {
                            reg.pool_in_flight[pi] = reg.pool_in_flight[pi].saturating_sub(1);
                        }
                    }
                }
            }
        }
    }

    enum DispatchPlan {
        Live {
            session_id: u64,
            sig: CallbackSig,
            closure_ref: ClosureRefV,
            snapshot: Option<Arc<SendClosureSnapshot>>,
        },
        Snapshot {
            session_id: u64,
            sig: CallbackSig,
            snapshot: Arc<SendClosureSnapshot>,
        },
    }

    let plan_result: Result<DispatchPlan, (Option<u64>, &str, String, CallbackVal)> = {
        let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        let (token, expected_ud_phys, fallback_sid) = if tramp_id >= UD_TRAMP_BASE {
            let ud_phys = (tramp_id - UD_TRAMP_BASE) as usize;
            let tok = unsafe { read_slot(raw, ud_phys, 0, false) };
            (tok, Some(ud_phys), None)
        } else {
            let pi = tramp_id as usize;
            let (tok, sid) = if pi < POOL_SIZE {
                let s = reg.pool_sessions[pi];
                (reg.pool_tokens[pi], (s != 0).then_some(s))
            } else {
                (0, None)
            };
            (tok, None, sid)
        };

        let Some((idx, gen)) = decode_lease_token(token) else {
            drop(reg);
            record_rejection(
                fallback_sid,
                "foreign.callback-expired",
                "invalid or expired callback lease token".into(),
            );
            unsafe { *raw_ret = fail_closed_ret(&CallbackVal::I32) };
            return;
        };

        let cur_thread = std::thread::current().id();
        let (session_id, sig, closure_ref, owner_thread, send_snapshot, active, slot_gen, slot_sess_gen) = {
            let Some(slot) = reg.slots.get(idx) else {
                drop(reg);
                record_rejection(
                    None,
                    "foreign.callback-expired",
                    "callback lease slot out of range".into(),
                );
                unsafe { *raw_ret = fail_closed_ret(&CallbackVal::I32) };
                return;
            };
            (
                slot.session_id,
                slot.sig.clone(),
                slot.closure_ref,
                slot.owner_thread,
                slot.send_snapshot.clone(),
                slot.active,
                slot.generation,
                slot.session_gen,
            )
        };
        let live_sess_gen = reg
            .sessions
            .get(&session_id)
            .map_or(0, |s| s.current_gen);

        if !active || slot_gen != gen || slot_sess_gen == 0 || live_sess_gen != slot_sess_gen {
            Err((
                Some(session_id),
                "foreign.callback-expired",
                "callback invoked after lease revocation or session generation advance".into(),
                sig.ret,
            ))
        } else if userdata_slot(&sig) != expected_ud_phys {
            Err((
                Some(session_id),
                "foreign.callback-abi",
                "trampoline userdata slot mismatch".into(),
                sig.ret,
            ))
        } else if cur_thread == owner_thread {
            let has_live_hook = LIVE_HOOK_STACK.with(|s| !s.borrow().is_empty());
            if has_live_hook {
                reg.slots[idx].in_flight += 1;
                lease_slot_idx = Some(idx);
                if let Some(pi) = reg.slots[idx].pool_idx {
                    reg.pool_in_flight[pi] += 1;
                    active_pool_idx = Some(pi);
                }
                Ok(DispatchPlan::Live {
                    session_id,
                    sig,
                    closure_ref,
                    snapshot: send_snapshot,
                })
            } else if sig.mode == CallbackMode::Storable {
                if let Some(snapshot) = send_snapshot {
                    reg.slots[idx].in_flight += 1;
                    lease_slot_idx = Some(idx);
                    if let Some(pi) = reg.slots[idx].pool_idx {
                        reg.pool_in_flight[pi] += 1;
                        active_pool_idx = Some(pi);
                    }
                    Ok(DispatchPlan::Snapshot {
                        session_id,
                        sig,
                        snapshot,
                    })
                } else {
                    Err((
                        Some(session_id),
                        "foreign.callback-not-send",
                        "storable callback captures non-Send VM state and has no live VM frame".into(),
                        sig.ret,
                    ))
                }
            } else {
                Err((
                    Some(session_id),
                    "foreign.callback-expired",
                    "sync callback invoked outside live foreign call frame".into(),
                    sig.ret,
                ))
            }
        } else if sig.mode != CallbackMode::Storable {
            Err((
                Some(session_id),
                "foreign.callback-cross-thread",
                "sync callback cannot execute from another OS thread".into(),
                sig.ret,
            ))
        } else if let Some(snapshot) = send_snapshot {
            reg.slots[idx].in_flight += 1;
            lease_slot_idx = Some(idx);
            if let Some(pi) = reg.slots[idx].pool_idx {
                reg.pool_in_flight[pi] += 1;
                active_pool_idx = Some(pi);
            }
            Ok(DispatchPlan::Snapshot {
                session_id,
                sig,
                snapshot,
            })
        } else {
            Err((
                Some(session_id),
                "foreign.callback-not-send",
                "storable callback captures non-Send state and cannot execute on worker thread".into(),
                sig.ret,
            ))
        }
    };

    let _inflight = InFlightGuard(lease_slot_idx, active_pool_idx);
    let plan = match plan_result {
        Ok(p) => p,
        Err((sid, code, msg, ret_kind)) => {
            record_rejection(sid, code, msg);
            unsafe { *raw_ret = fail_closed_ret(&ret_kind) };
            return;
        }
    };

    let (session_id, sig, exec_res) = match plan {
        DispatchPlan::Live {
            session_id,
            sig,
            closure_ref,
            snapshot,
        } => {
            let decoded = match unsafe { decode_bridged_args(raw, &sig) } {
                Ok(a) => a,
                Err((code, msg)) => {
                    record_rejection(Some(session_id), &code, msg);
                    unsafe { *raw_ret = fail_closed_ret(&sig.ret) };
                    return;
                }
            };
            let hook = LIVE_HOOK_STACK.with(|s| s.borrow().last().copied());
            let Some(hook) = hook else {
                record_rejection(
                    Some(session_id),
                    "foreign.callback-expired",
                    "live AV callback hook absent".into(),
                );
                unsafe { *raw_ret = fail_closed_ret(&sig.ret) };
                return;
            };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                (hook.call)(hook.ctx, closure_ref, &sig, &decoded)
            }))
            .unwrap_or_else(|_| {
                Err((
                    "foreign.callback-panic".into(),
                    "callback panicked across FFI boundary".into(),
                ))
            });
            // A storable lease can outlive the VM frame that created its
            // closure environment. On the same OS thread a later execution
            // still has a live hook, but it cannot resolve the old closure
            // handle. The lease's owned snapshot is the valid execution plan;
            // retry with it only for this pre-execution validity rejection.
            let res = match res {
                Err((code, message))
                    if code == "foreign.callback-expired"
                        && message == "callback closure environment is no longer valid" =>
                {
                    if let Some(snapshot) = snapshot {
                        run_snapshot_callback(&snapshot, &sig, &decoded)
                    } else {
                        Err((code, message))
                    }
                }
                other => other,
            };
            (session_id, sig, res)
        }
        DispatchPlan::Snapshot {
            session_id,
            sig,
            snapshot,
        } => {
            let decoded = match unsafe { decode_bridged_args(raw, &sig) } {
                Ok(a) => a,
                Err((code, msg)) => {
                    record_rejection(Some(session_id), &code, msg);
                    unsafe { *raw_ret = fail_closed_ret(&sig.ret) };
                    return;
                }
            };
            let res = run_snapshot_callback(&snapshot, &sig, &decoded);
            (session_id, sig, res)
        }
    };

    match exec_res {
        Ok(ret_val) => unsafe { *raw_ret = ret_val },
        Err((code, msg)) => {
            record_rejection(Some(session_id), &code, msg);
            unsafe { *raw_ret = fail_closed_ret(&sig.ret) };
        }
    }
}

pub fn outcome_to_err(out: ExecOutcome) -> (String, String) {
    match out {
        ExecOutcome::Infra(msg) => {
            if let Some((code, rest)) = msg.split_once(':') {
                (code.trim().to_string(), rest.trim().to_string())
            } else {
                ("foreign.callback".into(), msg)
            }
        }
        ExecOutcome::Cancelled => ("foreign.cancelled".into(), "callback cancelled".into()),
        ExecOutcome::Resource { kind, message } => {
            (format!("foreign.resource.{kind:?}"), message)
        }
        ExecOutcome::Trap { kind, .. } => (format!("foreign.trap.{kind:?}"), "callback trapped".into()),
        ExecOutcome::Error { message, .. } => ("foreign.callback-error".into(), message),
        ExecOutcome::Exit { code, .. } => ("foreign.callback-exit".into(), format!("exit {code}")),
        ExecOutcome::Success { .. } => ("foreign.callback".into(), "unexpected outcome".into()),
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
core::arch::global_asm!(
    "ace_av_cb_tramp_common:",
    "    sub rsp, 136",
    "    mov [rsp + 32], rcx",
    "    mov [rsp + 40], rdx",
    "    mov [rsp + 48], r8",
    "    mov [rsp + 56], r9",
    "    movq [rsp + 64], xmm0",
    "    movq [rsp + 72], xmm1",
    "    movq [rsp + 80], xmm2",
    "    movq [rsp + 88], xmm3",
    "    lea rax, [rsp + 176]",
    "    mov [rsp + 96], rax",
    "    xor eax, eax",
    "    mov [rsp + 112], rax",
    "    mov [rsp + 120], rax",
    "    mov ecx, r10d",
    "    lea rdx, [rsp + 32]",
    "    lea r8, [rsp + 112]",
    "    call {dispatch}",
    "    mov rax, [rsp + 112]",
    "    movq xmm0, [rsp + 120]",
    "    add rsp, 136",
    "    ret",
    ".globl ace_av_cb_tramp_0",  "ace_av_cb_tramp_0:",  "    mov r10d, 0",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_1",  "ace_av_cb_tramp_1:",  "    mov r10d, 1",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_2",  "ace_av_cb_tramp_2:",  "    mov r10d, 2",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_3",  "ace_av_cb_tramp_3:",  "    mov r10d, 3",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_4",  "ace_av_cb_tramp_4:",  "    mov r10d, 4",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_5",  "ace_av_cb_tramp_5:",  "    mov r10d, 5",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_6",  "ace_av_cb_tramp_6:",  "    mov r10d, 6",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_7",  "ace_av_cb_tramp_7:",  "    mov r10d, 7",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_8",  "ace_av_cb_tramp_8:",  "    mov r10d, 8",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_9",  "ace_av_cb_tramp_9:",  "    mov r10d, 9",  "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_10", "ace_av_cb_tramp_10:", "    mov r10d, 10", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_11", "ace_av_cb_tramp_11:", "    mov r10d, 11", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_12", "ace_av_cb_tramp_12:", "    mov r10d, 12", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_13", "ace_av_cb_tramp_13:", "    mov r10d, 13", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_14", "ace_av_cb_tramp_14:", "    mov r10d, 14", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_15", "ace_av_cb_tramp_15:", "    mov r10d, 15", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_16", "ace_av_cb_tramp_16:", "    mov r10d, 16", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_17", "ace_av_cb_tramp_17:", "    mov r10d, 17", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_18", "ace_av_cb_tramp_18:", "    mov r10d, 18", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_19", "ace_av_cb_tramp_19:", "    mov r10d, 19", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_20", "ace_av_cb_tramp_20:", "    mov r10d, 20", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_21", "ace_av_cb_tramp_21:", "    mov r10d, 21", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_22", "ace_av_cb_tramp_22:", "    mov r10d, 22", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_23", "ace_av_cb_tramp_23:", "    mov r10d, 23", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_24", "ace_av_cb_tramp_24:", "    mov r10d, 24", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_25", "ace_av_cb_tramp_25:", "    mov r10d, 25", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_26", "ace_av_cb_tramp_26:", "    mov r10d, 26", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_27", "ace_av_cb_tramp_27:", "    mov r10d, 27", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_28", "ace_av_cb_tramp_28:", "    mov r10d, 28", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_29", "ace_av_cb_tramp_29:", "    mov r10d, 29", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_30", "ace_av_cb_tramp_30:", "    mov r10d, 30", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_31", "ace_av_cb_tramp_31:", "    mov r10d, 31", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_32", "ace_av_cb_tramp_32:", "    mov r10d, 32", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_33", "ace_av_cb_tramp_33:", "    mov r10d, 33", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_34", "ace_av_cb_tramp_34:", "    mov r10d, 34", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_35", "ace_av_cb_tramp_35:", "    mov r10d, 35", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_36", "ace_av_cb_tramp_36:", "    mov r10d, 36", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_37", "ace_av_cb_tramp_37:", "    mov r10d, 37", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_38", "ace_av_cb_tramp_38:", "    mov r10d, 38", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_39", "ace_av_cb_tramp_39:", "    mov r10d, 39", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_40", "ace_av_cb_tramp_40:", "    mov r10d, 40", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_41", "ace_av_cb_tramp_41:", "    mov r10d, 41", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_42", "ace_av_cb_tramp_42:", "    mov r10d, 42", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_43", "ace_av_cb_tramp_43:", "    mov r10d, 43", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_44", "ace_av_cb_tramp_44:", "    mov r10d, 44", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_45", "ace_av_cb_tramp_45:", "    mov r10d, 45", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_46", "ace_av_cb_tramp_46:", "    mov r10d, 46", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_47", "ace_av_cb_tramp_47:", "    mov r10d, 47", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_48", "ace_av_cb_tramp_48:", "    mov r10d, 48", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_49", "ace_av_cb_tramp_49:", "    mov r10d, 49", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_50", "ace_av_cb_tramp_50:", "    mov r10d, 50", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_51", "ace_av_cb_tramp_51:", "    mov r10d, 51", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_52", "ace_av_cb_tramp_52:", "    mov r10d, 52", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_53", "ace_av_cb_tramp_53:", "    mov r10d, 53", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_54", "ace_av_cb_tramp_54:", "    mov r10d, 54", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_55", "ace_av_cb_tramp_55:", "    mov r10d, 55", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_56", "ace_av_cb_tramp_56:", "    mov r10d, 56", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_57", "ace_av_cb_tramp_57:", "    mov r10d, 57", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_58", "ace_av_cb_tramp_58:", "    mov r10d, 58", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_59", "ace_av_cb_tramp_59:", "    mov r10d, 59", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_60", "ace_av_cb_tramp_60:", "    mov r10d, 60", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_61", "ace_av_cb_tramp_61:", "    mov r10d, 61", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_62", "ace_av_cb_tramp_62:", "    mov r10d, 62", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_63", "ace_av_cb_tramp_63:", "    mov r10d, 63", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_0",  "ace_av_cb_tramp_ud_0:",  "    mov r10d, 0x1000", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_1",  "ace_av_cb_tramp_ud_1:",  "    mov r10d, 0x1001", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_2",  "ace_av_cb_tramp_ud_2:",  "    mov r10d, 0x1002", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_3",  "ace_av_cb_tramp_ud_3:",  "    mov r10d, 0x1003", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_4",  "ace_av_cb_tramp_ud_4:",  "    mov r10d, 0x1004", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_5",  "ace_av_cb_tramp_ud_5:",  "    mov r10d, 0x1005", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_6",  "ace_av_cb_tramp_ud_6:",  "    mov r10d, 0x1006", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_7",  "ace_av_cb_tramp_ud_7:",  "    mov r10d, 0x1007", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_8",  "ace_av_cb_tramp_ud_8:",  "    mov r10d, 0x1008", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_9",  "ace_av_cb_tramp_ud_9:",  "    mov r10d, 0x1009", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_10", "ace_av_cb_tramp_ud_10:", "    mov r10d, 0x100a", "    jmp ace_av_cb_tramp_common",
    ".globl ace_av_cb_tramp_ud_11", "ace_av_cb_tramp_ud_11:", "    mov r10d, 0x100b", "    jmp ace_av_cb_tramp_common",
    dispatch = sym ace_av_cb_tramp_dispatch,
);

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
extern "C" {
    fn ace_av_cb_tramp_0();
    fn ace_av_cb_tramp_1();
    fn ace_av_cb_tramp_2();
    fn ace_av_cb_tramp_3();
    fn ace_av_cb_tramp_4();
    fn ace_av_cb_tramp_5();
    fn ace_av_cb_tramp_6();
    fn ace_av_cb_tramp_7();
    fn ace_av_cb_tramp_8();
    fn ace_av_cb_tramp_9();
    fn ace_av_cb_tramp_10();
    fn ace_av_cb_tramp_11();
    fn ace_av_cb_tramp_12();
    fn ace_av_cb_tramp_13();
    fn ace_av_cb_tramp_14();
    fn ace_av_cb_tramp_15();
    fn ace_av_cb_tramp_16();
    fn ace_av_cb_tramp_17();
    fn ace_av_cb_tramp_18();
    fn ace_av_cb_tramp_19();
    fn ace_av_cb_tramp_20();
    fn ace_av_cb_tramp_21();
    fn ace_av_cb_tramp_22();
    fn ace_av_cb_tramp_23();
    fn ace_av_cb_tramp_24();
    fn ace_av_cb_tramp_25();
    fn ace_av_cb_tramp_26();
    fn ace_av_cb_tramp_27();
    fn ace_av_cb_tramp_28();
    fn ace_av_cb_tramp_29();
    fn ace_av_cb_tramp_30();
    fn ace_av_cb_tramp_31();
    fn ace_av_cb_tramp_32();
    fn ace_av_cb_tramp_33();
    fn ace_av_cb_tramp_34();
    fn ace_av_cb_tramp_35();
    fn ace_av_cb_tramp_36();
    fn ace_av_cb_tramp_37();
    fn ace_av_cb_tramp_38();
    fn ace_av_cb_tramp_39();
    fn ace_av_cb_tramp_40();
    fn ace_av_cb_tramp_41();
    fn ace_av_cb_tramp_42();
    fn ace_av_cb_tramp_43();
    fn ace_av_cb_tramp_44();
    fn ace_av_cb_tramp_45();
    fn ace_av_cb_tramp_46();
    fn ace_av_cb_tramp_47();
    fn ace_av_cb_tramp_48();
    fn ace_av_cb_tramp_49();
    fn ace_av_cb_tramp_50();
    fn ace_av_cb_tramp_51();
    fn ace_av_cb_tramp_52();
    fn ace_av_cb_tramp_53();
    fn ace_av_cb_tramp_54();
    fn ace_av_cb_tramp_55();
    fn ace_av_cb_tramp_56();
    fn ace_av_cb_tramp_57();
    fn ace_av_cb_tramp_58();
    fn ace_av_cb_tramp_59();
    fn ace_av_cb_tramp_60();
    fn ace_av_cb_tramp_61();
    fn ace_av_cb_tramp_62();
    fn ace_av_cb_tramp_63();
    fn ace_av_cb_tramp_ud_0();
    fn ace_av_cb_tramp_ud_1();
    fn ace_av_cb_tramp_ud_2();
    fn ace_av_cb_tramp_ud_3();
    fn ace_av_cb_tramp_ud_4();
    fn ace_av_cb_tramp_ud_5();
    fn ace_av_cb_tramp_ud_6();
    fn ace_av_cb_tramp_ud_7();
    fn ace_av_cb_tramp_ud_8();
    fn ace_av_cb_tramp_ud_9();
    fn ace_av_cb_tramp_ud_10();
    fn ace_av_cb_tramp_ud_11();
}

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
pub fn trampoline_addr_for_pool(pool_idx: usize) -> usize {
    let table: [unsafe extern "C" fn(); POOL_SIZE] = [
        ace_av_cb_tramp_0,  ace_av_cb_tramp_1,  ace_av_cb_tramp_2,  ace_av_cb_tramp_3,
        ace_av_cb_tramp_4,  ace_av_cb_tramp_5,  ace_av_cb_tramp_6,  ace_av_cb_tramp_7,
        ace_av_cb_tramp_8,  ace_av_cb_tramp_9,  ace_av_cb_tramp_10, ace_av_cb_tramp_11,
        ace_av_cb_tramp_12, ace_av_cb_tramp_13, ace_av_cb_tramp_14, ace_av_cb_tramp_15,
        ace_av_cb_tramp_16, ace_av_cb_tramp_17, ace_av_cb_tramp_18, ace_av_cb_tramp_19,
        ace_av_cb_tramp_20, ace_av_cb_tramp_21, ace_av_cb_tramp_22, ace_av_cb_tramp_23,
        ace_av_cb_tramp_24, ace_av_cb_tramp_25, ace_av_cb_tramp_26, ace_av_cb_tramp_27,
        ace_av_cb_tramp_28, ace_av_cb_tramp_29, ace_av_cb_tramp_30, ace_av_cb_tramp_31,
        ace_av_cb_tramp_32, ace_av_cb_tramp_33, ace_av_cb_tramp_34, ace_av_cb_tramp_35,
        ace_av_cb_tramp_36, ace_av_cb_tramp_37, ace_av_cb_tramp_38, ace_av_cb_tramp_39,
        ace_av_cb_tramp_40, ace_av_cb_tramp_41, ace_av_cb_tramp_42, ace_av_cb_tramp_43,
        ace_av_cb_tramp_44, ace_av_cb_tramp_45, ace_av_cb_tramp_46, ace_av_cb_tramp_47,
        ace_av_cb_tramp_48, ace_av_cb_tramp_49, ace_av_cb_tramp_50, ace_av_cb_tramp_51,
        ace_av_cb_tramp_52, ace_av_cb_tramp_53, ace_av_cb_tramp_54, ace_av_cb_tramp_55,
        ace_av_cb_tramp_56, ace_av_cb_tramp_57, ace_av_cb_tramp_58, ace_av_cb_tramp_59,
        ace_av_cb_tramp_60, ace_av_cb_tramp_61, ace_av_cb_tramp_62, ace_av_cb_tramp_63,
    ];
    table[pool_idx] as usize
}

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
pub fn trampoline_addr_for_pool(_pool_idx: usize) -> usize {
    0
}

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
pub fn trampoline_addr_for_ud(ud_phys_slot: usize) -> Result<usize, String> {
    let table: [unsafe extern "C" fn(); UD_TRAMP_SLOTS] = [
        ace_av_cb_tramp_ud_0,  ace_av_cb_tramp_ud_1,  ace_av_cb_tramp_ud_2,
        ace_av_cb_tramp_ud_3,  ace_av_cb_tramp_ud_4,  ace_av_cb_tramp_ud_5,
        ace_av_cb_tramp_ud_6,  ace_av_cb_tramp_ud_7,  ace_av_cb_tramp_ud_8,
        ace_av_cb_tramp_ud_9,  ace_av_cb_tramp_ud_10, ace_av_cb_tramp_ud_11,
    ];
    table
        .get(ud_phys_slot)
        .map(|f| *f as usize)
        .ok_or_else(|| {
            format!("foreign.callback: userdata physical slot {ud_phys_slot} exceeds {UD_TRAMP_SLOTS}")
        })
}

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
pub fn trampoline_addr_for_ud(_ud_phys_slot: usize) -> Result<usize, String> {
    Err("foreign.callback: unsupported target for general callback trampolines".into())
}

#[cfg(all(
    test,
    any(
        all(windows, target_arch = "x86_64"),
        all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    )
))]
mod tests {
    use super::*;

    // These tests share a process-wide pool, including a full-capacity check.
    pub(super) static SERIAL: Mutex<()> = Mutex::new(());
    fn mock_live_hook(
        _ctx: *mut (),
        _cref: ClosureRefV,
        sig: &CallbackSig,
        args: &[BridgedArg],
    ) -> Result<Win64RawRet, (String, String)> {
        if sig.ret == CallbackVal::F64 {
            let (BridgedArg::F64(a), BridgedArg::I64(b), BridgedArg::F32(c), BridgedArg::ViewText(t), BridgedArg::I32(stack_v)) =
                (&args[0], &args[1], &args[2], &args[3], &args[4])
            else {
                return Err(("test".into(), format!("unexpected args {args:?}")));
            };
            let s = std::str::from_utf8(t).unwrap();
            let val = *a + (*b as f64) + (*c as f64) + (s.len() as f64) + (*stack_v as f64);
            Ok(Win64RawRet {
                gp: 0,
                xmm: val.to_bits(),
            })
        } else {
            Ok(Win64RawRet::default())
        }
    }

    #[test]
    fn win64_mixed_gp_fp_stack_userdata_trampoline() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        let sig = CallbackSig {
            params: vec![
                CallbackVal::F64,
                CallbackVal::I64,
                CallbackVal::F32,
                CallbackVal::ViewText,
                CallbackVal::I32,
            ],
            ret: CallbackVal::F64,
            userdata_pos: Some(2),
            mode: CallbackMode::Sync,
        };
        assert_eq!(sig.userdata_phys_slot(), Some(2));
        let cref = ClosureRefV {
            func: 0,
            sig: 0,
            env: 1,
            gen: 1,
        };
        let lease = register_lease(sid, 1, sig, cref, None).unwrap();
        let _hook = LiveAvHookGuard::push(std::ptr::null_mut(), mock_live_hook);
        type MixedFn = extern "C" fn(f64, i64, u64, f32, *const u8, u64, i32) -> f64;
        let f: MixedFn = unsafe { std::mem::transmute(lease.fn_ptr) };
        let msg = b"hello";
        let got = f(1.5, 20, lease.userdata.unwrap(), 2.25, msg.as_ptr(), msg.len() as u64, 100);
        assert!((got - (1.5 + 20.0 + 2.25 + 5.0 + 100.0)).abs() < 1e-9, "got {got}");

        assert!(revoke_lease(lease.token));
        let after = f(1.5, 20, lease.userdata.unwrap(), 2.25, msg.as_ptr(), msg.len() as u64, 100);
        assert!(after.is_nan(), "revoked lease must fail-closed to NaN, got {after}");
        assert_eq!(rejected_calls(sid), 1);
        drop_session(sid);
    }

    #[test]
    fn pool_trampoline_userdata_less_and_stale_generation() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(5);
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::Void,
            userdata_pos: None,
            mode: CallbackMode::Sync,
        };
        let cref = ClosureRefV {
            func: 0,
            sig: 0,
            env: 1,
            gen: 1,
        };
        let lease = register_lease(sid, 5, sig, cref, None).unwrap();
        assert!(lease.userdata.is_none());
        let _hook = LiveAvHookGuard::push(std::ptr::null_mut(), mock_live_hook);
        type VoidFn = extern "C" fn(i32);
        let f: VoidFn = unsafe { std::mem::transmute(lease.fn_ptr) };
        f(42);
        assert_eq!(rejected_calls(sid), 0);

        set_session_generation(sid, 6);
        f(42);
        assert_eq!(rejected_calls(sid), 1);
        drop_session(sid);
    }

    thread_local! {
        static COUNTED_CALLBACK_HITS: std::cell::RefCell<[u32; 2]> =
            const { std::cell::RefCell::new([0, 0]) };
    }

    fn callback_hits(index: usize) -> u32 {
        COUNTED_CALLBACK_HITS.with(|hits| hits.borrow()[index])
    }

    fn counted_callback_hook(
        _ctx: *mut (),
        cref: ClosureRefV,
        _sig: &CallbackSig,
        args: &[BridgedArg],
    ) -> Result<Win64RawRet, (String, String)> {
        let n = match args {
            [BridgedArg::I32(n)] => *n,
            _ => return Err(("test".into(), format!("unexpected args {args:?}"))),
        };
        let index = match cref.func {
            13091 => 0,
            13092 => 1,
            other => {
                return Err((
                    "test".into(),
                    format!("unexpected callback closure func {other}"),
                ))
            }
        };
        COUNTED_CALLBACK_HITS.with(|hits| {
            let mut hits = hits.borrow_mut();
            hits[index] += 1;
        });
        let value = if index == 0 { 100 + n } else { 200 + n };
        Ok(Win64RawRet {
            gp: (value as u32) as u64,
            xmm: 0,
        })
    }

    /// PLAN-1373 V-04: a revoked userdata token must not enter a replacement
    /// closure in the reused slot, nor revoke the replacement, nor invoke a
    /// lease from a generation retired by `set_session_generation`.
    #[test]
    fn revoked_userdata_token_does_not_reach_replacement_or_survive_generation() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        COUNTED_CALLBACK_HITS.with(|hits| *hits.borrow_mut() = [0, 0]);
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::I32,
            userdata_pos: Some(0),
            mode: CallbackMode::Storable,
        };
        let cref = |func| ClosureRefV {
            func,
            sig: 0,
            env: 1,
            gen: 1,
        };
        let a = register_lease(sid, 1, sig.clone(), cref(13091), None).unwrap();
        let _hook = LiveAvHookGuard::push(std::ptr::null_mut(), counted_callback_hook);
        type Callback = extern "C" fn(u64, i32) -> i32;
        let call_a: Callback = unsafe { std::mem::transmute(a.fn_ptr) };
        let a_ud = a.userdata.expect("userdata callback carries its token");

        assert_eq!(call_a(a_ud, 5), 105);
        assert_eq!(callback_hits(0), 1);
        assert_eq!(callback_hits(1), 0);

        assert!(revoke_lease(a.token));
        let rejected = rejected_calls(sid);
        assert_eq!(call_a(a_ud, 6), i32::MIN);
        assert_eq!(rejected_calls(sid), rejected + 1);
        assert_eq!(callback_hits(0), 1, "revoked A closure body must not run");
        assert_eq!(callback_hits(1), 0);

        let b = register_lease(sid, 1, sig.clone(), cref(13092), None).unwrap();
        assert_ne!(a.token, b.token, "replacement B needs a fresh lease token");
        let call_b: Callback = unsafe { std::mem::transmute(b.fn_ptr) };
        let b_ud = b.userdata.expect("replacement callback carries its token");
        assert_eq!(call_b(b_ud, 7), 207);
        assert_eq!(callback_hits(1), 1);

        let rejected = rejected_calls(sid);
        assert_eq!(
            call_b(a_ud, 8),
            i32::MIN,
            "old token A must reject while replacement B is active"
        );
        assert_eq!(rejected_calls(sid), rejected + 1);
        assert_eq!(callback_hits(0), 1, "old A token must not enter any body");
        assert_eq!(callback_hits(1), 1, "old A token must not enter B body");
        assert_eq!(call_b(b_ud, 9), 209);
        assert_eq!(callback_hits(1), 2);
        assert!(
            !revoke_lease(a.token),
            "old A token must not revoke replacement B"
        );
        assert!(session_has_active_callbacks(sid));
        assert_eq!(call_b(b_ud, 10), 210);

        let rejected = rejected_calls(sid);
        set_session_generation(sid, 2);
        assert_eq!(
            call_b(b_ud, 11),
            i32::MIN,
            "B from the retired generation must not execute"
        );
        assert_eq!(rejected_calls(sid), rejected + 1);
        assert_eq!(callback_hits(1), 3);
        assert!(!session_has_active_callbacks(sid));
        assert!(
            !revoke_lease(b.token),
            "generation change must retire B rather than leave its slot live"
        );
        {
            let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                !reg.slots
                    .iter()
                    .any(|slot| slot.active && slot.session_id == sid),
                "generation change must retire old-generation lease slots"
            );
        }
        drop(_hook);
        drop_session(sid);
    }

    /// PLAN-1373 V-04: userdata-less pool trampolines must also become
    /// reusable after a generation change, while the retired token stays
    /// inert. Before the fix one old active slot kept its pool token forever
    /// and the 64th replacement registration failed.
    #[test]
    fn generation_change_releases_userdata_less_pool_slots() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::I32,
            userdata_pos: None,
            mode: CallbackMode::Sync,
        };
        let cref = ClosureRefV {
            func: 13091,
            sig: 0,
            env: 1,
            gen: 1,
        };
        let stale = register_lease(sid, 1, sig.clone(), cref, None).unwrap();
        assert!(stale.userdata.is_none());
        set_session_generation(sid, 2);
        assert!(!session_has_active_callbacks(sid));
        assert!(
            !revoke_lease(stale.token),
            "a retired token must no longer be able to mutate a lease"
        );
        let mut live = Vec::with_capacity(POOL_SIZE);
        for index in 0..POOL_SIZE {
            let lease = register_lease(sid, 2, sig.clone(), cref, None).unwrap_or_else(|error| {
                panic!("pool slot {index} should be free after generation change: {error}")
            });
            assert!(lease.userdata.is_none());
            live.push(lease);
        }
        assert!(session_has_active_callbacks(sid));
        assert!(matches!(
            register_lease(sid, 2, sig, cref, None),
            Err(error) if error.starts_with("foreign.callback-pool")
        ));
        drop(live);
        drop_session(sid);
    }

    /// PLAN-1373 V-04 failure boundary: a rejected registration must not
    /// publish a token or leave a live slot behind.
    #[test]
    fn failed_registration_does_not_publish_a_live_lease() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        let bad = CallbackSig {
            params: vec![CallbackVal::I32; 12],
            ret: CallbackVal::I32,
            userdata_pos: Some(12),
            mode: CallbackMode::Storable,
        };
        assert!(bad.validate().is_err());
        let error = match register_lease(
            sid,
            1,
            bad,
            ClosureRefV {
                func: 13091,
                sig: 0,
                env: 1,
                gen: 1,
            },
            None,
        ) {
            Ok(_) => panic!("an invalid callback signature must not register"),
            Err(error) => error,
        };
        assert!(!error.is_empty());
        assert!(!session_has_active_callbacks(sid));
        assert_eq!(last_lease_token(sid), None);
        {
            let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                !reg.slots
                    .iter()
                    .any(|slot| slot.active && slot.session_id == sid),
                "failed registration must not leave an active lease"
            );
        }
        drop_session(sid);
    }

    /// PLAN-1480 V-02: Reentrant callback must NEVER hold the registry lock
    /// across external code: inside an active callback hook we can register a
    /// nested lease, invoke it, and revoke it without deadlock.
    #[test]
    fn reentrant_callback_never_holds_registry_lock_across_external_call() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        struct ReenterCtx {
            sid: u64,
            nested_hits: std::sync::atomic::AtomicU32,
        }
        fn reenter_hook(
            ctx: *mut (),
            cref: ClosureRefV,
            _sig: &CallbackSig,
            args: &[BridgedArg],
        ) -> Result<Win64RawRet, (String, String)> {
            let ctx = unsafe { &*(ctx as *const ReenterCtx) };
            let [BridgedArg::I32(n)] = args else {
                return Err(("test".into(), format!("unexpected args {args:?}")));
            };
            if cref.func == 14801 {
                let inner_sig = CallbackSig {
                    params: vec![CallbackVal::I32],
                    ret: CallbackVal::I32,
                    userdata_pos: Some(0),
                    mode: CallbackMode::Sync,
                };
                let inner = register_lease(
                    ctx.sid,
                    1,
                    inner_sig,
                    ClosureRefV {
                        func: 14802,
                        sig: 0,
                        env: 1,
                        gen: 1,
                    },
                    None,
                )
                .map_err(|e| ("test".into(), e))?;
                let inner_fn: extern "C" fn(u64, i32) -> i32 =
                    unsafe { std::mem::transmute(inner.fn_ptr) };
                let out = inner_fn(inner.userdata.unwrap(), *n * 3);
                assert!(revoke_lease_for_session(ctx.sid, inner.token));
                Ok(Win64RawRet {
                    gp: (out as u32) as u64,
                    xmm: 0,
                })
            } else {
                ctx.nested_hits.fetch_add(1, Ordering::SeqCst);
                Ok(Win64RawRet {
                    gp: ((*n + 1) as u32) as u64,
                    xmm: 0,
                })
            }
        }
        let mut ctx = ReenterCtx {
            sid,
            nested_hits: std::sync::atomic::AtomicU32::new(0),
        };
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::I32,
            userdata_pos: Some(0),
            mode: CallbackMode::Sync,
        };
        let outer = register_lease(
            sid,
            1,
            sig,
            ClosureRefV {
                func: 14801,
                sig: 0,
                env: 1,
                gen: 1,
            },
            None,
        )
        .unwrap();
        let _hook = LiveAvHookGuard::push((&mut ctx as *mut ReenterCtx).cast(), reenter_hook);
        let outer_fn: extern "C" fn(u64, i32) -> i32 = unsafe { std::mem::transmute(outer.fn_ptr) };
        assert_eq!(outer_fn(outer.userdata.unwrap(), 21), 64);
        assert_eq!(ctx.nested_hits.load(Ordering::SeqCst), 1);
        assert_eq!(session_accounting(sid).in_flight_calls, 0);
        assert_eq!(session_accounting(sid).active_leases, 1);
        drop(_hook);
        drop_session(sid);
        assert_eq!(session_accounting(sid).active_leases, 0);
    }

    /// PLAN-1480 V-02: Registration checks session liveness and current
    /// generation; session B cannot revoke session A's lease token.
    #[test]
    fn closed_or_stale_generation_registration_rejected_and_cross_session_revoke_blocked() {
        let _serial = SERIAL.lock().unwrap();
        let sid_a = allocate_session_id(3);
        let sid_b = allocate_session_id(1);
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::I32,
            userdata_pos: Some(0),
            mode: CallbackMode::Storable,
        };
        let cref = ClosureRefV {
            func: 14803,
            sig: 0,
            env: 1,
            gen: 1,
        };

        // Stale generation (2 != 3) must fail before publishing any lease.
        let err_stale = register_lease(sid_a, 2, sig.clone(), cref, None)
            .err()
            .expect("stale gen must fail");
        assert!(
            err_stale.starts_with("foreign.callback-generation"),
            "{err_stale}"
        );
        assert_eq!(session_accounting(sid_a).active_leases, 0);

        // Valid registration in session A.
        let lease_a = register_lease(sid_a, 3, sig.clone(), cref, None).unwrap();
        assert_eq!(session_accounting(sid_a).active_leases, 1);

        // Session B must NOT be able to revoke session A's lease.
        assert!(!revoke_lease_for_session(sid_b, lease_a.token));
        assert_eq!(session_accounting(sid_a).active_leases, 1);

        // Session A can revoke its own lease.
        assert!(revoke_lease_for_session(sid_a, lease_a.token));
        assert_eq!(session_accounting(sid_a).active_leases, 0);

        // Dropped/closed session must reject new registrations.
        drop_session(sid_a);
        let err_closed = register_lease(sid_a, 3, sig, cref, None)
            .err()
            .expect("closed session must fail");
        assert!(
            err_closed.starts_with("foreign.callback-session"),
            "{err_closed}"
        );
        drop_session(sid_b);
    }

    /// PLAN-1480 V-02: A userdata-less 64-slot pool trampoline revoked while
    /// a provider call is still in flight blocks new entries immediately, keeps
    /// the in-flight call running to completion, and MUST NOT be reused until
    /// the in-flight provider stops invoking (in_flight == 0).
    #[test]
    fn pool_64_slot_inflight_blocks_reuse_until_provider_stops() {
        let _serial = SERIAL.lock().unwrap();
        let sid = allocate_session_id(1);
        let sig = CallbackSig {
            params: vec![CallbackVal::I32],
            ret: CallbackVal::I32,
            userdata_pos: None,
            mode: CallbackMode::Sync,
        };
        let cref = ClosureRefV {
            func: 14804,
            sig: 0,
            env: 1,
            gen: 1,
        };
        let entered = Arc::new(std::sync::Barrier::new(2));
        let release = Arc::new(std::sync::Barrier::new(2));
        struct BarrierCtx {
            entered: Arc<std::sync::Barrier>,
            release: Arc<std::sync::Barrier>,
        }
        fn blocking_hook(
            ctx: *mut (),
            _cref: ClosureRefV,
            _sig: &CallbackSig,
            args: &[BridgedArg],
        ) -> Result<Win64RawRet, (String, String)> {
            let ctx = unsafe { &*(ctx as *const BarrierCtx) };
            let [BridgedArg::I32(n)] = args else {
                return Err(("test".into(), "bad args".into()));
            };
            ctx.entered.wait();
            ctx.release.wait();
            Ok(Win64RawRet {
                gp: ((*n * 3) as u32) as u64,
                xmm: 0,
            })
        }

        let first = register_lease(sid, 1, sig.clone(), cref, None).unwrap();
        let fn_ptr = first.fn_ptr;
        let first_tok = first.token;
        let entered_w = entered.clone();
        let release_w = release.clone();
        let sig_w = sig.clone();
        let worker = std::thread::spawn(move || {
            // Note: Live hook runs on the owner thread, so run on this thread by
            // keeping owner_thread == main and using a second thread to revoke & probe!
            entered_w.wait();
            // Revoke slot 0 while main thread is in flight inside blocking_hook!
            assert!(revoke_lease_for_session(sid, first_tok));
            // New call on revoked trampoline fails closed immediately.
            let cb: extern "C" fn(i32) -> i32 = unsafe { std::mem::transmute(fn_ptr) };
            assert_eq!(cb(7), i32::MIN);
            // All 63 OTHER pool slots can be registered, but the 64th MUST fail
            // with `foreign.callback-pool` because slot 0 is still in flight!
            let mut others = Vec::with_capacity(POOL_SIZE - 1);
            for _ in 0..(POOL_SIZE - 1) {
                others.push(register_lease(sid, 1, sig_w.clone(), cref, None).unwrap());
            }
            let blocked_64th = register_lease(sid, 1, sig_w.clone(), cref, None)
                .err()
                .expect("in-flight pool slot must not be reused before provider returns");
            assert!(
                blocked_64th.starts_with("foreign.callback-pool"),
                "{blocked_64th}"
            );
            assert_eq!(global_pool_in_use(), POOL_SIZE);
            // Allow the in-flight provider call to finish.
            release_w.wait();
            others
        });

        let mut bctx = BarrierCtx {
            entered: entered.clone(),
            release: release.clone(),
        };
        let _hook = LiveAvHookGuard::push((&mut bctx as *mut BarrierCtx).cast(), blocking_hook);
        let cb: extern "C" fn(i32) -> i32 = unsafe { std::mem::transmute(fn_ptr) };
        assert_eq!(cb(21), 63);
        drop(_hook);

        let others = worker.join().unwrap();
        // Now that the in-flight call returned, the 64th slot is safely reusable!
        let reused_64th = register_lease(sid, 1, sig, cref, None).unwrap();
        assert_eq!(reused_64th.fn_ptr, fn_ptr);
        assert_eq!(global_pool_in_use(), POOL_SIZE);
        drop(others);
        drop(reused_64th);
        drop_session(sid);
        assert_eq!(global_pool_in_use(), 0);
        assert_eq!(session_accounting(sid).active_leases, 0);
        assert_eq!(session_accounting(sid).in_flight_calls, 0);
    }
}
