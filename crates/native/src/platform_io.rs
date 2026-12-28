//! PLAN-1039: Native Win64 COFF shim & PE dependency/symbol audit for
//! `platform.io/1` and `platform.mem/1`.
//!
//! Emits `mn-platform-shim` directly via Cranelift COFF (`x86_64-pc-windows-msvc`),
//! holding a `.bss` ledger (`mn_pio_state`) and importing ONLY `kernel32.dll`
//! Win32 entrypoints (`GetStdHandle`, `WriteFile`, `GetLastError`,
//! `GetSystemInfo`, `VirtualAlloc`, `VirtualFree`) with ZERO libc/ucrtbase/
//! `malloc`/`free`/`std::io`.

/// The same HOST declarations apply to native tools producing portable ABC.
pub use ace_av_core::platform_io::{lookup_symbol, MAX_PLATFORM_IMPORTS};

use crate::emit::{make_isa, WINCALL};
use crate::MnError;
use ace_av_core::platform_io::{
    PlatformOpKind, ERR_ALREADY_RELEASED, ERR_BORROWED, ERR_BUDGET, ERR_INVALID_BOUNDS,
    ERR_INVALID_HANDLE, ERR_INVALID_VALUE, ERR_OS_FAILED, ERR_UNSUPPORTED, ERR_WRONG_ORIGIN,
    MAX_OS_REGION_BYTES, MAX_PLATFORM_CALL_BYTES, MAX_PLATFORM_RUN_BYTES,
};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, InstBuilder, MemFlags, Signature, StackSlotData, StackSlotKind, Value,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, DataDescription, DataId, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

pub(crate) const MAX_NATIVE_SLOTS: usize = 1024;
pub(crate) const STATE_HEADER_BYTES: usize = 64;
pub(crate) const SLOT_BYTES: usize = 96;
pub(crate) const STATE_BYTES: usize = STATE_HEADER_BYTES + MAX_NATIVE_SLOTS * SLOT_BYTES;
/// PLAN-1065: per-dir-slot staging for the `FindFirstFileW` first entry
/// (cFileName ≤ 260 UTF-16 units; 520 bytes + slack).
pub(crate) const DIR_STAGE_UNIT_BYTES: usize = 520;
/// PLAN-1065: fixed .bss scratch areas for the large sys973 buffers
/// (env name/value, canonical final path, spawn cmdline — 32,768 UTF-16
/// units each, the AV parity cap). They live in the state, NOT on the
/// stack: the PE's small default stack reserve cannot take 2×64KB
/// frames, and platform calls are single-threaded/non-reentrant.
pub(crate) const STATE_SCRATCH_COUNT: usize = 4;
pub(crate) const STATE_SCRATCH_BYTES: usize = 65_568;
pub(crate) const STATE_TOTAL_BYTES: usize = STATE_BYTES
    + MAX_NATIVE_SLOTS * DIR_STAGE_UNIT_BYTES
    + STATE_SCRATCH_COUNT * STATE_SCRATCH_BYTES;

/// Address of .bss scratch slot `idx` (0..STATE_SCRATCH_COUNT).
pub(crate) fn state_scratch_ptr(
    om: &mut cranelift_object::ObjectModule,
    fb: &mut cranelift_frontend::FunctionBuilder<'_>,
    state: cranelift_module::DataId,
    idx: usize,
) -> cranelift_codegen::ir::Value {
    debug_assert!(idx < STATE_SCRATCH_COUNT);
    let base = state_ptr(om, state, fb);
    let off =
        (STATE_BYTES + MAX_NATIVE_SLOTS * DIR_STAGE_UNIT_BYTES + idx * STATE_SCRATCH_BYTES) as i64;
    fb.ins().iadd_imm(base, off)
}

// Header field byte offsets inside `mn_pio_state`
pub(crate) const H_NEXT_GEN: i32 = 0; // i32
pub(crate) const H_LAST_OS_ERROR: i32 = 4; // i32
pub(crate) const H_PAGE_SIZE: i32 = 8; // i32
pub(crate) const H_ALLOC_GRANULARITY: i32 = 12; // i32
pub(crate) const H_WRITTEN_TOTAL: i32 = 16; // i64
pub(crate) const H_LIVE_MAPPED: i32 = 24; // i64
pub(crate) const H_NUM_SLOTS: i32 = 32; // i32
pub(crate) const H_BYTES_WRITTEN_TMP: i32 = 36; // i32
pub(crate) const H_READ_TOTAL: i32 = 40; // i64 (PLAN-1065: run read budget)
pub(crate) const H_LAST_CLOCK_HI: i32 = 48; // i32 (PLAN-1065: clock_hi)

// Per-slot field byte offsets (stride 96 bytes)
pub(crate) const S_KIND: i32 = 0; // i32 (0=empty, 1=StdStream, 2=OsMemRegion)
pub(crate) const S_RELEASED: i32 = 4; // i32
pub(crate) const S_GEN: i32 = 8; // i32
pub(crate) const S_BORROW: i32 = 12; // i32
pub(crate) const S_OS_PTR: i32 = 16; // i64
pub(crate) const S_LOGICAL_LEN: i32 = 24; // i64
pub(crate) const S_MAPPED_LEN: i32 = 32; // i64
pub(crate) const S_STREAM_ID: i32 = 40; // i32 (-10 stdin, -11 stdout, -12 stderr)
pub(crate) const S_LAST_HI: i32 = 44; // i32 (OsFile: high 32 of last 64-bit result)
pub(crate) const S_PROC_JOB: i32 = 48; // i64 (OsProcess: kill-on-close job)
pub(crate) const S_PROC_OUT: i32 = 56; // i64 (OsProcess: stdout read end; 0 = no capture)
pub(crate) const S_PROC_ERR: i32 = 64; // i64 (OsProcess: stderr read end)
pub(crate) const S_DIR_PENDING: i32 = 72; // i32 (OsDir: 1 = first entry staged)
pub(crate) const S_DIR_PENDING_LEN: i32 = 76; // i32 (OsDir: staged unit count)

pub(crate) const KIND_STREAM: i64 = 1;
pub(crate) const KIND_MEM: i64 = 2;
pub(crate) const KIND_FILE: i64 = 3;
pub(crate) const KIND_DIR: i64 = 4;
pub(crate) const KIND_PROC: i64 = 5;

const MEM_COMMIT_RESERVE: i64 = 0x3000;
const PAGE_READWRITE: i64 = 0x04;
const MEM_RELEASE: i64 = 0x8000;

// SYSTEM_INFO x64 field offsets (matches av-core::platform_io::win32::SYSTEM_INFO)
const SYSINFO_BYTES: u32 = 48;
const SYSINFO_PAGE_SIZE_OFF: i32 = 4;
const SYSINFO_GRANULARITY_OFF: i32 = 40;

/// File and memory operations use the single native platform ledger. The
/// scheduler serializes their calls so helper scratch and origin checks
/// remain coherent across task chains.
pub(crate) fn scheduler_supports(kind: PlatformOpKind) -> bool {
    use PlatformOpKind::*;
    matches!(
        kind,
        MemPageSize
            | MemAllocGranularity
            | MemAlloc
            | MemFree
            | MemLogicalLen
            | MemMappedLen
            | MemBorrow
            | MemUnborrow
            | MemReadU8
            | MemWriteU8
            | FileOpenW16
            | FileReadSome
            | FileWriteSome
            | FileSeek
            | FileTell
            | FileHi
            | FileSize
            | FileMtimeMs
            | FileFlush
            | FileClose
            | PathAttrsW16
            | FileDeleteW16
            | SleepMs
            | IoLastError
            | NetTcpConnect
            | NetTcpWriteSome
            | NetTcpWriteRegion
            | NetTcpReadInto
            | NetTcpClose
            | NetTcpListen
            | NetTcpAccept
            | NetTcpLocalPort
    )
}

pub fn shim_symbol_for(kind: PlatformOpKind) -> &'static str {
    match kind {
        PlatformOpKind::IoStdout => "mn_pio_stdout",
        PlatformOpKind::IoStderr => "mn_pio_stderr",
        PlatformOpKind::IoWriteSome => "mn_pio_write_some",
        PlatformOpKind::IoWriteSomeSlice => "mn_pio_write_some_slice",
        PlatformOpKind::IoLastError => "mn_pio_last_error",
        PlatformOpKind::MemPageSize => "mn_pio_mem_page_size",
        PlatformOpKind::MemAllocGranularity => "mn_pio_mem_alloc_granularity",
        PlatformOpKind::MemAlloc => "mn_pio_mem_alloc",
        PlatformOpKind::MemFree => "mn_pio_mem_free",
        PlatformOpKind::MemLogicalLen => "mn_pio_mem_logical_len",
        PlatformOpKind::MemMappedLen => "mn_pio_mem_mapped_len",
        PlatformOpKind::MemBorrow => "mn_pio_mem_borrow",
        PlatformOpKind::MemUnborrow => "mn_pio_mem_unborrow",
        PlatformOpKind::MemWriteU8 => "mn_pio_mem_write_u8",
        PlatformOpKind::MemReadU8 => "mn_pio_mem_read_u8",
        // PLAN-1147 T-03: byte-buffer / checked-range ops — symbol-shape
        // only on this lane; the shim below is the named-unsupported stub.
        PlatformOpKind::MemBufStat => "mn_pio_mem_buf_stat",
        PlatformOpKind::MemBufSetLen => "mn_pio_mem_buf_set_len",
        PlatformOpKind::MemBufSetPos => "mn_pio_mem_buf_set_pos",
        PlatformOpKind::MemBufEpoch => "mn_pio_mem_buf_epoch",
        PlatformOpKind::MemBufReset => "mn_pio_mem_buf_reset",
        PlatformOpKind::MemViewCheck => "mn_pio_mem_view_check",
        PlatformOpKind::MemViewReadU8 => "mn_pio_mem_view_read_u8",
        PlatformOpKind::MemViewWriteU8 => "mn_pio_mem_view_write_u8",
        // PLAN-1147 T-06: the transfer budget is ledger state; the AC shim
        // keeps the named-unsupported stub until the lane carries it.
        PlatformOpKind::TransferBegin => "mn_pio_transfer_begin",
        PlatformOpKind::TransferEnd => "mn_pio_transfer_end",
        PlatformOpKind::TransferStat => "mn_pio_transfer_stat",
        // PLAN-1040 Linux probe seam shims (raw syscall marshalling).
        PlatformOpKind::ProbeOpenat => "mn_pio_probe_openat",
        PlatformOpKind::ProbeWriteFd => "mn_pio_probe_write_fd",
        PlatformOpKind::ProbeClose => "mn_pio_probe_close",
        // PLAN-1041 Windows text-console classification + Unicode write.
        PlatformOpKind::IoConsoleKind => "mn_pio_console_kind",
        PlatformOpKind::IoConsoleWrite16 => "mn_pio_console_write16",
        PlatformOpKind::NetTcpConnect => "mn_pio_net_connect",
        PlatformOpKind::NetTcpWriteSome => "mn_pio_net_write_some",
        PlatformOpKind::NetTcpWriteRegion => "mn_pio_net_write_region",
        PlatformOpKind::NetTcpReadInto => "mn_pio_net_read_into",
        PlatformOpKind::NetTcpReadIntoDeadline => "mn_pio_net_read_into_deadline",
        PlatformOpKind::NetTcpWriteRegionDeadline => "mn_pio_net_write_region_deadline",
        PlatformOpKind::NetTcpClose => "mn_pio_net_close",
        PlatformOpKind::NetTcpListen => "mn_pio_net_listen",
        PlatformOpKind::NetTcpAccept => "mn_pio_net_accept",
        PlatformOpKind::NetTcpLocalPort => "mn_pio_net_local_port",
        PlatformOpKind::NetTlsConnect => "mn_pio_net_tls_connect",
        PlatformOpKind::NetTlsWriteRegionDeadline => "mn_pio_net_tls_write_region_deadline",
        PlatformOpKind::NetTlsReadIntoDeadline => "mn_pio_net_tls_read_into_deadline",
        PlatformOpKind::NetTlsCancel => "mn_pio_net_tls_cancel",
        PlatformOpKind::NetTlsClose => "mn_pio_net_tls_close",
        PlatformOpKind::NetTcpListenerClose => "mn_pio_net_tcp_listener_close",
        PlatformOpKind::NetPollReady => "mn_pio_net_poll_ready",
        PlatformOpKind::IoStdinReadSome => "mn_pio_io_stdin_read_some",
        PlatformOpKind::ProcSpawnInDirW16 => "mn_pio_proc_spawn_in_dir_w16",
        PlatformOpKind::ProcSpawnInDirBytes => "mn_pio_proc_spawn_in_dir_bytes",
        // PLAN-973 system-resource ops (symbol = mn_pio_<callee>).
        PlatformOpKind::IoStdin => "mn_pio_stdin",
        PlatformOpKind::FileOpenW16 => "mn_pio_file_open_w16",
        PlatformOpKind::FileOpenBytes => "mn_pio_file_open_bytes",
        PlatformOpKind::FileReadSome => "mn_pio_file_read_some",
        PlatformOpKind::FileWriteSome => "mn_pio_file_write_some",
        PlatformOpKind::FileReadSomeDeadline => "mn_pio_file_read_some_deadline",
        PlatformOpKind::FileWriteSomeDeadline => "mn_pio_file_write_some_deadline",
        PlatformOpKind::FileStageRegisterW16 => "mn_pio_file_stage_register_w16",
        PlatformOpKind::FileSeek => "mn_pio_file_seek",
        PlatformOpKind::FileTell => "mn_pio_file_tell",
        PlatformOpKind::FileHi => "mn_pio_file_hi",
        PlatformOpKind::FileSize => "mn_pio_file_size",
        PlatformOpKind::FileMtimeMs => "mn_pio_file_mtime_ms",
        PlatformOpKind::FileFlush => "mn_pio_file_flush",
        PlatformOpKind::FileClose => "mn_pio_file_close",
        PlatformOpKind::PathAttrsW16 => "mn_pio_path_attrs_w16",
        PlatformOpKind::PathAttrsBytes => "mn_pio_path_attrs_bytes",
        PlatformOpKind::FileDeleteW16 => "mn_pio_file_delete_w16",
        PlatformOpKind::FileDeleteBytes => "mn_pio_file_delete_bytes",
        PlatformOpKind::DirCreateW16 => "mn_pio_dir_create_w16",
        PlatformOpKind::DirCreateBytes => "mn_pio_dir_create_bytes",
        PlatformOpKind::DirDeleteW16 => "mn_pio_dir_delete_w16",
        PlatformOpKind::DirDeleteBytes => "mn_pio_dir_delete_bytes",
        PlatformOpKind::FileReplaceW16 => "mn_pio_file_replace_w16",
        PlatformOpKind::FilePublishW16 => "mn_pio_file_publish_w16",
        PlatformOpKind::FileReplaceBytes => "mn_pio_file_replace_bytes",
        PlatformOpKind::CanonicalW16 => "mn_pio_canonical_w16",
        PlatformOpKind::CanonicalBytes => "mn_pio_canonical_bytes",
        PlatformOpKind::DirOpenW16 => "mn_pio_dir_open_w16",
        PlatformOpKind::DirNextW16 => "mn_pio_dir_next_w16",
        PlatformOpKind::DirClose => "mn_pio_dir_close",
        PlatformOpKind::DirOpenBytes => "mn_pio_dir_open_bytes",
        PlatformOpKind::DirFillBytes => "mn_pio_dir_fill_bytes",
        PlatformOpKind::EnvGetW16 => "mn_pio_env_get_w16",
        PlatformOpKind::EnvSetW16 => "mn_pio_env_set_w16",
        PlatformOpKind::EnvRemoveW16 => "mn_pio_env_remove_w16",
        PlatformOpKind::EnvGetBytes => "mn_pio_env_get_bytes",
        PlatformOpKind::ClockUnixMs => "mn_pio_clock_unix_ms",
        PlatformOpKind::ClockMonoMs => "mn_pio_clock_mono_ms",
        PlatformOpKind::ClockHi => "mn_pio_clock_hi",
        PlatformOpKind::SleepMs => "mn_pio_sleep_ms",
        PlatformOpKind::RandFill => "mn_pio_rand_fill",
        PlatformOpKind::ProcSpawnW16 => "mn_pio_proc_spawn_w16",
        PlatformOpKind::ProcSpawnBytes => "mn_pio_proc_spawn_bytes",
        PlatformOpKind::ProcPipeRead => "mn_pio_proc_pipe_read",
        PlatformOpKind::ProcWait => "mn_pio_proc_wait",
        PlatformOpKind::ProcRelease => "mn_pio_proc_release",
        PlatformOpKind::ProcExit => "mn_pio_proc_exit",
        PlatformOpKind::ProcCmdlineW16 => "mn_pio_proc_cmdline_w16",
        // PLAN-982 (Q-982-2 (a) step 1): the host-provided per-run argv op
        // has NO native shim (it only exists in a hosted run); standalone
        // binaries route to the cmdline fallback via the same symbol-shape
        // stub returning "unsupported".
        PlatformOpKind::ProcRunArgvW16 => "mn_pio_proc_run_argv_w16",
        PlatformOpKind::ProcCmdlineFillBytes => "mn_pio_proc_cmdline_fill_bytes",
        PlatformOpKind::ProcCwdW16 => "mn_pio_proc_cwd_w16",
        PlatformOpKind::ProcCwdBytes => "mn_pio_proc_cwd_bytes",
        PlatformOpKind::ProcChdirW16 => "mn_pio_proc_chdir_w16",
        PlatformOpKind::ProcChdirBytes => "mn_pio_proc_chdir_bytes",
        PlatformOpKind::ProcSpawnPipedW16 => "mn_pio_proc_spawn_piped_w16",
        PlatformOpKind::ProcSpawnPipedBytes => "mn_pio_proc_spawn_piped_bytes",
        PlatformOpKind::ProcPipeWrite => "mn_pio_proc_pipe_write",
        PlatformOpKind::ProcPipeClose => "mn_pio_proc_pipe_close",
        PlatformOpKind::ProcTryWait => "mn_pio_proc_try_wait",
        PlatformOpKind::ProcKill => "mn_pio_proc_kill",
        PlatformOpKind::SignalInstall => "mn_pio_signal_install",
        PlatformOpKind::SignalPoll => "mn_pio_signal_poll",
        PlatformOpKind::SignalRaiseSelf => "mn_pio_signal_raise_self",
        PlatformOpKind::TtyIsTty => "mn_pio_tty_is_tty",
        PlatformOpKind::TtySize => "mn_pio_tty_size",
        PlatformOpKind::TtySetRaw => "mn_pio_tty_set_raw",
        // PLAN-1241: OS threads, hardware atomics & futex.
        PlatformOpKind::ThreadQuery => "mn_pio_thread_query",
        PlatformOpKind::ThreadParkTimeout => "mn_pio_thread_park_timeout",
        PlatformOpKind::ThreadUnpark => "mn_pio_thread_unpark",
        PlatformOpKind::ThreadSpawnWork => "mn_pio_thread_spawn_work",
        PlatformOpKind::ThreadJoin => "mn_pio_thread_join",
        PlatformOpKind::ThreadIsFinished => "mn_pio_thread_is_finished",
        PlatformOpKind::ThreadRelease => "mn_pio_thread_release",
        PlatformOpKind::AtomicNew => "mn_pio_atomic_new",
        PlatformOpKind::AtomicLoad => "mn_pio_atomic_load",
        PlatformOpKind::AtomicStore => "mn_pio_atomic_store",
        PlatformOpKind::AtomicSwap => "mn_pio_atomic_swap",
        PlatformOpKind::AtomicCas => "mn_pio_atomic_cas",
        PlatformOpKind::AtomicFetchAdd => "mn_pio_atomic_fetch_add",
        PlatformOpKind::AtomicWait => "mn_pio_atomic_wait",
        PlatformOpKind::AtomicWake => "mn_pio_atomic_wake",
        PlatformOpKind::AtomicRelease => "mn_pio_atomic_release",
        // PLAN-1242: UDP, IPC, DNS, socket options & TLS server.
        PlatformOpKind::NetUdpBind => "mn_pio_net_udp_bind",
        PlatformOpKind::NetUdpSendTo => "mn_pio_net_udp_send_to",
        PlatformOpKind::NetUdpRecvFrom => "mn_pio_net_udp_recv_from",
        PlatformOpKind::NetUdpCtrl => "mn_pio_net_udp_ctrl",
        PlatformOpKind::NetIpcOpen => "mn_pio_net_ipc_open",
        PlatformOpKind::NetIpcAccept => "mn_pio_net_ipc_accept",
        PlatformOpKind::NetIpcIo => "mn_pio_net_ipc_io",
        PlatformOpKind::NetDnsResolve => "mn_pio_net_dns_resolve",
        PlatformOpKind::NetSockOpt => "mn_pio_net_sock_opt",
        PlatformOpKind::NetTlsSrvOpen => "mn_pio_net_tls_srv_open",
        PlatformOpKind::NetTlsSrvIo => "mn_pio_net_tls_srv_io",
        PlatformOpKind::FsLinkOp => "mn_pio_fs_link_op",
        PlatformOpKind::FsAttrOp => "mn_pio_fs_attr_op",
        PlatformOpKind::FsLockOp => "mn_pio_fs_lock_op",
        PlatformOpKind::FsMmapOpen => "mn_pio_fs_mmap_open",
        PlatformOpKind::FsMmapCtrl => "mn_pio_fs_mmap_ctrl",
        PlatformOpKind::FsWatchOp => "mn_pio_fs_watch_op",
        PlatformOpKind::SysInfoStr => "mn_pio_sys_info_str",
        PlatformOpKind::SysInfoI32 => "mn_pio_sys_info_i32",
        PlatformOpKind::DlOpen => "mn_pio_dl_open",
        PlatformOpKind::DlSym => "mn_pio_dl_sym",
        PlatformOpKind::DlCall => "mn_pio_dl_call",
        PlatformOpKind::DlClose => "mn_pio_dl_close",
        PlatformOpKind::SqliteOpen => "mn_pio_sqlite_open",
        PlatformOpKind::SqliteClose => "mn_pio_sqlite_close",
        PlatformOpKind::SqliteExec => "mn_pio_sqlite_exec",
        PlatformOpKind::SqlitePrepare => "mn_pio_sqlite_prepare",
        PlatformOpKind::SqliteBindInt => "mn_pio_sqlite_bind_int",
        PlatformOpKind::SqliteBindText => "mn_pio_sqlite_bind_text",
        PlatformOpKind::SqliteBindNull => "mn_pio_sqlite_bind_null",
        PlatformOpKind::SqliteStep => "mn_pio_sqlite_step",
        PlatformOpKind::SqliteColumnCount => "mn_pio_sqlite_column_count",
        PlatformOpKind::SqliteColumnType => "mn_pio_sqlite_column_type",
        PlatformOpKind::SqliteColumnInt => "mn_pio_sqlite_column_int",
        PlatformOpKind::SqliteColumnTextInto => "mn_pio_sqlite_column_text_into",
        PlatformOpKind::SqliteReset => "mn_pio_sqlite_reset",
        PlatformOpKind::SqliteFinalize => "mn_pio_sqlite_finalize",
        PlatformOpKind::SqliteLastErrorInto => "mn_pio_sqlite_last_error_into",
        PlatformOpKind::ViewLen => "mn_pio_view_len",
        PlatformOpKind::ViewAt => "mn_pio_view_at",
        PlatformOpKind::ViewSlice => "mn_pio_view_slice",
        PlatformOpKind::ViewShare => "mn_pio_view_share",
        PlatformOpKind::ViewMaterialize => "mn_pio_view_materialize",
        PlatformOpKind::ViewBufAt => "mn_pio_view_buf_at",
        PlatformOpKind::ViewBufFree => "mn_pio_view_buf_free",
        PlatformOpKind::ViewClose => "mn_pio_view_close",
    }
}

