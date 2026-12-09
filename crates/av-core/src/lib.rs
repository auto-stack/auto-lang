//! auto-av-core — PLAN-798 correctness layer for the limited AV execution
//! profile (`av.core-i32/1`).
//!
//! Layers, in dependency order:
//! - [`contract`]: frozen identities, budgets and the outcome taxonomy.
//! - [`mir`]: the Typed MIR data model (explicit basic blocks, typed mutable
//!   local/temp slots, unique terminators) plus per-function units.
//! - [`mir_verify`]: the MIR verifier — the ONLY constructor of `CheckedMir`.
//! - [`abc`]: the versioned ABC wire codec (little-endian, paged).
//! - [`abc_verify`]: shape→CFG→init→signature admission producing the
//!   `LoadedModule`; AV executes nothing unverified.
//! - [`av`]: the AV executor with an explicit frame/slot stack (guest
//!   recursion never rides the host stack), fuel, frames, wall, slot-byte and
//!   cancellation budgets.
//!
//! Normal dependencies are `ace-foreign-contract` (shared declaration data)
//! and `serde_json`; there is no auto-lang/UI/man/Cranelift dependency. The
//! HIR adapter, cache and native cross-check live in `ace-av` (formerly
//! `auto-av-probe`).

pub mod abc;
pub mod abc_verify;
pub mod av;
pub mod callback_bridge;
pub mod clock;
pub mod closures;
pub mod compact_abc;
pub mod contract;
// PLAN-824 `av.dynamic/1` (T-02 core window): the DynValue container and
// the portable freeze/restore codec — same-source files previously
// compiled only by the parallel/824 harness; the harness keeps working
// (its #[path] copies compile against the same sources).
pub mod dynamic;
pub mod function_code;
pub mod instr_spec;
pub mod layout;
pub mod lifecycle;
pub mod loaded_program;
pub mod mir;
pub mod mir_verify;
pub mod owned_text;
pub mod ownership;
pub mod place;
pub mod portable;
pub mod program_snapshot;
pub mod span_map;

pub use abc::{decode_abc, encode_abc, AbcDecodeError, DecodedAbc};
pub use abc_verify::{
    admit_unit_mir, verify_abc, verify_abc_bytes, verify_compact_abc, verify_compact_abc_bytes,
    AbcAdmissionError, LoadedModule,
};
pub use av::{
    execute, execute_entry, execute_entry_reference, execute_platform, execute_program,
    execute_program_entry_args, execute_program_entry_args_with_hosts,
    execute_program_entry_args_with_http, execute_program_entry_at,
    execute_program_http_resumable, execute_program_http_resumable_with_widget_host,
    execute_program_platform, HttpEntryOutcome, SuspendedHttp,
    execute_program_reference, execute_program_steps, execute_program_steps_after_init,
    execute_program_text_platform, execute_reference, resume_program, CancelCheck, CancelFlag,
    DebugFrame, DebugLocal, DebugPosition, DebugSnapshot, EntryArg, ExecLimits, ExecTrace,
    PausedRun, PlatformSessionSummary, SteppedOutcome,
};
pub use compact_abc::{
    decode_compact_abc, encode_compact_abc, DecodedCompactAbc, COMPACT_ABC_MAGIC,
    COMPACT_ABC_PROFILE, COMPACT_ABC_SCHEMA, COMPACT_ABC_VERSION,
};
pub use contract::{
    AvSemanticsVersion, ExecOutcome, MirSemanticsVersion, ResourceKind, SpanInfo, TrapKind, Value,
    ABC_SCHEMA, AV_PROFILE, MIR_SCHEMA, PRODUCER_ID,
};
pub use function_code::{FunctionCode, SharedFunctionCode};
pub use mir::{MirModule, MirModuleUncheckedMarker, TraceEvent};
pub use mir_verify::{verify_mir, verify_mir_with_deadline, CheckedMir, MirVerifyError};
pub use program_snapshot::{
    BindingTarget, LazyCompileHook, LazyCompileOutput, LazyCompileRequest, LazyGlobalDef,
    LazyUnitId, ProgramSnapshot,
};
pub use span_map::SpanSegments;
pub mod foreign_exec;
pub mod frame_allocation;

/// PLAN-982: configuration document container/value primitives
/// (`config.document/1`) — host-side evaluation under an explicit session.
pub mod config_document;
/// Typed native host import contract (PLAN-863).
pub mod host;
pub mod http_client;
pub mod json_value;
pub mod math_value;
pub mod shell_host;
pub mod widget_host;
pub mod widget_identity;
// PLAN-981（IF-981-GFX-HOST-PORT）：AGE 图形宿主派发接面。
pub mod age_gfx;
/// Checked platform I/O and OS memory region primitives (PLAN-1039).
pub mod platform_io;