/// PLAN-973: true for the system-resource op kinds. The shim emitters
/// install the named-unsupported stub set for these (a REAL body per op
/// lands with its AC increment; a stub is an honest named rejection, never
/// a silent fallback).
pub fn is_sys973_kind(kind: PlatformOpKind) -> bool {
    use PlatformOpKind::*;
    matches!(
        kind,
        IoStdin
            | FileOpenW16
            | FileOpenBytes
            | FileReadSome
            | FileWriteSome
            | FileSeek
            | FileTell
            | FileHi
            | FileSize
            | FileMtimeMs
            | FileFlush
            | FileClose
            | PathAttrsW16
            | PathAttrsBytes
            | FileDeleteW16
            | FileDeleteBytes
            | DirCreateW16
            | DirCreateBytes
            | DirDeleteW16
            | DirDeleteBytes
            | FileReplaceW16
            | FileReplaceBytes
            | CanonicalW16
            | CanonicalBytes
            | DirOpenW16
            | DirNextW16
            | DirClose
            | DirOpenBytes
            | DirFillBytes
            | EnvGetW16
            | EnvSetW16
            | EnvRemoveW16
            | EnvGetBytes
            | ClockUnixMs
            | ClockMonoMs
            | ClockHi
            | SleepMs
            | RandFill
            | ProcSpawnW16
            | ProcSpawnBytes
            | ProcPipeRead
            | ProcWait
            | ProcRelease
            | ProcExit
            | ProcCmdlineW16
            | ProcRunArgvW16
            | ProcCmdlineFillBytes
            | ProcCwdW16
            | ProcCwdBytes
            | ProcChdirW16
            | ProcChdirBytes
            // PLAN-1147 T-03: scalar-only (i32 in/out) — marshalled straight
            // from the frozen op table like the other scalar sys973 kinds.
            | MemBufStat
            | MemBufSetLen
            | MemBufSetPos
            | MemBufEpoch
            | MemBufReset
            | MemViewCheck
            | MemViewReadU8
            | MemViewWriteU8
            | ProcSpawnPipedW16
            | ProcSpawnPipedBytes
            | ProcPipeWrite
            | ProcPipeClose
            | ProcTryWait
            | ProcKill
            | SignalInstall
            | SignalPoll
            | SignalRaiseSelf
            | TtyIsTty
            | TtySize
            | TtySetRaw
            | NetPollReady
            | ThreadQuery
            | ThreadParkTimeout
            | ThreadUnpark
            | ThreadSpawnWork
            | ThreadJoin
            | ThreadIsFinished
            | ThreadRelease
            | AtomicNew
            | AtomicLoad
            | AtomicStore
            | AtomicSwap
            | AtomicCas
            | AtomicFetchAdd
            | AtomicWait
            | AtomicWake
            | AtomicRelease
            | NetUdpBind
            | NetUdpSendTo
            | NetUdpRecvFrom
            | NetUdpCtrl
            | NetIpcOpen
            | NetIpcAccept
            | NetIpcIo
            | NetDnsResolve
            | NetSockOpt
            | NetTlsSrvOpen
            | NetTlsSrvIo
            | FsLinkOp
            | FsAttrOp
            | FsLockOp
            | FsMmapOpen
            | FsMmapCtrl
            | FsWatchOp
            | SysInfoStr
            | SysInfoI32
            | DlOpen
            | DlSym
            | DlCall
            | DlClose
            | SqliteOpen
            | SqliteClose
            | SqliteExec
            | SqlitePrepare
            | SqliteBindInt
            | SqliteBindText
            | SqliteBindNull
            | SqliteStep
            | SqliteColumnCount
            | SqliteColumnType
            | SqliteColumnInt
            | SqliteColumnTextInto
            | SqliteReset
            | SqliteFinalize
            | SqliteLastErrorInto
            | ViewLen
            | ViewAt
            | ViewSlice
            | ViewShare
            | ViewMaterialize
            | ViewBufAt
            | ViewBufFree
            | ViewClose
    )
}

/// The sys973 kinds in op-table order (stub emission set).
pub const SYS973_KINDS: &[PlatformOpKind] = &[
    PlatformOpKind::IoStdin,
    PlatformOpKind::FileOpenW16,
    PlatformOpKind::FileOpenBytes,
    PlatformOpKind::FileReadSome,
    PlatformOpKind::FileWriteSome,
    PlatformOpKind::FileSeek,
    PlatformOpKind::FileTell,
    PlatformOpKind::FileHi,
    PlatformOpKind::FileSize,
    PlatformOpKind::FileMtimeMs,
    PlatformOpKind::FileFlush,
    PlatformOpKind::FileClose,
    PlatformOpKind::PathAttrsW16,
    PlatformOpKind::PathAttrsBytes,
    PlatformOpKind::FileDeleteW16,
    PlatformOpKind::FileDeleteBytes,
    PlatformOpKind::DirCreateW16,
    PlatformOpKind::DirCreateBytes,
    PlatformOpKind::DirDeleteW16,
    PlatformOpKind::DirDeleteBytes,
    PlatformOpKind::FileReplaceW16,
    PlatformOpKind::FileReplaceBytes,
    PlatformOpKind::CanonicalW16,
    PlatformOpKind::CanonicalBytes,
    PlatformOpKind::DirOpenW16,
    PlatformOpKind::DirNextW16,
    PlatformOpKind::DirClose,
    PlatformOpKind::DirOpenBytes,
    PlatformOpKind::DirFillBytes,
    PlatformOpKind::EnvGetW16,
    PlatformOpKind::EnvSetW16,
    PlatformOpKind::EnvRemoveW16,
    PlatformOpKind::EnvGetBytes,
    PlatformOpKind::ClockUnixMs,
    PlatformOpKind::ClockMonoMs,
    PlatformOpKind::ClockHi,
    PlatformOpKind::SleepMs,
    PlatformOpKind::RandFill,
    PlatformOpKind::ProcSpawnW16,
    PlatformOpKind::ProcSpawnBytes,
    PlatformOpKind::ProcPipeRead,
    PlatformOpKind::ProcWait,
    PlatformOpKind::ProcRelease,
    PlatformOpKind::ProcExit,
    PlatformOpKind::ProcCmdlineW16,
    PlatformOpKind::ProcCmdlineFillBytes,
    PlatformOpKind::ProcCwdW16,
    PlatformOpKind::ProcCwdBytes,
    PlatformOpKind::ProcChdirW16,
    PlatformOpKind::ProcChdirBytes,
];

/// PLAN-1065: the sys973 kinds whose raw-bytes form does not apply to the
/// Windows platform form (W16 is the Windows face; the bytes legs belong
/// to the Linux target, PLAN-1063). These stay named-unsupported stubs.
pub const SYS973_WINDOWS_N_KINDS: &[PlatformOpKind] = &[
    PlatformOpKind::FileOpenBytes,
    PlatformOpKind::PathAttrsBytes,
    PlatformOpKind::FileDeleteBytes,
    PlatformOpKind::DirCreateBytes,
    PlatformOpKind::DirDeleteBytes,
    PlatformOpKind::FileReplaceBytes,
    PlatformOpKind::CanonicalBytes,
    PlatformOpKind::DirOpenBytes,
    PlatformOpKind::DirFillBytes,
    PlatformOpKind::EnvGetBytes,
    PlatformOpKind::ProcSpawnBytes,
    PlatformOpKind::ProcCmdlineFillBytes,
    PlatformOpKind::ProcCwdBytes,
    PlatformOpKind::ProcChdirBytes,
];

/// PLAN-1147 T-03: the byte-buffer / checked-range ops of the AC native
/// shim. The AC ordinary-project lane is blocked before any platform call
/// (PLAN-1147 T-02, ruling 6 pending), so these keep the honest
/// named-unsupported stub (`ERR_UNSUPPORTED`) — never a silent fallback
/// or a link hole. The real ledger bodies ship with the AC lane decision.
pub const BUF_1147_KINDS: &[PlatformOpKind] = &[
    PlatformOpKind::MemBufStat,
    PlatformOpKind::MemBufSetLen,
    PlatformOpKind::MemBufSetPos,
    PlatformOpKind::MemBufEpoch,
    PlatformOpKind::MemBufReset,
    PlatformOpKind::MemViewCheck,
    PlatformOpKind::MemViewReadU8,
    PlatformOpKind::MemViewWriteU8,
    // PLAN-1147 T-07: named-unsupported stub until the lane carries it.
    PlatformOpKind::FilePublishW16,
    // PLAN-1180 T-03: real bodies supplied by `ace-collections-runtime` on the
    // ordinary AC package lane; console/sched lanes keep honest stubs.
    PlatformOpKind::FileReadSomeDeadline,
    PlatformOpKind::FileWriteSomeDeadline,
    PlatformOpKind::FileStageRegisterW16,
    // PLAN-1233: process streaming pipes, signal latch, and TTY control.
    PlatformOpKind::ProcSpawnPipedW16,
    PlatformOpKind::ProcSpawnPipedBytes,
    PlatformOpKind::ProcPipeWrite,
    PlatformOpKind::ProcPipeClose,
    PlatformOpKind::ProcTryWait,
    PlatformOpKind::ProcKill,
    PlatformOpKind::SignalInstall,
    PlatformOpKind::SignalPoll,
    PlatformOpKind::SignalRaiseSelf,
    PlatformOpKind::TtyIsTty,
    PlatformOpKind::TtySize,
    PlatformOpKind::TtySetRaw,
    PlatformOpKind::NetPollReady,
    // PLAN-1241: OS threads, hardware atomics & futex.
    PlatformOpKind::ThreadQuery,
    PlatformOpKind::ThreadParkTimeout,
    PlatformOpKind::ThreadUnpark,
    PlatformOpKind::ThreadSpawnWork,
    PlatformOpKind::ThreadJoin,
    PlatformOpKind::ThreadIsFinished,
    PlatformOpKind::ThreadRelease,
    PlatformOpKind::AtomicNew,
    PlatformOpKind::AtomicLoad,
    PlatformOpKind::AtomicStore,
    PlatformOpKind::AtomicSwap,
    PlatformOpKind::AtomicCas,
    PlatformOpKind::AtomicFetchAdd,
    PlatformOpKind::AtomicWait,
    PlatformOpKind::AtomicWake,
    PlatformOpKind::AtomicRelease,
    // PLAN-1242: UDP, IPC, DNS, socket options & TLS server.
    PlatformOpKind::NetUdpBind,
    PlatformOpKind::NetUdpSendTo,
    PlatformOpKind::NetUdpRecvFrom,
    PlatformOpKind::NetUdpCtrl,
    PlatformOpKind::NetIpcOpen,
    PlatformOpKind::NetIpcAccept,
    PlatformOpKind::NetIpcIo,
    PlatformOpKind::NetDnsResolve,
    PlatformOpKind::NetSockOpt,
    PlatformOpKind::NetTlsSrvOpen,
    PlatformOpKind::NetTlsSrvIo,
    PlatformOpKind::FsLinkOp,
    PlatformOpKind::FsAttrOp,
    PlatformOpKind::FsLockOp,
    PlatformOpKind::FsMmapOpen,
    PlatformOpKind::FsMmapCtrl,
    PlatformOpKind::FsWatchOp,
    PlatformOpKind::SysInfoStr,
    PlatformOpKind::SysInfoI32,
    PlatformOpKind::DlOpen,
    PlatformOpKind::DlSym,
    PlatformOpKind::DlCall,
    PlatformOpKind::DlClose,
    PlatformOpKind::SqliteOpen,
    PlatformOpKind::SqliteClose,
    PlatformOpKind::SqliteExec,
    PlatformOpKind::SqlitePrepare,
    PlatformOpKind::SqliteBindInt,
    PlatformOpKind::SqliteBindText,
    PlatformOpKind::SqliteBindNull,
    PlatformOpKind::SqliteStep,
    PlatformOpKind::SqliteColumnCount,
    PlatformOpKind::SqliteColumnType,
    PlatformOpKind::SqliteColumnInt,
    PlatformOpKind::SqliteColumnTextInto,
    PlatformOpKind::SqliteReset,
    PlatformOpKind::SqliteFinalize,
    PlatformOpKind::SqliteLastErrorInto,
    PlatformOpKind::ViewLen,
    PlatformOpKind::ViewAt,
    PlatformOpKind::ViewSlice,
    PlatformOpKind::ViewShare,
    PlatformOpKind::ViewMaterialize,
    PlatformOpKind::ViewBufAt,
    PlatformOpKind::ViewBufFree,
    PlatformOpKind::ViewClose,
];

/// PLAN-973: the shim signature for a sys973 kind, derived from the
/// frozen op table (each StrView param lowers to an I64 pointer + I32
/// byte-length pair, exactly like `IoWriteSome`).
pub fn sys973_shim_sig(kind: PlatformOpKind, conv: cranelift_codegen::isa::CallConv) -> Signature {
    use ace_av_core::mir::MirType;
    let spec = ace_av_core::platform_io::PLATFORM_OPS
        .iter()
        .find(|op| op.kind == kind)
        .expect("sys973 kind is in the op table");
    let mut params = Vec::new();
    for p in spec.params {
        if *p == MirType::StrView {
            params.push(AbiParam::new(types::I64));
            params.push(AbiParam::new(types::I32));
        } else {
            params.push(AbiParam::new(types::I32));
        }
    }
    Signature {
        call_conv: conv,
        params,
        returns: vec![AbiParam::new(types::I32)],
    }
}

/// Emit the named-unsupported stub for one sys973 kind (returns
/// `ERR_UNSUPPORTED`; the REAL body replaces the stub in its increment).
pub fn emit_sys973_stub(
    om: &mut ObjectModule,
    kind: PlatformOpKind,
    conv: cranelift_codegen::isa::CallConv,
) -> Result<(), MnError> {
    let s = sys973_shim_sig(kind, conv);
    let id = declare_fn(om, shim_symbol_for(kind), Linkage::Export, &s)?;
    define_fn(om, id, s, |_om, fb, _entry| {
        ret_err(fb, ERR_UNSUPPORTED);
    })
}

pub fn cranelift_shim_sig(kind: PlatformOpKind) -> Signature {
    cranelift_shim_sig_for(kind, WINCALL)
}

/// PLAN-1040: the shim signature under the target's call convention
/// (`WindowsFastcall` for COFF, `SystemV` for the Linux ELF shim).
/// PLAN-1147 T-07: publish carries 7 i32 params (two w16 windows + mode).
pub fn cranelift_shim_sig_for(
    kind: PlatformOpKind,
    conv: cranelift_codegen::isa::CallConv,
) -> Signature {
    let params = match kind {
        // PLAN-1147 T-07: two w16 windows (region, off, units each) + mode.
        PlatformOpKind::FilePublishW16 => vec![AbiParam::new(types::I32); 7],
        PlatformOpKind::IoStdout
        | PlatformOpKind::IoStderr
        | PlatformOpKind::IoLastError
        | PlatformOpKind::MemPageSize
        | PlatformOpKind::MemAllocGranularity => vec![],
        PlatformOpKind::IoWriteSome => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::IoWriteSomeSlice => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::MemAlloc
        | PlatformOpKind::MemFree
        | PlatformOpKind::MemLogicalLen
        | PlatformOpKind::MemMappedLen
        | PlatformOpKind::MemBorrow
        | PlatformOpKind::MemUnborrow => vec![AbiParam::new(types::I32)],
        PlatformOpKind::IoConsoleKind => vec![AbiParam::new(types::I32)],
        PlatformOpKind::IoConsoleWrite16 => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::MemReadU8 => vec![AbiParam::new(types::I32), AbiParam::new(types::I32)],
        // PLAN-974: rejected by name before lowering (unreachable).
        PlatformOpKind::NetTcpConnect
        | PlatformOpKind::NetTcpWriteSome
        | PlatformOpKind::NetTcpWriteRegion
        | PlatformOpKind::NetTcpReadInto
        | PlatformOpKind::NetTcpClose
        | PlatformOpKind::NetTcpListen
        | PlatformOpKind::NetTcpAccept
        | PlatformOpKind::NetTcpLocalPort => sys973_shim_sig(kind, conv).params,
        PlatformOpKind::MemWriteU8 => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::ProbeOpenat => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::ProbeWriteFd => vec![
            AbiParam::new(types::I32),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
        ],
        PlatformOpKind::ProbeClose => vec![AbiParam::new(types::I32)],
        // PLAN-973: every remaining kind is a sys973 op — its signature
        // derives from the frozen op table.
        _ => sys973_shim_sig(kind, conv).params,
    };
    Signature {
        call_conv: conv,
        params,
        returns: vec![AbiParam::new(types::I32)],
    }
}

pub(crate) fn sig(params: &[types::Type], ret: Option<types::Type>) -> Signature {
    Signature {
        call_conv: WINCALL,
        params: params.iter().copied().map(AbiParam::new).collect(),
        returns: ret.into_iter().map(AbiParam::new).collect(),
    }
}

struct Win32Ids {
    get_std_handle: FuncId,
    write_file: FuncId,
    get_last_error: FuncId,
    get_system_info: FuncId,
    virtual_alloc: FuncId,
    virtual_free: FuncId,
    // PLAN-1041: Windows text-console classification + Unicode write.
    get_console_mode: FuncId,
    write_console_w: FuncId,
}

pub(crate) struct LocalIds {
    pub(crate) state_sysinfo: FuncId,
    pub(crate) find_slot: FuncId,
    pub(crate) alloc_slot: FuncId,
    pub(crate) write_slice: FuncId,
}

pub(crate) fn state_ptr(
    om: &mut ObjectModule,
    state: DataId,
    fb: &mut FunctionBuilder<'_>,
) -> Value {
    let gv = om.declare_data_in_func(state, fb.func);
    fb.ins().symbol_value(types::I64, gv)
}

pub(crate) fn ret_err(fb: &mut FunctionBuilder<'_>, code: i32) {
    let v = fb.ins().iconst(types::I32, code as i64);
    fb.ins().return_(&[v]);
}

pub(crate) fn define_fn<F>(
    om: &mut ObjectModule,
    id: FuncId,
    f_sig: Signature,
    build: F,
) -> Result<(), MnError>
where
    F: FnOnce(&mut ObjectModule, &mut FunctionBuilder<'_>, cranelift_codegen::ir::Block),
{
    let mut ctx = om.make_context();
    ctx.func.signature = f_sig;
    {
        let mut fb_ctx = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        fb.switch_to_block(entry);
        fb.seal_block(entry);
        build(om, &mut fb, entry);
        fb.finalize();
    }
    if om.isa().triple().architecture
        == target_lexicon::Architecture::Aarch64(target_lexicon::Aarch64Architecture::Aarch64)
    {
        crate::emit::prepare_elf_data(crate::mn_target::TargetDesc::LINUX_AARCH64, &mut ctx);
    }
    om.define_function(id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define platform shim fn: {e}")))
}

pub(crate) fn declare_fn(
    om: &mut ObjectModule,
    name: &str,
    linkage: Linkage,
    f_sig: &Signature,
) -> Result<FuncId, MnError> {
    om.declare_function(name, linkage, f_sig)
        .map_err(|e| MnError::Backend(format!("declare {name}: {e}")))
}

/// Emit the standalone checked Win64 platform shim COFF (`mn-platform-shim`).
/// Zero C runtime, zero `msvcrt`/`ucrtbase`, zero `malloc`/`free`, zero `std::io`.
pub fn emit_platform_shim_coff() -> Result<Vec<u8>, MnError> {
    emit_platform_shim_inner(false, false, MAX_PLATFORM_RUN_BYTES as i64)
}

/// Hosted compiler tier platform shim (PLAN-1054 T-13): keeps identical handle,
/// origin, per-call and live-region safety invariants while sizing cumulative
/// per-run read/write byte budget (`64 MiB`) for compiling the whole subject S.
/// Links with `ace-collections-runtime`, so `ordinary_runtime = true` skips
/// emitting duplicate `BUF_1147_KINDS` stubs and exports the ledger hooks.
pub fn emit_hosted_platform_shim_coff() -> Result<Vec<u8>, MnError> {
    emit_platform_shim_inner(false, true, 64 << 20)
}

pub(crate) fn emit_platform_shim_with_net(uses_net: bool) -> Result<Vec<u8>, MnError> {
    emit_platform_shim_inner(uses_net, false, MAX_PLATFORM_RUN_BYTES as i64)
}

/// PLAN-1180 T-02: ordinary AC package lane platform shim. Exports ledger and
/// transfer-budget helpers for `ace-collections-runtime` (which supplies the
/// real `MemBuf*`/`MemView*`/`Transfer*`/`FilePublishW16` bodies, and when
/// `uses_net` is true, the WinSock `mn_pio_net_*` bodies).
pub(crate) fn emit_platform_shim_ordinary(uses_net: bool) -> Result<Vec<u8>, MnError> {
    emit_platform_shim_inner(uses_net, true, MAX_PLATFORM_RUN_BYTES as i64)
}

/// D-1190-01 / PLAN-1068: minimal zero-import COFF stub exporting the three
/// ledger hooks referenced by `ac_sched_runtime.lib` (`net.rs` in the single
/// CGU) when a scheduler program does not use platform I/O, preserving the
/// `kernel32.dll`-only PE import audit.
pub(crate) fn emit_sched_ledger_stub_coff() -> Result<Vec<u8>, MnError> {
    let isa = make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn-sched-ledger-stub", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("sched ledger stub builder: {e}")))?;
    let mut om = ObjectModule::new(builder);

    let state_sig = sig(&[], Some(types::I64));
    let state_id = declare_fn(&mut om, "mn_pio_state_address", Linkage::Export, &state_sig)?;
    define_fn(&mut om, state_id, state_sig, |_, fb, _| {
        let zero = fb.ins().iconst(types::I64, 0);
        fb.ins().return_(&[zero]);
    })?;

    let find_sig = sig(&[types::I32, types::I32], Some(types::I64));
    let find_id = declare_fn(&mut om, "mn_pio_local_find_slot", Linkage::Export, &find_sig)?;
    define_fn(&mut om, find_id, find_sig, |_, fb, _| {
        let zero = fb.ins().iconst(types::I64, 0);
        fb.ins().return_(&[zero]);
    })?;

    let alloc_sig = sig(
        &[types::I32, types::I64, types::I64, types::I64, types::I32],
        Some(types::I32),
    );
    let alloc_id = declare_fn(
        &mut om,
        "mn_pio_local_alloc_slot",
        Linkage::Export,
        &alloc_sig,
    )?;
    define_fn(&mut om, alloc_id, alloc_sig, |_, fb, _| {
        let err = fb.ins().iconst(types::I32, -1);
        fb.ins().return_(&[err]);
    })?;

    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit sched ledger stub coff: {e}")))
}

fn emit_platform_shim_inner(
    uses_net: bool,
    ordinary_runtime: bool,
    run_bytes_cap: i64,
) -> Result<Vec<u8>, MnError> {
    let isa = make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn-platform-shim", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("platform shim builder: {e}")))?;
    let mut om = ObjectModule::new(builder);

    let state = om
        .declare_data("mn_pio_state", Linkage::Local, true, false)
        .map_err(|e| MnError::Backend(format!("declare mn_pio_state: {e}")))?;
    let mut dd = DataDescription::new();
    dd.define_zeroinit(STATE_TOTAL_BYTES);
    dd.set_align(8);
    om.define_data(state, &dd)
        .map_err(|e| MnError::Backend(format!("define mn_pio_state: {e}")))?;

    // PLAN-1180 T-02: 16-byte per-transfer budget state `{active, limit, file_bytes, net_bytes}`
    // kept separate from `mn_pio_state` so `Header` stays exactly 64 bytes for sched-runtime.
    let xfer_state = om
        .declare_data("mn_pio_xfer_state", Linkage::Local, true, false)
        .map_err(|e| MnError::Backend(format!("declare mn_pio_xfer_state: {e}")))?;
    let mut xdd = DataDescription::new();
    xdd.define_zeroinit(16);
    xdd.set_align(8);
    om.define_data(xfer_state, &xdd)
        .map_err(|e| MnError::Backend(format!("define mn_pio_xfer_state: {e}")))?;

    let win = Win32Ids {
        get_std_handle: declare_fn(
            &mut om,
            "GetStdHandle",
            Linkage::Import,
            &sig(&[types::I32], Some(types::I64)),
        )?,
        write_file: declare_fn(
            &mut om,
            "WriteFile",
            Linkage::Import,
            &sig(
                &[types::I64, types::I64, types::I32, types::I64, types::I64],
                Some(types::I32),
            ),
        )?,
        get_last_error: declare_fn(
            &mut om,
            "GetLastError",
            Linkage::Import,
            &sig(&[], Some(types::I32)),
        )?,
        get_system_info: declare_fn(
            &mut om,
            "GetSystemInfo",
            Linkage::Import,
            &sig(&[types::I64], None),
        )?,
        virtual_alloc: declare_fn(
            &mut om,
            "VirtualAlloc",
            Linkage::Import,
            &sig(
                &[types::I64, types::I64, types::I32, types::I32],
                Some(types::I64),
            ),
        )?,
        virtual_free: declare_fn(
            &mut om,
            "VirtualFree",
            Linkage::Import,
            &sig(&[types::I64, types::I64, types::I32], Some(types::I32)),
        )?,
        get_console_mode: declare_fn(
            &mut om,
            "GetConsoleMode",
            Linkage::Import,
            &sig(&[types::I64, types::I64], Some(types::I32)),
        )?,
        write_console_w: declare_fn(
            &mut om,
            "WriteConsoleW",
            Linkage::Import,
            &sig(
                &[types::I64, types::I64, types::I32, types::I64, types::I64],
                Some(types::I32),
            ),
        )?,
    };

    let state_sysinfo_sig = sig(&[], Some(types::I64));
    let find_slot_sig = sig(&[types::I32, types::I32], Some(types::I64));
    let alloc_slot_sig = sig(
        &[types::I32, types::I64, types::I64, types::I64, types::I32],
        Some(types::I32),
    );
    let write_slice_sig = sig(
        &[types::I32, types::I64, types::I32, types::I32, types::I32],
        Some(types::I32),
    );

    let ledger_linkage = if uses_net || ordinary_runtime {
        Linkage::Export
    } else {
        Linkage::Local
    };
    let loc = LocalIds {
        state_sysinfo: declare_fn(
            &mut om,
            "mn_pio_local_state_sysinfo",
            Linkage::Local,
            &state_sysinfo_sig,
        )?,
        find_slot: declare_fn(
            &mut om,
            "mn_pio_local_find_slot",
            ledger_linkage,
            &find_slot_sig,
        )?,
        alloc_slot: declare_fn(
            &mut om,
            "mn_pio_local_alloc_slot",
            ledger_linkage,
            &alloc_slot_sig,
        )?,
        write_slice: declare_fn(
            &mut om,
            "mn_pio_local_write_slice",
            Linkage::Local,
            &write_slice_sig,
        )?,
    };

    let flags = MemFlags::trusted();

    // 1. `mn_pio_local_state_sysinfo() -> *mut State`
    define_fn(
        &mut om,
        loc.state_sysinfo,
        state_sysinfo_sig.clone(),
        |om, fb, _| {
            let base = state_ptr(om, state, fb);
            let ps = fb.ins().load(types::I32, flags, base, H_PAGE_SIZE);
            let zero = fb.ins().iconst(types::I32, 0);
            let need = fb.ins().icmp(IntCC::Equal, ps, zero);
            let init_blk = fb.create_block();
            let done_blk = fb.create_block();
            fb.ins().brif(need, init_blk, &[], done_blk, &[]);
            fb.seal_block(init_blk);
            fb.switch_to_block(init_blk);
            {
                let ss = fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    SYSINFO_BYTES,
                    3,
                ));
                let sptr = fb.ins().stack_addr(types::I64, ss, 0);
                let gsi = om.declare_func_in_func(win.get_system_info, fb.func);
                fb.ins().call(gsi, &[sptr]);
                let ps_val = fb
                    .ins()
                    .load(types::I32, flags, sptr, SYSINFO_PAGE_SIZE_OFF);
                let ag_val = fb
                    .ins()
                    .load(types::I32, flags, sptr, SYSINFO_GRANULARITY_OFF);
                fb.ins().store(flags, ps_val, base, H_PAGE_SIZE);
                fb.ins().store(flags, ag_val, base, H_ALLOC_GRANULARITY);
                fb.ins().jump(done_blk, &[]);
            }
            fb.seal_block(done_blk);
            fb.switch_to_block(done_blk);
            fb.ins().return_(&[base]);
        },
    )?;

    // 2. `mn_pio_local_find_slot(handle: i32, expected_kind: i32) -> i64`
    //    Returns slot pointer (> 0) or negative ERR_* sign-extended to i64.
    define_fn(
        &mut om,
        loc.find_slot,
        find_slot_sig.clone(),
        |om, fb, entry| crate::platform_io::emit_find_slot_body(om, fb, entry, state, flags),
    )?;

    // 3. `mn_pio_local_alloc_slot(kind: i32, os_ptr: i64, logical: i64, mapped: i64) -> i32`
    define_fn(
        &mut om,
        loc.alloc_slot,
        alloc_slot_sig.clone(),
        |om, fb, entry| crate::platform_io::emit_alloc_slot_body(om, fb, entry, state, flags),
    )?;

    // 4. `mn_pio_local_write_slice(h, ptr, slen, off, req_len) -> i32`
    define_fn(
        &mut om,
        loc.write_slice,
        write_slice_sig.clone(),
        |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let ptr = fb.block_params(entry)[1];
            let slen = fb.block_params(entry)[2];
            let off = fb.block_params(entry)[3];
            let req_len = fb.block_params(entry)[4];

            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let exp_kind = fb.ins().iconst(types::I32, KIND_STREAM);
            let c1 = fb.ins().call(find, &[h, exp_kind]);
            let slot = fb.inst_results(c1)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad_slot = fb.create_block();
            let chk_bounds = fb.create_block();
            fb.ins().brif(neg, bad_slot, &[], chk_bounds, &[]);
            fb.seal_block(bad_slot);
            fb.seal_block(chk_bounds);

            fb.switch_to_block(bad_slot);
            let s32 = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[s32]);

            fb.switch_to_block(chk_bounds);
            let z32 = fb.ins().iconst(types::I32, 0);
            let b1 = fb.ins().icmp(IntCC::SignedLessThan, off, z32);
            let b2 = fb.ins().icmp(IntCC::SignedLessThan, req_len, z32);
            let b3 = fb.ins().icmp(IntCC::SignedLessThan, slen, z32);
            let off64 = fb.ins().sextend(types::I64, off);
            let req64 = fb.ins().sextend(types::I64, req_len);
            let slen64 = fb.ins().sextend(types::I64, slen);
            let end64 = fb.ins().iadd(off64, req64);
            let b4 = fb.ins().icmp(IntCC::SignedGreaterThan, end64, slen64);
            let b12 = fb.ins().bor(b1, b2);
            let b34 = fb.ins().bor(b3, b4);
            let oob = fb.ins().bor(b12, b34);
            let bad_b = fb.create_block();
            let chk_empty = fb.create_block();
            fb.ins().brif(oob, bad_b, &[], chk_empty, &[]);
            fb.seal_block(bad_b);
            fb.seal_block(chk_empty);

            fb.switch_to_block(bad_b);
            ret_err(fb, ERR_INVALID_BOUNDS);

            fb.switch_to_block(chk_empty);
            let is_empty = fb.ins().icmp(IntCC::Equal, req_len, z32);
            let ret_zero = fb.create_block();
            let chk_budget = fb.create_block();
            fb.ins().brif(is_empty, ret_zero, &[], chk_budget, &[]);
            fb.seal_block(ret_zero);
            fb.seal_block(chk_budget);

            fb.switch_to_block(ret_zero);
            fb.ins().return_(&[z32]);

            fb.switch_to_block(chk_budget);
            let base = state_ptr(om, state, fb);
            let max_call = fb.ins().iconst(types::I64, MAX_PLATFORM_CALL_BYTES as i64);
            let over_call = fb.ins().icmp(IntCC::SignedGreaterThan, req64, max_call);
            let chunk64 = fb.ins().select(over_call, max_call, req64);
            let chunk32 = fb.ins().ireduce(types::I32, chunk64);
            let wt = fb.ins().load(types::I64, flags, base, H_WRITTEN_TOTAL);
            let next_wt = fb.ins().iadd(wt, chunk64);
            let max_run = fb.ins().iconst(types::I64, run_bytes_cap);
            let over_run = fb.ins().icmp(IntCC::SignedGreaterThan, next_wt, max_run);
            let bad_budget = fb.create_block();
            let do_os = fb.create_block();
            fb.ins().brif(over_run, bad_budget, &[], do_os, &[]);
            fb.seal_block(bad_budget);
            fb.seal_block(do_os);

            fb.switch_to_block(bad_budget);
            ret_err(fb, ERR_BUDGET);

            fb.switch_to_block(do_os);
            fb.ins().store(flags, z32, base, H_BYTES_WRITTEN_TMP);
            let os_h = fb.ins().load(types::I64, flags, slot, S_OS_PTR);
            let buf_ptr = fb.ins().iadd(ptr, off64);
            let tmp_off = fb.ins().iconst(types::I64, H_BYTES_WRITTEN_TMP as i64);
            let out_ptr = fb.ins().iadd(base, tmp_off);
            let wf = om.declare_func_in_func(win.write_file, fb.func);
            let wc = fb.ins().call(wf, &[os_h, buf_ptr, chunk32, out_ptr, z64]);
            let ok = fb.inst_results(wc)[0];
            let failed = fb.ins().icmp(IntCC::Equal, ok, z32);
            let err_os = fb.create_block();
            let ok_os = fb.create_block();
            fb.ins().brif(failed, err_os, &[], ok_os, &[]);
            fb.seal_block(err_os);
            fb.seal_block(ok_os);

            fb.switch_to_block(err_os);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let gc = fb.ins().call(gle, &[]);
            let ecode = fb.inst_results(gc)[0];
            let ez = fb.ins().icmp(IntCC::Equal, ecode, z32);
            let fb_err = fb.ins().iconst(types::I32, 109);
            let rec_e = fb.ins().select(ez, fb_err, ecode);
            fb.ins().store(flags, rec_e, base, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(ok_os);
            let nw = fb.ins().load(types::I32, flags, base, H_BYTES_WRITTEN_TMP);
            let gt_chunk = fb.ins().icmp(IntCC::UnsignedGreaterThan, nw, chunk32);
            let nw_clamped = fb.ins().select(gt_chunk, chunk32, nw);
            let nw64 = fb.ins().uextend(types::I64, nw_clamped);
            let wt2 = fb.ins().iadd(wt, nw64);
            fb.ins().store(flags, wt2, base, H_WRITTEN_TOTAL);
            fb.ins().store(flags, z32, base, H_LAST_OS_ERROR);
            fb.ins().return_(&[nw_clamped]);
        },
    )?;

    // Helper closure for stdout / stderr / stdin (PLAN-1065: stdin joins
    // with its own std id so file-read target checks can distinguish it).
    let mut emit_std_query = |kind: PlatformOpKind, std_id: i64| -> Result<(), MnError> {
        let name = shim_symbol_for(kind);
        let s = cranelift_shim_sig(kind);
        let id = declare_fn(&mut om, name, Linkage::Export, &s)?;
        define_fn(&mut om, id, s, |om, fb, _| {
            let base = state_ptr(om, state, fb);
            let sid = fb.ins().iconst(types::I32, std_id);
            let gsh = om.declare_func_in_func(win.get_std_handle, fb.func);
            let c = fb.ins().call(gsh, &[sid]);
            let raw = fb.inst_results(c)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let inv = fb.ins().iconst(types::I64, -1);
            let is0 = fb.ins().icmp(IntCC::Equal, raw, z64);
            let ism1 = fb.ins().icmp(IntCC::Equal, raw, inv);
            let bad = fb.ins().bor(is0, ism1);
            let err_blk = fb.create_block();
            let ok_blk = fb.create_block();
            fb.ins().brif(bad, err_blk, &[], ok_blk, &[]);
            fb.seal_block(err_blk);
            fb.seal_block(ok_blk);

            fb.switch_to_block(err_blk);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let gc = fb.ins().call(gle, &[]);
            let ec = fb.inst_results(gc)[0];
            let z32 = fb.ins().iconst(types::I32, 0);
            let ez = fb.ins().icmp(IntCC::Equal, ec, z32);
            let def_e = fb.ins().iconst(types::I32, 6);
            let rec_e = fb.ins().select(ez, def_e, ec);
            fb.ins().store(flags, rec_e, base, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(ok_blk);
            let z32 = fb.ins().iconst(types::I32, 0);
            fb.ins().store(flags, z32, base, H_LAST_OS_ERROR);
            let alloc = om.declare_func_in_func(loc.alloc_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_STREAM);
            let ac = fb.ins().call(alloc, &[k, raw, z64, z64, sid]);
            let h = fb.inst_results(ac)[0];
            fb.ins().return_(&[h]);
        })
    };

    emit_std_query(PlatformOpKind::IoStdout, -11)?;
    emit_std_query(PlatformOpKind::IoStderr, -12)?;
    emit_std_query(PlatformOpKind::IoStdin, -10)?;

    // IoWriteSome(h, ptr, len) -> write_slice(h, ptr, len, 0, len)
    {
        let s = cranelift_shim_sig(PlatformOpKind::IoWriteSome);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::IoWriteSome),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let ptr = fb.block_params(entry)[1];
            let len = fb.block_params(entry)[2];
            let z32 = fb.ins().iconst(types::I32, 0);
            let ws = om.declare_func_in_func(loc.write_slice, fb.func);
            let c = fb.ins().call(ws, &[h, ptr, len, z32, len]);
            let r = fb.inst_results(c)[0];
            fb.ins().return_(&[r]);
        })?;
    }

    // IoWriteSomeSlice(h, ptr, slen, off, req_len)
    {
        let s = cranelift_shim_sig(PlatformOpKind::IoWriteSomeSlice);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::IoWriteSomeSlice),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let ptr = fb.block_params(entry)[1];
            let slen = fb.block_params(entry)[2];
            let off = fb.block_params(entry)[3];
            let rlen = fb.block_params(entry)[4];
            let ws = om.declare_func_in_func(loc.write_slice, fb.func);
            let c = fb.ins().call(ws, &[h, ptr, slen, off, rlen]);
            let r = fb.inst_results(c)[0];
            fb.ins().return_(&[r]);
        })?;
    }

    // IoLastError()
    {
        let s = cranelift_shim_sig(PlatformOpKind::IoLastError);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::IoLastError),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, _| {
            let base = state_ptr(om, state, fb);
            let v = fb.ins().load(types::I32, flags, base, H_LAST_OS_ERROR);
            fb.ins().return_(&[v]);
        })?;
    }

    // IoConsoleKind(h) — PLAN-1041: GetConsoleMode classification.
    // ok!=0 -> 1 (text console); fail w/ GetLastError==5 -> record + -8;
    // any other failure -> 2 (byte sink; not recorded as an error).
    {
        let s = cranelift_shim_sig(PlatformOpKind::IoConsoleKind);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::IoConsoleKind),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let exp_kind = fb.ins().iconst(types::I32, KIND_STREAM);
            let c = fb.ins().call(find, &[h, exp_kind]);
            let slot = fb.inst_results(c)[0];
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad = fb.create_block();
            let ok_slot = fb.create_block();
            fb.ins().brif(neg, bad, &[], ok_slot, &[]);
            fb.seal_block(bad);
            fb.seal_block(ok_slot);

            fb.switch_to_block(bad);
            let s32 = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[s32]);

            fb.switch_to_block(ok_slot);
            let os_h = fb.ins().load(types::I64, flags, slot, S_OS_PTR);
            let st = state_ptr(om, state, fb);
            let tmp_off = fb.ins().iconst(types::I64, H_BYTES_WRITTEN_TMP as i64);
            let mode_ptr = fb.ins().iadd(st, tmp_off);
            let gcm = om.declare_func_in_func(win.get_console_mode, fb.func);
            let call = fb.ins().call(gcm, &[os_h, mode_ptr]);
            let ok = fb.inst_results(call)[0];
            let z32 = fb.ins().iconst(types::I32, 0);
            let is_ok = fb.ins().icmp(IntCC::NotEqual, ok, z32);
            let console = fb.create_block();
            let failed = fb.create_block();
            fb.ins().brif(is_ok, console, &[], failed, &[]);
            fb.seal_block(console);
            fb.seal_block(failed);

            fb.switch_to_block(console);
            let kind_text = fb.ins().iconst(types::I32, 1);
            fb.ins().return_(&[kind_text]);

            fb.switch_to_block(failed);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let call = fb.ins().call(gle, &[]);
            let err = fb.inst_results(call)[0];
            let five = fb.ins().iconst(types::I32, 5);
            let denied = fb.ins().icmp(IntCC::Equal, err, five);
            let hard = fb.create_block();
            let sink = fb.create_block();
            fb.ins().brif(denied, hard, &[], sink, &[]);
            fb.seal_block(hard);
            fb.seal_block(sink);

            fb.switch_to_block(hard);
            fb.ins().store(flags, err, st, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(sink);
            let kind_sink = fb.ins().iconst(types::I32, 2);
            fb.ins().return_(&[kind_sink]);
        })?;
    }

    // IoConsoleWrite16(stream_h, region_h, unit_off, unit_len) — PLAN-1041:
    // WriteConsoleW over UTF-16LE units staged in an OS memory region.
    {
        let s = cranelift_shim_sig(PlatformOpKind::IoConsoleWrite16);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::IoConsoleWrite16),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let sh = fb.block_params(entry)[0];
            let rh = fb.block_params(entry)[1];
            let uoff = fb.block_params(entry)[2];
            let ulen = fb.block_params(entry)[3];
            let z32 = fb.ins().iconst(types::I32, 0);
            let z64 = fb.ins().iconst(types::I64, 0);

            // negative offset/length -> ERR_INVALID_BOUNDS
            let o_neg = fb.ins().icmp(IntCC::SignedLessThan, uoff, z32);
            let l_neg = fb.ins().icmp(IntCC::SignedLessThan, ulen, z32);
            let any_neg = fb.ins().bor(o_neg, l_neg);
            let bad_bounds = fb.create_block();
            let cont1 = fb.create_block();
            fb.ins().brif(any_neg, bad_bounds, &[], cont1, &[]);
            fb.seal_block(bad_bounds);
            fb.seal_block(cont1);
            fb.switch_to_block(bad_bounds);
            ret_err(fb, ERR_INVALID_BOUNDS);
            fb.switch_to_block(cont1);

            // stream slot (StdStream)
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let kind_stream = fb.ins().iconst(types::I32, KIND_STREAM);
            let cs = fb.ins().call(find, &[sh, kind_stream]);
            let sslot = fb.inst_results(cs)[0];
            let s_neg = fb.ins().icmp(IntCC::SignedLessThan, sslot, z64);
            let bad_slot = fb.create_block();
            let cont2 = fb.create_block();
            fb.ins().brif(s_neg, bad_slot, &[], cont2, &[]);
            fb.seal_block(bad_slot);
            fb.seal_block(cont2);
            fb.switch_to_block(bad_slot);
            let e1 = fb.ins().ireduce(types::I32, sslot);
            fb.ins().return_(&[e1]);
            fb.switch_to_block(cont2);

            // region slot (OsMemRegion)
            let kind_mem = fb.ins().iconst(types::I32, KIND_MEM);
            let cr = fb.ins().call(find, &[rh, kind_mem]);
            let rslot = fb.inst_results(cr)[0];
            let r_neg = fb.ins().icmp(IntCC::SignedLessThan, rslot, z64);
            let bad_rslot = fb.create_block();
            let cont3 = fb.create_block();
            fb.ins().brif(r_neg, bad_rslot, &[], cont3, &[]);
            fb.seal_block(bad_rslot);
            fb.seal_block(cont3);
            fb.switch_to_block(bad_rslot);
            let e2 = fb.ins().ireduce(types::I32, rslot);
            fb.ins().return_(&[e2]);
            fb.switch_to_block(cont3);

            let st = state_ptr(om, state, fb);

            // released region -> ERR_ALREADY_RELEASED
            let rel = fb.ins().load(types::I32, flags, rslot, S_RELEASED);
            let is_rel = fb.ins().icmp(IntCC::NotEqual, rel, z32);
            let was_rel = fb.create_block();
            let cont4 = fb.create_block();
            fb.ins().brif(is_rel, was_rel, &[], cont4, &[]);
            fb.seal_block(was_rel);
            fb.seal_block(cont4);
            fb.switch_to_block(was_rel);
            ret_err(fb, ERR_ALREADY_RELEASED);
            fb.switch_to_block(cont4);

            // bounds: 2*(uoff+ulen) <= logical_len (unsigned)
            let off64 = fb.ins().uextend(types::I64, uoff);
            let len64 = fb.ins().uextend(types::I64, ulen);
            let two = fb.ins().iconst(types::I64, 2);
            let boff = fb.ins().imul(off64, two);
            let blen = fb.ins().imul(len64, two);
            let bsum = fb.ins().iadd(boff, blen);
            let logical = fb.ins().load(types::I64, flags, rslot, S_LOGICAL_LEN);
            let fits = fb.ins().icmp(IntCC::UnsignedLessThanOrEqual, bsum, logical);
            let bad_b = fb.create_block();
            let cont5 = fb.create_block();
            fb.ins().brif(fits, cont5, &[], bad_b, &[]);
            fb.seal_block(bad_b);
            fb.seal_block(cont5);
            fb.switch_to_block(bad_b);
            ret_err(fb, ERR_INVALID_BOUNDS);
            fb.switch_to_block(cont5);

            // empty -> 0
            let is_empty = fb.ins().icmp(IntCC::Equal, ulen, z32);
            let empty = fb.create_block();
            let cont6 = fb.create_block();
            fb.ins().brif(is_empty, empty, &[], cont6, &[]);
            fb.seal_block(empty);
            fb.seal_block(cont6);
            fb.switch_to_block(empty);
            fb.ins().return_(&[z32]);
            fb.switch_to_block(cont6);

            // per-call budget (bytes = 2*ulen)
            let cap32 = fb.ins().iconst(types::I32, MAX_PLATFORM_CALL_BYTES as i64);
            let blen32 = fb.ins().ireduce(types::I32, blen);
            let over_call = fb.ins().icmp(IntCC::SignedGreaterThan, blen32, cap32);
            let bad_budget = fb.create_block();
            let cont7 = fb.create_block();
            fb.ins().brif(over_call, bad_budget, &[], cont7, &[]);
            fb.seal_block(bad_budget);
            fb.seal_block(cont7);
            fb.switch_to_block(bad_budget);
            ret_err(fb, ERR_BUDGET);
            fb.switch_to_block(cont7);

            // cumulative budget: written_total + blen <= MAX_RUN
            let wt = fb.ins().load(types::I64, flags, st, H_WRITTEN_TOTAL);
            let run_cap = fb.ins().iconst(types::I64, run_bytes_cap);
            let nwt = fb.ins().iadd(wt, blen);
            let over_run = fb.ins().icmp(IntCC::SignedGreaterThan, nwt, run_cap);
            let bad_run = fb.create_block();
            let cont8 = fb.create_block();
            fb.ins().brif(over_run, bad_run, &[], cont8, &[]);
            fb.seal_block(bad_run);
            fb.seal_block(cont8);
            fb.switch_to_block(bad_run);
            ret_err(fb, ERR_BUDGET);
            fb.switch_to_block(cont8);

            // units ptr = region base + 2*uoff; one WriteConsoleW call
            let base = fb.ins().load(types::I64, flags, rslot, S_OS_PTR);
            let uptr = fb.ins().iadd(base, boff);
            let os_h = fb.ins().load(types::I64, flags, sslot, S_OS_PTR);
            let tmp_off2 = fb.ins().iconst(types::I64, H_BYTES_WRITTEN_TMP as i64);
            let wptr = fb.ins().iadd(st, tmp_off2);
            let wcw = om.declare_func_in_func(win.write_console_w, fb.func);
            let call = fb.ins().call(wcw, &[os_h, uptr, ulen, wptr, z64]);
            let ok = fb.inst_results(call)[0];
            let okz = fb.ins().icmp(IntCC::Equal, ok, z32);
            let failed = fb.create_block();
            let done = fb.create_block();
            fb.ins().brif(okz, failed, &[], done, &[]);
            fb.seal_block(failed);
            fb.seal_block(done);

            fb.switch_to_block(failed);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let call = fb.ins().call(gle, &[]);
            let err = fb.inst_results(call)[0];
            fb.ins().store(flags, err, st, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(done);
            let written = fb.ins().load(types::I32, flags, st, H_BYTES_WRITTEN_TMP);
            let capped = fb.ins().umin(written, ulen);
            let capped64 = fb.ins().uextend(types::I64, capped);
            let two2 = fb.ins().iconst(types::I64, 2);
            let bytes = fb.ins().imul(capped64, two2);
            let total = fb.ins().load(types::I64, flags, st, H_WRITTEN_TOTAL);
            let ntotal = fb.ins().iadd(total, bytes);
            fb.ins().store(flags, ntotal, st, H_WRITTEN_TOTAL);
            fb.ins().store(flags, z32, st, H_LAST_OS_ERROR);
            fb.ins().return_(&[capped]);
        })?;
    }

    // MemPageSize() & MemAllocGranularity()
    for (kind, field) in [
        (PlatformOpKind::MemPageSize, H_PAGE_SIZE),
        (PlatformOpKind::MemAllocGranularity, H_ALLOC_GRANULARITY),
    ] {
        let s = cranelift_shim_sig(kind);
        let id = declare_fn(&mut om, shim_symbol_for(kind), Linkage::Export, &s)?;
        define_fn(&mut om, id, s, |om, fb, _| {
            let si = om.declare_func_in_func(loc.state_sysinfo, fb.func);
            let c = fb.ins().call(si, &[]);
            let base = fb.inst_results(c)[0];
            let v = fb.ins().load(types::I32, flags, base, field);
            fb.ins().return_(&[v]);
        })?;
    }

    // MemAlloc(len: i32) -> handle or ERR_*
    {
        let s = cranelift_shim_sig(PlatformOpKind::MemAlloc);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::MemAlloc),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let len = fb.block_params(entry)[0];
            let z32 = fb.ins().iconst(types::I32, 0);
            let le0 = fb.ins().icmp(IntCC::SignedLessThanOrEqual, len, z32);
            let bad_len = fb.create_block();
            let chk_ps = fb.create_block();
            fb.ins().brif(le0, bad_len, &[], chk_ps, &[]);
            fb.seal_block(bad_len);
            fb.seal_block(chk_ps);

            fb.switch_to_block(bad_len);
            ret_err(fb, ERR_INVALID_BOUNDS);

            fb.switch_to_block(chk_ps);
            let si = om.declare_func_in_func(loc.state_sysinfo, fb.func);
            let sc = fb.ins().call(si, &[]);
            let base = fb.inst_results(sc)[0];
            let ps32 = fb.ins().load(types::I32, flags, base, H_PAGE_SIZE);
            let ps_bad = fb.ins().icmp(IntCC::SignedLessThanOrEqual, ps32, z32);
            let bad_ps = fb.create_block();
            let chk_b = fb.create_block();
            fb.ins().brif(ps_bad, bad_ps, &[], chk_b, &[]);
            fb.seal_block(bad_ps);
            fb.seal_block(chk_b);

            fb.switch_to_block(bad_ps);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(chk_b);
            let logical = fb.ins().sextend(types::I64, len);
            let ps = fb.ins().sextend(types::I64, ps32);
            let one64 = fb.ins().iconst(types::I64, 1);
            let ps_m1 = fb.ins().isub(ps, one64);
            let sum = fb.ins().iadd(logical, ps_m1);
            let mask = fb.ins().bnot(ps_m1);
            let aligned = fb.ins().band(sum, mask);

            let live = fb.ins().load(types::I64, flags, base, H_LIVE_MAPPED);
            let next_live = fb.ins().iadd(live, aligned);
            let max_live = fb.ins().iconst(types::I64, MAX_OS_REGION_BYTES as i64);
            let over_mem = fb.ins().icmp(IntCC::SignedGreaterThan, next_live, max_live);
            let bad_bud = fb.create_block();
            let do_va = fb.create_block();
            fb.ins().brif(over_mem, bad_bud, &[], do_va, &[]);
            fb.seal_block(bad_bud);
            fb.seal_block(do_va);

            fb.switch_to_block(bad_bud);
            ret_err(fb, ERR_BUDGET);

            fb.switch_to_block(do_va);
            let z64 = fb.ins().iconst(types::I64, 0);
            let ftype = fb.ins().iconst(types::I32, MEM_COMMIT_RESERVE);
            let fprot = fb.ins().iconst(types::I32, PAGE_READWRITE);
            let va = om.declare_func_in_func(win.virtual_alloc, fb.func);
            let vc = fb.ins().call(va, &[z64, aligned, ftype, fprot]);
            let ptr = fb.inst_results(vc)[0];
            let null_p = fb.ins().icmp(IntCC::Equal, ptr, z64);
            let err_os = fb.create_block();
            let ok_os = fb.create_block();
            fb.ins().brif(null_p, err_os, &[], ok_os, &[]);
            fb.seal_block(err_os);
            fb.seal_block(ok_os);

            fb.switch_to_block(err_os);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let gc = fb.ins().call(gle, &[]);
            let ec = fb.inst_results(gc)[0];
            let ez = fb.ins().icmp(IntCC::Equal, ec, z32);
            let def_e = fb.ins().iconst(types::I32, 8);
            let rec_e = fb.ins().select(ez, def_e, ec);
            fb.ins().store(flags, rec_e, base, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(ok_os);
            let alloc = om.declare_func_in_func(loc.alloc_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let z32m = fb.ins().iconst(types::I32, 0);
            let ac = fb.ins().call(alloc, &[k, ptr, logical, aligned, z32m]);
            let h = fb.inst_results(ac)[0];
            let slot_err = fb.ins().icmp(IntCC::SignedLessThanOrEqual, h, z32m);
            let err_slot = fb.create_block();
            let ok_slot = fb.create_block();
            fb.ins().brif(slot_err, err_slot, &[], ok_slot, &[]);
            fb.seal_block(err_slot);
            fb.seal_block(ok_slot);

            fb.switch_to_block(err_slot);
            let rel_ty = fb.ins().iconst(types::I32, MEM_RELEASE);
            let vf = om.declare_func_in_func(win.virtual_free, fb.func);
            fb.ins().call(vf, &[ptr, z64, rel_ty]);
            fb.ins().return_(&[h]);

            fb.switch_to_block(ok_slot);
            fb.ins().store(flags, next_live, base, H_LIVE_MAPPED);
            fb.ins().store(flags, z32, base, H_LAST_OS_ERROR);
            fb.ins().return_(&[h]);
        })?;
    }

    // MemFree(handle: i32) -> 0 or ERR_*
    {
        let s = cranelift_shim_sig(PlatformOpKind::MemFree);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::MemFree),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let fc = fb.ins().call(find, &[h, k]);
            let slot = fb.inst_results(fc)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad_slot = fb.create_block();
            let chk_bor = fb.create_block();
            fb.ins().brif(neg, bad_slot, &[], chk_bor, &[]);
            fb.seal_block(bad_slot);
            fb.seal_block(chk_bor);

            fb.switch_to_block(bad_slot);
            let s32 = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[s32]);

            fb.switch_to_block(chk_bor);
            let z32 = fb.ins().iconst(types::I32, 0);
            let bc = fb.ins().load(types::I32, flags, slot, S_BORROW);
            let borrowed = fb.ins().icmp(IntCC::SignedGreaterThan, bc, z32);
            let bad_bor = fb.create_block();
            let do_vf = fb.create_block();
            fb.ins().brif(borrowed, bad_bor, &[], do_vf, &[]);
            fb.seal_block(bad_bor);
            fb.seal_block(do_vf);

            fb.switch_to_block(bad_bor);
            ret_err(fb, ERR_BORROWED);

            fb.switch_to_block(do_vf);
            let ptr = fb.ins().load(types::I64, flags, slot, S_OS_PTR);
            let mapped = fb.ins().load(types::I64, flags, slot, S_MAPPED_LEN);
            let rel_ty = fb.ins().iconst(types::I32, MEM_RELEASE);
            let vf = om.declare_func_in_func(win.virtual_free, fb.func);
            let vc = fb.ins().call(vf, &[ptr, z64, rel_ty]);
            let ok = fb.inst_results(vc)[0];
            let failed = fb.ins().icmp(IntCC::Equal, ok, z32);
            let err_os = fb.create_block();
            let ok_os = fb.create_block();
            fb.ins().brif(failed, err_os, &[], ok_os, &[]);
            fb.seal_block(err_os);
            fb.seal_block(ok_os);

            fb.switch_to_block(err_os);
            let base = state_ptr(om, state, fb);
            let gle = om.declare_func_in_func(win.get_last_error, fb.func);
            let gc = fb.ins().call(gle, &[]);
            let ec = fb.inst_results(gc)[0];
            let ez = fb.ins().icmp(IntCC::Equal, ec, z32);
            let def_e = fb.ins().iconst(types::I32, 87);
            let rec_e = fb.ins().select(ez, def_e, ec);
            fb.ins().store(flags, rec_e, base, H_LAST_OS_ERROR);
            ret_err(fb, ERR_OS_FAILED);

            fb.switch_to_block(ok_os);
            let base = state_ptr(om, state, fb);
            let one32 = fb.ins().iconst(types::I32, 1);
            fb.ins().store(flags, one32, slot, S_RELEASED);
            let live = fb.ins().load(types::I64, flags, base, H_LIVE_MAPPED);
            let next_live = fb.ins().isub(live, mapped);
            fb.ins().store(flags, next_live, base, H_LIVE_MAPPED);
            fb.ins().store(flags, z32, base, H_LAST_OS_ERROR);
            fb.ins().return_(&[z32]);
        })?;
    }

    // MemLogicalLen / MemMappedLen
    for (kind, field) in [
        (PlatformOpKind::MemLogicalLen, S_LOGICAL_LEN),
        (PlatformOpKind::MemMappedLen, S_MAPPED_LEN),
    ] {
        let s = cranelift_shim_sig(kind);
        let id = declare_fn(&mut om, shim_symbol_for(kind), Linkage::Export, &s)?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let fc = fb.ins().call(find, &[h, k]);
            let slot = fb.inst_results(fc)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad = fb.create_block();
            let ok = fb.create_block();
            fb.ins().brif(neg, bad, &[], ok, &[]);
            fb.seal_block(bad);
            fb.seal_block(ok);

            fb.switch_to_block(bad);
            let e = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[e]);

            fb.switch_to_block(ok);
            let len64 = fb.ins().load(types::I64, flags, slot, field);
            let len32 = fb.ins().ireduce(types::I32, len64);
            fb.ins().return_(&[len32]);
        })?;
    }

    // MemBorrow / MemUnborrow
    for (kind, acquire) in [
        (PlatformOpKind::MemBorrow, true),
        (PlatformOpKind::MemUnborrow, false),
    ] {
        let s = cranelift_shim_sig(kind);
        let id = declare_fn(&mut om, shim_symbol_for(kind), Linkage::Export, &s)?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let fc = fb.ins().call(find, &[h, k]);
            let slot = fb.inst_results(fc)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad = fb.create_block();
            let ok = fb.create_block();
            fb.ins().brif(neg, bad, &[], ok, &[]);
            fb.seal_block(bad);
            fb.seal_block(ok);

            fb.switch_to_block(bad);
            let e = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[e]);

            fb.switch_to_block(ok);
            let bc = fb.ins().load(types::I32, flags, slot, S_BORROW);
            let one32 = fb.ins().iconst(types::I32, 1);
            if acquire {
                let next = fb.ins().iadd(bc, one32);
                fb.ins().store(flags, next, slot, S_BORROW);
                fb.ins().return_(&[next]);
            } else {
                let z32 = fb.ins().iconst(types::I32, 0);
                let empty = fb.ins().icmp(IntCC::SignedLessThanOrEqual, bc, z32);
                let uflow = fb.create_block();
                let dec = fb.create_block();
                fb.ins().brif(empty, uflow, &[], dec, &[]);
                fb.seal_block(uflow);
                fb.seal_block(dec);

                fb.switch_to_block(uflow);
                ret_err(fb, ERR_INVALID_BOUNDS);

                fb.switch_to_block(dec);
                let prev = fb.ins().isub(bc, one32);
                fb.ins().store(flags, prev, slot, S_BORROW);
                fb.ins().return_(&[prev]);
            }
        })?;
    }

    // MemWriteU8(handle, offset, byte) -> 0 or ERR_*
    {
        let s = cranelift_shim_sig(PlatformOpKind::MemWriteU8);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::MemWriteU8),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let off = fb.block_params(entry)[1];
            let byte = fb.block_params(entry)[2];
            let z32 = fb.ins().iconst(types::I32, 0);
            let max_b = fb.ins().iconst(types::I32, 255);
            let lo = fb.ins().icmp(IntCC::SignedLessThan, byte, z32);
            let hi = fb.ins().icmp(IntCC::SignedGreaterThan, byte, max_b);
            let bad_val = fb.ins().bor(lo, hi);
            let err_val = fb.create_block();
            let chk_slot = fb.create_block();
            fb.ins().brif(bad_val, err_val, &[], chk_slot, &[]);
            fb.seal_block(err_val);
            fb.seal_block(chk_slot);

            fb.switch_to_block(err_val);
            ret_err(fb, ERR_INVALID_VALUE);

            fb.switch_to_block(chk_slot);
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let fc = fb.ins().call(find, &[h, k]);
            let slot = fb.inst_results(fc)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad_slot = fb.create_block();
            let chk_oob = fb.create_block();
            fb.ins().brif(neg, bad_slot, &[], chk_oob, &[]);
            fb.seal_block(bad_slot);
            fb.seal_block(chk_oob);

            fb.switch_to_block(bad_slot);
            let e = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[e]);

            fb.switch_to_block(chk_oob);
            let logical = fb.ins().load(types::I64, flags, slot, S_LOGICAL_LEN);
            let off64 = fb.ins().sextend(types::I64, off);
            let oob1 = fb.ins().icmp(IntCC::SignedLessThan, off, z32);
            let oob2 = fb
                .ins()
                .icmp(IntCC::SignedGreaterThanOrEqual, off64, logical);
            let oob = fb.ins().bor(oob1, oob2);
            let bad_oob = fb.create_block();
            let do_wr = fb.create_block();
            fb.ins().brif(oob, bad_oob, &[], do_wr, &[]);
            fb.seal_block(bad_oob);
            fb.seal_block(do_wr);

            fb.switch_to_block(bad_oob);
            ret_err(fb, ERR_INVALID_BOUNDS);

            fb.switch_to_block(do_wr);
            let base_ptr = fb.ins().load(types::I64, flags, slot, S_OS_PTR);
            let addr = fb.ins().iadd(base_ptr, off64);
            let b8 = fb.ins().ireduce(types::I8, byte);
            fb.ins().store(flags, b8, addr, 0);
            fb.ins().return_(&[z32]);
        })?;
    }

    // MemReadU8(handle, offset) -> 0..=255 or ERR_*
    {
        let s = cranelift_shim_sig(PlatformOpKind::MemReadU8);
        let id = declare_fn(
            &mut om,
            shim_symbol_for(PlatformOpKind::MemReadU8),
            Linkage::Export,
            &s,
        )?;
        define_fn(&mut om, id, s, |om, fb, entry| {
            let h = fb.block_params(entry)[0];
            let off = fb.block_params(entry)[1];
            let z32 = fb.ins().iconst(types::I32, 0);
            let find = om.declare_func_in_func(loc.find_slot, fb.func);
            let k = fb.ins().iconst(types::I32, KIND_MEM);
            let fc = fb.ins().call(find, &[h, k]);
            let slot = fb.inst_results(fc)[0];
            let z64 = fb.ins().iconst(types::I64, 0);
            let neg = fb.ins().icmp(IntCC::SignedLessThan, slot, z64);
            let bad_slot = fb.create_block();
            let chk_oob = fb.create_block();
            fb.ins().brif(neg, bad_slot, &[], chk_oob, &[]);
            fb.seal_block(bad_slot);
            fb.seal_block(chk_oob);

            fb.switch_to_block(bad_slot);
            let e = fb.ins().ireduce(types::I32, slot);
            fb.ins().return_(&[e]);

            fb.switch_to_block(chk_oob);
            let logical = fb.ins().load(types::I64, flags, slot, S_LOGICAL_LEN);
            let off64 = fb.ins().sextend(types::I64, off);
            let oob1 = fb.ins().icmp(IntCC::SignedLessThan, off, z32);
            let oob2 = fb
                .ins()
                .icmp(IntCC::SignedGreaterThanOrEqual, off64, logical);
            let oob = fb.ins().bor(oob1, oob2);
            let bad_oob = fb.create_block();
            let do_rd = fb.create_block();
            fb.ins().brif(oob, bad_oob, &[], do_rd, &[]);
            fb.seal_block(bad_oob);
            fb.seal_block(do_rd);

            fb.switch_to_block(bad_oob);
            ret_err(fb, ERR_INVALID_BOUNDS);

            fb.switch_to_block(do_rd);
            let base_ptr = fb.ins().load(types::I64, flags, slot, S_OS_PTR);
            let addr = fb.ins().iadd(base_ptr, off64);
            let val = fb.ins().uload8(types::I32, flags, addr, 0);
            fb.ins().return_(&[val]);
        })?;
    }

    // PLAN-1065: the Windows-applicable sys973 ops (36 W) get REAL bodies
    // (Win32 calls under the same ledger); the bytes-form ops that do not
    // apply to this platform form (14 N) keep the honest named-unsupported
    // stub — never a silent fallback or a link hole. The Linux legs of the
    // shared table ship with PLAN-1063 (Windows runs none of them).
    for kind in SYS973_WINDOWS_N_KINDS {
        emit_sys973_stub(&mut om, *kind, WINCALL)?;
    }
    emit_sys973_stub(&mut om, PlatformOpKind::ProcRunArgvW16, WINCALL)?;
    // PLAN-1147 T-03: byte-buffer / publish ops — named-unsupported stubs on
    // frozen console/sched lanes; ordinary AC links real bodies from
    // `ace-collections-runtime`.
    if !ordinary_runtime {
        for kind in BUF_1147_KINDS {
            emit_sys973_stub(&mut om, *kind, WINCALL)?;
        }
    }
    crate::platform_io_sys973::emit_sys973_win_bodies(
        &mut om,
        state,
        xfer_state,
        &loc,
        WINCALL,
        run_bytes_cap,
    )?;
    if uses_net || ordinary_runtime {
        let state_sig = sig(&[], Some(types::I64));
        let state_address =
            declare_fn(&mut om, "mn_pio_state_address", Linkage::Export, &state_sig)?;
        define_fn(&mut om, state_address, state_sig.clone(), |om, fb, _| {
            let ptr = state_ptr(om, state, fb);
            fb.ins().return_(&[ptr]);
        })?;
        let xfer_address = declare_fn(
            &mut om,
            "mn_pio_xfer_state_address",
            Linkage::Export,
            &state_sig,
        )?;
        define_fn(&mut om, xfer_address, state_sig, |om, fb, _| {
            let ptr = state_ptr(om, xfer_state, fb);
            fb.ins().return_(&[ptr]);
        })?;
    }
    emit_live_resources(&mut om, state)?;

    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit platform shim coff: {e}")))?;
    Ok(bytes)
}

pub(crate) const LIVE_RESOURCES: &str = "mn_pio_has_live_resources";

fn emit_live_resources(om: &mut ObjectModule, state: DataId) -> Result<(), MnError> {
    let signature = sig(&[], Some(types::I32));
    let function = declare_fn(om, LIVE_RESOURCES, Linkage::Export, &signature)?;
    define_fn(om, function, signature, |om, fb, _| {
        let flags = MemFlags::trusted();
        let base = state_ptr(om, state, fb);
        let slots = fb.ins().load(types::I32, flags, base, H_NUM_SLOTS);
        let first = fb.ins().iadd_imm(base, STATE_HEADER_BYTES as i64);
        let zero = fb.ins().iconst(types::I32, 0);

        let scan = fb.create_block();
        fb.append_block_param(scan, types::I32);
        fb.ins().jump(scan, &[zero.into()]);
        fb.switch_to_block(scan);
        let index = fb.block_params(scan)[0];
        let finished = fb.ins().icmp(IntCC::Equal, index, slots);
        let inspect = fb.create_block();
        let done = fb.create_block();
        fb.ins().brif(finished, done, &[], inspect, &[]);
        fb.seal_block(inspect);
        fb.switch_to_block(inspect);
        let wide_index = fb.ins().uextend(types::I64, index);
        let offset = fb.ins().imul_imm(wide_index, SLOT_BYTES as i64);
        let slot = fb.ins().iadd(first, offset);
        let kind = fb.ins().load(types::I32, flags, slot, S_KIND);
        let owned = fb
            .ins()
            .icmp_imm(IntCC::UnsignedGreaterThan, kind, KIND_STREAM);
        let released = fb.ins().load(types::I32, flags, slot, S_RELEASED);
        let open = fb.ins().icmp_imm(IntCC::Equal, released, 0);
        let live = fb.ins().band(owned, open);
        let report = fb.create_block();
        let next = fb.ins().iadd_imm(index, 1);
        fb.ins().brif(live, report, &[], scan, &[next.into()]);
        fb.seal_block(scan);
        fb.seal_block(report);
        fb.seal_block(done);

        fb.switch_to_block(report);
        ret_err(fb, 1);
        fb.switch_to_block(done);
        ret_err(fb, 0);
    })
}

/// PLAN-1040: the shared slot-lookup body (identical ledger semantics on
/// the Win64 COFF and Linux ELF shims). Returns the slot pointer (> 0) or
/// the negative ERR_* sign-extended to i64.
pub(crate) fn emit_find_slot_body(
    om: &mut ObjectModule,
    fb: &mut FunctionBuilder<'_>,
    entry: cranelift_codegen::ir::Block,
    state: cranelift_module::DataId,
    flags: MemFlags,
) {
    let handle = fb.block_params(entry)[0];
    let expected_kind = fb.block_params(entry)[1];
    let base = state_ptr(om, state, fb);
    let bad_h = fb.ins().iconst(types::I64, ERR_INVALID_HANDLE as i64);
    let bad_o = fb.ins().iconst(types::I64, ERR_WRONG_ORIGIN as i64);
    let bad_r = fb.ins().iconst(types::I64, ERR_ALREADY_RELEASED as i64);

    let zero32 = fb.ins().iconst(types::I32, 0);
    let le_zero = fb.ins().icmp(IntCC::SignedLessThanOrEqual, handle, zero32);
    let err_h = fb.create_block();
    let chk_idx = fb.create_block();
    fb.ins().brif(le_zero, err_h, &[], chk_idx, &[]);
    fb.seal_block(chk_idx);

    fb.switch_to_block(chk_idx);
    let mask16 = fb.ins().iconst(types::I32, 0xFFFF);
    let low16 = fb.ins().band(handle, mask16);
    let one32 = fb.ins().iconst(types::I32, 1);
    let idx = fb.ins().isub(low16, one32);
    let shifted = fb.ins().ushr_imm(handle, 16);
    let mask15 = fb.ins().iconst(types::I32, 0x7FFF);
    let gen = fb.ins().band(shifted, mask15);

    let num = fb.ins().load(types::I32, flags, base, H_NUM_SLOTS);
    let neg_idx = fb.ins().icmp(IntCC::SignedLessThan, idx, zero32);
    let oob_idx = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, idx, num);
    let bad_idx = fb.ins().bor(neg_idx, oob_idx);
    let chk_slot = fb.create_block();
    fb.ins().brif(bad_idx, err_h, &[], chk_slot, &[]);
    fb.seal_block(chk_slot);

    fb.switch_to_block(chk_slot);
    let idx64 = fb.ins().sextend(types::I64, idx);
    let off64 = fb.ins().imul_imm(idx64, SLOT_BYTES as i64);
    let hdr = fb.ins().iconst(types::I64, STATE_HEADER_BYTES as i64);
    let slot_off = fb.ins().iadd(off64, hdr);
    let slot = fb.ins().iadd(base, slot_off);

    let skind = fb.ins().load(types::I32, flags, slot, S_KIND);
    let sgen = fb.ins().load(types::I32, flags, slot, S_GEN);
    let empty = fb.ins().icmp(IntCC::Equal, skind, zero32);
    let gen_mismatch = fb.ins().icmp(IntCC::NotEqual, sgen, gen);
    let bad_meta = fb.ins().bor(empty, gen_mismatch);
    let chk_origin = fb.create_block();
    fb.ins().brif(bad_meta, err_h, &[], chk_origin, &[]);
    fb.seal_block(err_h);
    fb.seal_block(chk_origin);

    fb.switch_to_block(err_h);
    fb.ins().return_(&[bad_h]);

    fb.switch_to_block(chk_origin);
    let kind_mismatch = fb.ins().icmp(IntCC::NotEqual, skind, expected_kind);
    let err_o = fb.create_block();
    let chk_rel = fb.create_block();
    fb.ins().brif(kind_mismatch, err_o, &[], chk_rel, &[]);
    fb.seal_block(err_o);
    fb.seal_block(chk_rel);

    fb.switch_to_block(err_o);
    fb.ins().return_(&[bad_o]);

    fb.switch_to_block(chk_rel);
    let srel = fb.ins().load(types::I32, flags, slot, S_RELEASED);
    let is_rel = fb.ins().icmp(IntCC::NotEqual, srel, zero32);
    let err_r = fb.create_block();
    let ok_blk = fb.create_block();
    fb.ins().brif(is_rel, err_r, &[], ok_blk, &[]);
    fb.seal_block(err_r);
    fb.seal_block(ok_blk);

    fb.switch_to_block(err_r);
    fb.ins().return_(&[bad_r]);

    fb.switch_to_block(ok_blk);
    fb.ins().return_(&[slot]);
}

/// PLAN-1040: the shared slot-allocation body (identical ledger semantics
/// on the Win64 COFF and Linux ELF shims).
pub(crate) fn emit_alloc_slot_body(
    om: &mut ObjectModule,
    fb: &mut FunctionBuilder<'_>,
    entry: cranelift_codegen::ir::Block,
    state: cranelift_module::DataId,
    flags: MemFlags,
) {
    let kind = fb.block_params(entry)[0];
    let os_ptr = fb.block_params(entry)[1];
    let logical = fb.block_params(entry)[2];
    let mapped = fb.block_params(entry)[3];
    // PLAN-1065: 5th param `extra` — the std-stream id for stream slots
    // (0 otherwise); the declared signature carries it even when a caller
    // lane never passes a nonzero id.
    let extra = fb
        .block_params(entry)
        .get(4)
        .copied()
        .unwrap_or_else(|| fb.ins().iconst(types::I32, 0));
    let base = state_ptr(om, state, fb);
    let num = fb.ins().load(types::I32, flags, base, H_NUM_SLOTS);
    let cap = fb.ins().iconst(types::I32, MAX_NATIVE_SLOTS as i64);
    let zero32 = fb.ins().iconst(types::I32, 0);
    let one32 = fb.ins().iconst(types::I32, 1);
    let hdr = fb.ins().iconst(types::I64, STATE_HEADER_BYTES as i64);

    let scan = fb.create_block();
    fb.append_block_param(scan, types::I32);
    let use_slot = fb.create_block();
    fb.append_block_param(use_slot, types::I32);
    fb.append_block_param(use_slot, types::I32);
    let grow_chk = fb.create_block();
    let err_blk = fb.create_block();

    fb.ins().jump(scan, &[zero32.into()]);
    fb.switch_to_block(scan);
    let idx_var = fb.block_params(scan)[0];
    let done_scan = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, idx_var, num);
    let inspect = fb.create_block();
    fb.ins().brif(done_scan, grow_chk, &[], inspect, &[]);
    fb.seal_block(grow_chk);
    fb.seal_block(inspect);

    fb.switch_to_block(inspect);
    let i64v = fb.ins().sextend(types::I64, idx_var);
    let ioff = fb.ins().imul_imm(i64v, SLOT_BYTES as i64);
    let soff = fb.ins().iadd(ioff, hdr);
    let cand = fb.ins().iadd(base, soff);
    let rel = fb.ins().load(types::I32, flags, cand, S_RELEASED);
    let bor = fb.ins().load(types::I32, flags, cand, S_BORROW);
    let is_rel = fb.ins().icmp(IntCC::NotEqual, rel, zero32);
    let not_bor = fb.ins().icmp(IntCC::Equal, bor, zero32);
    let reusable = fb.ins().band(is_rel, not_bor);
    let next_i = fb.ins().iadd(idx_var, one32);
    fb.ins().brif(
        reusable,
        use_slot,
        &[idx_var.into(), num.into()],
        scan,
        &[next_i.into()],
    );
    fb.seal_block(scan);

    fb.switch_to_block(grow_chk);
    let full = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, num, cap);
    let next_num = fb.ins().iadd(num, one32);
    fb.ins().brif(
        full,
        err_blk,
        &[],
        use_slot,
        &[num.into(), next_num.into()],
    );
    fb.seal_block(err_blk);
    fb.seal_block(use_slot);

    fb.switch_to_block(err_blk);
    ret_err(fb, ERR_BUDGET);

    fb.switch_to_block(use_slot);
    let slot_idx = fb.block_params(use_slot)[0];
    let new_num = fb.block_params(use_slot)[1];
    let g0 = fb.ins().load(types::I32, flags, base, H_NEXT_GEN);
    let is_z = fb.ins().icmp(IntCC::Equal, g0, zero32);
    let g = fb.ins().select(is_z, one32, g0);
    let g1 = fb.ins().iadd(g, one32);
    let m15 = fb.ins().iconst(types::I32, 0x7FFF);
    let ng0 = fb.ins().band(g1, m15);
    let ng_z = fb.ins().icmp(IntCC::Equal, ng0, zero32);
    let ng = fb.ins().select(ng_z, one32, ng0);
    fb.ins().store(flags, ng, base, H_NEXT_GEN);

    let slot_idx64 = fb.ins().sextend(types::I64, slot_idx);
    let off64 = fb.ins().imul_imm(slot_idx64, SLOT_BYTES as i64);
    let slot_off = fb.ins().iadd(off64, hdr);
    let slot = fb.ins().iadd(base, slot_off);
    let z64 = fb.ins().iconst(types::I64, 0);
    for off in (0..SLOT_BYTES as i32).step_by(8) {
        fb.ins().store(flags, z64, slot, off);
    }
    fb.ins().store(flags, kind, slot, S_KIND);
    fb.ins().store(flags, zero32, slot, S_RELEASED);
    fb.ins().store(flags, g, slot, S_GEN);
    fb.ins().store(flags, zero32, slot, S_BORROW);
    fb.ins().store(flags, os_ptr, slot, S_OS_PTR);
    fb.ins().store(flags, logical, slot, S_LOGICAL_LEN);
    fb.ins().store(flags, mapped, slot, S_MAPPED_LEN);
    fb.ins().store(flags, extra, slot, S_STREAM_ID);

    fb.ins().store(flags, new_num, base, H_NUM_SLOTS);
    let hi = fb.ins().ishl_imm(g, 16);
    let handle_idx = fb.ins().iadd(slot_idx, one32);
    let h = fb.ins().bor(hi, handle_idx);
    fb.ins().return_(&[h]);
}

/// Allowed PE import symbols for the checked Win64 platform I/O lane (zero libc/CRT).
pub const ALLOWED_KERNEL32_IMPORTS: &[&str] = &[
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "GetLastError",
    "GetSystemInfo",
    "VirtualAlloc",
    "VirtualFree",
    // PLAN-1041: Windows text-console classification + Unicode write.
    "GetConsoleMode",
    "SetConsoleMode",
    "SetConsoleCtrlHandler",
    "GetConsoleScreenBufferInfo",
    "WriteConsoleW",
    // PLAN-1065: sys973 system-resource bodies (public kernel32 entry
    // points only — file/path/dir/env/clock/process surfaces).
    "CloseHandle",
    "CreateDirectoryW",
    "CreateFileW",
    "CreateJobObjectW",
    "CreatePipe",
    "CreateProcessW",
    "DeleteFileW",
    "FindClose",
    "FindFirstFileW",
    "FindNextFileW",
    "FlushFileBuffers",
    "GetCommandLineW",
    "GetCurrentDirectoryW",
    // PLAN-1054: text-runtime checks `ACE_TEXT_DIAG` via GetEnvironmentVariableA
    // (already admitted in ALLOWED_ORDINARY_KERNEL32_IMPORTS).
    "GetEnvironmentVariableA",
    "GetEnvironmentVariableW",
    "GetExitCodeProcess",
    "GetFileAttributesW",
    "GetFileInformationByHandle",
    "GetFileSizeEx",
    "GetFinalPathNameByHandleW",
    "GetSystemTimeAsFileTime",
    "MoveFileExW",
    "PeekNamedPipe",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "ReadFile",
    "RemoveDirectoryW",
    "SetCurrentDirectoryW",
    "SetEnvironmentVariableW",
    "SetFilePointerEx",
    "SetHandleInformation",
    "SetInformationJobObject",
    "SetLastError",
    "SleepEx",
    "WaitForSingleObject",
    "AssignProcessToJobObject",
    "TerminateJobObject",
    "GetCurrentThreadId",
    "SwitchToThread",
    "CreateThread",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
    "SleepConditionVariableSRW",
    "WakeConditionVariable",
    "WakeAllConditionVariable",
];

/// PLAN-1065: the CSPRNG entry lives in bcrypt.dll — the ONE non-kernel32
/// system DLL the lane may depend on, exactly this symbol and nothing else.
pub const ALLOWED_BCRYPT_IMPORTS: &[&str] = &["BCryptGenRandom"];

/// PLAN-1180 T-02: kernel32 allowlist for the ordinary AC package lane
/// (`ace-collections-runtime` adds `GetCurrentProcess` and
/// `K32GetProcessMemoryInfo` for physical commit observation).
pub const ALLOWED_ORDINARY_KERNEL32_IMPORTS: &[&str] = &[
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "GetLastError",
    "GetSystemInfo",
    "VirtualAlloc",
    "VirtualFree",
    "GetConsoleMode",
    "SetConsoleMode",
    "SetConsoleCtrlHandler",
    "GetConsoleScreenBufferInfo",
    "WriteConsoleW",
    "CloseHandle",
    "CreateDirectoryW",
    "CreateFileW",
    "CreateJobObjectW",
    "CreatePipe",
    "CreateProcessW",
    "DeleteFileW",
    "FindClose",
    "FindFirstFileW",
    "FindNextFileW",
    "FlushFileBuffers",
    "GetCommandLineW",
    "GetCurrentDirectoryW",
    "GetCurrentProcess",
    "GetEnvironmentVariableA",
    "GetEnvironmentVariableW",
    "GetExitCodeProcess",
    "GetFileAttributesW",
    "GetFileInformationByHandle",
    "GetFileSizeEx",
    "GetFinalPathNameByHandleW",
    "GetModuleFileNameW",
    "GetProcessHeap",
    "GetSystemTimeAsFileTime",
    "HeapAlloc",
    "HeapFree",
    "K32GetProcessMemoryInfo",
    "MoveFileExW",
    "PeekNamedPipe",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "ReadFile",
    "RemoveDirectoryW",
    "SetCurrentDirectoryW",
    "SetEnvironmentVariableW",
    "SetFilePointerEx",
    "SetHandleInformation",
    "SetInformationJobObject",
    "SetLastError",
    "SleepEx",
    "WaitForSingleObject",
    "AssignProcessToJobObject",
    "TerminateJobObject",
    "GetCurrentThreadId",
    "SwitchToThread",
    "CreateThread",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
    "SleepConditionVariableSRW",
    "WakeConditionVariable",
    "WakeAllConditionVariable",
];

/// PLAN-1218 / PLAN-1300: ordinary net-capable AC PEs may also dynamically load
/// the TLS stream provider DLL (sibling via `GetModuleFileNameW`, `AUTO_STDLIB_NATIVE_DIR`,
/// or `AUTO_ACE_TLS_PROVIDER`) via `LoadLibraryW` / `GetProcAddress`.
/// Non-net PEs audited by `audit_ordinary_pe_imports` still forbid these symbols.
pub const ALLOWED_ORDINARY_NET_KERNEL32_IMPORTS: &[&str] = &[
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "GetLastError",
    "GetSystemInfo",
    "VirtualAlloc",
    "VirtualFree",
    "GetConsoleMode",
    "SetConsoleMode",
    "SetConsoleCtrlHandler",
    "GetConsoleScreenBufferInfo",
    "WriteConsoleW",
    "CloseHandle",
    "CreateDirectoryW",
    "CreateFileW",
    "CreateJobObjectW",
    "CreatePipe",
    "CreateProcessW",
    "DeleteFileW",
    "FindClose",
    "FindFirstFileW",
    "FindNextFileW",
    "FlushFileBuffers",
    "GetCommandLineW",
    "GetCurrentDirectoryW",
    "GetCurrentProcess",
    "GetEnvironmentVariableA",
    "GetEnvironmentVariableW",
    "GetExitCodeProcess",
    "GetFileAttributesW",
    "GetFileInformationByHandle",
    "GetFileSizeEx",
    "GetFinalPathNameByHandleW",
    "GetModuleFileNameW",
    "GetProcessHeap",
    "GetProcAddress",
    "GetSystemTimeAsFileTime",
    "HeapAlloc",
    "HeapFree",
    "K32GetProcessMemoryInfo",
    "LoadLibraryW",
    "MoveFileExW",
    "PeekNamedPipe",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "ReadFile",
    "RemoveDirectoryW",
    "SetCurrentDirectoryW",
    "SetEnvironmentVariableW",
    "SetFilePointerEx",
    "SetHandleInformation",
    "SetInformationJobObject",
    "SetLastError",
    "SleepEx",
    "WaitForSingleObject",
    "AssignProcessToJobObject",
    "TerminateJobObject",
    "GetCurrentThreadId",
    "SwitchToThread",
    "CreateThread",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
    "SleepConditionVariableSRW",
    "WakeConditionVariable",
    "WakeAllConditionVariable",
];

/// PLAN-1180 T-02 (D-1147-04 ruling (a)): minimal named `ws2_32.dll` client
/// symbol set verified on the real linked ordinary AC TCP/HTTP PE. Extra
/// WinSock symbols (e.g. `bind`/`listen`/`accept`/`WSASocketW`) and ordinal
/// imports are rejected.
pub const ALLOWED_ORDINARY_WS2_32_IMPORTS: &[&str] = &[
    "WSAStartup",
    "WSACleanup",
    "WSAGetLastError",
    "WSAPoll",
    "GetAddrInfoW",
    "FreeAddrInfoW",
    "socket",
    "connect",
    "getsockopt",
    "ioctlsocket",
    "send",
    "recv",
    "closesocket",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeImportReport {
    pub dlls: Vec<String>,
    pub symbols: Vec<(String, String)>,
}

/// Inspect a linked Win64 PE executable and reject ANY DLL outside the
/// frozen set (kernel32.dll + bcrypt.dll for the PLAN-1065 CSPRNG entry)
/// — `msvcrt.dll`, `ucrtbase.dll`, `vcruntime*.dll`, `api-ms-win-crt-*`
/// stay forbidden — and any unapproved / CRT-delegated import symbol
/// (`malloc`, `free`, `puts`, `printf`, etc.).
pub fn audit_pe_imports(pe_bytes: &[u8]) -> Result<PeImportReport, MnError> {
    audit_pe_imports_with(
        pe_bytes,
        ALLOWED_KERNEL32_IMPORTS,
        ALLOWED_BCRYPT_IMPORTS,
        "native platform-io",
    )
}

/// PLAN-1180 T-02: audit an ordinary AC package PE that does NOT have a
/// reachable authorized network call. `ws2_32.dll` is forbidden.
pub fn audit_ordinary_pe_imports(pe_bytes: &[u8]) -> Result<PeImportReport, MnError> {
    audit_pe_imports_table(
        pe_bytes,
        &[
            ("kernel32.dll", ALLOWED_ORDINARY_KERNEL32_IMPORTS),
            ("bcrypt.dll", ALLOWED_BCRYPT_IMPORTS),
        ],
        "ordinary platform-io",
    )
}

/// PLAN-1180 T-02 (D-1147-04 ruling (a)): audit an ordinary AC package PE that
/// has reachable AND explicitly authorized network calls. Only the minimal
/// named `ws2_32.dll` symbol set is admitted alongside kernel32/bcrypt.
pub fn audit_ordinary_net_pe_imports(pe_bytes: &[u8]) -> Result<PeImportReport, MnError> {
    audit_pe_imports_table(
        pe_bytes,
        &[
            ("kernel32.dll", ALLOWED_ORDINARY_NET_KERNEL32_IMPORTS),
            ("bcrypt.dll", ALLOWED_BCRYPT_IMPORTS),
            ("ws2_32.dll", ALLOWED_ORDINARY_WS2_32_IMPORTS),
        ],
        "ordinary platform-net",
    )
}

/// PLAN-1242: opt-in extended network allowlist (UDP, Named Pipe IPC, DNS, socket options).
pub const ALLOWED_ORDINARY_NETX_KERNEL32_IMPORTS: &[&str] = &[
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "GetLastError",
    "GetSystemInfo",
    "VirtualAlloc",
    "VirtualFree",
    "GetConsoleMode",
    "SetConsoleMode",
    "SetConsoleCtrlHandler",
    "GetConsoleScreenBufferInfo",
    "WriteConsoleW",
    "CloseHandle",
    "CreateDirectoryW",
    "CreateFileW",
    "CreateJobObjectW",
    "CreatePipe",
    "CreateProcessW",
    "CreateNamedPipeW",
    "ConnectNamedPipe",
    "DisconnectNamedPipe",
    "WaitNamedPipeW",
    "SetNamedPipeHandleState",
    "GetOverlappedResult",
    "CreateEventW",
    "CancelIoEx",
    "DeleteFileW",
    "FindClose",
    "FindFirstFileW",
    "FindNextFileW",
    "FlushFileBuffers",
    "GetCommandLineW",
    "GetCurrentDirectoryW",
    "GetCurrentProcess",
    "GetEnvironmentVariableA",
    "GetEnvironmentVariableW",
    "GetExitCodeProcess",
    "GetFileAttributesW",
    "GetFileInformationByHandle",
    "GetFileSizeEx",
    "GetFinalPathNameByHandleW",
    "GetModuleFileNameW",
    "GetProcessHeap",
    "GetProcAddress",
    "GetSystemTimeAsFileTime",
    "HeapAlloc",
    "HeapFree",
    "K32GetProcessMemoryInfo",
    "LoadLibraryW",
    "MoveFileExW",
    "PeekNamedPipe",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "ReadFile",
    "RemoveDirectoryW",
    "SetCurrentDirectoryW",
    "SetEnvironmentVariableW",
    "SetFilePointerEx",
    "SetHandleInformation",
    "SetInformationJobObject",
    "SetLastError",
    "SleepEx",
    "WaitForSingleObject",
    "AssignProcessToJobObject",
    "TerminateJobObject",
    "GetCurrentThreadId",
    "SwitchToThread",
    "CreateThread",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
    "SleepConditionVariableSRW",
    "WakeConditionVariable",
    "WakeAllConditionVariable",
];

pub const ALLOWED_ORDINARY_NETX_WS2_32_IMPORTS: &[&str] = &[
    "WSAStartup",
    "WSACleanup",
    "WSAGetLastError",
    "WSAPoll",
    "GetAddrInfoW",
    "FreeAddrInfoW",
    "socket",
    "bind",
    "connect",
    "sendto",
    "recvfrom",
    "getsockname",
    "getsockopt",
    "setsockopt",
    "shutdown",
    "ioctlsocket",
    "send",
    "recv",
    "closesocket",
];

pub fn audit_ordinary_netx_pe_imports(pe_bytes: &[u8]) -> Result<PeImportReport, MnError> {
    audit_pe_imports_table(
        pe_bytes,
        &[
            ("kernel32.dll", ALLOWED_ORDINARY_NETX_KERNEL32_IMPORTS),
            ("bcrypt.dll", ALLOWED_BCRYPT_IMPORTS),
            ("ws2_32.dll", ALLOWED_ORDINARY_NETX_WS2_32_IMPORTS),
        ],
        "ordinary platform-netx",
    )
}

/// PLAN-1243: opt-in `std.fsx` / `std.info` / `std.dl` Win32 kernel32 allowlist.
pub const ALLOWED_ORDINARY_SYSX_DL_KERNEL32_IMPORTS: &[&str] = &[
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "GetLastError",
    "GetSystemInfo",
    "VirtualAlloc",
    "VirtualFree",
    "GetConsoleMode",
    "SetConsoleMode",
    "SetConsoleCtrlHandler",
    "GetConsoleScreenBufferInfo",
    "WriteConsoleW",
    "CloseHandle",
    "CreateDirectoryW",
    "CreateFileW",
    "CreateJobObjectW",
    "CreatePipe",
    "CreateProcessW",
    "DeleteFileW",
    "FindClose",
    "FindFirstFileW",
    "FindNextFileW",
    "FlushFileBuffers",
    "GetCommandLineW",
    "GetCurrentDirectoryW",
    "GetCurrentProcess",
    "GetCurrentProcessId",
    "GetEnvironmentStringsW",
    "FreeEnvironmentStringsW",
    "GetEnvironmentVariableA",
    "GetEnvironmentVariableW",
    "GetExitCodeProcess",
    "GetFileAttributesExW",
    "GetFileAttributesW",
    "SetFileAttributesW",
    "GetFileInformationByHandle",
    "GetFileSizeEx",
    "GetFinalPathNameByHandleW",
    "GetModuleFileNameW",
    "GetProcessHeap",
    "GetSystemTimeAsFileTime",
    "HeapAlloc",
    "HeapFree",
    "K32GetProcessMemoryInfo",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "GetModuleFileNameW",
    "GetComputerNameExW",
    "GetTimeZoneInformation",
    "CreateHardLinkW",
    "CreateSymbolicLinkW",
    "SetFileTime",
    "LockFileEx",
    "UnlockFileEx",
    "CreateFileMappingW",
    "MapViewOfFile",
    "UnmapViewOfFile",
    "FindFirstChangeNotificationW",
    "FindNextChangeNotification",
    "FindCloseChangeNotification",
    "LoadLibraryA",
    "LoadLibraryW",
    "GetProcAddress",
    "FreeLibrary",
    "GetOverlappedResult",
    "GetTickCount64",
    "MoveFileExW",
    "PeekNamedPipe",
    "ReadFile",
    "RemoveDirectoryW",
    "SetCurrentDirectoryW",
    "SetEnvironmentVariableW",
    "SetFilePointerEx",
    "SetHandleInformation",
    "SetInformationJobObject",
    "SetLastError",
    "SleepEx",
    "WaitForSingleObject",
    "AssignProcessToJobObject",
    "TerminateJobObject",
    // Shared collections runtime synchronization (PLAN-1309).
    "GetCurrentThreadId",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
];

pub fn audit_ordinary_sysx_dl_pe_imports(pe_bytes: &[u8]) -> Result<PeImportReport, MnError> {
    audit_pe_imports_table(
        pe_bytes,
        &[
            ("kernel32.dll", ALLOWED_ORDINARY_SYSX_DL_KERNEL32_IMPORTS),
            ("bcrypt.dll", ALLOWED_BCRYPT_IMPORTS),
        ],
        "ordinary platform-sysx-dl",
    )
}

/// PLAN-1067 T-07: the same audit over a LANE-SPECIFIC allowlist, so a lane
/// that legitimately needs a different OS surface (the task-scheduler
/// runtime's threads, locks and TLS) can be audited without loosening the
/// frozen platform-io contract above. Everything else is unchanged: no
/// unexpected DLLs, no ordinals, no symbol outside the supplied list.
pub fn audit_pe_imports_with(
    pe_bytes: &[u8],
    kernel32: &[&str],
    extra_dll_symbols: &[&str],
    lane: &str,
) -> Result<PeImportReport, MnError> {
    audit_pe_imports_table(
        pe_bytes,
        &[
            ("kernel32.dll", kernel32),
            ("bcrypt.dll", extra_dll_symbols),
        ],
        lane,
    )
}

/// Table-driven Win64 PE import audit: every imported DLL must appear in
/// `allowed` (case-insensitive), ordinal imports are forbidden, and every
/// named symbol must appear in that DLL's allowlist.
pub fn audit_pe_imports_table(
    pe_bytes: &[u8],
    allowed: &[(&str, &[&str])],
    lane: &str,
) -> Result<PeImportReport, MnError> {
    use cranelift_object::object::pe::{ImageNtHeaders64, IMAGE_DIRECTORY_ENTRY_IMPORT};
    use cranelift_object::object::read::pe::{ImageThunkData, PeFile64};
    use cranelift_object::object::LittleEndian as LE;

    let pe =
        PeFile64::parse(pe_bytes).map_err(|e| MnError::Infra(format!("pe.audit.parse: {e}")))?;
    let data_dirs = pe.data_directories();
    let import_dir = data_dirs
        .get(IMAGE_DIRECTORY_ENTRY_IMPORT)
        .ok_or_else(|| MnError::Infra("pe.audit.no-import-table".into()))?;
    if import_dir.virtual_address.get(LE) == 0 {
        return Err(MnError::Infra("pe.audit.empty-import-table".into()));
    }
    let table = pe
        .import_table()
        .map_err(|e| MnError::Infra(format!("pe.audit.import-table: {e}")))?
        .ok_or_else(|| MnError::Infra("pe.audit.missing-import-table".into()))?;

    let mut dlls = Vec::new();
    let mut symbols = Vec::new();
    let mut descs = table
        .descriptors()
        .map_err(|e| MnError::Infra(format!("pe.audit.descriptors: {e}")))?;
    while let Some(desc) = descs
        .next()
        .map_err(|e| MnError::Infra(format!("pe.audit.descriptor: {e}")))?
    {
        let raw_dll = table
            .name(desc.name.get(LE))
            .map_err(|e| MnError::Infra(format!("pe.audit.dll-name: {e}")))?;
        let dll = String::from_utf8_lossy(raw_dll).into_owned();
        let Some((_, allowed_syms)) = allowed
            .iter()
            .find(|(name, _)| dll.eq_ignore_ascii_case(name))
        else {
            return Err(MnError::Unsupported(
                "pe.audit.forbidden-dll",
                format!("unexpected DLL `{dll}` in the {lane} executable"),
            ));
        };
        dlls.push(dll.clone());

        let ilt = desc.original_first_thunk.get(LE);
        let thunk_rva = if ilt != 0 {
            ilt
        } else {
            desc.first_thunk.get(LE)
        };
        let mut thunks = table
            .thunks(thunk_rva)
            .map_err(|e| MnError::Infra(format!("pe.audit.thunks: {e}")))?;
        while let Some(thunk) = thunks
            .next::<ImageNtHeaders64>()
            .map_err(|e| MnError::Infra(format!("pe.audit.thunk: {e}")))?
        {
            if thunk.is_ordinal() {
                return Err(MnError::Unsupported(
                    "pe.audit.ordinal-import",
                    format!("ordinal import from `{dll}` is forbidden in the {lane} audit"),
                ));
            }
            let (_, name_bytes) = table
                .hint_name(thunk.address())
                .map_err(|e| MnError::Infra(format!("pe.audit.hint-name: {e}")))?;
            let sym = String::from_utf8_lossy(name_bytes).into_owned();
            if !allowed_syms.contains(&sym.as_str()) {
                return Err(MnError::Unsupported(
                    "pe.audit.forbidden-symbol",
                    format!("unexpected Win32 import `{sym}` from `{dll}` in the {lane} lane"),
                ));
            }
            symbols.push((dll.clone(), sym));
        }
    }
    Ok(PeImportReport { dlls, symbols })
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod plan1180_pe_audit_tests {
    use super::*;
    use crate::link_driver::{link_only_with_net, ObjectInput};
    use crate::sched::audit_sched_pe_imports;

    #[test]
    fn v02_real_pe_forbidden_winsock_symbol_dll_and_ordinal_rejected() {
        let link_probe = |tag: &str, sym: &str, params: &[types::Type]| -> Vec<u8> {
            let isa = crate::emit::make_isa().unwrap();
            let builder = ObjectBuilder::new(isa, tag, default_libcall_names()).unwrap();
            let mut om = ObjectModule::new(builder);
            let sym_sig = sig(params, Some(types::I64));
            let exit_sig = sig(&[types::I32], None);
            let start_sig = sig(&[], None);
            let sym_id = declare_fn(&mut om, sym, Linkage::Import, &sym_sig).unwrap();
            let exit_id = declare_fn(&mut om, "ExitProcess", Linkage::Import, &exit_sig).unwrap();
            let start_id = declare_fn(&mut om, "v02_entry", Linkage::Export, &start_sig).unwrap();
            define_fn(&mut om, start_id, start_sig, |om, fb, _| {
                let sym_ref = om.declare_func_in_func(sym_id, fb.func);
                let exit_ref = om.declare_func_in_func(exit_id, fb.func);
                let args: Vec<Value> = params
                    .iter()
                    .map(|t| fb.ins().iconst(*t, 0))
                    .collect();
                let _c = fb.ins().call(sym_ref, &args);
                let z32 = fb.ins().iconst(types::I32, 0);
                fb.ins().call(exit_ref, &[z32]);
                fb.ins().return_(&[]);
            })
            .unwrap();
            let obj_bytes = om.finish().emit().unwrap();

            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../target/acnet1180/{tag}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let linked = link_only_with_net(
                &[] as &[ObjectInput],
                &obj_bytes,
                "v02_entry",
                &dir,
                &[],
                "v02 pe audit test\n",
                true,
            )
            .expect("link real PE");
            let pe_bytes = std::fs::read(&linked.exe_path).expect("read linked PE");
            let _ = std::fs::remove_dir_all(&dir);
            pe_bytes
        };

        // (a) Real linked PE importing one forbidden NAMED WinSock symbol
        // (`WSASocketW`) -> rejected as `pe.audit.forbidden-symbol`.
        let wsasock_pe = link_probe(
            "v02_wsasock_pe",
            "WSASocketW",
            &[types::I32, types::I32, types::I32, types::I64, types::I32, types::I32],
        );
        let res = audit_ordinary_net_pe_imports(&wsasock_pe);
        assert!(
            matches!(
                &res,
                Err(MnError::Unsupported("pe.audit.forbidden-symbol", msg))
                    if msg.contains("WSASocketW") && msg.to_ascii_lowercase().contains("ws2_32.dll")
            ),
            "real PE with ws2_32!WSASocketW must be rejected: {res:?}"
        );

        // (b) Default, file-only, and scheduler audits all reject `ws2_32.dll`.
        for (name, r) in [
            ("audit_pe_imports", audit_pe_imports(&wsasock_pe)),
            ("audit_ordinary_pe_imports", audit_ordinary_pe_imports(&wsasock_pe)),
            ("audit_sched_pe_imports", audit_sched_pe_imports(&wsasock_pe)),
            (
                "kernel32-only table",
                audit_pe_imports_table(
                    &wsasock_pe,
                    &[("kernel32.dll", ALLOWED_ORDINARY_KERNEL32_IMPORTS)],
                    "kernel32-only control",
                ),
            ),
        ] {
            assert!(
                matches!(
                    &r,
                    Err(MnError::Unsupported("pe.audit.forbidden-dll", msg))
                        if msg.to_ascii_lowercase().contains("ws2_32.dll")
                ),
                "{name} must reject ws2_32.dll: {r:?}"
            );
        }

        // (c) Real linked PE importing a Windows SDK ordinal WinSock entry
        // (`bind` from `ws2_32.lib`) -> rejected as `pe.audit.ordinal-import`.
        let ordinal_pe = link_probe("v02_ordinal_pe", "bind", &[types::I64, types::I64, types::I32]);
        let ord_res = audit_ordinary_net_pe_imports(&ordinal_pe);
        assert!(
            matches!(
                &ord_res,
                Err(MnError::Unsupported("pe.audit.ordinal-import", _))
            ),
            "ordinal import from ws2_32.lib must be rejected: {ord_res:?}"
        );
    }
}
