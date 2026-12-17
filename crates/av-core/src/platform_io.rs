//! PLAN-1039: Checked Platform I/O & OS Memory Region Primitives (`platform.io/1`, `platform.mem/1`).
//!
//! Single authoritative operation catalog, pre-OS ownership/generation/borrow/bounds
//! verification ledger, per-run capability re-authorization, and direct Windows x64 Win32
//! provider (`kernel32` `GetStdHandle`, `WriteFile`, `GetLastError`, `GetSystemInfo`,
//! `VirtualAlloc`, `VirtualFree`) with zero `std::io` / `libc` / CRT delegation on the OS path.

use crate::av::{CancelCheck, CancelFlag};
use crate::contract::Value;
use crate::host::{AdmissionError, HostError, ProviderScope};
use crate::mir::{MirHostImport, MirModule, MirType};
use std::collections::BTreeSet;

pub const CATEGORY_IO: &str = "platform.io/1";
pub const CATEGORY_MEM: &str = "platform.mem/1";
// PLAN-973 system-resource categories: files & paths, environment, clock,
// entropy and child processes — the same frozen op-table discipline as
// io/mem above (i32 in/out only; 64-bit values compose lo+hi in Auto).
pub const CATEGORY_FILE: &str = "platform.file/1";
pub const CATEGORY_ENV: &str = "platform.env/1";
pub const CATEGORY_CLOCK: &str = "platform.clock/1";
pub const CATEGORY_ENTROPY: &str = "platform.entropy/1";
pub const CATEGORY_PROC: &str = "platform.process/1";
pub const CATEGORY_SIGNAL: &str = "platform.signal/1";
pub const CATEGORY_TTY: &str = "platform.tty/1";
pub const CATEGORY_THREAD: &str = "platform.thread/1";
pub const CATEGORY_SYS_INFO: &str = "platform.sys.info/1";
pub const CATEGORY_DL: &str = "platform.dl/1";
pub const CATEGORY_SQLITE: &str = "platform.sqlite/1";
/// PLAN-1007 T-C03: provider-owned read-only large buffer view primitives.
pub const CATEGORY_VIEW: &str = "platform.view/1";
/// PLAN-1040: the Linux direct-syscall internal probe seam (category
/// `platform.probe/1`). NOT a public file API — the full public File/path
/// contract stays PLAN-973's. These ops exist so the 1040 acceptance can
/// witness raw `openat`/`write`/`close` syscall marshalling (register
/// slots incl. the 4th argument, mode bits, negative errno
/// classification) from ordinary Auto sources on both AV (Linux backend)
/// and AC (ELF shim) without exposing arbitrary syscalls.
pub const CATEGORY_PROBE: &str = "platform.probe/1";

pub const CAP_STDOUT: &str = "platform.io.stdout";
pub const CAP_STDERR: &str = "platform.io.stderr";
pub const CAP_WRITE: &str = "platform.io.write";
pub const CAP_MEM: &str = "platform.mem";
pub const CAP_PROBE: &str = "platform.probe";
/// PLAN-974 (T-02): `platform.net/1` — the minimal TCP socket face.
pub const CATEGORY_NET: &str = "platform.net/1";
pub const CAP_NET_CONNECT: &str = "platform.net.connect";
pub const CAP_NET_WRITE: &str = "platform.net.write";
pub const CAP_NET_READ: &str = "platform.net.read";
pub const CAP_NET_CLOSE: &str = "platform.net.close";
/// PLAN-974 (T-02 inc3): the server face (listen + accept).
pub const CAP_NET_LISTEN: &str = "platform.net.listen";
pub const CAP_NET_UDP: &str = "platform.net.udp";
pub const CAP_NET_IPC: &str = "platform.net.ipc";
pub const CAP_NET_DNS: &str = "platform.net.dns";
pub const CAP_NET_TLS_SERVER: &str = "platform.net.tls_server";
/// PLAN-973 capabilities. One capability per resource family; stdin joins
/// the io category with its own grant so a session can take output-only.
pub const CAP_STDIN: &str = "platform.io.stdin";
pub const CAP_FILE: &str = "platform.file";
pub const CAP_PATH: &str = "platform.file.path";
pub const CAP_FS_ADV: &str = "platform.file.advanced";
pub const CAP_ENV: &str = "platform.env";
pub const CAP_CLOCK: &str = "platform.clock";
pub const CAP_ENTROPY: &str = "platform.entropy";
pub const CAP_PROC: &str = "platform.process";
pub const CAP_SYS_INFO: &str = "platform.sys.info";
pub const CAP_DL: &str = "platform.dl";
pub const CAP_SQLITE: &str = "platform.sqlite";
pub const CAP_SIGNAL: &str = "platform.signal";
pub const CAP_THREAD: &str = "platform.thread";
pub const CAP_ATOMIC: &str = "platform.atomic";
/// PLAN-1007 T-C03: provider-owned read-only large buffer view capability.
pub const CAP_VIEW: &str = "platform.view";
/// PLAN-982 (Q-982-2 ruling (a), step 1): the narrow argv-read grant. It
/// satisfies the per-run argv op AND the two cmdline-read imports (reading
/// the process command line IS an argv read), without opening the spawn
/// family that `platform.process` carries.
pub const CAP_PROC_ARGV: &str = "platform.process.argv";

/// PLAN-982 (Q-982-2 ruling (a) step 1 / B): does `grants` satisfy this
/// import? The three argv-READ symbols (the two cmdline reads + the per-run
/// argv line) accept EITHER key — the narrow `platform.process.argv` (argv
/// reading without the spawn family) or the wide `platform.process` (which
/// subsumes argv reading). Spawn & co. still need the exact wide key: the
/// narrow grant NEVER satisfies them.
pub fn capability_satisfied(
    grants: &std::collections::BTreeSet<String>,
    capability: &str,
    symbol: &str,
) -> bool {
    if grants.contains(capability) {
        return true;
    }
    let is_argv_read = matches!(
        symbol,
        "auto.platform.process.cmdline_w16.v1"
            | "auto.platform.process.cmdline_fill_bytes.v1"
            | "auto.platform.process.run_argv_w16.v1"
    );
    if !is_argv_read {
        return false;
    }
    if capability == CAP_PROC {
        grants.contains(CAP_PROC_ARGV)
    } else if capability == CAP_PROC_ARGV {
        grants.contains(CAP_PROC)
    } else {
        false
    }
}

pub const MAX_PLATFORM_IMPORTS: usize = 16;
pub const MAX_TOTAL_HOST_IMPORTS: usize = 64;
pub const MAX_PLATFORM_CALL_BYTES: usize = 65_536;
pub const MAX_PLATFORM_RUN_BYTES: usize = 1_048_576;
pub const MAX_OS_REGION_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LEDGER_HANDLES: usize = 1024;
pub const MAX_ATOMIC_SLOTS: usize = 256;
pub const MAX_THREAD_HANDLES: usize = 16;
/// PLAN-974: concurrent TCP sockets per run (the ledger counts them).
pub const MAX_NET_SOCKETS: usize = 16;
/// PLAN-974: cumulative net bytes (read + written) per run.
pub const MAX_NET_RUN_BYTES: usize = 1_048_576;
/// PLAN-974: the raw backend marker for "no TCP backend here" (a named
/// control, never a silent zero).
pub const NET_TCP_UNSUPPORTED: u32 = 0x0010_4002;
/// PLAN-1040: bound of one probe `openat` path (excludes the NUL we
/// append ourselves; NAME_MAX-bound kernel paths stay far below this).
pub const MAX_PROBE_PATH_BYTES: usize = 4096;
/// PLAN-1040: marker a backend returns from the probe seam when the
/// current platform has no probe implementation (Windows Win32 backend);
/// distinct from any errno (<=~133) and Win32 error space on purpose.
pub const PROBE_UNSUPPORTED: u32 = 0x0010_4000;
/// PLAN-1040: the only `dirfd` the probe seam admits for `openat`
/// (Linux `AT_FDCWD`); arbitrary dirfds would smuggle kernel handles.
pub const PROBE_AT_FDCWD: i32 = -100;
/// PLAN-1041: marker a backend returns from `console_write16` when the
/// platform has no Windows text-console write (the Linux backend — the
/// common algorithm never selects the console path there because
/// `console_kind` is always 2). Distinct from errno (<=~133) and the
/// Win32 error space on purpose, like `PROBE_UNSUPPORTED`.
pub const CONSOLE_WRITE16_UNSUPPORTED: u32 = 0x0010_4001;
/// PLAN-1041: console classification results (see `IoConsoleKind`).
pub const CONSOLE_KIND_TEXT: i32 = 1;
pub const CONSOLE_KIND_BYTE_SINK: i32 = 2;

// Checked negative i32 error codes returned to guest code (deterministic; never trap on OS or preflight failure).
pub const ERR_UNAUTHORIZED: i32 = -1;
pub const ERR_INVALID_HANDLE: i32 = -2;
pub const ERR_WRONG_ORIGIN: i32 = -3;
pub const ERR_INVALID_BOUNDS: i32 = -4;
pub const ERR_BORROWED: i32 = -5;
pub const ERR_ALREADY_RELEASED: i32 = -6;
pub const ERR_INVALID_VALUE: i32 = -7;
pub const ERR_OS_FAILED: i32 = -8;
pub const ERR_BUDGET: i32 = -9;
/// PLAN-974 inc3: a nonblocking accept found no pending connection — a
/// RETRYABLE condition (the guest polls); never an OS failure.
pub const ERR_WOULDB_BLOCK: i32 = -10;
/// PLAN-973: the op is named-unsupported on THIS backend/target (e.g.
/// Linux `env_set` before the entry-captured environ arrives — deferred to
/// PLAN-1063 with the deferred-required/NOT_RUN handover). A named
/// rejection, never a silent fallback to another provider.
pub const ERR_UNSUPPORTED: i32 = -10;
/// PLAN-973: wait deadline expired (process still running; the ledger has
/// already killed the job tree per the V-03 contract before returning).
pub const ERR_TIMEOUT: i32 = -11;
/// PLAN-1147 T-03: a generation-checked range/view access whose epoch no
/// longer matches the owner region's current generation (the owner was
/// reset or its slot re-allocated since the range was taken). Checked
/// AFTER the released/origin classes, so a range over a freed buffer keeps
/// the sharper `ERR_ALREADY_RELEASED`.
pub const ERR_STALE: i32 = -12;
pub const ERR_STILL_RUNNING: i32 = -12;
pub const ERR_NOT_A_TTY: i32 = -14;

/// PLAN-973 uniform open-flags bit set (mapped to OS flags per backend;
/// read/write/create/truncate/exclusive/append are separate switches per
/// the platform-IO design §7).
pub const OPEN_READ: i32 = 1;
pub const OPEN_WRITE: i32 = 2;
pub const OPEN_CREATE: i32 = 4;
pub const OPEN_TRUNCATE: i32 = 8;
pub const OPEN_EXCLUSIVE: i32 = 16;
pub const OPEN_APPEND: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamDir {
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LenUnit {
    None,
    Utf8Bytes,
    ByteCount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleOrigin {
    None,
    StdStream,
    OsMemRegion,
    NetSocket,
    /// PLAN-973: ledger file handle (`file_*` ops).
    OsFile,
    /// PLAN-973: ledger directory-enumeration handle (`dir_*` ops).
    OsDir,
    /// PLAN-973: ledger child-process handle (`proc_*` ops).
    OsProcess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamKind {
    Stdout,
    Stderr,
    /// PLAN-973: the standard input stream — readable via `file_read_some`
    /// (the legacy `IO.read_line` seam); never writable.
    Stdin,
}

impl StreamKind {
    pub fn capability(self) -> &'static str {
        match self {
            StreamKind::Stdout => CAP_STDOUT,
            StreamKind::Stderr => CAP_STDERR,
            StreamKind::Stdin => CAP_STDIN,
        }
    }

    pub fn win32_std_id(self) -> i32 {
        match self {
            StreamKind::Stdout => -11, // STD_OUTPUT_HANDLE
            StreamKind::Stderr => -12, // STD_ERROR_HANDLE
            StreamKind::Stdin => -10,  // STD_INPUT_HANDLE
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformOpKind {
    IoStdout,
    IoStderr,
    IoWriteSome,
    IoWriteSomeSlice,
    IoLastError,
    MemPageSize,
    MemAllocGranularity,
    MemAlloc,
    MemFree,
    MemLogicalLen,
    MemMappedLen,
    MemBorrow,
    MemUnborrow,
    MemWriteU8,
    MemReadU8,
    /// PLAN-1147 T-03 byte-buffer ledger state: (handle, what) ->
    /// capacity | length | cursor (what = 0 | 1 | 2).
    MemBufStat,
    /// (handle, len) -> 0; a shrink zeroes the vacated tail, cursor clamps.
    MemBufSetLen,
    /// (handle, pos) -> 0; 0..=len only.
    MemBufSetPos,
    /// (handle) -> current epoch (generation, >= 1).
    MemBufEpoch,
    /// (handle) -> new epoch; zeroes the bytes, len = 0, cursor = 0.
    MemBufReset,
    /// (handle, epoch, off, len) -> 0: generation + bounds pre-check only.
    MemViewCheck,
    /// (handle, epoch, off) -> 0..=255 or ERR_*.
    MemViewReadU8,
    /// (handle, epoch, off, byte) -> 0 or ERR_*.
    MemViewWriteU8,
    // PLAN-1147 T-06: the explicitly authorized per-transfer budget path.
    TransferBegin,
    TransferEnd,
    TransferStat,
    // PLAN-1147 T-07: the publish operation (fail-if-exists / overwrite).
    FilePublishW16,
    // PLAN-1180 T-03 (D-1147-03 ruling B): absolute monotonic-clock deadline
    // I/O primitives (`(deadline_lo, deadline_hi)` in monotonic ms -> -11 on
    // expiry) and staging registration for post-run / cancel cleanup.
    FileReadSomeDeadline,
    FileWriteSomeDeadline,
    NetTcpReadIntoDeadline,
    NetTcpWriteRegionDeadline,
    FileStageRegisterW16,
    /// PLAN-1040 probe seam: raw `openat(dirfd, path, flags, mode)` —
    /// returns a raw positive fd or the raw negative Linux errno.
    ProbeOpenat,
    /// PLAN-1040 probe seam: raw `write(fd, bytes)` — returns the written
    /// count or the raw negative Linux errno.
    ProbeWriteFd,
    /// PLAN-1040 probe seam: raw `close(fd)` — returns 0 or the raw
    /// negative Linux errno.
    ProbeClose,
    /// PLAN-1041: classify a std stream handle — 1 = Windows text console,
    /// 2 = byte sink (file/pipe/Linux stream). Negative error codes on real
    /// classification failures (permission); invalid-handle surfaces at the
    /// std-handle query step (1039 behavior).
    IoConsoleKind,
    /// PLAN-1041: write UTF-16LE code units from an OS memory region to a
    /// Windows text console via `WriteConsoleW`. Params: (stream handle,
    /// region handle, unit offset, unit count). Returns units written
    /// (progress) or a negative error code.
    IoConsoleWrite16,
    /// PLAN-974: connect a TCP socket (host, port) — returns a ledger
    /// socket handle or a negative error code.
    NetTcpConnect,
    /// PLAN-974: write UTF-8 bytes to a socket — returns bytes written.
    NetTcpWriteSome,
    /// PLAN-974: read into an OS memory region — returns bytes read
    /// (0 = orderly EOF) or a negative error code.
    NetTcpReadInto,
    /// PLAN-974: close a socket — 0 or a negative error code.
    NetTcpClose,
    /// PLAN-974 inc3: bind a loopback listener (port 0 = ephemeral); the
    /// actual port is observed via `net_tcp_local_port`.
    NetTcpListen,
    /// PLAN-974 inc3: accept one connection on a listener — returns a NEW
    /// socket handle (a fresh ledger entry).
    NetTcpAccept,
    /// PLAN-974 T-08: write RAW BYTES from an OS memory region (non-UTF-8
    /// frames; the write_some Str face stays UTF-8-only).
    NetTcpWriteRegion,
    /// PLAN-974 inc3: the listener's actual bound port (ephemeral recall).
    NetTcpLocalPort,
    /// PLAN-1195: streaming TLS & listener close & stdin read & proc spawn in dir.
    NetTlsConnect,
    NetTlsWriteRegionDeadline,
    NetTlsReadIntoDeadline,
    NetTlsCancel,
    NetTlsClose,
    NetTcpListenerClose,
    NetPollReady,
    IoStdinReadSome,
    ProcSpawnInDirW16,
    ProcSpawnInDirBytes,
    // ---- PLAN-973 system-resource operations --------------------------------
    /// stdin ledger handle (`GetStdHandle` / fd 0).
    IoStdin,
    /// Windows file open: UTF-16LE path units staged in an OS region.
    /// Params (region, unit off, unit count, OPEN_* flags) → file handle.
    FileOpenW16,
    /// Linux file open: raw path bytes (NUL rejected pre-OS). Params
    /// (path, OPEN_* flags) → file handle.
    FileOpenBytes,
    /// Read some bytes into an OS region. Params (handle, region, byte
    /// off, byte len) → byte count (0 = EOF at a nonempty read) or error.
    /// Accepts file handles and the stdin stream handle.
    FileReadSome,
    /// Write some bytes from an OS region. Params (handle, region, byte
    /// off, byte len) → byte count written (real progress) or error.
    FileWriteSome,
    /// Seek. Params (handle, origin 0=set/1=cur/2=end, pos lo, pos hi as
    /// signed 64-bit offset) → new position lo; high half via `file_hi`.
    FileSeek,
    /// Current position lo; high half via `file_hi`.
    FileTell,
    /// High 32 bits of the last 64-bit result on this handle
    /// (seek/tell/size/mtime).
    FileHi,
    /// File size lo; high half via `file_hi`.
    FileSize,
    /// Last-write time as unix milliseconds lo; high half via `file_hi`.
    FileMtimeMs,
    /// Flush OS buffers to durable storage (distinct from Auto buffering).
    FileFlush,
    /// Close a file handle; owner-visible close errors surface here.
    FileClose,
    /// Windows path attributes (GetFileAttributesW): bit0 = directory,
    /// bit1 = read-only; negative error when the path cannot be queried.
    PathAttrsW16,
    /// Linux path attributes via openat(O_PATH)+fstat: same bit layout.
    PathAttrsBytes,
    /// Windows delete file (DeleteFileW).
    FileDeleteW16,
    /// Linux delete file (unlinkat, flags 0).
    FileDeleteBytes,
    /// Windows create directory (CreateDirectoryW).
    DirCreateW16,
    /// Linux create directory (mkdirat, mode 0o777 & umask).
    DirCreateBytes,
    /// Windows delete directory (RemoveDirectoryW — must be empty).
    DirDeleteW16,
    /// Linux delete directory (unlinkat with AT_REMOVEDIR — must be empty).
    DirDeleteBytes,
    /// Windows atomic replace (MoveFileExW, REPLACE_EXISTING) — dest is
    /// replaced in one OS step; a failure keeps the old file untouched.
    FileReplaceW16,
    /// Linux rename (renameat, atomic on the same filesystem).
    FileReplaceBytes,
    /// Windows canonical path: resolve to `\\?\`-prefixed final path
    /// (GetFullPathNameW + GetFinalPathNameByHandleW when openable).
    /// Params (region, unit off, unit count, out region, out unit cap) →
    /// written unit count.
    CanonicalW16,
    /// Linux canonical path via the O_PATH + readlink(/proc/self/fd)
    /// component walk (no libc realpath). Same param/return shape over
    /// raw bytes.
    CanonicalBytes,
    /// Windows directory enumeration open (FindFirstFileW pattern
    /// `<dir>\*`); the first entry is staged in the ledger and drained by
    /// the first `dir_next_w16`.
    DirOpenW16,
    /// Windows next entry name into a region (unit cap) → unit count,
    /// 0 = end of stream.
    DirNextW16,
    /// Close a directory handle (FindClose / close).
    DirClose,
    /// Linux directory open (openat O_RDONLY|O_DIRECTORY) → dir handle.
    DirOpenBytes,
    /// Linux batched directory read (getdents64) into a region → byte
    /// count filled; the shared Auto layer parses linux_dirent64 records.
    DirFillBytes,
    /// Windows env get: (name region, unit off, unit count, out region,
    /// out unit cap) → value unit count (0 = unset).
    EnvGetW16,
    /// Windows env set (SetEnvironmentVariableW): empty value removes.
    EnvSetW16,
    /// Windows env remove.
    EnvRemoveW16,
    /// Linux env get via /proc/self/environ (raw byte snapshot parse in
    /// the shared Auto layer).
    EnvGetBytes,
    /// Unix wall clock in epoch milliseconds (lo; hi via `clock_hi`).
    ClockUnixMs,
    /// Monotonic clock in milliseconds (lo; hi via `clock_hi`) — deadlines
    /// and sleeps only, never wall time.
    ClockMonoMs,
    /// High 32 bits of the last clock result.
    ClockHi,
    /// Sleep the guest thread for whole milliseconds (interruptible by
    /// cancellation on the AV host).
    SleepMs,
    /// Fill an OS region with system CSPRNG bytes (BCryptGenRandom /
    /// getrandom). Params (region, off, len).
    RandFill,
    /// Windows spawn (CreateProcessW + job kill-on-close + optional
    /// capture pipes). Params (cmdline region, unit off, unit count,
    /// mode bit0 = capture) → process handle.
    ProcSpawnW16,
    /// Read captured child output. Params (proc handle, which 1=stdout
    /// 2=stderr, region, off, cap, timeout ms) → byte count; 0 = that
    /// pipe reached EOF; `-11` timeout with no data (V-03: the child is
    /// NOT killed by a pipe-read timeout — `proc_wait` owns the kill).
    ProcPipeRead,
    /// Wait for the child. Params (proc handle, timeout ms <0 = forever).
    /// → exit code; `-11` timeout AFTER killing the job tree (children
    /// included) per the V-03 reclamation contract.
    ProcWait,
    /// Release the process handle (closes pipes; job close kills any
    /// still-running tree).
    ProcRelease,
    /// Terminate the running program with the given exit code. On AV this
    /// returns a controlled `ExecOutcome::Exit` (never kills the host);
    /// on AC it lowers to `ExitProcess`/`exit_group`.
    ProcExit,
    /// Windows copy the full command line into a region (GetCommandLineW)
    /// → unit count; the shared Auto layer parses quoting.
    ProcCmdlineW16,
    /// Linux fill /proc/self/cmdline into a region → byte count
    /// (NUL-separated; the Auto layer parses).
    ProcCmdlineFillBytes,
    /// PLAN-982 (Q-982-2 ruling (a), step 1): the PER-RUN argv line into a
    /// region → unit count. The host sets `[argv0, ...script args]` as a
    /// pre-quoted win32 command line before the execution; unset (standalone
    /// binaries, backends without a host-provided list) errors and the Auto
    /// layer falls back to `proc_cmdline_w16`.
    ProcRunArgvW16,
    /// Windows current directory into a region → unit count.
    ProcCwdW16,
    /// Linux getcwd into a region → byte count.
    ProcCwdBytes,
    /// Windows change directory (SetCurrentDirectoryW).
    ProcChdirW16,
    /// Linux change directory (chdir).
    ProcChdirBytes,
    /// Linux spawn: NUL-separated argv blob (`"cmd\0arg1\0arg2\0"`) +
    /// mode bit0 = capture. Deferred-required on Linux (1063) — the
    /// Windows surface uses `proc_spawn_w16`.
    ProcSpawnBytes,
    ProcSpawnPipedW16,
    ProcSpawnPipedBytes,
    ProcPipeWrite,
    ProcPipeClose,
    ProcTryWait,
    ProcKill,
    SignalInstall,
    SignalPoll,
    SignalRaiseSelf,
    TtyIsTty,
    TtySize,
    TtySetRaw,
    // PLAN-1241: OS threads, hardware atomics & futex (16 ops total).
    ThreadQuery,
    ThreadParkTimeout,
    ThreadUnpark,
    ThreadSpawnWork,
    ThreadJoin,
    ThreadIsFinished,
    ThreadRelease,
    AtomicNew,
    AtomicLoad,
    AtomicStore,
    AtomicSwap,
    AtomicCas,
    AtomicFetchAdd,
    AtomicWait,
    AtomicWake,
    AtomicRelease,
    // PLAN-1242: UDP, IPC, DNS, socket options & TLS server.
    NetUdpBind,
    NetUdpSendTo,
    NetUdpRecvFrom,
    NetUdpCtrl,
    NetIpcOpen,
    NetIpcAccept,
    NetIpcIo,
    NetDnsResolve,
    NetSockOpt,
    NetTlsSrvOpen,
    NetTlsSrvIo,
    FsLinkOp,
    FsAttrOp,
    FsLockOp,
    FsMmapOpen,
    FsMmapCtrl,
    FsWatchOp,
    SysInfoStr,
    SysInfoI32,
    DlOpen,
    DlSym,
    DlCall,
    DlClose,
    SqliteOpen,
    SqliteClose,
    SqliteExec,
    SqlitePrepare,
    SqliteBindInt,
    SqliteBindText,
    SqliteBindNull,
    SqliteStep,
    SqliteColumnCount,
    SqliteColumnType,
    SqliteColumnInt,
    SqliteColumnTextInto,
    SqliteReset,
    SqliteFinalize,
    SqliteLastErrorInto,
    ViewLen,
    ViewAt,
    ViewSlice,
    ViewShare,
    ViewMaterialize,
    ViewBufAt,
    ViewBufFree,
    ViewClose,
}

#[derive(Clone, Copy, Debug)]
pub struct PlatformOpSpec {
    pub kind: PlatformOpKind,
    pub callee: &'static str,
    pub symbol: &'static str,
    pub category: &'static str,
    pub capability: &'static str,
    pub params: &'static [MirType],
    pub param_dirs: &'static [ParamDir],
    pub len_unit: LenUnit,
    pub origin: HandleOrigin,
    pub max_call_bytes: u32,
}

const D_0: &[ParamDir] = &[];
const D_1: &[ParamDir] = &[ParamDir::In];
const D_2: &[ParamDir] = &[ParamDir::In, ParamDir::In];
const D_3: &[ParamDir] = &[ParamDir::In, ParamDir::In, ParamDir::In];
const D_4: &[ParamDir] = &[ParamDir::In, ParamDir::In, ParamDir::In, ParamDir::In];
const D_5: &[ParamDir] = &[ParamDir::In; 5];
const D_6: &[ParamDir] = &[ParamDir::In; 6];
const D_7: &[ParamDir] = &[ParamDir::In; 7];

const P_EMPTY: &[MirType] = &[];
const P_I32: &[MirType] = &[MirType::I32];
const P_I32_STR: &[MirType] = &[MirType::I32, MirType::StrView];
const P_I32_STR_2I32: &[MirType] = &[MirType::I32, MirType::StrView, MirType::I32, MirType::I32];
const P_2I32: &[MirType] = &[MirType::I32, MirType::I32];
const P_3I32: &[MirType] = &[MirType::I32, MirType::I32, MirType::I32];
const P_4I32: &[MirType] = &[MirType::I32, MirType::I32, MirType::I32, MirType::I32];
const P_STR_I32: &[MirType] = &[MirType::StrView, MirType::I32];
const P_5I32: &[MirType] = &[
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
];
const P_7I32: &[MirType] = &[
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
];
const P_6I32: &[MirType] = &[
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
    MirType::I32,
];
// PLAN-973 path-bearing shapes (raw byte paths on Linux).
const P_STR: &[MirType] = &[MirType::StrView];
const P_2STR: &[MirType] = &[MirType::StrView, MirType::StrView];
const P_STR_2I32: &[MirType] = &[MirType::StrView, MirType::I32, MirType::I32];
const P_STR_I32_STR_2I32: &[MirType] = &[
    MirType::StrView,
    MirType::I32,
    MirType::StrView,
    MirType::I32,
    MirType::I32,
];
const P_2STR_I32: &[MirType] = &[MirType::StrView, MirType::StrView, MirType::I32];
const P_I32_2STR_2I32: &[MirType] = &[
    MirType::I32,
    MirType::StrView,
    MirType::StrView,
    MirType::I32,
    MirType::I32,
];

pub const PLATFORM_OPS: &[PlatformOpSpec] = &[
    PlatformOpSpec {
        kind: PlatformOpKind::IoStdout,
        callee: "io_stdout",
        symbol: "auto.platform.io.stdout.v1",
        category: CATEGORY_IO,
        capability: CAP_STDOUT,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::StdStream,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoStderr,
        callee: "io_stderr",
        symbol: "auto.platform.io.stderr.v1",
        category: CATEGORY_IO,
        capability: CAP_STDERR,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::StdStream,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoWriteSome,
        callee: "io_write_some",
        symbol: "auto.platform.io.write_some.v1",
        category: CATEGORY_IO,
        capability: CAP_WRITE,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::StdStream,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoWriteSomeSlice,
        callee: "io_write_some_slice",
        symbol: "auto.platform.io.write_some_slice.v1",
        category: CATEGORY_IO,
        capability: CAP_WRITE,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::StdStream,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoLastError,
        callee: "io_last_error",
        symbol: "auto.platform.io.last_error.v1",
        category: CATEGORY_IO,
        capability: CAP_WRITE,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoConsoleKind,
        callee: "io_console_kind",
        symbol: "auto.platform.io.console_kind.v1",
        category: CATEGORY_IO,
        capability: CAP_WRITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::StdStream,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoConsoleWrite16,
        callee: "io_console_write16",
        symbol: "auto.platform.io.console_write16.v1",
        category: CATEGORY_IO,
        capability: CAP_WRITE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::StdStream,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemPageSize,
        callee: "mem_page_size",
        symbol: "auto.platform.mem.page_size.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemAllocGranularity,
        callee: "mem_alloc_granularity",
        symbol: "auto.platform.mem.alloc_granularity.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemAlloc,
        callee: "mem_alloc",
        symbol: "auto.platform.mem.alloc.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_OS_REGION_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemFree,
        callee: "mem_free",
        symbol: "auto.platform.mem.free.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemLogicalLen,
        callee: "mem_logical_len",
        symbol: "auto.platform.mem.logical_len.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemMappedLen,
        callee: "mem_mapped_len",
        symbol: "auto.platform.mem.mapped_len.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemBorrow,
        callee: "mem_borrow",
        symbol: "auto.platform.mem.borrow.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemUnborrow,
        callee: "mem_unborrow",
        symbol: "auto.platform.mem.unborrow.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemWriteU8,
        callee: "mem_write_u8",
        symbol: "auto.platform.mem.write_u8.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::MemReadU8,
        callee: "mem_read_u8",
        symbol: "auto.platform.mem.read_u8.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemBufStat,
        callee: "mem_buf_stat",
        symbol: "auto.platform.mem.buf_stat.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemBufSetLen,
        callee: "mem_buf_set_len",
        symbol: "auto.platform.mem.buf_set_len.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemBufSetPos,
        callee: "mem_buf_set_pos",
        symbol: "auto.platform.mem.buf_set_pos.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemBufEpoch,
        callee: "mem_buf_epoch",
        symbol: "auto.platform.mem.buf_epoch.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemBufReset,
        callee: "mem_buf_reset",
        symbol: "auto.platform.mem.buf_reset.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemViewCheck,
        callee: "mem_view_check",
        symbol: "auto.platform.mem.view_check.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemViewReadU8,
        callee: "mem_view_read_u8",
        symbol: "auto.platform.mem.view_read_u8.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-03: byte-buffer state / generation-checked range ops.
    PlatformOpSpec {
        kind: PlatformOpKind::MemViewWriteU8,
        callee: "mem_view_write_u8",
        symbol: "auto.platform.mem.view_write_u8.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    // PLAN-1147 T-06 (ruling 1): the transfer budget is ledger state; no
    // handle origin, no byte charge of its own (the charged I/O still goes
    // through the file/net specs above).
    PlatformOpSpec {
        kind: PlatformOpKind::TransferBegin,
        callee: "transfer_begin",
        symbol: "auto.platform.transfer.begin.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::TransferEnd,
        callee: "transfer_end",
        symbol: "auto.platform.transfer.end.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::TransferStat,
        callee: "transfer_stat",
        symbol: "auto.platform.transfer.stat.v1",
        category: CATEGORY_MEM,
        capability: CAP_MEM,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    // ---- PLAN-1040 Linux direct-syscall internal probe seam -------------
    PlatformOpSpec {
        kind: PlatformOpKind::ProbeOpenat,
        callee: "probe_openat",
        symbol: "auto.platform.probe.openat.v1",
        category: CATEGORY_PROBE,
        capability: CAP_PROBE,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProbeWriteFd,
        callee: "probe_write_fd",
        symbol: "auto.platform.probe.write_fd.v1",
        category: CATEGORY_PROBE,
        capability: CAP_PROBE,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProbeClose,
        callee: "probe_close",
        symbol: "auto.platform.probe.close.v1",
        category: CATEGORY_PROBE,
        capability: CAP_PROBE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpConnect,
        callee: "net_tcp_connect",
        symbol: "auto.platform.net.tcp_connect.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_CONNECT,
        params: P_STR_I32,
        param_dirs: D_2,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::None,
        max_call_bytes: 256,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpWriteRegion,
        callee: "net_tcp_write_region",
        symbol: "auto.platform.net.tcp_write_region.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_WRITE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpWriteSome,
        callee: "net_tcp_write_some",
        symbol: "auto.platform.net.tcp_write_some.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_WRITE,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpReadInto,
        callee: "net_tcp_read_into",
        symbol: "auto.platform.net.tcp_read_into.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_READ,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpClose,
        callee: "net_tcp_close",
        symbol: "auto.platform.net.tcp_close.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_CLOSE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpListen,
        callee: "net_tcp_listen",
        symbol: "auto.platform.net.tcp_listen.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_LISTEN,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    // ---- PLAN-973 system-resource operations -------------------------------
    PlatformOpSpec {
        kind: PlatformOpKind::IoStdin,
        callee: "io_stdin",
        symbol: "auto.platform.io.stdin.v1",
        category: CATEGORY_IO,
        capability: CAP_STDIN,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::StdStream,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileOpenW16,
        callee: "file_open_w16",
        symbol: "auto.platform.file.open_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileOpenBytes,
        callee: "file_open_bytes",
        symbol: "auto.platform.file.open_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_STR_I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsFile,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileReadSome,
        callee: "file_read_some",
        symbol: "auto.platform.file.read_some.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsFile,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileWriteSome,
        callee: "file_write_some",
        symbol: "auto.platform.file.write_some.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsFile,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileSeek,
        callee: "file_seek",
        symbol: "auto.platform.file.seek.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileTell,
        callee: "file_tell",
        symbol: "auto.platform.file.tell.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileHi,
        callee: "file_hi",
        symbol: "auto.platform.file.hi.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileSize,
        callee: "file_size",
        symbol: "auto.platform.file.size.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileMtimeMs,
        callee: "file_mtime_ms",
        symbol: "auto.platform.file.mtime_ms.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileFlush,
        callee: "file_flush",
        symbol: "auto.platform.file.flush.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileClose,
        callee: "file_close",
        symbol: "auto.platform.file.close.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::PathAttrsW16,
        callee: "path_attrs_w16",
        symbol: "auto.platform.file.path_attrs_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::PathAttrsBytes,
        callee: "path_attrs_bytes",
        symbol: "auto.platform.file.path_attrs_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileDeleteW16,
        callee: "file_delete_w16",
        symbol: "auto.platform.file.delete_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileDeleteBytes,
        callee: "file_delete_bytes",
        symbol: "auto.platform.file.delete_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirCreateW16,
        callee: "dir_create_w16",
        symbol: "auto.platform.file.dir_create_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirCreateBytes,
        callee: "dir_create_bytes",
        symbol: "auto.platform.file.dir_create_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirDeleteW16,
        callee: "dir_delete_w16",
        symbol: "auto.platform.file.dir_delete_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirDeleteBytes,
        callee: "dir_delete_bytes",
        symbol: "auto.platform.file.dir_delete_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileReplaceW16,
        callee: "file_replace_w16",
        symbol: "auto.platform.file.replace_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FilePublishW16,
        callee: "file_publish_w16",
        symbol: "auto.platform.file.publish_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_7I32,
        param_dirs: D_7,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileReadSomeDeadline,
        callee: "file_read_some_deadline",
        symbol: "auto.platform.file.read_some_deadline.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileWriteSomeDeadline,
        callee: "file_write_some_deadline",
        symbol: "auto.platform.file.write_some_deadline.v1",
        category: CATEGORY_FILE,
        capability: CAP_FILE,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpReadIntoDeadline,
        callee: "net_tcp_read_into_deadline",
        symbol: "auto.platform.net.tcp_read_into_deadline.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_READ,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpWriteRegionDeadline,
        callee: "net_tcp_write_region_deadline",
        symbol: "auto.platform.net.tcp_write_region_deadline.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_WRITE,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileStageRegisterW16,
        callee: "file_stage_register_w16",
        symbol: "auto.platform.file.stage_register_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FileReplaceBytes,
        callee: "file_replace_bytes",
        symbol: "auto.platform.file.replace_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_2STR,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: 2 * MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::CanonicalW16,
        callee: "canonical_w16",
        symbol: "auto.platform.file.canonical_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_5I32,
        param_dirs: D_5,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::CanonicalBytes,
        callee: "canonical_bytes",
        symbol: "auto.platform.file.canonical_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR_2I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirOpenW16,
        callee: "dir_open_w16",
        symbol: "auto.platform.file.dir_open_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsDir,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirNextW16,
        callee: "dir_next_w16",
        symbol: "auto.platform.file.dir_next_w16.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsDir,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirClose,
        callee: "dir_close",
        symbol: "auto.platform.file.dir_close.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsDir,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirOpenBytes,
        callee: "dir_open_bytes",
        symbol: "auto.platform.file.dir_open_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsDir,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DirFillBytes,
        callee: "dir_fill_bytes",
        symbol: "auto.platform.file.dir_fill_bytes.v1",
        category: CATEGORY_FILE,
        capability: CAP_PATH,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsDir,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::EnvGetW16,
        callee: "env_get_w16",
        symbol: "auto.platform.env.get_w16.v1",
        category: CATEGORY_ENV,
        capability: CAP_ENV,
        params: P_5I32,
        param_dirs: D_5,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::EnvSetW16,
        callee: "env_set_w16",
        symbol: "auto.platform.env.set_w16.v1",
        category: CATEGORY_ENV,
        capability: CAP_ENV,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::EnvRemoveW16,
        callee: "env_remove_w16",
        symbol: "auto.platform.env.remove_w16.v1",
        category: CATEGORY_ENV,
        capability: CAP_ENV,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::EnvGetBytes,
        callee: "env_get_bytes",
        symbol: "auto.platform.env.get_bytes.v1",
        category: CATEGORY_ENV,
        capability: CAP_ENV,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ClockUnixMs,
        callee: "clock_unix_ms",
        symbol: "auto.platform.clock.unix_ms.v1",
        category: CATEGORY_CLOCK,
        capability: CAP_CLOCK,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ClockMonoMs,
        callee: "clock_mono_ms",
        symbol: "auto.platform.clock.mono_ms.v1",
        category: CATEGORY_CLOCK,
        capability: CAP_CLOCK,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ClockHi,
        callee: "clock_hi",
        symbol: "auto.platform.clock.hi.v1",
        category: CATEGORY_CLOCK,
        capability: CAP_CLOCK,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SleepMs,
        callee: "sleep_ms",
        symbol: "auto.platform.clock.sleep_ms.v1",
        category: CATEGORY_CLOCK,
        capability: CAP_CLOCK,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpAccept,
        callee: "net_tcp_accept",
        symbol: "auto.platform.net.tcp_accept.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_LISTEN,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpLocalPort,
        callee: "net_tcp_local_port",
        symbol: "auto.platform.net.tcp_local_port.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_LISTEN,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsConnect,
        callee: "net_tls_connect",
        symbol: "auto.platform.net.tls_connect.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_CONNECT,
        params: P_STR_I32_STR_2I32,
        param_dirs: D_5,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsWriteRegionDeadline,
        callee: "net_tls_write_region_deadline",
        symbol: "auto.platform.net.tls_write_region_deadline.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_WRITE,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsReadIntoDeadline,
        callee: "net_tls_read_into_deadline",
        symbol: "auto.platform.net.tls_read_into_deadline.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_READ,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsCancel,
        callee: "net_tls_cancel",
        symbol: "auto.platform.net.tls_cancel.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_CLOSE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsClose,
        callee: "net_tls_close",
        symbol: "auto.platform.net.tls_close.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_CLOSE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTcpListenerClose,
        callee: "net_tcp_listener_close",
        symbol: "auto.platform.net.tcp_listener_close.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_LISTEN,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetPollReady,
        callee: "net_poll_ready",
        symbol: "auto.platform.net.poll_ready.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_READ,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::IoStdinReadSome,
        callee: "io_stdin_read_some",
        symbol: "auto.platform.io.stdin_read_some.v1",
        category: CATEGORY_IO,
        capability: CAP_STDIN,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnInDirW16,
        callee: "proc_spawn_in_dir_w16",
        symbol: "auto.platform.process.spawn_in_dir_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnInDirBytes,
        callee: "proc_spawn_in_dir_bytes",
        symbol: "auto.platform.process.spawn_in_dir_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2STR_I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::RandFill,
        callee: "rand_fill",
        symbol: "auto.platform.entropy.rand_fill.v1",
        category: CATEGORY_ENTROPY,
        capability: CAP_ENTROPY,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnW16,
        callee: "proc_spawn_w16",
        symbol: "auto.platform.process.spawn_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcPipeRead,
        callee: "proc_pipe_read",
        symbol: "auto.platform.process.pipe_read.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcWait,
        callee: "proc_wait",
        symbol: "auto.platform.process.wait.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcRelease,
        callee: "proc_release",
        symbol: "auto.platform.process.release.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcExit,
        callee: "proc_exit",
        symbol: "auto.platform.process.exit.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcCmdlineW16,
        callee: "proc_cmdline_w16",
        symbol: "auto.platform.process.cmdline_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcCmdlineFillBytes,
        callee: "proc_cmdline_fill_bytes",
        symbol: "auto.platform.process.cmdline_fill_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcRunArgvW16,
        callee: "proc_run_argv_w16",
        symbol: "auto.platform.process.run_argv_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC_ARGV,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcCwdW16,
        callee: "proc_cwd_w16",
        symbol: "auto.platform.process.cwd_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcCwdBytes,
        callee: "proc_cwd_bytes",
        symbol: "auto.platform.process.cwd_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcChdirW16,
        callee: "proc_chdir_w16",
        symbol: "auto.platform.process.chdir_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcChdirBytes,
        callee: "proc_chdir_bytes",
        symbol: "auto.platform.process.chdir_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnBytes,
        callee: "proc_spawn_bytes",
        symbol: "auto.platform.process.spawn_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_STR_I32,
        param_dirs: D_2,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnPipedW16,
        callee: "proc_spawn_piped_w16",
        symbol: "auto.platform.process.spawn_piped_w16.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcSpawnPipedBytes,
        callee: "proc_spawn_piped_bytes",
        symbol: "auto.platform.process.spawn_piped_bytes.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcPipeWrite,
        callee: "proc_pipe_write",
        symbol: "auto.platform.process.pipe_write.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_5I32,
        param_dirs: D_5,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcPipeClose,
        callee: "proc_pipe_close",
        symbol: "auto.platform.process.pipe_close.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcTryWait,
        callee: "proc_try_wait",
        symbol: "auto.platform.process.try_wait.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ProcKill,
        callee: "proc_kill",
        symbol: "auto.platform.process.kill.v1",
        category: CATEGORY_PROC,
        capability: CAP_PROC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsProcess,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SignalInstall,
        callee: "signal_install",
        symbol: "auto.platform.signal.install.v1",
        category: CATEGORY_SIGNAL,
        capability: CAP_SIGNAL,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SignalPoll,
        callee: "signal_poll",
        symbol: "auto.platform.signal.poll.v1",
        category: CATEGORY_SIGNAL,
        capability: CAP_SIGNAL,
        params: P_EMPTY,
        param_dirs: D_0,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SignalRaiseSelf,
        callee: "signal_raise_self",
        symbol: "auto.platform.signal.raise_self.v1",
        category: CATEGORY_SIGNAL,
        capability: CAP_SIGNAL,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::TtyIsTty,
        callee: "tty_is_tty",
        symbol: "auto.platform.tty.is_tty.v1",
        category: CATEGORY_TTY,
        capability: CAP_STDOUT,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::TtySize,
        callee: "tty_size",
        symbol: "auto.platform.tty.size.v1",
        category: CATEGORY_TTY,
        capability: CAP_STDOUT,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::TtySetRaw,
        callee: "tty_set_raw",
        symbol: "auto.platform.tty.set_raw.v1",
        category: CATEGORY_TTY,
        capability: CAP_STDIN,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    // ---- PLAN-1241: OS threads, hardware atomics & futex ----
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadQuery,
        callee: "thread_query",
        symbol: "auto.platform.thread.query.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadParkTimeout,
        callee: "thread_park_timeout",
        symbol: "auto.platform.thread.park_timeout.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadUnpark,
        callee: "thread_unpark",
        symbol: "auto.platform.thread.unpark.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadSpawnWork,
        callee: "thread_spawn_work",
        symbol: "auto.platform.thread.spawn_work.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadJoin,
        callee: "thread_join",
        symbol: "auto.platform.thread.join.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadIsFinished,
        callee: "thread_is_finished",
        symbol: "auto.platform.thread.is_finished.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ThreadRelease,
        callee: "thread_release",
        symbol: "auto.platform.thread.release.v1",
        category: CATEGORY_THREAD,
        capability: CAP_THREAD,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicNew,
        callee: "atomic_new",
        symbol: "auto.platform.atomic.new.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicLoad,
        callee: "atomic_load",
        symbol: "auto.platform.atomic.load.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicStore,
        callee: "atomic_store",
        symbol: "auto.platform.atomic.store.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicSwap,
        callee: "atomic_swap",
        symbol: "auto.platform.atomic.swap.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicCas,
        callee: "atomic_cas",
        symbol: "auto.platform.atomic.cas.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicFetchAdd,
        callee: "atomic_fetch_add",
        symbol: "auto.platform.atomic.fetch_add.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicWait,
        callee: "atomic_wait",
        symbol: "auto.platform.atomic.wait.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicWake,
        callee: "atomic_wake",
        symbol: "auto.platform.atomic.wake.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::AtomicRelease,
        callee: "atomic_release",
        symbol: "auto.platform.atomic.release.v1",
        category: CATEGORY_THREAD,
        capability: CAP_ATOMIC,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    // ---- PLAN-1242: UDP, IPC, DNS, socket options & TLS server ----
    PlatformOpSpec {
        kind: PlatformOpKind::NetUdpBind,
        callee: "net_udp_bind",
        symbol: "auto.platform.net.udp_bind.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_UDP,
        params: P_STR_I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetUdpSendTo,
        callee: "net_udp_send_to",
        symbol: "auto.platform.net.udp_send_to.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_UDP,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetUdpRecvFrom,
        callee: "net_udp_recv_from",
        symbol: "auto.platform.net.udp_recv_from.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_UDP,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetUdpCtrl,
        callee: "net_udp_ctrl",
        symbol: "auto.platform.net.udp_ctrl.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_UDP,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetIpcOpen,
        callee: "net_ipc_open",
        symbol: "auto.platform.net.ipc_open.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_IPC,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetIpcAccept,
        callee: "net_ipc_accept",
        symbol: "auto.platform.net.ipc_accept.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_IPC,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetIpcIo,
        callee: "net_ipc_io",
        symbol: "auto.platform.net.ipc_io.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_IPC,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetDnsResolve,
        callee: "net_dns_resolve",
        symbol: "auto.platform.net.dns_resolve.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_DNS,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetSockOpt,
        callee: "net_sock_opt",
        symbol: "auto.platform.net.sock_opt.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_WRITE,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::NetSocket,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsSrvOpen,
        callee: "net_tls_srv_open",
        symbol: "auto.platform.net.tls_srv_open.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_TLS_SERVER,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::NetTlsSrvIo,
        callee: "net_tls_srv_io",
        symbol: "auto.platform.net.tls_srv_io.v1",
        category: CATEGORY_NET,
        capability: CAP_NET_TLS_SERVER,
        params: P_6I32,
        param_dirs: D_6,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsLinkOp,
        callee: "fs_link_op",
        symbol: "auto.platform.file.link_op.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_I32_2STR_2I32,
        param_dirs: D_5,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsAttrOp,
        callee: "fs_attr_op",
        symbol: "auto.platform.file.attr_op.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsLockOp,
        callee: "fs_lock_op",
        symbol: "auto.platform.file.lock_op.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::OsFile,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsMmapOpen,
        callee: "fs_mmap_open",
        symbol: "auto.platform.file.mmap_open.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_STR_I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsMmapCtrl,
        callee: "fs_mmap_ctrl",
        symbol: "auto.platform.file.mmap_ctrl.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_5I32,
        param_dirs: D_5,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::FsWatchOp,
        callee: "fs_watch_op",
        symbol: "auto.platform.file.watch_op.v1",
        category: CATEGORY_FILE,
        capability: CAP_FS_ADV,
        params: P_I32_STR_2I32,
        param_dirs: D_4,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SysInfoStr,
        callee: "sys_info_str",
        symbol: "auto.platform.sys.info_str.v1",
        category: CATEGORY_SYS_INFO,
        capability: CAP_SYS_INFO,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::OsMemRegion,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SysInfoI32,
        callee: "sys_info_i32",
        symbol: "auto.platform.sys.info_i32.v1",
        category: CATEGORY_SYS_INFO,
        capability: CAP_SYS_INFO,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DlOpen,
        callee: "dl_open",
        symbol: "auto.platform.dl.open.v1",
        category: CATEGORY_DL,
        capability: CAP_DL,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DlSym,
        callee: "dl_sym",
        symbol: "auto.platform.dl.sym.v1",
        category: CATEGORY_DL,
        capability: CAP_DL,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DlCall,
        callee: "dl_call",
        symbol: "auto.platform.dl.call.v1",
        category: CATEGORY_DL,
        capability: CAP_DL,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::DlClose,
        callee: "dl_close",
        symbol: "auto.platform.dl.close.v1",
        category: CATEGORY_DL,
        capability: CAP_DL,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteOpen,
        callee: "pio_sqlite_open",
        symbol: "auto.platform.sqlite.open.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_STR,
        param_dirs: D_1,
        len_unit: LenUnit::ByteCount,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PROBE_PATH_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteClose,
        callee: "pio_sqlite_close",
        symbol: "auto.platform.sqlite.close.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteExec,
        callee: "pio_sqlite_exec",
        symbol: "auto.platform.sqlite.exec.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqlitePrepare,
        callee: "pio_sqlite_prepare",
        symbol: "auto.platform.sqlite.prepare.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32_STR,
        param_dirs: D_2,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteBindInt,
        callee: "pio_sqlite_bind_int",
        symbol: "auto.platform.sqlite.bind_int.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteBindText,
        callee: "pio_sqlite_bind_text",
        symbol: "auto.platform.sqlite.bind_text.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_STR_2I32,
        param_dirs: D_3,
        len_unit: LenUnit::Utf8Bytes,
        origin: HandleOrigin::None,
        max_call_bytes: MAX_PLATFORM_CALL_BYTES as u32,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteBindNull,
        callee: "pio_sqlite_bind_null",
        symbol: "auto.platform.sqlite.bind_null.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteStep,
        callee: "pio_sqlite_step",
        symbol: "auto.platform.sqlite.step.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteColumnCount,
        callee: "pio_sqlite_column_count",
        symbol: "auto.platform.sqlite.column_count.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteColumnType,
        callee: "pio_sqlite_column_type",
        symbol: "auto.platform.sqlite.column_type.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteColumnInt,
        callee: "pio_sqlite_column_int",
        symbol: "auto.platform.sqlite.column_int.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteColumnTextInto,
        callee: "pio_sqlite_column_text_into",
        symbol: "auto.platform.sqlite.column_text_into.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_5I32,
        param_dirs: D_5,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteReset,
        callee: "pio_sqlite_reset",
        symbol: "auto.platform.sqlite.reset.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteFinalize,
        callee: "pio_sqlite_finalize",
        symbol: "auto.platform.sqlite.finalize.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::SqliteLastErrorInto,
        callee: "pio_sqlite_last_error_into",
        symbol: "auto.platform.sqlite.last_error_into.v1",
        category: CATEGORY_SQLITE,
        capability: CAP_SQLITE,
        params: P_4I32,
        param_dirs: D_4,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewLen,
        callee: "view_len",
        symbol: "auto.platform.view.len.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewAt,
        callee: "view_at",
        symbol: "auto.platform.view.at.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewSlice,
        callee: "view_slice",
        symbol: "auto.platform.view.slice.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_3I32,
        param_dirs: D_3,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewShare,
        callee: "view_share",
        symbol: "auto.platform.view.share.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewMaterialize,
        callee: "view_materialize",
        symbol: "auto.platform.view.materialize.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewBufAt,
        callee: "view_buf_at",
        symbol: "auto.platform.view.buf_at.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_2I32,
        param_dirs: D_2,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewBufFree,
        callee: "view_buf_free",
        symbol: "auto.platform.view.buf_free.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
    PlatformOpSpec {
        kind: PlatformOpKind::ViewClose,
        callee: "view_close",
        symbol: "auto.platform.view.close.v1",
        category: CATEGORY_VIEW,
        capability: CAP_VIEW,
        params: P_I32,
        param_dirs: D_1,
        len_unit: LenUnit::None,
        origin: HandleOrigin::None,
        max_call_bytes: 0,
    },
];

pub fn lookup_callee(callee: &str) -> Option<&'static PlatformOpSpec> {
    PLATFORM_OPS.iter().find(|op| op.callee == callee)
}

pub fn lookup_symbol(symbol: &str) -> Option<&'static PlatformOpSpec> {
    PLATFORM_OPS.iter().find(|op| op.symbol == symbol)
}

pub fn is_platform_symbol(symbol: &str) -> bool {
    symbol.starts_with("auto.platform.")
}

pub fn declaration(symbol: &str, sig: u32) -> Result<MirHostImport, AdmissionError> {
    let spec = lookup_symbol(symbol).ok_or_else(|| AdmissionError {
        code: "host.unknown-symbol",
        message: "unknown platform operation symbol".into(),
    })?;
    Ok(MirHostImport {
        category: spec.category.into(),
        symbol: spec.symbol.into(),
        sig,
        capability: spec.capability.into(),
        max_call_bytes: spec.max_call_bytes,
    })
}

pub fn validate_import(
    module: &MirModule,
    h: &MirHostImport,
    spec: &PlatformOpSpec,
) -> Result<(), AdmissionError> {
    let sig = module.sig_of(h.sig).ok_or_else(|| AdmissionError {
        code: "host.signature",
        message: "platform operation signature is not a function type".into(),
    })?;
    let params_ok = sig.params.len() == spec.params.len()
        && sig
            .params
            .iter()
            .zip(spec.params.iter())
            .all(|(p, expected)| module.types.get(*p as usize) == Some(expected));
    let ret_ok = module.types.get(sig.result as usize) == Some(&MirType::I32);
    if h.category != spec.category
        || h.capability != spec.capability
        || h.max_call_bytes != spec.max_call_bytes
        || !params_ok
        || !ret_ok
    {
        return Err(AdmissionError {
            code: "host.signature",
            message: "platform operation category/symbol/signature/capability/budget mismatch"
                .into(),
        });
    }
    if !module.capabilities.iter().any(|c| c == &h.capability) {
        return Err(AdmissionError {
            code: "host.unauthorized",
            message: "platform capability requirement is missing".into(),
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unified Host Resource Ledger + Win32 Provider
// ---------------------------------------------------------------------------

pub trait PlatformIoBackend {
    fn std_handle(&mut self, stream: StreamKind) -> Result<usize, u32>;
    fn write_some(
        &mut self,
        stream: StreamKind,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32>;
    fn system_info(&mut self) -> (u32, u32);
    fn virtual_alloc(&mut self, commit_bytes: usize) -> Result<*mut u8, u32>;
    /// PLAN-1040: `mapped_len` is the exact mapping length the ledger
    /// recorded at alloc time. The Win32 implementation ignores it
    /// (`VirtualFree(base, 0, MEM_RELEASE)` releases the whole region by
    /// base); the Linux implementation needs it — `munmap(base, len)`
    /// takes no "whole region" form.
    fn virtual_free(&mut self, base: *mut u8, mapped_len: usize) -> Result<(), u32>;
    /// PLAN-1040 probe seam. `path` is the raw guest byte slice WITHOUT a
    /// NUL terminator; the backend appends one on the OS boundary. Returns
    /// the raw positive fd or the raw NEGATIVE Linux errno value. The
    /// default reports `PROBE_UNSUPPORTED` (no probe on this platform).
    fn probe_openat(
        &mut self,
        _dirfd: i32,
        _path: &[u8],
        _flags: i32,
        _mode: i32,
    ) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn probe_write_fd(&mut self, _fd: i32, _bytes: &[u8]) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn probe_close(&mut self, _fd: i32) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-1041: classify a std-stream OS handle. `Ok(1)` = Windows text
    /// console, `Ok(2)` = byte sink (file/pipe/Linux stream). `Err` carries
    /// the raw OS error for REAL classification failures (e.g. access
    /// denied); "not a console" is `Ok(2)`, never an error. The default
    /// reports byte-sink (platforms without a text-console API).
    fn console_kind(&mut self, _os_handle: usize) -> Result<i32, u32> {
        Ok(CONSOLE_KIND_BYTE_SINK)
    }
    /// PLAN-1041: write UTF-16LE code units to a text console via
    /// `WriteConsoleW`. Returns units written (real OS progress; may be
    /// fewer than requested — the caller keeps unit-level state). The
    /// default reports the unsupported marker (no console write here).
    fn console_write16(
        &mut self,
        _stream: StreamKind,
        _os_handle: usize,
        _units: &[u16],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(CONSOLE_WRITE16_UNSUPPORTED)
    }
    /// PLAN-974 (T-02): the TCP backend face. `host` is the raw guest
    /// byte slice (no NUL). Returns a backend-owned socket id (stored in
    /// the ledger entry, mirroring `os_handle`) or the raw OS error.
    fn net_connect(&mut self, _host: &[u8], _port: i32) -> Result<u64, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// Write bytes to a backend socket; returns real OS progress.
    fn net_write_some(
        &mut self,
        _socket: u64,
        _bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// Read into `buf`; `Ok(0)` = orderly EOF. Returns bytes read.
    fn net_read_some(&mut self, _socket: u64, _buf: &mut [u8]) -> Result<usize, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// Close a backend socket; the entry release is ledger-owned.
    fn net_close(&mut self, _socket: u64) -> Result<(), u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-1234: poll `(backend_id, is_listener, events, out_revents)` for readiness.
    fn net_poll_ready(
        &mut self,
        _entries: &mut [(u64, bool, i32, i32)],
        _timeout_ms: i32,
    ) -> Result<usize, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-1242: socket options (0=TCP_NODELAY, 1=SO_REUSEADDR, 2=shutdown).
    fn net_sock_opt(&mut self, _socket: u64, _op: i32, _val: i32) -> i32 {
        -10
    }
    /// PLAN-1242: TLS server open/io via explicit TLS provider.
    fn net_tls_srv_open(&mut self, _port: i32, _spec: &[u8]) -> i32 {
        -99
    }
    fn net_tls_srv_io(
        &mut self,
        _h: i32,
        _op: i32,
        _buf: &mut [u8],
        _timeout_ms: i32,
    ) -> i32 {
        -99
    }
    /// PLAN-1243: opt-in advanced FS, sys.info & sys.dl backend hooks.
    fn fs_link_op(&mut self, _op: i32, _a: &[u8], _b: &[u8], _flag: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    fn fs_attr_op(&mut self, _op: i32, _path: &[u8], _arg1: i32, _arg2: i32) -> i32 {
        -99
    }
    fn fs_lock_op(&mut self, _os_handle: i64, _op: i32, _flags: i32) -> i32 {
        -99
    }
    fn fs_mmap_open(&mut self, _path: &[u8], _max_len: i32) -> i32 {
        -99
    }
    fn fs_mmap_ctrl(&mut self, _mh: i32, _op: i32, _off: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    fn fs_watch_op(&mut self, _op: i32, _path: &[u8], _wh: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    fn sys_info_str(&mut self, _kind: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    fn sys_info_i32(&mut self, _kind: i32) -> i32 {
        -99
    }
    fn dl_open(&mut self, _path: &[u8]) -> i32 {
        -99
    }
    fn dl_sym(&mut self, _dh: i32, _name: &[u8]) -> i32 {
        -99
    }
    fn dl_call(&mut self, _sh: i32, _argc: i32, _arg0: i32) -> i32 {
        -99
    }
    fn dl_close(&mut self, _dh: i32) -> i32 {
        -99
    }
    fn sqlite_open(&mut self, _path: &[u8]) -> i32 {
        -99
    }
    fn sqlite_close(&mut self, _conn: i32) -> i32 {
        -99
    }
    fn sqlite_exec(&mut self, _conn: i32, _sql: &[u8]) -> i32 {
        -99
    }
    fn sqlite_prepare(&mut self, _conn: i32, _sql: &[u8]) -> i32 {
        -99
    }
    fn sqlite_bind_int(&mut self, _stmt: i32, _idx: i32, _val: i32) -> i32 {
        -99
    }
    fn sqlite_bind_text(&mut self, _val: &[u8], _stmt: i32, _idx: i32) -> i32 {
        -99
    }
    fn sqlite_bind_null(&mut self, _stmt: i32, _idx: i32) -> i32 {
        -99
    }
    fn sqlite_step(&mut self, _stmt: i32) -> i32 {
        -99
    }
    fn sqlite_column_count(&mut self, _stmt: i32) -> i32 {
        -99
    }
    fn sqlite_column_type(&mut self, _stmt: i32, _col: i32) -> i32 {
        -99
    }
    fn sqlite_column_int(&mut self, _stmt: i32, _col: i32) -> i32 {
        -99
    }
    fn sqlite_column_text_into(&mut self, _stmt: i32, _col: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    fn sqlite_reset(&mut self, _stmt: i32) -> i32 {
        -99
    }
    fn sqlite_finalize(&mut self, _stmt: i32) -> i32 {
        -99
    }
    fn sqlite_last_error_into(&mut self, _conn: i32, _out: &mut [u8]) -> i32 {
        -99
    }
    /// PLAN-1218: streaming TLS transport port (explicit provider; -99 = unsupported).
    fn net_tls_connect(
        &mut self,
        _host: &[u8],
        _port: i32,
        _trust: &[u8],
        _deadline_ms: i64,
    ) -> i32 {
        -99
    }
    fn net_tls_write_deadline(&mut self, _sid: i32, _data: &[u8], _deadline_ms: i64) -> i32 {
        -10
    }
    fn net_tls_read_deadline(&mut self, _sid: i32, _buf: &mut [u8], _deadline_ms: i64) -> i32 {
        -10
    }
    fn net_tls_cancel(&mut self, _sid: i32) -> i32 {
        -10
    }
    fn net_tls_close(&mut self, _sid: i32) -> i32 {
        -10
    }
    /// PLAN-974 inc3: bind a loopback listener (port 0 = ephemeral);
    /// returns a backend-owned listener id.
    fn net_listen(&mut self, _port: i32) -> Result<u64, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-974 inc3: accept one connection on a listener; returns a
    /// backend socket id (the ledger opens a FRESH entry for it).
    fn net_accept(&mut self, _listener: u64) -> Result<u64, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-974 inc3: the listener's actual bound port.
    fn net_local_port(&mut self, _listener: u64) -> Result<i32, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }

    // ---- PLAN-973 system-resource backend surface --------------------------
    // Unit/layout conventions (frozen in the plan T-01 record):
    // - `*_w16` ops: paths/values staged as UTF-16LE code units (the
    //   shared Auto layer converted them; the backend appends the NUL
    //   terminator on the OS boundary only).
    // - `*_bytes` ops: raw guest path bytes WITHOUT a terminator.
    // - open flags: the uniform `OPEN_*` bit set (read/write/create/
    //   truncate/exclusive/append are separate switches).
    // - attrs bits: 1 = directory, 2 = read-only.
    // Defaults report `PROBE_UNSUPPORTED` so each backend implements
    // exactly the surface it genuinely serves (no silent cross-fallback).

    /// Windows file open (`CreateFileW`) → raw OS handle.
    fn file_open_w16(&mut self, _units: &[u16], _flags: i32) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux file open (`openat`, O_CLOEXEC always) → raw fd.
    fn file_open_bytes(&mut self, _path: &[u8], _flags: i32) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Read some bytes into `buf` (`ReadFile`/`read`). `Ok(0)` on a
    /// nonempty request is EOF; a zero-capacity request never implies EOF.
    fn file_read_some(
        &mut self,
        _os_handle: usize,
        _buf: &mut [u8],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Write some bytes (`WriteFile`/`write`) → real byte progress.
    fn file_write_some(
        &mut self,
        _os_handle: usize,
        _bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Seek (`SetFilePointerEx`/`lseek`); origin 0=set 1=cur 2=end.
    fn file_seek(&mut self, _os_handle: usize, _origin: i32, _offset: i64) -> Result<i64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Current file position.
    fn file_tell(&mut self, _os_handle: usize) -> Result<i64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// File size in bytes.
    fn file_size(&mut self, _os_handle: usize) -> Result<u64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Last-write time as unix milliseconds.
    fn file_mtime_ms(&mut self, _os_handle: usize) -> Result<i64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Flush OS buffers to durable storage.
    fn file_flush(&mut self, _os_handle: usize) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Close a raw file handle; close errors surface here.
    fn file_close(&mut self, _os_handle: usize) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows path attribute bits (1=dir, 2=readonly).
    fn path_attrs_w16(&mut self, _units: &[u16]) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux path attribute bits.
    fn path_attrs_bytes(&mut self, _path: &[u8]) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn file_delete_w16(&mut self, _units: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn file_delete_bytes(&mut self, _path: &[u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn dir_create_w16(&mut self, _units: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn dir_create_bytes(&mut self, _path: &[u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Delete an EMPTY directory (RemoveDirectoryW / unlinkat AT_REMOVEDIR).
    fn dir_delete_w16(&mut self, _units: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn dir_delete_bytes(&mut self, _path: &[u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Atomic replace (`MoveFileExW`/`renameat`): dest replaced in one OS
    /// step; a failure leaves the old file untouched.
    fn file_replace_w16(&mut self, _src: &[u16], _dst: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-1147 T-07: publish with an explicit commit mode (0 overwrite,
    /// 1 fail-if-exists).
    fn file_publish_w16(&mut self, _src: &[u16], _dst: &[u16], _mode: u32) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-1180 T-03: file read bounded by a monotonic-clock absolute deadline
    /// (`deadline_ms`, same epoch as `clock_mono_ms`). Returns `Err(u32::MAX - 1)`
    /// on deadline expiry (`ERR_TIMEOUT = -11`), `Err(995)`/`Err(125)` on cancel.
    fn file_read_some_deadline(
        &mut self,
        _os_handle: usize,
        _buf: &mut [u8],
        _deadline_ms: i64,
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-1180 T-03: file write bounded by a monotonic-clock absolute deadline.
    fn file_write_some_deadline(
        &mut self,
        _os_handle: usize,
        _bytes: &[u8],
        _deadline_ms: i64,
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-1180 T-03: TCP read bounded by a monotonic-clock absolute deadline.
    fn net_read_some_deadline(
        &mut self,
        _socket: u64,
        _buf: &mut [u8],
        _deadline_ms: i64,
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-1180 T-03: TCP write bounded by a monotonic-clock absolute deadline.
    fn net_write_some_deadline(
        &mut self,
        _socket: u64,
        _bytes: &[u8],
        _deadline_ms: i64,
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        Err(NET_TCP_UNSUPPORTED)
    }
    /// PLAN-1180 T-03: record a staging-file cleanup failure observed during
    /// post-run teardown so hosts can inspect the exact path and OS error code.
    fn record_staging_cleanup_error(&mut self, _path_w16: &[u16], _os_err: u32) {}
    fn file_replace_bytes(&mut self, _src: &[u8], _dst: &[u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Canonical path into `out` → written unit count. Windows resolves
    /// the `\\?\`-prefixed final path; Linux does the O_PATH+readlink
    /// component walk.
    fn canonical_w16(&mut self, _units: &[u16], _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn canonical_bytes(&mut self, _path: &[u8], _out: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows directory open (`FindFirstFileW` on `<dir>\*`) → handle
    /// plus the first entry name (drained by the first `dir_next_w16`).
    fn dir_open_w16(&mut self, _units: &[u16]) -> Result<(usize, Option<Vec<u16>>), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Next entry name into `out` → unit count; `Ok(0)` = end.
    fn dir_next_w16(&mut self, _os_handle: usize, _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn dir_close(&mut self, _os_handle: usize) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux directory open (O_RDONLY|O_DIRECTORY) → fd.
    fn dir_open_bytes(&mut self, _path: &[u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux batched `getdents64` into `buf` → byte count filled.
    fn dir_fill_bytes(&mut self, _os_handle: usize, _buf: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows env get → value unit count; `Ok(0)` = unset.
    fn env_get_w16(&mut self, _name: &[u16], _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows env set (empty value removes).
    fn env_set_w16(&mut self, _name: &[u16], _value: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn env_remove_w16(&mut self, _name: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux env snapshot via /proc/self/environ → byte count filled.
    fn env_get_bytes(&mut self, _out: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Wall clock (epoch ms).
    fn clock_unix_ms(&mut self) -> Result<i64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Monotonic clock (ms) — deadlines/sleeps only.
    fn clock_mono_ms(&mut self) -> Result<i64, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Sleep whole ms, cancellation-checked between bounded slices.
    fn sleep_ms(&mut self, _ms: u32, _cancel: &CancelFlag) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// CSPRNG fill (`BCryptGenRandom`/`getrandom`).
    fn rand_fill(&mut self, _buf: &mut [u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows spawn (`CreateProcessW` + job kill-on-close; capture pipes
    /// when requested — the parent's write ends are closed here so EOF is
    /// observable). Returns the raw process/job/pipe-read handles.
    fn proc_spawn_w16(&mut self, _cmdline: &[u16], _capture: bool) -> Result<ProcSpawn, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux spawn (NUL-separated argv blob + mode bit0 = capture).
    fn proc_spawn_bytes(&mut self, _argv_blob: &[u8], _capture: bool) -> Result<ProcSpawn, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_spawn_in_dir_bytes(
        &mut self,
        _argv_blob: &[u8],
        _dir: &[u8],
        _capture: bool,
    ) -> Result<ProcSpawn, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn io_stdin_read_some(&mut self, _buf: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Bytes currently available on a capture pipe (`PeekNamedPipe`).
    fn pipe_avail(&mut self, _os_handle: usize) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Wait for the child process handle: `Ok(true)` = exited within the
    /// timeout, `Ok(false)` = timeout (child NOT killed — the caller owns
    /// the V-03 kill contract). `timeout_ms < 0` = wait forever.
    fn wait_child(&mut self, _os_handle: usize, _timeout_ms: i32) -> Result<bool, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Child exit code after a signaled wait.
    fn child_exit_code(&mut self, _os_handle: usize) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Kill the whole job tree (`TerminateJobObject`) — grandchildren
    /// included (V-03/V-08 reclamation contract).
    fn kill_tree(&mut self, _job_handle: usize) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Close a raw non-file handle (job / pipe ends).
    fn close_raw(&mut self, _os_handle: usize) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Windows full command line → unit count (shared Auto parses quotes).
    fn proc_cmdline_w16(&mut self, _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// PLAN-982 (Q-982-2 (a) step 1): the host-provided per-run argv line
    /// → unit count. Unset by default (standalone context — the Auto layer
    /// falls back to the process command line).
    fn proc_run_argv_w16(&mut self, _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    /// Linux /proc/self/cmdline fill → byte count.
    fn proc_cmdline_fill_bytes(&mut self, _out: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_cwd_w16(&mut self, _out: &mut [u16]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_cwd_bytes(&mut self, _out: &mut [u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_chdir_w16(&mut self, _units: &[u16]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_chdir_bytes(&mut self, _path: &[u8]) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_spawn_piped_w16(&mut self, _cmdline: &[u16]) -> Result<ProcSpawn, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_spawn_piped_bytes(&mut self, _argv_blob: &[u8]) -> Result<ProcSpawn, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn proc_pipe_write(&mut self, _os_handle: usize, _bytes: &[u8]) -> Result<usize, u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn signal_install(&mut self, _mask: i32) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn signal_poll(&mut self) -> i32 {
        0
    }
    fn signal_raise_self(&mut self, _sig: i32) -> Result<(), u32> {
        Err(PROBE_UNSUPPORTED)
    }
    fn tty_is_tty(&mut self, _stream_id: i32) -> Result<bool, u32> {
        Ok(false)
    }
    fn tty_size(&mut self, _stream_id: i32) -> Result<i32, u32> {
        Ok(0)
    }
    fn tty_set_raw(&mut self, _enable: bool) -> Result<i32, u32> {
        Ok(ERR_NOT_A_TTY)
    }
}

/// PLAN-973: raw OS handle bundle returned by `proc_spawn_w16` (the
/// ledger takes ownership; `write` ends are already closed in the parent
/// so pipe EOF tracks child exit).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcSpawn {
    pub process: usize,
    pub job: usize,
    pub out_read: usize,
    pub err_read: usize,
    pub in_write: usize,
}

#[cfg(windows)]
mod win32 {
    pub const MEM_COMMIT: u32 = 0x1000;
    pub const MEM_RESERVE: u32 = 0x2000;
    pub const MEM_RELEASE: u32 = 0x8000;
    pub const PAGE_READWRITE: u32 = 0x04;
    pub const ERROR_INVALID_HANDLE: u32 = 6;
    pub const ERROR_ACCESS_DENIED: u32 = 5;
    // PLAN-973 flag constants (public Win32 semantics; no CRT).
    pub const GENERIC_READ: u32 = 0x8000_0000;
    pub const GENERIC_WRITE: u32 = 0x4000_0000;
    pub const FILE_SHARE_READ: u32 = 0x1;
    pub const FILE_SHARE_WRITE: u32 = 0x2;
    pub const FILE_SHARE_DELETE: u32 = 0x4;
    pub const CREATE_NEW: u32 = 1;
    pub const CREATE_ALWAYS: u32 = 2;
    pub const OPEN_EXISTING: u32 = 3;
    pub const OPEN_ALWAYS: u32 = 4;
    pub const TRUNCATE_EXISTING: u32 = 5;
    pub const INVALID_HANDLE_VALUE: isize = -1;
    pub const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;
    pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
    pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    pub const FILE_READ_ATTRIBUTES: u32 = 0x0080;
    pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    pub const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    /// PLAN-1147 T-07: flush the commit through to disk before returning.
    pub const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    pub const STARTF_USESTDHANDLES: u32 = 0x100;
    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    pub const INFINITE_U32: u32 = 0xFFFF_FFFF;
    pub const WAIT_OBJECT_0: u32 = 0;
    pub const WAIT_TIMEOUT: u32 = 0x102;
    pub const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    #[allow(non_upper_case_globals)]
    pub const JobObjectExtendedLimitInformation: i32 = 9;
    /// `BCryptGenRandom` with a NULL algorithm handle +
    /// `BCRYPT_USE_SYSTEM_PREFERRED_RNG` (0x2) — the documented public
    /// system CSPRNG entry; no handle management, no user entropy.
    pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x2;
    /// unix epoch shift: FILETIME (100ns since 1601-01-01) → unix ms.
    pub const FILETIME_UNIX_EPOCH_100NS: i64 = 116_444_736_000_000_000;

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct SYSTEM_INFO {
        pub wProcessorArchitecture: u16,
        pub wReserved: u16,
        pub dwPageSize: u32,
        pub lpMinimumApplicationAddress: *mut u8,
        pub lpMaximumApplicationAddress: *mut u8,
        pub dwActiveProcessorMask: usize,
        pub dwNumberOfProcessors: u32,
        pub dwProcessorType: u32,
        pub dwAllocationGranularity: u32,
        pub wProcessorLevel: u16,
        pub wProcessorRevision: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    #[allow(non_snake_case)]
    pub struct FILETIME {
        pub dwLowDateTime: u32,
        pub dwHighDateTime: u32,
    }

    impl FILETIME {
        pub fn to_unix_ms(self) -> i64 {
            let raw = ((self.dwHighDateTime as i64) << 32) | self.dwLowDateTime as i64;
            (raw - FILETIME_UNIX_EPOCH_100NS) / 10_000
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    #[allow(non_snake_case)]
    pub struct BY_HANDLE_FILE_INFORMATION {
        pub dwFileAttributes: u32,
        pub ftCreationTime: FILETIME,
        pub ftLastAccessTime: FILETIME,
        pub ftLastWriteTime: FILETIME,
        pub dwVolumeSerialNumber: u32,
        pub nFileSizeHigh: u32,
        pub nFileSizeLow: u32,
        pub nNumberOfLinks: u32,
        pub nFileIndexHigh: u32,
        pub nFileIndexLow: u32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct WIN32_FIND_DATAW {
        pub dwFileAttributes: u32,
        pub ftCreationTime: FILETIME,
        pub ftLastAccessTime: FILETIME,
        pub ftLastWriteTime: FILETIME,
        pub nFileSizeHigh: u32,
        pub nFileSizeLow: u32,
        pub dwReserved0: u32,
        pub dwReserved1: u32,
        pub cFileName: [u16; 260],
        pub cAlternateFileName: [u16; 14],
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct SECURITY_ATTRIBUTES {
        pub nLength: u32,
        pub lpSecurityDescriptor: *mut u8,
        pub bInheritHandle: i32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct STARTUPINFOW {
        pub cb: u32,
        pub lpReserved: *mut u16,
        pub lpDesktop: *mut u16,
        pub lpTitle: *mut u16,
        pub dwX: u32,
        pub dwY: u32,
        pub dwXSize: u32,
        pub dwYSize: u32,
        pub dwXCountChars: u32,
        pub dwYCountChars: u32,
        pub dwFillAttribute: u32,
        pub dwFlags: u32,
        pub wShowWindow: u16,
        pub cbReserved2: u16,
        pub lpReserved2: *mut u8,
        pub hStdInput: isize,
        pub hStdOutput: isize,
        pub hStdError: isize,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct PROCESS_INFORMATION {
        pub hProcess: isize,
        pub hThread: isize,
        pub dwProcessId: u32,
        pub dwThreadId: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    #[allow(non_snake_case)]
    pub struct IO_COUNTERS {
        pub ReadOperationCount: u64,
        pub WriteOperationCount: u64,
        pub OtherOperationCount: u64,
        pub ReadTransferCount: u64,
        pub WriteTransferCount: u64,
        pub OtherTransferCount: u64,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
        pub PerProcessUserTimeLimit: i64,
        pub PerJobUserTimeLimit: i64,
        pub LimitFlags: u32,
        pub MinimumWorkingSetSize: usize,
        pub MaximumWorkingSetSize: usize,
        pub ActiveProcessLimit: u32,
        pub Affinity: usize,
        pub PriorityClass: u32,
        pub SchedulingClass: u32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    pub struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        pub BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION,
        pub IoInfo: IO_COUNTERS,
        pub ProcessMemoryLimit: usize,
        pub JobMemoryLimit: usize,
        pub PeakProcessMemoryUsed: usize,
        pub PeakJobMemoryUsed: usize,
    }

    extern "system" {
        pub fn GetStdHandle(nStdHandle: i32) -> isize;
        pub fn WriteFile(
            hFile: isize,
            lpBuffer: *const u8,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        pub fn GetLastError() -> u32;
        pub fn SetLastError(dwErrCode: u32);
        pub fn GetSystemInfo(lpSystemInfo: *mut SYSTEM_INFO);
        pub fn VirtualAlloc(
            lpAddress: *mut u8,
            dwSize: usize,
            flAllocationType: u32,
            flProtect: u32,
        ) -> *mut u8;
        pub fn VirtualFree(lpAddress: *mut u8, dwSize: usize, dwFreeType: u32) -> i32;
        // PLAN-1041: Windows text-console classification + Unicode write.
        pub fn GetConsoleMode(hConsoleHandle: isize, lpMode: *mut u32) -> i32;
        pub fn SetConsoleMode(hConsoleHandle: isize, dwMode: u32) -> i32;
        pub fn SetConsoleCtrlHandler(
            HandlerRoutine: Option<unsafe extern "system" fn(u32) -> i32>,
            Add: i32,
        ) -> i32;
        pub fn GetConsoleScreenBufferInfo(
            hConsoleOutput: isize,
            lpConsoleScreenBufferInfo: *mut u8,
        ) -> i32;
        pub fn WriteConsoleW(
            hConsoleOutput: isize,
            lpBuffer: *const u16,
            nNumberOfCharsToWrite: u32,
            lpNumberOfCharsWritten: *mut u32,
            lpReserved: *mut u8,
        ) -> i32;
        // PLAN-973: file & path surface (public kernel32 entry points).
        pub fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *mut SECURITY_ATTRIBUTES,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: isize,
        ) -> isize;
        pub fn ReadFile(
            hFile: isize,
            lpBuffer: *mut u8,
            nNumberOfBytesToRead: u32,
            lpNumberOfBytesRead: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        pub fn CloseHandle(hObject: isize) -> i32;
        pub fn SetFilePointerEx(
            hFile: isize,
            liDistanceToMove: i64,
            lpNewFilePointer: *mut i64,
            dwMoveMethod: u32,
        ) -> i32;
        pub fn GetFileSizeEx(hFile: isize, lpFileSize: *mut i64) -> i32;
        pub fn GetFileInformationByHandle(
            hFile: isize,
            lpFileInformation: *mut BY_HANDLE_FILE_INFORMATION,
        ) -> i32;
        pub fn FlushFileBuffers(hFile: isize) -> i32;
        pub fn GetFileAttributesW(lpFileName: *const u16) -> u32;
        pub fn DeleteFileW(lpFileName: *const u16) -> i32;
        pub fn CreateDirectoryW(
            lpPathName: *const u16,
            lpSecurityAttributes: *mut SECURITY_ATTRIBUTES,
        ) -> i32;
        pub fn RemoveDirectoryW(lpPathName: *const u16) -> i32;
        pub fn MoveFileExW(
            lpExistingFileName: *const u16,
            lpNewFileName: *const u16,
            dwFlags: u32,
        ) -> i32;
        pub fn GetFinalPathNameByHandleW(
            hFile: isize,
            lpszFilePath: *mut u16,
            cchFilePath: u32,
            dwFlags: u32,
        ) -> u32;
        pub fn FindFirstFileW(
            lpFileName: *const u16,
            lpFindFileData: *mut WIN32_FIND_DATAW,
        ) -> isize;
        pub fn FindNextFileW(hFindFile: isize, lpFindFileData: *mut WIN32_FIND_DATAW) -> i32;
        pub fn FindClose(hFindFile: isize) -> i32;
        // PLAN-973: environment, clock, sleep.
        pub fn GetEnvironmentVariableW(lpName: *const u16, lpBuffer: *mut u16, nSize: u32) -> u32;
        pub fn SetEnvironmentVariableW(lpName: *const u16, lpValue: *const u16) -> i32;
        pub fn GetSystemTimeAsFileTime(lpSystemTimeAsFileTime: *mut FILETIME);
        pub fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> i32;
        pub fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> i32;
        pub fn SleepEx(dwMilliseconds: u32, bAlertable: i32) -> u32;
        // PLAN-973: process surface.
        pub fn CreateProcessW(
            lpApplicationName: *const u16,
            lpCommandLine: *mut u16,
            lpProcessAttributes: *mut SECURITY_ATTRIBUTES,
            lpThreadAttributes: *mut SECURITY_ATTRIBUTES,
            bInheritHandles: i32,
            dwCreationFlags: u32,
            lpEnvironment: *mut u8,
            lpCurrentDirectory: *const u16,
            lpStartupInfo: *mut STARTUPINFOW,
            lpProcessInformation: *mut PROCESS_INFORMATION,
        ) -> i32;
        pub fn CreatePipe(
            hReadPipe: *mut isize,
            hWritePipe: *mut isize,
            lpPipeAttributes: *mut SECURITY_ATTRIBUTES,
            nSize: u32,
        ) -> i32;
        pub fn CreateJobObjectW(
            lpJobAttributes: *mut SECURITY_ATTRIBUTES,
            lpName: *const u16,
        ) -> isize;
        pub fn SetInformationJobObject(
            hJob: isize,
            JobObjectInformationClass: i32,
            lpJobObjectInformation: *mut u8,
            cbJobObjectInformationLength: u32,
        ) -> i32;
        pub fn AssignProcessToJobObject(hJob: isize, hProcess: isize) -> i32;
        pub fn TerminateJobObject(hJob: isize, uExitCode: u32) -> i32;
        pub fn WaitForSingleObject(hHandle: isize, dwMilliseconds: u32) -> u32;
        pub fn GetExitCodeProcess(hProcess: isize, lpExitCode: *mut u32) -> i32;
        pub fn PeekNamedPipe(
            hNamedPipe: isize,
            lpBuffer: *mut u8,
            nBufferSize: u32,
            lpBytesRead: *mut u32,
            lpTotalBytesAvail: *mut u32,
            lpBytesLeftThisMessage: *mut u32,
        ) -> i32;
        pub fn GetCurrentDirectoryW(nBufferLength: u32, lpBuffer: *mut u16) -> u32;
        pub fn SetCurrentDirectoryW(lpPathName: *const u16) -> i32;
        pub fn GetCommandLineW() -> *mut u16;
        pub fn SetHandleInformation(hObject: isize, dwMask: u32, dwFlags: u32) -> i32;
        pub fn LoadLibraryW(lpLibFileName: *const u16) -> isize;
        pub fn GetProcAddress(hModule: isize, lpProcName: *const u8) -> *const core::ffi::c_void;
    }

    // bcrypt.dll — the documented public system CSPRNG entry. Linked via
    // its import library (NOT default-linked like kernel32).
    #[link(name = "bcrypt")]
    extern "system" {
        pub fn BCryptGenRandom(
            hAlgorithm: isize,
            pbBuffer: *mut u8,
            cbBuffer: u32,
            dwFlags: u32,
        ) -> i32;
    }

    pub fn query_system_info() -> (u32, u32) {
        let mut info = std::mem::MaybeUninit::<SYSTEM_INFO>::zeroed();
        unsafe {
            GetSystemInfo(info.as_mut_ptr());
            let info = info.assume_init();
            (info.dwPageSize, info.dwAllocationGranularity)
        }
    }

    /// Map the uniform `OPEN_*` bit set to (access, disposition).
    pub fn open_flags_to_native(flags: i32) -> Result<(u32, u32), u32> {
        let read = flags & 1 != 0;
        let write = flags & 2 != 0;
        let create = flags & 4 != 0;
        let truncate = flags & 8 != 0;
        let exclusive = flags & 16 != 0;
        let append = flags & 32 != 0;
        if !read && !write && !append {
            return Err(87); // ERROR_INVALID_PARAMETER
        }
        let mut access = 0u32;
        if read {
            access |= GENERIC_READ;
        }
        if write || append {
            access |= GENERIC_WRITE;
        }
        let disposition = if create && exclusive {
            CREATE_NEW
        } else if create && truncate {
            CREATE_ALWAYS
        } else if create {
            OPEN_ALWAYS
        } else if truncate {
            TRUNCATE_EXISTING
        } else {
            OPEN_EXISTING
        };
        Ok((access, disposition))
    }
}

/// Real Win32 backend calling `kernel32` directly (zero `std::io::stdout()`, zero `libc`).
#[derive(Debug, Default)]
pub struct Win32PlatformIo {
    pub dispatches: DispatchCounters,
    /// PLAN-974: backend-owned TCP sockets (slot id = index + 1; the
    /// ledger entry stores that id, mirroring `os_handle`). Taking the
    /// slot closes the socket by drop.
    pub net_sockets: std::cell::RefCell<Vec<Option<std::net::TcpStream>>>,
    /// PLAN-974 inc3: backend-owned listeners (id = index + 1).
    pub net_listeners: std::cell::RefCell<Vec<Option<std::net::TcpListener>>>,
    /// PLAN-982 (Q-982-2 (a) step 1): the HOST-provided argv line for THIS
    /// execution — `[argv0, ...script args]` as a pre-quoted win32 command
    /// line. The backend is constructed per run, so consecutive and
    /// concurrent executions each read their own arguments (`None` =
    /// standalone context → the Auto layer falls back to the process
    /// command line).
    pub run_argv_w16: Option<Vec<u16>>,
    /// PLAN-1180 T-03: traceable `(path, os_err)` pairs for any uncommitted
    /// staging file whose post-run/cancel cleanup failed.
    pub staging_cleanup_errors: std::cell::RefCell<Vec<(String, u32)>>,
    /// PLAN-1218: optional explicit path to `ace_tls_stream_provider.dll`.
    /// When `None` and `AUTO_ACE_TLS_PROVIDER` is unset, `net_tls_connect`
    /// returns `-99` (`HTTP_ERR_UNSUPPORTED_SCHEME`) with zero network I/O.
    pub tls_provider_path: Option<std::path::PathBuf>,
    /// PLAN-1218: open TLS session IDs owned by this backend for Drop cleanup.
    pub net_tls_sessions: std::cell::RefCell<Vec<Option<i32>>>,
    /// PLAN-1233: original stdin console mode saved before raw-mode entry.
    pub orig_stdin_mode: std::cell::Cell<Option<u32>>,
    /// PLAN-1243: bounded RO mmap buffers, directory watch snapshots & dl handles.
    pub mmap_slots: std::cell::RefCell<Vec<Option<Vec<u8>>>>,
    pub watch_slots: std::cell::RefCell<
        Vec<Option<(std::path::PathBuf, std::collections::BTreeMap<String, (u64, i128)>)>>,
    >,
    pub dl_libs: std::cell::RefCell<Vec<Option<isize>>>,
    pub dl_syms: std::cell::RefCell<Vec<Option<usize>>>,
    /// PLAN-1301: optional explicit path to `ace_std_sqlite.dll` and tracked handles for Drop cleanup.
    pub sqlite_provider_path: Option<std::path::PathBuf>,
    pub sqlite_conns: std::cell::RefCell<Vec<i32>>,
    pub sqlite_stmts: std::cell::RefCell<Vec<i32>>,
}

#[derive(Clone, Copy)]
struct AvSqliteProviderFns {
    open: unsafe extern "C" fn(*const u8, usize) -> i32,
    close: extern "C" fn(i32) -> i32,
    exec: unsafe extern "C" fn(i32, *const u8, usize) -> i32,
    prepare: unsafe extern "C" fn(i32, *const u8, usize) -> i32,
    bind_int: extern "C" fn(i32, i32, i64) -> i32,
    bind_text: unsafe extern "C" fn(i32, i32, *const u8, usize) -> i32,
    bind_null: extern "C" fn(i32, i32) -> i32,
    step: extern "C" fn(i32) -> i32,
    column_count: extern "C" fn(i32) -> i32,
    column_type: extern "C" fn(i32, i32) -> i32,
    column_int: extern "C" fn(i32, i32) -> i64,
    column_text: unsafe extern "C" fn(i32, i32, *mut u8, usize) -> i32,
    reset: extern "C" fn(i32) -> i32,
    finalize: extern "C" fn(i32) -> i32,
    last_error: unsafe extern "C" fn(i32, *mut u8, usize) -> i32,
}

#[cfg(windows)]
fn win32_load_sqlite_provider(path: &std::path::Path) -> Option<AvSqliteProviderFns> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<std::path::PathBuf, AvSqliteProviderFns>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(&fns) = guard.get(path) {
            return Some(fns);
        }
    }
    if !path.is_file() {
        return None;
    }
    let mut w16: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    w16.push(0);
    unsafe {
        let h = win32::LoadLibraryW(w16.as_ptr());
        if h == 0 {
            return None;
        }
        let p_abi = win32::GetProcAddress(h, b"ace_sqlite_abi_version\0".as_ptr());
        if p_abi.is_null() {
            return None;
        }
        let abi_fn: extern "C" fn() -> u32 = core::mem::transmute(p_abi);
        if abi_fn() != 1 {
            return None;
        }
        let p_open = win32::GetProcAddress(h, b"ace_sqlite_open\0".as_ptr());
        let p_close = win32::GetProcAddress(h, b"ace_sqlite_close\0".as_ptr());
        let p_exec = win32::GetProcAddress(h, b"ace_sqlite_exec\0".as_ptr());
        let p_prep = win32::GetProcAddress(h, b"ace_sqlite_prepare\0".as_ptr());
        let p_bi = win32::GetProcAddress(h, b"ace_sqlite_bind_int\0".as_ptr());
        let p_bt = win32::GetProcAddress(h, b"ace_sqlite_bind_text\0".as_ptr());
        let p_bn = win32::GetProcAddress(h, b"ace_sqlite_bind_null\0".as_ptr());
        let p_step = win32::GetProcAddress(h, b"ace_sqlite_step\0".as_ptr());
        let p_cc = win32::GetProcAddress(h, b"ace_sqlite_column_count\0".as_ptr());
        let p_ct = win32::GetProcAddress(h, b"ace_sqlite_column_type\0".as_ptr());
        let p_ci = win32::GetProcAddress(h, b"ace_sqlite_column_int\0".as_ptr());
        let p_ctxt = win32::GetProcAddress(h, b"ace_sqlite_column_text\0".as_ptr());
        let p_rst = win32::GetProcAddress(h, b"ace_sqlite_reset\0".as_ptr());
        let p_fin = win32::GetProcAddress(h, b"ace_sqlite_finalize\0".as_ptr());
        let p_err = win32::GetProcAddress(h, b"ace_sqlite_last_error\0".as_ptr());
        if p_open.is_null()
            || p_close.is_null()
            || p_exec.is_null()
            || p_prep.is_null()
            || p_bi.is_null()
            || p_bt.is_null()
            || p_bn.is_null()
            || p_step.is_null()
            || p_cc.is_null()
            || p_ct.is_null()
            || p_ci.is_null()
            || p_ctxt.is_null()
            || p_rst.is_null()
            || p_fin.is_null()
            || p_err.is_null()
        {
            return None;
        }
        let fns = AvSqliteProviderFns {
            open: core::mem::transmute(p_open),
            close: core::mem::transmute(p_close),
            exec: core::mem::transmute(p_exec),
            prepare: core::mem::transmute(p_prep),
            bind_int: core::mem::transmute(p_bi),
            bind_text: core::mem::transmute(p_bt),
            bind_null: core::mem::transmute(p_bn),
            step: core::mem::transmute(p_step),
            column_count: core::mem::transmute(p_cc),
            column_type: core::mem::transmute(p_ct),
            column_int: core::mem::transmute(p_ci),
            column_text: core::mem::transmute(p_ctxt),
            reset: core::mem::transmute(p_rst),
            finalize: core::mem::transmute(p_fin),
            last_error: core::mem::transmute(p_err),
        };
        if let Ok(mut guard) = cache.lock() {
            guard.insert(path.to_path_buf(), fns);
        }
        Some(fns)
    }
}

#[derive(Clone, Copy)]
struct AvTlsProviderFns {
    connect: unsafe extern "C" fn(*const u8, usize, u16, *const u8, usize, i32) -> i32,
    write: unsafe extern "C" fn(i32, *const u8, usize, i32) -> i32,
    read: unsafe extern "C" fn(i32, *mut u8, usize, i32) -> i32,
    cancel: extern "C" fn(i32) -> i32,
    close: extern "C" fn(i32) -> i32,
    server_open: Option<unsafe extern "C" fn(u16, *const u8, usize) -> i32>,
    server_io: Option<unsafe extern "C" fn(i32, i32, *mut u8, usize, i32) -> i32>,
}

#[cfg(windows)]
fn win32_load_tls_provider(path: &std::path::Path) -> Option<AvTlsProviderFns> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<std::path::PathBuf, AvTlsProviderFns>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(&fns) = guard.get(path) {
            return Some(fns);
        }
    }
    if !path.is_file() {
        return None;
    }
    let mut w16: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    w16.push(0);
    unsafe {
        let h = win32::LoadLibraryW(w16.as_ptr());
        if h == 0 {
            return None;
        }
        let p_conn = win32::GetProcAddress(h, b"ace_tls_connect\0".as_ptr());
        let p_write = win32::GetProcAddress(h, b"ace_tls_write\0".as_ptr());
        let p_read = win32::GetProcAddress(h, b"ace_tls_read\0".as_ptr());
        let p_cancel = win32::GetProcAddress(h, b"ace_tls_cancel\0".as_ptr());
        let p_close = win32::GetProcAddress(h, b"ace_tls_close\0".as_ptr());
        if p_conn.is_null()
            || p_write.is_null()
            || p_read.is_null()
            || p_cancel.is_null()
            || p_close.is_null()
        {
            return None;
        }
        let p_srv_open = win32::GetProcAddress(h, b"ace_tls_server_open\0".as_ptr());
        let p_srv_io = win32::GetProcAddress(h, b"ace_tls_server_io\0".as_ptr());
        let fns = AvTlsProviderFns {
            connect: core::mem::transmute(p_conn),
            write: core::mem::transmute(p_write),
            read: core::mem::transmute(p_read),
            cancel: core::mem::transmute(p_cancel),
            close: core::mem::transmute(p_close),
            server_open: if p_srv_open.is_null() {
                None
            } else {
                Some(core::mem::transmute(p_srv_open))
            },
            server_io: if p_srv_io.is_null() {
                None
            } else {
                Some(core::mem::transmute(p_srv_io))
            },
        };
        if let Ok(mut guard) = cache.lock() {
            guard.insert(path.to_path_buf(), fns);
        }
        Some(fns)
    }
}

impl Win32PlatformIo {
    /// Set the per-run argv line (UTF-16, win32-quoted, no trailing NUL).
    /// Call before handing the backend to the executor.
    pub fn set_run_argv_w16(&mut self, line: Vec<u16>) {
        self.run_argv_w16 = Some(line);
    }

    /// PLAN-1218: configure the explicit TLS stream provider DLL for this run.
    pub fn set_tls_provider(&mut self, path: std::path::PathBuf) {
        self.tls_provider_path = Some(path);
    }

    #[cfg(windows)]
    fn resolve_tls_provider(&self) -> Result<AvTlsProviderFns, i32> {
        let path = if let Some(explicit) = &self.tls_provider_path {
            explicit.clone()
        } else {
            let ctx = ace_stdlib_native::ResolveContext::from_host_env();
            if ctx.override_dir.is_some() {
                match ace_stdlib_native::resolve_library(ace_stdlib_native::NativeLibId::Tls, &ctx)
                {
                    Ok(resolved) => resolved.path,
                    Err(ace_stdlib_native::StdlibNativeError::NotFound { .. }) => return Err(-99),
                    Err(_) => return Err(-8),
                }
            } else if let Some(legacy) = std::env::var_os("AUTO_ACE_TLS_PROVIDER")
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from)
            {
                legacy
            } else {
                match ace_stdlib_native::resolve_library(ace_stdlib_native::NativeLibId::Tls, &ctx)
                {
                    Ok(resolved) => resolved.path,
                    Err(ace_stdlib_native::StdlibNativeError::NotFound { .. }) => return Err(-99),
                    Err(_) => return Err(-8),
                }
            }
        };
        win32_load_tls_provider(&path).ok_or(-8)
    }

    /// PLAN-1301: configure the explicit SQLite provider DLL for this run.
    pub fn set_sqlite_provider(&mut self, path: std::path::PathBuf) {
        self.sqlite_provider_path = Some(path);
    }

    #[cfg(windows)]
    fn resolve_sqlite_provider(&self) -> Result<AvSqliteProviderFns, i32> {
        let path = if let Some(explicit) = &self.sqlite_provider_path {
            explicit.clone()
        } else {
            let ctx = ace_stdlib_native::ResolveContext::from_host_env();
            if ctx.override_dir.is_some() {
                match ace_stdlib_native::resolve_library(
                    ace_stdlib_native::NativeLibId::Sqlite,
                    &ctx,
                ) {
                    Ok(resolved) => resolved.path,
                    Err(ace_stdlib_native::StdlibNativeError::NotFound { .. }) => return Err(-99),
                    Err(_) => return Err(-8),
                }
            } else if let Some(legacy) = std::env::var_os("AUTO_ACE_SQLITE_PROVIDER")
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from)
            {
                legacy
            } else {
                match ace_stdlib_native::resolve_library(
                    ace_stdlib_native::NativeLibId::Sqlite,
                    &ctx,
                ) {
                    Ok(resolved) => resolved.path,
                    Err(ace_stdlib_native::StdlibNativeError::NotFound { .. }) => return Err(-99),
                    Err(_) => return Err(-8),
                }
            }
        };
        win32_load_sqlite_provider(&path).ok_or(-8)
    }
}

impl Drop for Win32PlatformIo {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            if let Some(orig) = self.orig_stdin_mode.get() {
                unsafe {
                    let h = win32::GetStdHandle(-10);
                    if h != 0 && h != win32::INVALID_HANDLE_VALUE {
                        let _ = win32::SetConsoleMode(h, orig);
                    }
                }
            }
            let Ok(fns) = self.resolve_tls_provider() else {
                return;
            };
            let mut sessions = self.net_tls_sessions.borrow_mut();
            for slot in sessions.iter_mut() {
                if let Some(sid) = slot.take() {
                    let _ = (fns.close)(sid);
                }
            }
            if !self.sqlite_stmts.borrow().is_empty() || !self.sqlite_conns.borrow().is_empty() {
                if let Ok(sq) = self.resolve_sqlite_provider() {
                    for sid in self.sqlite_stmts.borrow_mut().drain(..) {
                        let _ = (sq.finalize)(sid);
                    }
                    for cid in self.sqlite_conns.borrow_mut().drain(..) {
                        let _ = (sq.close)(cid);
                    }
                }
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DispatchCounters {
    pub std_handle: u64,
    pub write_some: u64,
    pub system_info: u64,
    pub virtual_alloc: u64,
    pub virtual_free: u64,
    /// PLAN-1041 console ops.
    pub console_kind: u64,
    pub console_write16: u64,
    /// PLAN-974 net ops.
    pub net_connect: u64,
    pub net_write: u64,
    pub net_read: u64,
    pub net_close: u64,
    /// PLAN-973 system-resource ops (one shared counter — the per-op
    /// breakdown lives in the op table, not N extra fields).
    pub sys: u64,
}

impl PlatformIoBackend for Win32PlatformIo {
    #[cfg(windows)]
    fn net_connect(&mut self, host: &[u8], port: i32) -> Result<u64, u32> {
        self.dispatches.net_connect += 1;
        use std::net::ToSocketAddrs as _;
        let host = std::str::from_utf8(host).map_err(|_| 87u32)?;
        let port_u16 = u16::try_from(port).map_err(|_| 87u32)?;
        let target = (host, port_u16)
            .to_socket_addrs()
            .map_err(io_err_code)?
            .next()
            .ok_or(87u32)?;
        let stream =
            std::net::TcpStream::connect_timeout(&target, std::time::Duration::from_secs(5))
                .map_err(io_err_code)?;
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .map_err(io_err_code)?;
        stream
            .set_write_timeout(Some(std::time::Duration::from_secs(5)))
            .map_err(io_err_code)?;
        let mut slots = self.net_sockets.borrow_mut();
        let idx = match slots.iter().position(|s| s.is_none()) {
            Some(free) => {
                slots[free] = Some(stream);
                free
            }
            None => {
                slots.push(Some(stream));
                slots.len() - 1
            }
        };
        Ok(idx as u64 + 1)
    }

    #[cfg(windows)]
    fn net_write_some(
        &mut self,
        socket: u64,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_write += 1;
        use std::io::Write as _;
        if CancelCheck::poll(cancel) {
            return Err(995); // ERROR_OPERATION_ABORTED
        }
        let mut slots = self.net_sockets.borrow_mut();
        let Some(stream) = slots.get_mut(socket as usize - 1).and_then(|s| s.as_mut()) else {
            return Err(6); // ERROR_INVALID_HANDLE
        };
        let mut written = 0usize;
        while written < bytes.len() {
            if CancelCheck::poll(cancel) {
                return Err(995);
            }
            match stream.write(&bytes[written..]) {
                Ok(0) => return Err(232), // ERROR_NO_DATA
                Ok(n) => written += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    return if written > 0 {
                        Ok(written)
                    } else {
                        Err(io_err_code(e))
                    }
                }
                Err(e) => {
                    return if written > 0 {
                        Ok(written)
                    } else {
                        Err(io_err_code(e))
                    }
                }
            }
        }
        Ok(written)
    }

    #[cfg(windows)]
    fn net_read_some(&mut self, socket: u64, buf: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.net_read += 1;
        use std::io::Read as _;
        let mut slots = self.net_sockets.borrow_mut();
        let Some(stream) = slots.get_mut(socket as usize - 1).and_then(|s| s.as_mut()) else {
            return Err(6); // ERROR_INVALID_HANDLE
        };
        // paced bounded wait (accept's discipline): peer data normally
        // arrives within microseconds; a quiet window returns the
        // RETRYABLE -10 instead of a hard timeout, and the guest loop
        // re-calls — closing the accept/read interleaving race of inc3
        let _ = stream.set_nonblocking(true);
        let deadline = crate::clock::MonotonicInstant::now() + std::time::Duration::from_millis(500);
        loop {
            match stream.read(buf) {
                Ok(n) => {
                    let _ = stream.set_nonblocking(false);
                    return Ok(n);
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    if crate::clock::MonotonicInstant::now() >= deadline {
                        return Err(u32::MAX);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => {
                    let _ = stream.set_nonblocking(false);
                    return Err(io_err_code(e));
                }
            }
        }
    }

    #[cfg(windows)]
    fn net_close(&mut self, socket: u64) -> Result<(), u32> {
        self.dispatches.net_close += 1;
        let mut slots = self.net_sockets.borrow_mut();
        let idx = socket as usize - 1;
        if idx >= slots.len() || slots[idx].is_none() {
            return Err(6); // ERROR_INVALID_HANDLE
        }
        slots[idx] = None;
        Ok(())
    }

    #[cfg(windows)]
    fn net_poll_ready(
        &mut self,
        entries: &mut [(u64, bool, i32, i32)],
        timeout_ms: i32,
    ) -> Result<usize, u32> {
        use std::os::windows::io::AsRawSocket;
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct WsaPollFd {
            fd: usize,
            events: i16,
            revents: i16,
        }
        #[link(name = "ws2_32")]
        extern "system" {
            fn WSAPoll(fd_array: *mut WsaPollFd, fds: u32, timeout: i32) -> i32;
            fn WSAGetLastError() -> i32;
        }
        if entries.is_empty() {
            return Ok(0);
        }
        if entries.len() > 64 {
            return Err(87);
        }
        let socks = self.net_sockets.borrow();
        let listeners = self.net_listeners.borrow();
        let mut fds = [WsaPollFd { fd: 0, events: 0, revents: 0 }; 64];
        for (i, &(id, is_listener, ev, _)) in entries.iter().enumerate() {
            let idx = id.saturating_sub(1) as usize;
            let raw = if is_listener {
                listeners.get(idx).and_then(|o| o.as_ref()).map(|l| l.as_raw_socket() as usize)
            } else {
                socks.get(idx).and_then(|o| o.as_ref()).map(|s| s.as_raw_socket() as usize)
            };
            let Some(raw_fd) = raw else {
                return Err(6);
            };
            let mut wev: i16 = 0;
            if (ev & 1) != 0 {
                wev |= 0x0100; // POLLRDNORM
            }
            if (ev & 2) != 0 {
                wev |= 0x0010; // POLLWRNORM
            }
            fds[i] = WsaPollFd { fd: raw_fd, events: wev, revents: 0 };
        }
        drop(socks);
        drop(listeners);
        let rc = unsafe { WSAPoll(fds.as_mut_ptr(), entries.len() as u32, timeout_ms) };
        if rc < 0 {
            let e = unsafe { WSAGetLastError() };
            return Err(if e == 0 { 6 } else { e as u32 });
        }
        let mut ready = 0usize;
        for (i, item) in entries.iter_mut().enumerate() {
            let r = fds[i].revents;
            let mut out = 0i32;
            if (r & 0x0100) != 0 {
                out |= 1;
            }
            if (r & 0x0010) != 0 {
                out |= 2;
            }
            if (r & 0x0001) != 0 {
                out |= 4;
            }
            if (r & (0x0002 | 0x0004)) != 0 {
                out |= 8;
            }
            item.3 = out;
            if out != 0 {
                ready += 1;
            }
        }
        Ok(ready)
    }

    #[cfg(windows)]
    fn net_sock_opt(&mut self, socket: u64, op: i32, val: i32) -> i32 {
        use std::net::Shutdown;
        use std::os::windows::io::AsRawSocket;
        #[link(name = "ws2_32")]
        extern "system" {
            fn setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
        }
        let idx = socket.saturating_sub(1) as usize;
        let socks = self.net_sockets.borrow();
        let Some(Some(stream)) = socks.get(idx) else {
            return ERR_INVALID_HANDLE;
        };
        match op {
            0 => {
                if stream.set_nodelay(val != 0).is_ok() {
                    0
                } else {
                    ERR_OS_FAILED
                }
            }
            1 => {
                let raw = stream.as_raw_socket() as usize;
                let v: i32 = if val != 0 { 1 } else { 0 };
                let rc = unsafe {
                    setsockopt(raw, 0xFFFF, 0x0004, &v as *const i32 as *const u8, 4)
                };
                if rc == 0 { 0 } else { ERR_OS_FAILED }
            }
            2 => {
                let how = match val {
                    0 => Shutdown::Read,
                    1 => Shutdown::Write,
                    _ => Shutdown::Both,
                };
                if stream.shutdown(how).is_ok() {
                    0
                } else {
                    ERR_OS_FAILED
                }
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn net_tls_srv_open(&mut self, port: i32, spec: &[u8]) -> i32 {
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let Some(srv_open) = fns.server_open else {
            return -99;
        };
        if !(0..=65535).contains(&port) {
            return ERR_INVALID_VALUE;
        }
        unsafe { srv_open(port as u16, spec.as_ptr(), spec.len()) }
    }

    #[cfg(windows)]
    fn net_tls_srv_io(&mut self, h: i32, op: i32, buf: &mut [u8], timeout_ms: i32) -> i32 {
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let Some(srv_io) = fns.server_io else {
            return -99;
        };
        unsafe { srv_io(h, op, buf.as_mut_ptr(), buf.len(), timeout_ms) }
    }

    #[cfg(windows)]
    fn fs_link_op(&mut self, op: i32, a: &[u8], b: &[u8], flag: i32, out: &mut [u8]) -> i32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateHardLinkW(
                lp_file_name: *const u16,
                lp_existing_file_name: *const u16,
                lp_security_attributes: *mut core::ffi::c_void,
            ) -> i32;
            fn CreateSymbolicLinkW(
                lp_symlink_file_name: *const u16,
                lp_target_file_name: *const u16,
                dw_flags: u32,
            ) -> u8;
        }
        let Ok(sa) = core::str::from_utf8(a) else {
            return ERR_INVALID_VALUE;
        };
        let Ok(sb) = core::str::from_utf8(b) else {
            return ERR_INVALID_VALUE;
        };
        match op {
            0 => {
                let existing: Vec<u16> = sa.encode_utf16().chain(core::iter::once(0)).collect();
                let link: Vec<u16> = sb.encode_utf16().chain(core::iter::once(0)).collect();
                let ok = unsafe { CreateHardLinkW(link.as_ptr(), existing.as_ptr(), core::ptr::null_mut()) };
                if ok == 0 { ERR_OS_FAILED } else { 0 }
            }
            1 => {
                let target: Vec<u16> = sa.encode_utf16().chain(core::iter::once(0)).collect();
                let link: Vec<u16> = sb.encode_utf16().chain(core::iter::once(0)).collect();
                let flags = if flag != 0 { 0x1 | 0x2 } else { 0x2 };
                let ok = unsafe { CreateSymbolicLinkW(link.as_ptr(), target.as_ptr(), flags) };
                if ok == 0 { ERR_OS_FAILED } else { 0 }
            }
            2 => match std::fs::read_link(sa) {
                Ok(p) => {
                    let bytes = p.to_string_lossy().as_bytes().to_vec();
                    let n = bytes.len().min(out.len());
                    out[..n].copy_from_slice(&bytes[..n]);
                    n as i32
                }
                Err(_) => ERR_OS_FAILED,
            },
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn fs_attr_op(&mut self, op: i32, path: &[u8], arg1: i32, arg2: i32) -> i32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetFileTime(
                h_file: isize,
                lp_creation_time: *const u64,
                lp_last_access_time: *const u64,
                lp_last_write_time: *const u64,
            ) -> i32;
        }
        let Ok(ps) = core::str::from_utf8(path) else {
            return ERR_INVALID_VALUE;
        };
        match op {
            0 => match std::fs::symlink_metadata(ps) {
                Ok(md) => {
                    let ft = md.file_type();
                    if ft.is_symlink() {
                        3
                    } else if ft.is_dir() {
                        2
                    } else if ft.is_file() {
                        1
                    } else {
                        1
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
                Err(_) => ERR_OS_FAILED,
            },
            1 | 2 => {
                let Ok(md) = std::fs::metadata(ps) else {
                    return ERR_OS_FAILED;
                };
                let mut perms = md.permissions();
                let ro = if op == 1 { arg1 != 0 } else { (arg1 & 0o200) == 0 };
                perms.set_readonly(ro);
                if std::fs::set_permissions(ps, perms).is_err() {
                    ERR_OS_FAILED
                } else {
                    0
                }
            }
            3 => {
                let ms = ((arg2 as u32 as u64) << 32) | (arg1 as u32 as u64);
                let ft = ms.saturating_mul(10_000).saturating_add(116_444_736_000_000_000);
                let w16: Vec<u16> = ps.encode_utf16().chain(core::iter::once(0)).collect();
                let h = unsafe {
                    win32::CreateFileW(
                        w16.as_ptr(),
                        0x0100, // FILE_WRITE_ATTRIBUTES
                        0x7,
                        core::ptr::null_mut(),
                        3, // OPEN_EXISTING
                        0x0200_0000,
                        0,
                    )
                };
                if h == 0 || h == win32::INVALID_HANDLE_VALUE {
                    return ERR_OS_FAILED;
                }
                let ok = unsafe { SetFileTime(h, core::ptr::null(), core::ptr::null(), &ft) };
                unsafe {
                    let _ = win32::CloseHandle(h);
                }
                if ok == 0 { ERR_OS_FAILED } else { 0 }
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn fs_lock_op(&mut self, os_handle: i64, op: i32, flags: i32) -> i32 {
        #[repr(C)]
        struct Overlapped {
            internal: usize,
            internal_high: usize,
            offset: u32,
            offset_high: u32,
            h_event: isize,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn LockFileEx(
                h_file: isize,
                dw_flags: u32,
                dw_reserved: u32,
                n_bytes_low: u32,
                n_bytes_high: u32,
                lp_overlapped: *mut Overlapped,
            ) -> i32;
            fn UnlockFileEx(
                h_file: isize,
                dw_reserved: u32,
                n_bytes_low: u32,
                n_bytes_high: u32,
                lp_overlapped: *mut Overlapped,
            ) -> i32;
        }
        let mut ov = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: 0,
        };
        let h = os_handle as isize;
        match op {
            0 => {
                let mut dw = 0u32;
                if (flags & 1) != 0 {
                    dw |= 2; // LOCKFILE_EXCLUSIVE_LOCK
                }
                if (flags & 2) != 0 {
                    dw |= 1; // LOCKFILE_FAIL_IMMEDIATELY
                }
                let ok = unsafe { LockFileEx(h, dw, 0, u32::MAX, 0, &mut ov) };
                if ok == 0 {
                    let err = unsafe { win32::GetLastError() };
                    if err == 33 {
                        // ERROR_LOCK_VIOLATION
                        return -10; // RETRY
                    }
                    return ERR_OS_FAILED;
                }
                0
            }
            1 => {
                let ok = unsafe { UnlockFileEx(h, 0, u32::MAX, 0, &mut ov) };
                if ok == 0 { ERR_OS_FAILED } else { 0 }
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn fs_mmap_open(&mut self, path: &[u8], max_len: i32) -> i32 {
        let Ok(ps) = core::str::from_utf8(path) else {
            return ERR_INVALID_VALUE;
        };
        let cap = if max_len <= 0 { 1 << 20 } else { (max_len as usize).min(4 << 20) };
        let Ok(data) = std::fs::read(ps) else {
            return ERR_OS_FAILED;
        };
        let bounded = if data.len() > cap { data[..cap].to_vec() } else { data };
        let mut slots = self.mmap_slots.borrow_mut();
        slots.push(Some(bounded));
        slots.len() as i32
    }

    #[cfg(windows)]
    fn fs_mmap_ctrl(&mut self, mh: i32, op: i32, off: i32, out: &mut [u8]) -> i32 {
        let mut slots = self.mmap_slots.borrow_mut();
        let idx = (mh - 1) as usize;
        let Some(Some(buf)) = slots.get_mut(idx) else {
            return ERR_INVALID_HANDLE;
        };
        match op {
            0 => buf.len() as i32,
            1 => {
                if off < 0 || (off as usize) > buf.len() {
                    return ERR_INVALID_BOUNDS;
                }
                let avail = buf.len() - (off as usize);
                let n = out.len().min(avail);
                out[..n].copy_from_slice(&buf[off as usize..off as usize + n]);
                n as i32
            }
            2 => {
                slots[idx] = None;
                0
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn fs_watch_op(&mut self, op: i32, path: &[u8], wh: i32, out: &mut [u8]) -> i32 {
        fn snapshot_dir(
            dir: &std::path::Path,
        ) -> Option<std::collections::BTreeMap<String, (u64, i128)>> {
            let rd = std::fs::read_dir(dir).ok()?;
            let mut map = std::collections::BTreeMap::new();
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().into_owned();
                let (sz, mt) = match ent.metadata() {
                    Ok(m) => {
                        let ns = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_nanos() as i128)
                            .unwrap_or(0);
                        (m.len(), ns)
                    }
                    Err(_) => (0, 0),
                };
                map.insert(name, (sz, mt));
            }
            Some(map)
        }
        match op {
            0 => {
                let Ok(ps) = core::str::from_utf8(path) else {
                    return ERR_INVALID_VALUE;
                };
                let pb = std::path::PathBuf::from(ps);
                let Some(snap) = snapshot_dir(&pb) else {
                    return ERR_OS_FAILED;
                };
                let mut slots = self.watch_slots.borrow_mut();
                slots.push(Some((pb, snap)));
                slots.len() as i32
            }
            1 => {
                let mut slots = self.watch_slots.borrow_mut();
                let idx = (wh - 1) as usize;
                let Some(Some((pb, prev))) = slots.get_mut(idx) else {
                    return ERR_INVALID_HANDLE;
                };
                let Some(cur) = snapshot_dir(pb) else {
                    return ERR_OS_FAILED;
                };
                let mut changed = String::new();
                for (k, v) in &cur {
                    if prev.get(k) != Some(v) {
                        if !changed.is_empty() {
                            changed.push('\n');
                        }
                        changed.push_str(k);
                    }
                }
                for k in prev.keys() {
                    if !cur.contains_key(k) {
                        if !changed.is_empty() {
                            changed.push('\n');
                        }
                        changed.push_str(k);
                    }
                }
                *prev = cur;
                let bytes = changed.as_bytes();
                let n = bytes.len().min(out.len());
                out[..n].copy_from_slice(&bytes[..n]);
                n as i32
            }
            2 => {
                let mut slots = self.watch_slots.borrow_mut();
                let idx = (wh - 1) as usize;
                let Some(slot) = slots.get_mut(idx) else {
                    return ERR_INVALID_HANDLE;
                };
                *slot = None;
                0
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn sys_info_str(&mut self, kind: i32, out: &mut [u8]) -> i32 {
        let s: String = match kind {
            0 => std::env::consts::OS.to_string(),
            1 => std::env::consts::ARCH.to_string(),
            2 => std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "localhost".to_string()),
            3 => match std::env::current_exe() {
                Ok(p) => p.to_string_lossy().into_owned(),
                Err(_) => return ERR_OS_FAILED,
            },
            4 => {
                let mut keys: Vec<String> = std::env::vars().map(|(k, _)| k).collect();
                keys.sort();
                keys.join("\n")
            }
            _ => return ERR_INVALID_VALUE,
        };
        let bytes = s.as_bytes();
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as i32
    }

    #[cfg(windows)]
    fn sys_info_i32(&mut self, kind: i32) -> i32 {
        #[repr(C)]
        struct TzInfo {
            bias: i32,
            std_name: [u16; 32],
            std_date: [u16; 8],
            std_bias: i32,
            dst_name: [u16; 32],
            dst_date: [u16; 8],
            dst_bias: i32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTimeZoneInformation(lp_tzi: *mut TzInfo) -> u32;
        }
        match kind {
            0 => std::thread::available_parallelism()
                .map(|n| n.get() as i32)
                .unwrap_or(1),
            1 => 4096,
            2 => {
                let mut tzi = TzInfo {
                    bias: 0,
                    std_name: [0; 32],
                    std_date: [0; 8],
                    std_bias: 0,
                    dst_name: [0; 32],
                    dst_date: [0; 8],
                    dst_bias: 0,
                };
                let mode = unsafe { GetTimeZoneInformation(&mut tzi) };
                let extra = if mode == 2 { tzi.dst_bias } else { tzi.std_bias };
                -(tzi.bias + extra) * 60
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn dl_open(&mut self, path: &[u8]) -> i32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryA(lp_lib_file_name: *const u8) -> isize;
        }
        if path.is_empty() || path.contains(&0) {
            return ERR_INVALID_VALUE;
        }
        let mut cstr = Vec::with_capacity(path.len() + 1);
        cstr.extend_from_slice(path);
        cstr.push(0);
        let h = unsafe { LoadLibraryA(cstr.as_ptr()) };
        if h == 0 {
            return ERR_OS_FAILED;
        }
        let mut libs = self.dl_libs.borrow_mut();
        libs.push(Some(h));
        libs.len() as i32
    }

    #[cfg(windows)]
    fn dl_sym(&mut self, dh: i32, name: &[u8]) -> i32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetProcAddress(
                h_module: isize,
                lp_proc_name: *const u8,
            ) -> *const core::ffi::c_void;
        }
        if name.is_empty() || name.contains(&0) {
            return ERR_INVALID_VALUE;
        }
        let libs = self.dl_libs.borrow();
        let Some(Some(h)) = libs.get((dh - 1) as usize) else {
            return ERR_INVALID_HANDLE;
        };
        let mut cstr = Vec::with_capacity(name.len() + 1);
        cstr.extend_from_slice(name);
        cstr.push(0);
        let addr = unsafe { GetProcAddress(*h, cstr.as_ptr()) as usize };
        if addr == 0 {
            return ERR_OS_FAILED;
        }
        let mut syms = self.dl_syms.borrow_mut();
        syms.push(Some(addr));
        syms.len() as i32
    }

    #[cfg(windows)]
    fn dl_call(&mut self, sh: i32, argc: i32, arg0: i32) -> i32 {
        let syms = self.dl_syms.borrow();
        let Some(Some(addr)) = syms.get((sh - 1) as usize) else {
            return ERR_INVALID_HANDLE;
        };
        let p = *addr;
        match argc {
            0 => {
                let f: unsafe extern "system" fn() -> i32 = unsafe { core::mem::transmute(p) };
                unsafe { f() }
            }
            1 => {
                let f: unsafe extern "system" fn(i32) -> i32 = unsafe { core::mem::transmute(p) };
                unsafe { f(arg0) }
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    #[cfg(windows)]
    fn dl_close(&mut self, dh: i32) -> i32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn FreeLibrary(h_lib_module: isize) -> i32;
        }
        let mut libs = self.dl_libs.borrow_mut();
        let idx = (dh - 1) as usize;
        let Some(Some(h)) = libs.get(idx).copied().flatten().map(Some) else {
            return ERR_INVALID_HANDLE;
        };
        libs[idx] = None;
        let ok = unsafe { FreeLibrary(h) };
        if ok == 0 { ERR_OS_FAILED } else { 0 }
    }

    #[cfg(windows)]
    fn sqlite_open(&mut self, path: &[u8]) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let rc = unsafe { (fns.open)(path.as_ptr(), path.len()) };
        if rc > 0 {
            self.sqlite_conns.borrow_mut().push(rc);
        }
        rc
    }

    #[cfg(windows)]
    fn sqlite_close(&mut self, conn: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let rc = (fns.close)(conn);
        if rc == 0 {
            self.sqlite_conns.borrow_mut().retain(|&c| c != conn);
        }
        rc
    }

    #[cfg(windows)]
    fn sqlite_exec(&mut self, conn: i32, sql: &[u8]) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        unsafe { (fns.exec)(conn, sql.as_ptr(), sql.len()) }
    }

    #[cfg(windows)]
    fn sqlite_prepare(&mut self, conn: i32, sql: &[u8]) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let rc = unsafe { (fns.prepare)(conn, sql.as_ptr(), sql.len()) };
        if rc > 0 {
            self.sqlite_stmts.borrow_mut().push(rc);
        }
        rc
    }

    #[cfg(windows)]
    fn sqlite_bind_int(&mut self, stmt: i32, idx: i32, val: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.bind_int)(stmt, idx, val as i64)
    }

    #[cfg(windows)]
    fn sqlite_bind_text(&mut self, val: &[u8], stmt: i32, idx: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        unsafe { (fns.bind_text)(stmt, idx, val.as_ptr(), val.len()) }
    }

    #[cfg(windows)]
    fn sqlite_bind_null(&mut self, stmt: i32, idx: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.bind_null)(stmt, idx)
    }

    #[cfg(windows)]
    fn sqlite_step(&mut self, stmt: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.step)(stmt)
    }

    #[cfg(windows)]
    fn sqlite_column_count(&mut self, stmt: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.column_count)(stmt)
    }

    #[cfg(windows)]
    fn sqlite_column_type(&mut self, stmt: i32, col: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.column_type)(stmt, col)
    }

    #[cfg(windows)]
    fn sqlite_column_int(&mut self, stmt: i32, col: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.column_int)(stmt, col) as i32
    }

    #[cfg(windows)]
    fn sqlite_column_text_into(&mut self, stmt: i32, col: i32, out: &mut [u8]) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        unsafe { (fns.column_text)(stmt, col, out.as_mut_ptr(), out.len()) }
    }

    #[cfg(windows)]
    fn sqlite_reset(&mut self, stmt: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        (fns.reset)(stmt)
    }

    #[cfg(windows)]
    fn sqlite_finalize(&mut self, stmt: i32) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        let rc = (fns.finalize)(stmt);
        if rc == 0 {
            self.sqlite_stmts.borrow_mut().retain(|&s| s != stmt);
        }
        rc
    }

    #[cfg(windows)]
    fn sqlite_last_error_into(&mut self, conn: i32, out: &mut [u8]) -> i32 {
        let fns = match self.resolve_sqlite_provider() {
            Ok(f) => f,
            Err(e) => return e,
        };
        unsafe { (fns.last_error)(conn, out.as_mut_ptr(), out.len()) }
    }

    #[cfg(windows)]
    fn net_tls_connect(
        &mut self,
        host: &[u8],
        port: i32,
        trust: &[u8],
        deadline_ms: i64,
    ) -> i32 {
        self.dispatches.net_connect += 1;
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(code) => return code,
        };
        let Ok(port_u16) = u16::try_from(port) else {
            return -1;
        };
        let now = win32_qpc_mono_ms().unwrap_or(0);
        let rem = deadline_ms - now;
        if rem <= 0 {
            return -11;
        }
        let sid = unsafe {
            (fns.connect)(
                host.as_ptr(),
                host.len(),
                port_u16,
                trust.as_ptr(),
                trust.len(),
                rem.min(i32::MAX as i64) as i32,
            )
        };
        if sid > 0 {
            self.net_tls_sessions.borrow_mut().push(Some(sid));
        }
        sid
    }

    #[cfg(windows)]
    fn net_tls_write_deadline(&mut self, sid: i32, data: &[u8], deadline_ms: i64) -> i32 {
        self.dispatches.net_write += 1;
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(_) => return -8,
        };
        let now = win32_qpc_mono_ms().unwrap_or(0);
        let rem = deadline_ms - now;
        if rem <= 0 {
            return -11;
        }
        unsafe { (fns.write)(sid, data.as_ptr(), data.len(), rem.min(i32::MAX as i64) as i32) }
    }

    #[cfg(windows)]
    fn net_tls_read_deadline(&mut self, sid: i32, buf: &mut [u8], deadline_ms: i64) -> i32 {
        self.dispatches.net_read += 1;
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(_) => return -8,
        };
        let now = win32_qpc_mono_ms().unwrap_or(0);
        let rem = deadline_ms - now;
        if rem <= 0 {
            return -11;
        }
        unsafe { (fns.read)(sid, buf.as_mut_ptr(), buf.len(), rem.min(i32::MAX as i64) as i32) }
    }

    #[cfg(windows)]
    fn net_tls_cancel(&mut self, sid: i32) -> i32 {
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(_) => return -8,
        };
        (fns.cancel)(sid)
    }

    #[cfg(windows)]
    fn net_tls_close(&mut self, sid: i32) -> i32 {
        self.dispatches.net_close += 1;
        let fns = match self.resolve_tls_provider() {
            Ok(f) => f,
            Err(_) => return -8,
        };
        let mut sessions = self.net_tls_sessions.borrow_mut();
        for slot in sessions.iter_mut() {
            if *slot == Some(sid) {
                *slot = None;
            }
        }
        (fns.close)(sid)
    }

    #[cfg(windows)]
    fn net_read_some_deadline(
        &mut self,
        socket: u64,
        buf: &mut [u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_read += 1;
        use std::io::Read as _;
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let now = win32_qpc_mono_ms().unwrap_or(0);
        if now >= deadline_ms {
            return Err(u32::MAX - 1);
        }
        let mut slots = self.net_sockets.borrow_mut();
        let Some(stream) = slots.get_mut(socket as usize - 1).and_then(|s| s.as_mut()) else {
            return Err(6);
        };
        let _ = stream.set_nonblocking(true);
        loop {
            if CancelCheck::poll(cancel) {
                let _ = stream.set_nonblocking(false);
                return Err(995);
            }
            match stream.read(buf) {
                Ok(n) => {
                    let _ = stream.set_nonblocking(false);
                    return Ok(n);
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    let cur = win32_qpc_mono_ms().unwrap_or(deadline_ms);
                    if cur >= deadline_ms {
                        let _ = stream.set_nonblocking(false);
                        return Err(u32::MAX - 1);
                    }
                    let step = (deadline_ms - cur).min(5).max(1) as u64;
                    std::thread::sleep(std::time::Duration::from_millis(step));
                }
                Err(e) => {
                    let _ = stream.set_nonblocking(false);
                    return Err(io_err_code(e));
                }
            }
        }
    }

    #[cfg(windows)]
    fn net_write_some_deadline(
        &mut self,
        socket: u64,
        bytes: &[u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_write += 1;
        use std::io::Write as _;
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        if bytes.is_empty() {
            return Ok(0);
        }
        let now = win32_qpc_mono_ms().unwrap_or(0);
        if now >= deadline_ms {
            return Err(u32::MAX - 1);
        }
        let mut slots = self.net_sockets.borrow_mut();
        let Some(stream) = slots.get_mut(socket as usize - 1).and_then(|s| s.as_mut()) else {
            return Err(6);
        };
        let _ = stream.set_nonblocking(true);
        let mut written = 0usize;
        loop {
            if CancelCheck::poll(cancel) {
                let _ = stream.set_nonblocking(false);
                return Err(995);
            }
            match stream.write(&bytes[written..]) {
                Ok(0) => {
                    let _ = stream.set_nonblocking(false);
                    return if written > 0 { Ok(written) } else { Err(232) };
                }
                Ok(n) => {
                    written += n;
                    if written >= bytes.len() {
                        let _ = stream.set_nonblocking(false);
                        return Ok(written);
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    let cur = win32_qpc_mono_ms().unwrap_or(deadline_ms);
                    if cur >= deadline_ms {
                        let _ = stream.set_nonblocking(false);
                        return if written > 0 {
                            Ok(written)
                        } else {
                            Err(u32::MAX - 1)
                        };
                    }
                    let step = (deadline_ms - cur).min(5).max(1) as u64;
                    std::thread::sleep(std::time::Duration::from_millis(step));
                }
                Err(e) => {
                    let _ = stream.set_nonblocking(false);
                    return if written > 0 {
                        Ok(written)
                    } else {
                        Err(io_err_code(e))
                    };
                }
            }
        }
    }

    #[cfg(windows)]
    fn file_read_some_deadline(
        &mut self,
        os_handle: usize,
        buf: &mut [u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        let now = self.clock_mono_ms().unwrap_or(0);
        if now >= deadline_ms {
            return Err(u32::MAX - 1);
        }
        // Check if this OS handle is a pipe (e.g., Windows named/anonymous pipe):
        // PeekNamedPipe succeeds on pipes so we can genuinely bound the wait to
        // `deadline_ms` without blocking indefinitely in ReadFile. On ordinary
        // disk files PeekNamedPipe fails immediately with ERROR_INVALID_FUNCTION/
        // ERROR_INVALID_HANDLE/ERROR_NOT_SUPPORTED and we fall straight through.
        loop {
            if CancelCheck::poll(cancel) {
                return Err(995);
            }
            let mut avail: u32 = 0;
            let peek_ok = unsafe {
                win32::PeekNamedPipe(
                    os_handle as isize,
                    core::ptr::null_mut(),
                    0,
                    core::ptr::null_mut(),
                    &mut avail,
                    core::ptr::null_mut(),
                )
            };
            if peek_ok != 0 {
                if avail > 0 {
                    let want = (buf.len()).min(avail as usize);
                    let mut read: u32 = 0;
                    let ok = unsafe {
                        win32::ReadFile(
                            os_handle as isize,
                            buf.as_mut_ptr(),
                            want as u32,
                            &mut read,
                            core::ptr::null_mut(),
                        )
                    };
                    if ok == 0 {
                        let err = unsafe { win32::GetLastError() };
                        if err == 109 || err == 232 {
                            return Ok(0);
                        }
                        return Err(if err == 0 { 6 } else { err });
                    }
                    return Ok(read as usize);
                }
                let cur = self.clock_mono_ms().unwrap_or(deadline_ms);
                if cur >= deadline_ms {
                    return Err(u32::MAX - 1);
                }
                let step = (deadline_ms - cur).min(5).max(1) as u64;
                std::thread::sleep(std::time::Duration::from_millis(step));
                continue;
            }
            let err = unsafe { win32::GetLastError() };
            if err == 109 {
                return Ok(0); // ERROR_BROKEN_PIPE => EOF
            }
            break;
        }
        let mut read: u32 = 0;
        let chunk = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let ok = unsafe {
            win32::ReadFile(
                os_handle as isize,
                buf.as_mut_ptr(),
                chunk,
                &mut read,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            if err == 109 || err == 232 {
                return Ok(0);
            }
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(read as usize)
    }

    #[cfg(windows)]
    fn file_write_some_deadline(
        &mut self,
        os_handle: usize,
        bytes: &[u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        self.dispatches.sys += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        let now = self.clock_mono_ms().unwrap_or(0);
        if now >= deadline_ms {
            return Err(u32::MAX - 1);
        }
        let mut written_total = 0usize;
        loop {
            if CancelCheck::poll(cancel) {
                return Err(995);
            }
            let mut written: u32 = 0;
            let chunk = u32::try_from(bytes.len() - written_total).unwrap_or(u32::MAX);
            let ok = unsafe {
                win32::WriteFile(
                    os_handle as isize,
                    bytes[written_total..].as_ptr(),
                    chunk,
                    &mut written,
                    core::ptr::null_mut(),
                )
            };
            if ok != 0 {
                if written > 0 {
                    written_total += written as usize;
                    return Ok(written_total);
                }
                let cur = self.clock_mono_ms().unwrap_or(deadline_ms);
                if cur >= deadline_ms {
                    return if written_total > 0 {
                        Ok(written_total)
                    } else {
                        Err(u32::MAX - 1)
                    };
                }
                let step = (deadline_ms - cur).min(5).max(1) as u64;
                std::thread::sleep(std::time::Duration::from_millis(step));
                continue;
            }
            let err = unsafe { win32::GetLastError() };
            // On a PIPE_NOWAIT full pipe Windows returns ERROR_NO_DATA (232) or
            // ERROR_PIPE_BUSY (231) or WSAEWOULDBLOCK; retry until deadline_ms.
            if err == 232 || err == 231 {
                let cur = self.clock_mono_ms().unwrap_or(deadline_ms);
                if cur >= deadline_ms {
                    return if written_total > 0 {
                        Ok(written_total)
                    } else {
                        Err(u32::MAX - 1)
                    };
                }
                let step = (deadline_ms - cur).min(5).max(1) as u64;
                std::thread::sleep(std::time::Duration::from_millis(step));
                continue;
            }
            return if written_total > 0 {
                Ok(written_total)
            } else {
                Err(if err == 0 { 5 } else { err })
            };
        }
    }

    fn record_staging_cleanup_error(&mut self, path_w16: &[u16], os_err: u32) {
        let end = path_w16.iter().position(|&u| u == 0).unwrap_or(path_w16.len());
        let path = String::from_utf16_lossy(&path_w16[..end]);
        self.staging_cleanup_errors.borrow_mut().push((path, os_err));
    }

    #[cfg(windows)]
    fn net_listen(&mut self, port: i32) -> Result<u64, u32> {
        let listener =
            std::net::TcpListener::bind(("127.0.0.1", port as u16)).map_err(io_err_code)?;
        let mut slots = self.net_listeners.borrow_mut();
        let idx = match slots.iter().position(|s| s.is_none()) {
            Some(free) => {
                slots[free] = Some(listener);
                free
            }
            None => {
                slots.push(Some(listener));
                slots.len() - 1
            }
        };
        Ok(idx as u64 + 1)
    }

    #[cfg(windows)]
    fn net_accept(&mut self, listener: u64) -> Result<u64, u32> {
        let slots = self.net_listeners.borrow();
        let Some(l) = slots.get(listener as usize - 1).and_then(|s| s.as_ref()) else {
            return Err(6); // ERROR_INVALID_HANDLE
        };
        // paced bounded wait (5ms sleeps up to 50ms per call): a pending
        // connection returns promptly; none is a RETRYABLE condition and
        // the guest loop re-calls — no wall-budget hogging, no step burn
        l.set_nonblocking(true).map_err(io_err_code)?;
        let deadline = crate::clock::MonotonicInstant::now() + std::time::Duration::from_millis(50);
        let (stream, _peer) = loop {
            match l.accept() {
                Ok(pair) => break pair,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    if crate::clock::MonotonicInstant::now() >= deadline {
                        return Err(u32::MAX);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => return Err(io_err_code(e)),
            }
        };
        drop(slots);
        // the accepted socket MUST return to blocking mode before use —
        // a silently-swallowed failure here leaves reads WouldBlocking
        // instantly (the 29/32 partial-delivery puzzle of inc3)
        stream.set_nonblocking(false).map_err(io_err_code)?;
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .map_err(io_err_code)?;
        stream
            .set_write_timeout(Some(std::time::Duration::from_secs(5)))
            .map_err(io_err_code)?;
        let mut socks = self.net_sockets.borrow_mut();
        let idx = match socks.iter().position(|s| s.is_none()) {
            Some(free) => {
                socks[free] = Some(stream);
                free
            }
            None => {
                socks.push(Some(stream));
                socks.len() - 1
            }
        };
        Ok(idx as u64 + 1)
    }

    #[cfg(windows)]
    fn net_local_port(&mut self, listener: u64) -> Result<i32, u32> {
        let slots = self.net_listeners.borrow();
        let Some(l) = slots.get(listener as usize - 1).and_then(|s| s.as_ref()) else {
            return Err(6); // ERROR_INVALID_HANDLE
        };
        let addr = l.local_addr().map_err(io_err_code)?;
        Ok(addr.port() as i32)
    }

    #[cfg(windows)]
    fn std_handle(&mut self, stream: StreamKind) -> Result<usize, u32> {
        self.dispatches.std_handle += 1;
        let h = unsafe { win32::GetStdHandle(stream.win32_std_id()) };
        if h == 0 || h == -1 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 {
                win32::ERROR_INVALID_HANDLE
            } else {
                err
            });
        }
        Ok(h as usize)
    }

    #[cfg(not(windows))]
    fn std_handle(&mut self, _stream: StreamKind) -> Result<usize, u32> {
        self.dispatches.std_handle += 1;
        Err(50)
    }

    #[cfg(windows)]
    fn write_some(
        &mut self,
        _stream: StreamKind,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995); // ERROR_OPERATION_ABORTED
        }
        self.dispatches.write_some += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        let chunk = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let mut written: u32 = 0;
        let ok = unsafe {
            win32::WriteFile(
                os_handle as isize,
                bytes.as_ptr(),
                chunk,
                &mut written,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(written as usize)
    }

    #[cfg(not(windows))]
    fn write_some(
        &mut self,
        _stream: StreamKind,
        _os_handle: usize,
        _bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.write_some += 1;
        Err(50)
    }

    #[cfg(windows)]
    fn system_info(&mut self) -> (u32, u32) {
        self.dispatches.system_info += 1;
        win32::query_system_info()
    }

    #[cfg(not(windows))]
    fn system_info(&mut self) -> (u32, u32) {
        self.dispatches.system_info += 1;
        (4096, 65536)
    }

    #[cfg(windows)]
    fn virtual_alloc(&mut self, commit_bytes: usize) -> Result<*mut u8, u32> {
        self.dispatches.virtual_alloc += 1;
        let ptr = unsafe {
            win32::VirtualAlloc(
                core::ptr::null_mut(),
                commit_bytes,
                win32::MEM_RESERVE | win32::MEM_COMMIT,
                win32::PAGE_READWRITE,
            )
        };
        if ptr.is_null() {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 8 } else { err }); // ERROR_NOT_ENOUGH_MEMORY
        }
        Ok(ptr)
    }

    #[cfg(not(windows))]
    fn virtual_alloc(&mut self, _commit_bytes: usize) -> Result<*mut u8, u32> {
        self.dispatches.virtual_alloc += 1;
        Err(50)
    }

    #[cfg(windows)]
    fn virtual_free(&mut self, base: *mut u8, _mapped_len: usize) -> Result<(), u32> {
        self.dispatches.virtual_free += 1;
        let ok = unsafe { win32::VirtualFree(base, 0, win32::MEM_RELEASE) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 87 } else { err });
        }
        Ok(())
    }

    #[cfg(not(windows))]
    fn virtual_free(&mut self, _base: *mut u8, _mapped_len: usize) -> Result<(), u32> {
        self.dispatches.virtual_free += 1;
        Err(50)
    }

    #[cfg(windows)]
    fn console_kind(&mut self, os_handle: usize) -> Result<i32, u32> {
        self.dispatches.console_kind += 1;
        let mut mode: u32 = 0;
        let ok = unsafe { win32::GetConsoleMode(os_handle as isize, &mut mode) };
        if ok != 0 {
            return Ok(CONSOLE_KIND_TEXT);
        }
        // PLAN-1041 freeze: a real permission failure must surface, not be
        // swallowed into "redirect"; every other failure means the handle is
        // not a console (file/pipe/char device) — a byte sink.
        let err = unsafe { win32::GetLastError() };
        if err == win32::ERROR_ACCESS_DENIED {
            return Err(err);
        }
        Ok(CONSOLE_KIND_BYTE_SINK)
    }

    #[cfg(not(windows))]
    fn console_kind(&mut self, _os_handle: usize) -> Result<i32, u32> {
        self.dispatches.console_kind += 1;
        Ok(CONSOLE_KIND_BYTE_SINK)
    }

    #[cfg(windows)]
    fn console_write16(
        &mut self,
        _stream: StreamKind,
        os_handle: usize,
        units: &[u16],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995); // ERROR_OPERATION_ABORTED
        }
        self.dispatches.console_write16 += 1;
        if units.is_empty() {
            return Ok(0);
        }
        let mut written: u32 = 0;
        let ok = unsafe {
            win32::WriteConsoleW(
                os_handle as isize,
                units.as_ptr(),
                u32::try_from(units.len()).unwrap_or(u32::MAX),
                &mut written,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(written as usize)
    }

    #[cfg(not(windows))]
    fn console_write16(
        &mut self,
        _stream: StreamKind,
        _os_handle: usize,
        _units: &[u16],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.console_write16 += 1;
        Err(CONSOLE_WRITE16_UNSUPPORTED)
    }

    // ---- PLAN-973: Win32 file/path/env/clock/entropy/process surface -------

    #[cfg(windows)]
    fn file_open_w16(&mut self, units: &[u16], flags: i32) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let (mut access, disposition) = win32::open_flags_to_native(flags)?;
        // True OS append semantics (design §7): whenever APPEND is
        // requested the write access is FILE_APPEND_DATA — the OS moves
        // each write to EOF; a userspace seek-end+write is not allowed to
        // impersonate it. (GENERIC_WRITE would write at the shared pointer.)
        if flags & OPEN_APPEND != 0 {
            access = (access & win32::GENERIC_READ) | 0x0000_0004;
        }
        let mut path = units.to_vec();
        path.push(0);
        let h = unsafe {
            win32::CreateFileW(
                path.as_ptr(),
                access,
                win32::FILE_SHARE_READ | win32::FILE_SHARE_WRITE | win32::FILE_SHARE_DELETE,
                core::ptr::null_mut(),
                disposition,
                0x80, // FILE_ATTRIBUTE_NORMAL
                0,
            )
        };
        if h == win32::INVALID_HANDLE_VALUE {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(h as usize)
    }

    #[cfg(windows)]
    fn file_read_some(
        &mut self,
        os_handle: usize,
        buf: &mut [u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995); // ERROR_OPERATION_ABORTED
        }
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        let mut read: u32 = 0;
        let chunk = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let ok = unsafe {
            win32::ReadFile(
                os_handle as isize,
                buf.as_mut_ptr(),
                chunk,
                &mut read,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            // A broken pipe on a child's stdout is EOF, not a guest error
            // (the legacy 64KB-capture contract treats it as end of data).
            let err = unsafe { win32::GetLastError() };
            if err == 109 || err == 232 {
                return Ok(0); // ERROR_BROKEN_PIPE / ERROR_NO_DATA
            }
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(read as usize)
    }

    #[cfg(windows)]
    fn file_write_some(
        &mut self,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        self.dispatches.sys += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        let mut written: u32 = 0;
        let chunk = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let ok = unsafe {
            win32::WriteFile(
                os_handle as isize,
                bytes.as_ptr(),
                chunk,
                &mut written,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(written as usize)
    }

    #[cfg(windows)]
    fn file_seek(&mut self, os_handle: usize, origin: i32, offset: i64) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let method = match origin {
            0 => 0, // FILE_BEGIN
            1 => 1, // FILE_CURRENT
            2 => 2, // FILE_END
            _ => return Err(87),
        };
        let mut pos: i64 = 0;
        let ok = unsafe { win32::SetFilePointerEx(os_handle as isize, offset, &mut pos, method) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(pos)
    }

    #[cfg(windows)]
    fn file_tell(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let mut pos: i64 = 0;
        let ok = unsafe {
            win32::SetFilePointerEx(os_handle as isize, 0, &mut pos, 1) // FILE_CURRENT
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(pos)
    }

    #[cfg(windows)]
    fn file_size(&mut self, os_handle: usize) -> Result<u64, u32> {
        self.dispatches.sys += 1;
        let mut size: i64 = 0;
        let ok = unsafe { win32::GetFileSizeEx(os_handle as isize, &mut size) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(size as u64)
    }

    #[cfg(windows)]
    fn file_mtime_ms(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let mut info = win32::BY_HANDLE_FILE_INFORMATION::default();
        let ok = unsafe { win32::GetFileInformationByHandle(os_handle as isize, &mut info) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(info.ftLastWriteTime.to_unix_ms())
    }

    #[cfg(windows)]
    fn file_flush(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ok = unsafe { win32::FlushFileBuffers(os_handle as isize) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn file_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ok = unsafe { win32::CloseHandle(os_handle as isize) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn path_attrs_w16(&mut self, units: &[u16]) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        let attrs = unsafe { win32::GetFileAttributesW(path.as_ptr()) };
        if attrs == win32::INVALID_FILE_ATTRIBUTES {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        let mut bits = 0;
        if attrs & win32::FILE_ATTRIBUTE_DIRECTORY != 0 {
            bits |= 1;
        }
        if attrs & win32::FILE_ATTRIBUTE_READONLY != 0 {
            bits |= 2;
        }
        if attrs & 0x0400 != 0 {
            bits |= 4;
        }
        Ok(bits)
    }

    #[cfg(windows)]
    fn file_delete_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        let ok = unsafe { win32::DeleteFileW(path.as_ptr()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn dir_create_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        let ok = unsafe { win32::CreateDirectoryW(path.as_ptr(), core::ptr::null_mut()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn dir_delete_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        let ok = unsafe { win32::RemoveDirectoryW(path.as_ptr()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn file_replace_w16(&mut self, src: &[u16], dst: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut s = src.to_vec();
        s.push(0);
        let mut d = dst.to_vec();
        d.push(0);
        let ok =
            unsafe { win32::MoveFileExW(s.as_ptr(), d.as_ptr(), win32::MOVEFILE_REPLACE_EXISTING) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn file_publish_w16(&mut self, src: &[u16], dst: &[u16], mode: u32) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut s = src.to_vec();
        s.push(0);
        let mut d = dst.to_vec();
        d.push(0);
        let flags = match mode {
            0 => win32::MOVEFILE_REPLACE_EXISTING | win32::MOVEFILE_WRITE_THROUGH,
            1 => win32::MOVEFILE_WRITE_THROUGH,
            _ => return Err(87),
        };
        let ok = unsafe { win32::MoveFileExW(s.as_ptr(), d.as_ptr(), flags) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn canonical_w16(&mut self, units: &[u16], out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        // Require the target to exist and resolve via its open handle
        // (matching `std::fs::canonicalize` — never fall back to a logical
        // unverified full path on missing targets).
        let h = unsafe {
            win32::CreateFileW(
                path.as_ptr(),
                win32::FILE_READ_ATTRIBUTES,
                win32::FILE_SHARE_READ | win32::FILE_SHARE_WRITE | win32::FILE_SHARE_DELETE,
                core::ptr::null_mut(),
                win32::OPEN_EXISTING,
                win32::FILE_FLAG_BACKUP_SEMANTICS, // opens directories too
                0,
            )
        };
        if h == win32::INVALID_HANDLE_VALUE {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 2 } else { err });
        }
        let mut final_buf = vec![0u16; out.len() + 1];
        unsafe { win32::SetLastError(0) };
        let n = unsafe {
            win32::GetFinalPathNameByHandleW(h, final_buf.as_mut_ptr(), final_buf.len() as u32, 0)
        };
        let err = unsafe { win32::GetLastError() };
        unsafe { win32::CloseHandle(h) };
        if n == 0 {
            return Err(if err == 0 { 5 } else { err });
        }
        if (n as usize) >= final_buf.len() || (n as usize) > out.len() {
            return Err(122); // ERROR_INSUFFICIENT_BUFFER
        }
        out[..n as usize].copy_from_slice(&final_buf[..n as usize]);
        Ok(n as usize)
    }

    #[cfg(windows)]
    fn dir_open_w16(&mut self, units: &[u16]) -> Result<(usize, Option<Vec<u16>>), u32> {
        self.dispatches.sys += 1;
        let mut pattern = units.to_vec();
        // `<dir>\*` enumeration; a trailing separator is tolerated by the
        // Win32 path normalizer, so appending blindly is safe.
        pattern.extend_from_slice(&[0x5C, 0x2A, 0]); // '\\', '*', NUL
        let mut data = unsafe { std::mem::zeroed::<win32::WIN32_FIND_DATAW>() };
        let h = unsafe { win32::FindFirstFileW(pattern.as_ptr(), &mut data) };
        if h == win32::INVALID_HANDLE_VALUE {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        let first = cstr_units(&data.cFileName);
        Ok((h as usize, Some(first)))
    }

    #[cfg(windows)]
    fn dir_next_w16(&mut self, os_handle: usize, out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        loop {
            let mut data = unsafe { std::mem::zeroed::<win32::WIN32_FIND_DATAW>() };
            let ok = unsafe { win32::FindNextFileW(os_handle as isize, &mut data) };
            if ok == 0 {
                let err = unsafe { win32::GetLastError() };
                if err == 18 {
                    return Ok(0); // ERROR_NO_MORE_FILES — clean end
                }
                return Err(if err == 0 { 6 } else { err });
            }
            let name = cstr_units(&data.cFileName);
            if name.len() > out.len() {
                return Err(122); // ERROR_INSUFFICIENT_BUFFER
            }
            out[..name.len()].copy_from_slice(&name);
            return Ok(name.len());
        }
    }

    #[cfg(windows)]
    fn dir_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ok = unsafe { win32::FindClose(os_handle as isize) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn env_get_w16(&mut self, name: &[u16], out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let mut n = name.to_vec();
        n.push(0);
        if out.is_empty() {
            return Err(122);
        }
        let cap = u32::try_from(out.len() - 1).unwrap_or(u32::MAX);
        unsafe { win32::SetLastError(0) };
        let ret = unsafe { win32::GetEnvironmentVariableW(n.as_ptr(), out.as_mut_ptr(), cap + 1) };
        if ret == 0 {
            let err = unsafe { win32::GetLastError() };
            if err == 0 {
                return Ok(0); // present with empty value ""
            }
            return Err(err); // e.g. 203 (ERROR_ENVVAR_NOT_FOUND)
        }
        if ret > cap {
            return Err(234); // ERROR_MORE_DATA
        }
        Ok(ret as usize)
    }

    #[cfg(windows)]
    fn env_set_w16(&mut self, name: &[u16], value: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut n = name.to_vec();
        n.push(0);
        let mut v = value.to_vec();
        v.push(0);
        let ok = unsafe { win32::SetEnvironmentVariableW(n.as_ptr(), v.as_ptr()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn env_remove_w16(&mut self, name: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut n = name.to_vec();
        n.push(0);
        let ok = unsafe { win32::SetEnvironmentVariableW(n.as_ptr(), core::ptr::null()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn clock_unix_ms(&mut self) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let mut ft = win32::FILETIME::default();
        unsafe { win32::GetSystemTimeAsFileTime(&mut ft) };
        Ok(ft.to_unix_ms())
    }

    #[cfg(windows)]
    fn clock_mono_ms(&mut self) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let mut counter: i64 = 0;
        let mut freq: i64 = 0;
        let ok1 = unsafe { win32::QueryPerformanceFrequency(&mut freq) };
        let ok2 = unsafe { win32::QueryPerformanceCounter(&mut counter) };
        if ok1 == 0 || ok2 == 0 || freq <= 0 {
            return Err(87);
        }
        Ok(counter.saturating_mul(1000) / freq)
    }

    #[cfg(windows)]
    fn sleep_ms(&mut self, ms: u32, cancel: &CancelFlag) -> Result<(), u32> {
        self.dispatches.sys += 1;
        const SLICE_MS: u32 = 50;
        let mut remaining = ms;
        loop {
            if CancelCheck::poll(cancel) {
                return Err(995);
            }
            if remaining == 0 {
                return Ok(());
            }
            let slice = remaining.min(SLICE_MS);
            unsafe { win32::SleepEx(slice, 0) };
            remaining -= slice;
        }
    }

    #[cfg(windows)]
    fn rand_fill(&mut self, buf: &mut [u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(());
        }
        let status = unsafe {
            win32::BCryptGenRandom(
                0,
                buf.as_mut_ptr(),
                u32::try_from(buf.len()).unwrap_or(u32::MAX),
                win32::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            return Err((status as u32) | 0x0010_4000); // NTSTATUS fault marker
        }
        Ok(())
    }

    #[cfg(windows)]
    fn proc_spawn_w16(&mut self, cmdline: &[u16], capture: bool) -> Result<ProcSpawn, u32> {
        self.dispatches.sys += 1;
        if cmdline.is_empty() {
            return Err(87);
        }
        unsafe {
            // kill-on-close job: covers the whole descendant tree (V-03).
            let job = win32::CreateJobObjectW(core::ptr::null_mut(), core::ptr::null());
            if job == 0 {
                let err = win32::GetLastError();
                return Err(if err == 0 { 8 } else { err });
            }
            let mut info = std::mem::zeroed::<win32::JOBOBJECT_EXTENDED_LIMIT_INFORMATION>();
            info.BasicLimitInformation.LimitFlags = win32::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = win32::SetInformationJobObject(
                job,
                win32::JobObjectExtendedLimitInformation,
                &mut info as *mut _ as *mut u8,
                std::mem::size_of::<win32::JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                let err = win32::GetLastError();
                win32::CloseHandle(job);
                return Err(err);
            }

            let mut out_read: isize = 0;
            let mut out_write: isize = 0;
            let mut err_read: isize = 0;
            let mut err_write: isize = 0;
            if capture {
                let mut sa = win32::SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<win32::SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: core::ptr::null_mut(),
                    bInheritHandle: 1,
                };
                const PIPE_BUF: u32 = 1 << 20; // 1 MiB kernel buffer
                if win32::CreatePipe(&mut out_read, &mut out_write, &mut sa, PIPE_BUF) == 0 {
                    return Err(win32::GetLastError());
                }
                if win32::CreatePipe(&mut err_read, &mut err_write, &mut sa, PIPE_BUF) == 0 {
                    let e = win32::GetLastError();
                    win32::CloseHandle(out_read);
                    win32::CloseHandle(out_write);
                    return Err(e);
                }
                // only the write ends may cross into the child
                win32::SetHandleInformation(out_read, 0x1, 0);
                win32::SetHandleInformation(err_read, 0x1, 0);
            }

            let mut cmd = cmdline.to_vec();
            cmd.push(0);
            let mut si = std::mem::zeroed::<win32::STARTUPINFOW>();
            si.cb = std::mem::size_of::<win32::STARTUPINFOW>() as u32;
            let mut pi = std::mem::zeroed::<win32::PROCESS_INFORMATION>();
            if capture {
                si.dwFlags = win32::STARTF_USESTDHANDLES;
                si.hStdOutput = out_write;
                si.hStdError = err_write;
                si.hStdInput = -1; // no stdin for captured children
            }
            let ok = win32::CreateProcessW(
                core::ptr::null(),
                cmd.as_mut_ptr(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                if capture { 1 } else { 0 },
                win32::CREATE_NO_WINDOW,
                core::ptr::null_mut(),
                core::ptr::null(),
                &mut si,
                &mut pi,
            );
            if ok == 0 {
                let e = win32::GetLastError();
                if capture {
                    win32::CloseHandle(out_read);
                    win32::CloseHandle(out_write);
                    win32::CloseHandle(err_read);
                    win32::CloseHandle(err_write);
                }
                win32::CloseHandle(job);
                return Err(e);
            }
            win32::CloseHandle(pi.hThread);
            win32::AssignProcessToJobObject(job, pi.hProcess);
            if capture {
                // parent closes the write ends: EOF tracks child exit
                win32::CloseHandle(out_write);
                win32::CloseHandle(err_write);
            }
            Ok(ProcSpawn {
                process: pi.hProcess as usize,
                job: job as usize,
                out_read: out_read as usize,
                err_read: err_read as usize,
                in_write: 0,
            })
        }
    }

    #[cfg(windows)]
    fn pipe_avail(&mut self, os_handle: usize) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let mut avail: u32 = 0;
        let ok = unsafe {
            win32::PeekNamedPipe(
                os_handle as isize,
                core::ptr::null_mut(),
                0,
                core::ptr::null_mut(),
                &mut avail,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            // broken pipe = no more data ever (child exited + handles gone)
            if err == 109 || err == 232 {
                return Ok(0);
            }
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(avail as usize)
    }

    #[cfg(windows)]
    fn wait_child(&mut self, os_handle: usize, timeout_ms: i32) -> Result<bool, u32> {
        self.dispatches.sys += 1;
        let wait = if timeout_ms < 0 {
            win32::INFINITE_U32
        } else {
            timeout_ms as u32
        };
        let r = unsafe { win32::WaitForSingleObject(os_handle as isize, wait) };
        match r {
            win32::WAIT_OBJECT_0 => Ok(true),
            win32::WAIT_TIMEOUT => Ok(false),
            _ => Err(unsafe { win32::GetLastError() }),
        }
    }

    #[cfg(windows)]
    fn child_exit_code(&mut self, os_handle: usize) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        let mut code: u32 = 0;
        let ok = unsafe { win32::GetExitCodeProcess(os_handle as isize, &mut code) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(code as i32)
    }

    #[cfg(windows)]
    fn kill_tree(&mut self, job_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ok = unsafe { win32::TerminateJobObject(job_handle as isize, 1) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn close_raw(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ok = unsafe { win32::CloseHandle(os_handle as isize) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn proc_cmdline_w16(&mut self, out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let p = unsafe { win32::GetCommandLineW() };
        if p.is_null() {
            return Err(8);
        }
        let mut len = 0usize;
        while unsafe { core::ptr::read(p.add(len)) } != 0 {
            len += 1;
        }
        if len > out.len() {
            return Err(122);
        }
        for i in 0..len {
            out[i] = unsafe { core::ptr::read(p.add(i)) };
        }
        Ok(len)
    }

    /// PLAN-982 (Q-982-2 (a) step 1): the host-provided per-run argv line.
    /// Unset is a named "no run argv" (the Auto layer falls back to the
    /// process command line — standalone semantics preserved).
    #[cfg(windows)]
    fn proc_run_argv_w16(&mut self, out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let Some(line) = self.run_argv_w16.as_ref() else {
            return Err(PROBE_UNSUPPORTED);
        };
        if line.len() > out.len() {
            return Err(122);
        }
        out[..line.len()].copy_from_slice(line);
        Ok(line.len())
    }

    #[cfg(windows)]
    fn proc_cwd_w16(&mut self, out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        if out.is_empty() {
            return Err(122);
        }
        let cap = u32::try_from(out.len() - 1).unwrap_or(u32::MAX);
        let ret = unsafe { win32::GetCurrentDirectoryW(cap + 1, out.as_mut_ptr()) };
        if ret == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 6 } else { err });
        }
        if ret > cap {
            return Err(234);
        }
        Ok(ret as usize)
    }

    #[cfg(windows)]
    fn proc_chdir_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let mut path = units.to_vec();
        path.push(0);
        let ok = unsafe { win32::SetCurrentDirectoryW(path.as_ptr()) };
        if ok == 0 {
            let err = unsafe { win32::GetLastError() };
            return Err(if err == 0 { 5 } else { err });
        }
        Ok(())
    }

    #[cfg(windows)]
    fn proc_spawn_piped_w16(&mut self, cmdline: &[u16]) -> Result<ProcSpawn, u32> {
        self.dispatches.sys += 1;
        if cmdline.is_empty() {
            return Err(87);
        }
        unsafe {
            let job = win32::CreateJobObjectW(core::ptr::null_mut(), core::ptr::null());
            if job == 0 {
                let err = win32::GetLastError();
                return Err(if err == 0 { 8 } else { err });
            }
            let mut info = std::mem::zeroed::<win32::JOBOBJECT_EXTENDED_LIMIT_INFORMATION>();
            info.BasicLimitInformation.LimitFlags = win32::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if win32::SetInformationJobObject(
                job,
                win32::JobObjectExtendedLimitInformation,
                &mut info as *mut _ as *mut u8,
                std::mem::size_of::<win32::JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                let err = win32::GetLastError();
                win32::CloseHandle(job);
                return Err(err);
            }
            let mut sa = win32::SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<win32::SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: core::ptr::null_mut(),
                bInheritHandle: 1,
            };
            const PIPE_BUF: u32 = 1 << 20;
            let (mut in_read, mut in_write) = (0isize, 0isize);
            let (mut out_read, mut out_write) = (0isize, 0isize);
            let (mut err_read, mut err_write) = (0isize, 0isize);
            if win32::CreatePipe(&mut in_read, &mut in_write, &mut sa, PIPE_BUF) == 0 {
                let e = win32::GetLastError();
                win32::CloseHandle(job);
                return Err(e);
            }
            if win32::CreatePipe(&mut out_read, &mut out_write, &mut sa, PIPE_BUF) == 0 {
                let e = win32::GetLastError();
                win32::CloseHandle(in_read);
                win32::CloseHandle(in_write);
                win32::CloseHandle(job);
                return Err(e);
            }
            if win32::CreatePipe(&mut err_read, &mut err_write, &mut sa, PIPE_BUF) == 0 {
                let e = win32::GetLastError();
                win32::CloseHandle(in_read);
                win32::CloseHandle(in_write);
                win32::CloseHandle(out_read);
                win32::CloseHandle(out_write);
                win32::CloseHandle(job);
                return Err(e);
            }
            win32::SetHandleInformation(in_write, 0x1, 0);
            win32::SetHandleInformation(out_read, 0x1, 0);
            win32::SetHandleInformation(err_read, 0x1, 0);

            let mut cmd = cmdline.to_vec();
            cmd.push(0);
            let mut si = std::mem::zeroed::<win32::STARTUPINFOW>();
            si.cb = std::mem::size_of::<win32::STARTUPINFOW>() as u32;
            si.dwFlags = win32::STARTF_USESTDHANDLES;
            si.hStdInput = in_read;
            si.hStdOutput = out_write;
            si.hStdError = err_write;
            let mut pi = std::mem::zeroed::<win32::PROCESS_INFORMATION>();
            let ok = win32::CreateProcessW(
                core::ptr::null(),
                cmd.as_mut_ptr(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                1,
                win32::CREATE_NO_WINDOW,
                core::ptr::null_mut(),
                core::ptr::null(),
                &mut si,
                &mut pi,
            );
            win32::CloseHandle(in_read);
            win32::CloseHandle(out_write);
            win32::CloseHandle(err_write);
            if ok == 0 {
                let e = win32::GetLastError();
                win32::CloseHandle(in_write);
                win32::CloseHandle(out_read);
                win32::CloseHandle(err_read);
                win32::CloseHandle(job);
                return Err(e);
            }
            win32::CloseHandle(pi.hThread);
            win32::AssignProcessToJobObject(job, pi.hProcess);
            Ok(ProcSpawn {
                process: pi.hProcess as usize,
                job: job as usize,
                out_read: out_read as usize,
                err_read: err_read as usize,
                in_write: in_write as usize,
            })
        }
    }

    #[cfg(windows)]
    fn proc_pipe_write(&mut self, os_handle: usize, bytes: &[u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        if os_handle == 0 {
            return Err(6);
        }
        let mut written: u32 = 0;
        let ok = unsafe {
            win32::WriteFile(
                os_handle as isize,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut written,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let e = unsafe { win32::GetLastError() };
            return Err(if e == 0 { 5 } else { e });
        }
        Ok(written as usize)
    }

    #[cfg(windows)]
    fn signal_install(&mut self, _mask: i32) -> Result<(), u32> {
        self.dispatches.sys += 1;
        if !WIN32_SIG_INSTALLED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            unsafe {
                let _ = win32::SetConsoleCtrlHandler(Some(win32_ctrl_handler), 1);
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn signal_poll(&mut self) -> i32 {
        WIN32_SIG_LATCH.swap(0, std::sync::atomic::Ordering::SeqCst)
    }

    #[cfg(windows)]
    fn signal_raise_self(&mut self, sig: i32) -> Result<(), u32> {
        self.dispatches.sys += 1;
        if sig != 1 && sig != 2 {
            return Err(87);
        }
        WIN32_SIG_LATCH.fetch_or(sig, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    #[cfg(windows)]
    fn tty_is_tty(&mut self, stream_id: i32) -> Result<bool, u32> {
        self.dispatches.sys += 1;
        let std_id = match stream_id {
            0 => -10,
            1 => -11,
            2 => -12,
            _ => return Err(87),
        };
        unsafe {
            let h = win32::GetStdHandle(std_id);
            if h == 0 || h == win32::INVALID_HANDLE_VALUE {
                return Ok(false);
            }
            let mut mode: u32 = 0;
            Ok(win32::GetConsoleMode(h, &mut mode) != 0)
        }
    }

    #[cfg(windows)]
    fn tty_size(&mut self, stream_id: i32) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        let std_id = match stream_id {
            0 => -10,
            1 => -11,
            2 => -12,
            _ => return Err(87),
        };
        unsafe {
            let h = win32::GetStdHandle(std_id);
            if h == 0 || h == win32::INVALID_HANDLE_VALUE {
                return Ok(0);
            }
            let mut csbi = [0u8; 24];
            if win32::GetConsoleScreenBufferInfo(h, csbi.as_mut_ptr()) == 0 {
                return Ok(0);
            }
            let left = i16::from_le_bytes([csbi[10], csbi[11]]) as i32;
            let top = i16::from_le_bytes([csbi[12], csbi[13]]) as i32;
            let right = i16::from_le_bytes([csbi[14], csbi[15]]) as i32;
            let bottom = i16::from_le_bytes([csbi[16], csbi[17]]) as i32;
            let cols = (right - left + 1).max(0);
            let rows = (bottom - top + 1).max(0);
            Ok(cols * 65536 + rows)
        }
    }

    #[cfg(windows)]
    fn tty_set_raw(&mut self, enable: bool) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        unsafe {
            let h = win32::GetStdHandle(-10);
            if h == 0 || h == win32::INVALID_HANDLE_VALUE {
                return Ok(ERR_NOT_A_TTY);
            }
            let mut mode: u32 = 0;
            if win32::GetConsoleMode(h, &mut mode) == 0 {
                return Ok(ERR_NOT_A_TTY);
            }
            if enable {
                if self.orig_stdin_mode.get().is_none() {
                    self.orig_stdin_mode.set(Some(mode));
                }
                let raw = mode & !(0x0001 | 0x0002 | 0x0004);
                if win32::SetConsoleMode(h, raw) == 0 {
                    return Err(win32::GetLastError());
                }
                Ok(0)
            } else {
                let restore = self.orig_stdin_mode.take().unwrap_or(mode | 0x0007);
                if win32::SetConsoleMode(h, restore) == 0 {
                    return Err(win32::GetLastError());
                }
                Ok(0)
            }
        }
    }
}

#[cfg(windows)]
static WIN32_SIG_LATCH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
#[cfg(windows)]
static WIN32_SIG_INSTALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
unsafe extern "system" fn win32_ctrl_handler(ctrl_type: u32) -> i32 {
    if ctrl_type == 0 || ctrl_type == 1 {
        WIN32_SIG_LATCH.fetch_or(1, std::sync::atomic::Ordering::SeqCst);
        return 1;
    }
    if ctrl_type == 2 || ctrl_type == 5 || ctrl_type == 6 {
        WIN32_SIG_LATCH.fetch_or(2, std::sync::atomic::Ordering::SeqCst);
        return 1;
    }
    0
}

/// Take a NUL-terminated UTF-16 fixed array to its unit vector (no NUL).
#[cfg(windows)]
fn cstr_units(buf: &[u16]) -> Vec<u16> {
    let mut end = buf.len();
    for (i, &u) in buf.iter().enumerate() {
        if u == 0 {
            end = i;
            break;
        }
    }
    buf[..end].to_vec()
}

/// Observable test provider: delegates real Win32 OS handles/system_info/VirtualAlloc/VirtualFree
/// to `Win32PlatformIo`, captures `write_some` stream output cleanly, and supports programmable
/// partial-write and OS error injection for PIO-02 & V-MEM controls.
#[derive(Debug, Default)]
pub struct CapturePlatformIo {
    pub win32: Win32PlatformIo,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub max_write_chunk: Option<usize>,
    pub inject_write_error: Option<u32>,
    pub inject_alloc_error: Option<u32>,
    pub inject_free_error: Option<u32>,
    pub use_synthetic_std_handle: bool,
    /// PLAN-1041: force `console_kind == 1` so the console text path runs
    /// under capture without a real Windows console; console writes land in
    /// the UTF-16 unit buffers below (independent oracle for the Auto-side
    /// UTF-8→UTF-16 conversion loop).
    pub force_console_kind: bool,
    pub console16_stdout: Vec<u16>,
    pub console16_stderr: Vec<u16>,
    pub max_console16_units: Option<usize>,
    pub inject_console16_error: Option<u32>,
    /// PLAN-973 file-op oracles/faults: injected OS error on open/read/
    /// write/replace, a partial-read cap, fixed clock values (V-05
    /// injectable oracle) and a deterministic entropy pattern.
    pub inject_file_error: Option<u32>,
    pub max_file_read_chunk: Option<usize>,
    pub clock_unix_oracle: Option<i64>,
    pub clock_mono_oracle: Option<i64>,
    pub rand_oracle: Option<Vec<u8>>,
}

impl PlatformIoBackend for CapturePlatformIo {
    fn std_handle(&mut self, stream: StreamKind) -> Result<usize, u32> {
        if self.use_synthetic_std_handle {
            self.win32.dispatches.std_handle += 1;
            return Ok(match stream {
                StreamKind::Stdout => 0x1001,
                StreamKind::Stderr => 0x1002,
                StreamKind::Stdin => 0x1003,
            });
        }
        match self.win32.std_handle(stream) {
            Ok(h) => Ok(h),
            Err(err) => {
                // In headless GUI/runner tests where parent stdio might be detached, allow synthetic
                // capture handle only if explicitly opted in; otherwise propagate real Win32 error!
                Err(err)
            }
        }
    }

    fn write_some(
        &mut self,
        stream: StreamKind,
        _os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        self.win32.dispatches.write_some += 1;
        if let Some(err) = self.inject_write_error {
            return Err(err);
        }
        let n = self
            .max_write_chunk
            .map_or(bytes.len(), |cap| bytes.len().min(cap));
        let slice = &bytes[..n];
        let dest = match stream {
            StreamKind::Stdout => &mut self.stdout,
            StreamKind::Stderr => &mut self.stderr,
            // stdin is never written; a synthetic sink keeps capture clean
            StreamKind::Stdin => return Err(6),
        };
        dest.try_reserve_exact(slice.len()).map_err(|_| 8u32)?;
        dest.extend_from_slice(slice);
        Ok(n)
    }

    fn system_info(&mut self) -> (u32, u32) {
        self.win32.system_info()
    }

    fn virtual_alloc(&mut self, commit_bytes: usize) -> Result<*mut u8, u32> {
        if let Some(err) = self.inject_alloc_error {
            self.win32.dispatches.virtual_alloc += 1;
            return Err(err);
        }
        self.win32.virtual_alloc(commit_bytes)
    }

    fn virtual_free(&mut self, base: *mut u8, mapped_len: usize) -> Result<(), u32> {
        if let Some(err) = self.inject_free_error {
            self.win32.dispatches.virtual_free += 1;
            return Err(err);
        }
        self.win32.virtual_free(base, mapped_len)
    }

    // PLAN-1041: capture console ops — deterministic oracle + fault
    // injection for the console text path (OUT-02/OUT-03 controls).
    fn console_kind(&mut self, _os_handle: usize) -> Result<i32, u32> {
        self.win32.dispatches.console_kind += 1;
        if self.force_console_kind {
            return Ok(CONSOLE_KIND_TEXT);
        }
        self.win32.console_kind(_os_handle)
    }

    fn console_write16(
        &mut self,
        stream: StreamKind,
        _os_handle: usize,
        units: &[u16],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(995);
        }
        self.win32.dispatches.console_write16 += 1;
        if let Some(err) = self.inject_console16_error {
            return Err(err);
        }
        let n = self
            .max_console16_units
            .map_or(units.len(), |cap| units.len().min(cap));
        let dest = match stream {
            StreamKind::Stdout => &mut self.console16_stdout,
            StreamKind::Stderr => &mut self.console16_stderr,
            // stdin is never a console target
            StreamKind::Stdin => return Err(6),
        };
        dest.try_reserve_exact(n).map_err(|_| 8u32)?;
        dest.extend_from_slice(&units[..n]);
        Ok(n)
    }

    // ---- PLAN-973: real-OS delegation with capture-side oracles/faults ---

    fn file_open_w16(&mut self, units: &[u16], flags: i32) -> Result<usize, u32> {
        if let Some(err) = self.inject_file_error {
            self.win32.dispatches.sys += 1;
            return Err(err);
        }
        self.win32.file_open_w16(units, flags)
    }

    fn file_open_bytes(&mut self, path: &[u8], flags: i32) -> Result<usize, u32> {
        self.win32.file_open_bytes(path, flags)
    }

    fn file_read_some(
        &mut self,
        os_handle: usize,
        buf: &mut [u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if let Some(err) = self.inject_file_error {
            self.win32.dispatches.sys += 1;
            return Err(err);
        }
        let cap = self
            .max_file_read_chunk
            .map_or(buf.len(), |c| buf.len().min(c));
        self.win32
            .file_read_some(os_handle, &mut buf[..cap], cancel)
    }

    fn file_write_some(
        &mut self,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if let Some(err) = self.inject_file_error {
            self.win32.dispatches.sys += 1;
            return Err(err);
        }
        self.win32.file_write_some(os_handle, bytes, cancel)
    }

    fn file_seek(&mut self, os_handle: usize, origin: i32, offset: i64) -> Result<i64, u32> {
        self.win32.file_seek(os_handle, origin, offset)
    }

    fn file_tell(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.win32.file_tell(os_handle)
    }

    fn file_size(&mut self, os_handle: usize) -> Result<u64, u32> {
        self.win32.file_size(os_handle)
    }

    fn file_mtime_ms(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.win32.file_mtime_ms(os_handle)
    }

    fn file_flush(&mut self, os_handle: usize) -> Result<(), u32> {
        self.win32.file_flush(os_handle)
    }

    fn file_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.win32.file_close(os_handle)
    }

    fn path_attrs_w16(&mut self, units: &[u16]) -> Result<i32, u32> {
        self.win32.path_attrs_w16(units)
    }

    fn path_attrs_bytes(&mut self, path: &[u8]) -> Result<i32, u32> {
        self.win32.path_attrs_bytes(path)
    }

    fn file_delete_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        if let Some(err) = self.inject_file_error {
            self.win32.dispatches.sys += 1;
            return Err(err);
        }
        self.win32.file_delete_w16(units)
    }

    fn file_delete_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.win32.file_delete_bytes(path)
    }

    fn dir_create_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.win32.dir_create_w16(units)
    }

    fn dir_create_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.win32.dir_create_bytes(path)
    }

    fn dir_delete_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.win32.dir_delete_w16(units)
    }

    fn dir_delete_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.win32.dir_delete_bytes(path)
    }

    fn file_replace_w16(&mut self, src: &[u16], dst: &[u16]) -> Result<(), u32> {
        if let Some(err) = self.inject_file_error {
            self.win32.dispatches.sys += 1;
            return Err(err);
        }
        self.win32.file_replace_w16(src, dst)
    }

    fn file_replace_bytes(&mut self, src: &[u8], dst: &[u8]) -> Result<(), u32> {
        self.win32.file_replace_bytes(src, dst)
    }

    fn canonical_w16(&mut self, units: &[u16], out: &mut [u16]) -> Result<usize, u32> {
        self.win32.canonical_w16(units, out)
    }

    fn canonical_bytes(&mut self, path: &[u8], out: &mut [u8]) -> Result<usize, u32> {
        self.win32.canonical_bytes(path, out)
    }

    fn dir_open_w16(&mut self, units: &[u16]) -> Result<(usize, Option<Vec<u16>>), u32> {
        self.win32.dir_open_w16(units)
    }

    fn dir_next_w16(&mut self, os_handle: usize, out: &mut [u16]) -> Result<usize, u32> {
        self.win32.dir_next_w16(os_handle, out)
    }

    fn dir_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.win32.dir_close(os_handle)
    }

    fn dir_open_bytes(&mut self, path: &[u8]) -> Result<usize, u32> {
        self.win32.dir_open_bytes(path)
    }

    fn dir_fill_bytes(&mut self, os_handle: usize, buf: &mut [u8]) -> Result<usize, u32> {
        self.win32.dir_fill_bytes(os_handle, buf)
    }

    fn env_get_w16(&mut self, name: &[u16], out: &mut [u16]) -> Result<usize, u32> {
        self.win32.env_get_w16(name, out)
    }

    fn env_set_w16(&mut self, name: &[u16], value: &[u16]) -> Result<(), u32> {
        self.win32.env_set_w16(name, value)
    }

    fn env_remove_w16(&mut self, name: &[u16]) -> Result<(), u32> {
        self.win32.env_remove_w16(name)
    }

    fn env_get_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.win32.env_get_bytes(out)
    }

    fn clock_unix_ms(&mut self) -> Result<i64, u32> {
        self.win32.dispatches.sys += 1;
        if let Some(v) = self.clock_unix_oracle {
            return Ok(v);
        }
        self.win32.clock_unix_ms()
    }

    fn clock_mono_ms(&mut self) -> Result<i64, u32> {
        self.win32.dispatches.sys += 1;
        if let Some(v) = self.clock_mono_oracle {
            return Ok(v);
        }
        self.win32.clock_mono_ms()
    }

    fn sleep_ms(&mut self, ms: u32, cancel: &CancelFlag) -> Result<(), u32> {
        self.win32.sleep_ms(ms, cancel)
    }

    fn rand_fill(&mut self, buf: &mut [u8]) -> Result<(), u32> {
        self.win32.dispatches.sys += 1;
        if let Some(pattern) = &self.rand_oracle {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = pattern[i % pattern.len()];
            }
            return Ok(());
        }
        self.win32.rand_fill(buf)
    }

    fn proc_spawn_w16(&mut self, cmdline: &[u16], capture: bool) -> Result<ProcSpawn, u32> {
        self.win32.proc_spawn_w16(cmdline, capture)
    }

    fn pipe_avail(&mut self, os_handle: usize) -> Result<usize, u32> {
        self.win32.pipe_avail(os_handle)
    }

    fn wait_child(&mut self, os_handle: usize, timeout_ms: i32) -> Result<bool, u32> {
        self.win32.wait_child(os_handle, timeout_ms)
    }

    fn child_exit_code(&mut self, os_handle: usize) -> Result<i32, u32> {
        self.win32.child_exit_code(os_handle)
    }

    fn kill_tree(&mut self, job_handle: usize) -> Result<(), u32> {
        self.win32.kill_tree(job_handle)
    }

    fn close_raw(&mut self, os_handle: usize) -> Result<(), u32> {
        self.win32.close_raw(os_handle)
    }

    fn proc_cmdline_w16(&mut self, out: &mut [u16]) -> Result<usize, u32> {
        self.win32.proc_cmdline_w16(out)
    }

    fn proc_cmdline_fill_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.win32.proc_cmdline_fill_bytes(out)
    }

    fn proc_cwd_w16(&mut self, out: &mut [u16]) -> Result<usize, u32> {
        self.win32.proc_cwd_w16(out)
    }

    fn proc_cwd_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.win32.proc_cwd_bytes(out)
    }

    fn proc_chdir_w16(&mut self, units: &[u16]) -> Result<(), u32> {
        self.win32.proc_chdir_w16(units)
    }

    fn proc_chdir_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.win32.proc_chdir_bytes(path)
    }

    fn proc_spawn_piped_w16(&mut self, cmdline: &[u16]) -> Result<ProcSpawn, u32> {
        self.win32.proc_spawn_piped_w16(cmdline)
    }

    fn proc_spawn_piped_bytes(&mut self, argv_blob: &[u8]) -> Result<ProcSpawn, u32> {
        self.win32.proc_spawn_piped_bytes(argv_blob)
    }

    fn proc_pipe_write(&mut self, os_handle: usize, bytes: &[u8]) -> Result<usize, u32> {
        self.win32.proc_pipe_write(os_handle, bytes)
    }

    fn signal_install(&mut self, mask: i32) -> Result<(), u32> {
        self.win32.signal_install(mask)
    }

    fn signal_poll(&mut self) -> i32 {
        self.win32.signal_poll()
    }

    fn signal_raise_self(&mut self, sig: i32) -> Result<(), u32> {
        self.win32.signal_raise_self(sig)
    }

    fn tty_is_tty(&mut self, stream_id: i32) -> Result<bool, u32> {
        self.win32.tty_is_tty(stream_id)
    }

    fn tty_size(&mut self, stream_id: i32) -> Result<i32, u32> {
        self.win32.tty_size(stream_id)
    }

    fn tty_set_raw(&mut self, enable: bool) -> Result<i32, u32> {
        self.win32.tty_set_raw(enable)
    }
}

// ---------------------------------------------------------------------------
// PLAN-1040: Linux x86-64 direct-kernel backend (raw syscalls, zero libc /
// zero std::io / zero errno TLS)
// ---------------------------------------------------------------------------

/// x86-64 Linux syscall numbers used by the x86-64 host backend and the
/// probe seam / x86-64 ELF codegen (`crates/native`). Keep these values
/// strictly x86-64; native arm64 host calls use `linux_sysno_aarch64`.
#[allow(dead_code)]
pub mod linux_sysno {
    pub const READ: isize = 0;
    pub const WRITE: isize = 1;
    pub const CLOSE: isize = 3;
    pub const FSTAT: isize = 5;
    pub const POLL: isize = 7;
    pub const LSEEK: isize = 8;
    pub const MMAP: isize = 9;
    pub const MUNMAP: isize = 11;
    pub const IOCTL: isize = 16;
    pub const PIPE: isize = 22;
    pub const DUP2: isize = 33;
    pub const NANOSLEEP: isize = 35;
    pub const SOCKET: isize = 41;
    pub const CONNECT: isize = 42;
    pub const ACCEPT: isize = 43;
    pub const SENDTO: isize = 44;
    pub const RECVFROM: isize = 45;
    pub const BIND: isize = 49;
    pub const LISTEN: isize = 50;
    pub const GETSOCKNAME: isize = 51;
    pub const SETSOCKOPT: isize = 54;
    pub const GETSOCKOPT: isize = 55;
    pub const CLONE: isize = 56;
    pub const FORK: isize = 57;
    pub const EXECVE: isize = 59;
    pub const EXIT: isize = 60;
    pub const WAIT4: isize = 61;
    pub const KILL: isize = 62;
    pub const FCNTL: isize = 72;
    pub const GETCWD: isize = 79;
    pub const CHDIR: isize = 80;
    pub const FSYNC: isize = 74;
    pub const CLOCK_GETTIME: isize = 228;
    pub const GETDENTS64: isize = 217;
    pub const MKDIRAT: isize = 258;
    pub const NEWFSTATAT: isize = 262;
    pub const UNLINKAT: isize = 263;
    pub const RENAMEAT: isize = 264;
    pub const LINKAT: isize = 265;
    pub const READLINKAT: isize = 267;
    pub const OPENAT: isize = 257;
    pub const ACCEPT4: isize = 288;
    pub const PIPE2: isize = 293;
    pub const GETRANDOM: isize = 318;
    pub const SETPGID: isize = 154;
    pub const EXIT_GROUP: isize = 231;
}

/// AArch64 (`asm-generic`) Linux syscall numbers used by the native arm64
/// host backend. Legacy x86-64 syscalls (`FORK`, `DUP2`, `POLL`, `PIPE`) do
/// not exist on arm64 and are served via `CLONE`, `DUP3`, `PPOLL`, `PIPE2`.
#[allow(dead_code)]
pub mod linux_sysno_aarch64 {
    pub const GETCWD: isize = 17;
    pub const DUP3: isize = 24;
    pub const FCNTL: isize = 25;
    pub const IOCTL: isize = 29;
    pub const MKDIRAT: isize = 34;
    pub const UNLINKAT: isize = 35;
    pub const LINKAT: isize = 37;
    pub const RENAMEAT: isize = 38;
    pub const CHDIR: isize = 49;
    pub const OPENAT: isize = 56;
    pub const CLOSE: isize = 57;
    pub const PIPE2: isize = 59;
    pub const GETDENTS64: isize = 61;
    pub const LSEEK: isize = 62;
    pub const READ: isize = 63;
    pub const WRITE: isize = 64;
    pub const PPOLL: isize = 73;
    pub const READLINKAT: isize = 78;
    pub const NEWFSTATAT: isize = 79;
    pub const FSTAT: isize = 80;
    pub const FSYNC: isize = 82;
    pub const EXIT: isize = 93;
    pub const EXIT_GROUP: isize = 94;
    pub const NANOSLEEP: isize = 101;
    pub const CLOCK_GETTIME: isize = 113;
    pub const KILL: isize = 129;
    pub const SETPGID: isize = 154;
    pub const SOCKET: isize = 198;
    pub const BIND: isize = 200;
    pub const LISTEN: isize = 201;
    pub const ACCEPT: isize = 202;
    pub const CONNECT: isize = 203;
    pub const GETSOCKNAME: isize = 204;
    pub const SENDTO: isize = 206;
    pub const RECVFROM: isize = 207;
    pub const SETSOCKOPT: isize = 208;
    pub const GETSOCKOPT: isize = 209;
    pub const MUNMAP: isize = 215;
    pub const CLONE: isize = 220;
    pub const EXECVE: isize = 221;
    pub const MMAP: isize = 222;
    pub const ACCEPT4: isize = 242;
    pub const WAIT4: isize = 260;
    pub const GETRANDOM: isize = 278;
}

/// x86-64 O_ flag constants used by the file path (target UAPI).
#[allow(dead_code)]
pub mod linux_oflags {
    pub const O_RDONLY: i32 = 0;
    pub const O_WRONLY: i32 = 1;
    pub const O_RDWR: i32 = 2;
    pub const O_CREAT: i32 = 0o100;
    pub const O_EXCL: i32 = 0o200;
    pub const O_TRUNC: i32 = 0o1000;
    pub const O_APPEND: i32 = 0o2000;
    pub const O_DIRECTORY: i32 = 0o200000;
    pub const O_PATH: i32 = 0o10000000;
    pub const O_CLOEXEC: i32 = 0o2000000;
}

/// AArch64 `O_` flag constants (differs from x86-64 on `O_DIRECTORY`).
#[allow(dead_code)]
pub mod linux_oflags_aarch64 {
    pub const O_RDONLY: i32 = 0;
    pub const O_WRONLY: i32 = 1;
    pub const O_RDWR: i32 = 2;
    pub const O_CREAT: i32 = 0o100;
    pub const O_EXCL: i32 = 0o200;
    pub const O_TRUNC: i32 = 0o1000;
    pub const O_APPEND: i32 = 0o2000;
    pub const O_DIRECTORY: i32 = 0o40000;
    pub const O_PATH: i32 = 0o10000000;
    pub const O_CLOEXEC: i32 = 0o2000000;
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux_sysno as linux_host_sysno;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
use linux_sysno_aarch64 as linux_host_sysno;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux_oflags as linux_host_oflags;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
use linux_oflags_aarch64 as linux_host_oflags;

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
mod linux_stat_layout {
    #[cfg(target_arch = "x86_64")]
    pub const STAT_BUF_LEN: usize = 144;
    #[cfg(target_arch = "x86_64")]
    pub const STAT_MODE_OFF: usize = 24;
    #[cfg(target_arch = "x86_64")]
    pub const STAT_SIZE_OFF: usize = 48;
    #[cfg(target_arch = "x86_64")]
    pub const STAT_MTIM_SEC_OFF: usize = 96;
    #[cfg(target_arch = "x86_64")]
    pub const STAT_MTIM_NSEC_OFF: usize = 104;

    #[cfg(target_arch = "aarch64")]
    pub const STAT_BUF_LEN: usize = 128;
    #[cfg(target_arch = "aarch64")]
    pub const STAT_MODE_OFF: usize = 16;
    #[cfg(target_arch = "aarch64")]
    pub const STAT_SIZE_OFF: usize = 48;
    #[cfg(target_arch = "aarch64")]
    pub const STAT_MTIM_SEC_OFF: usize = 88;
    #[cfg(target_arch = "aarch64")]
    pub const STAT_MTIM_NSEC_OFF: usize = 96;
}

/// x86-64 poll(2) constants.
pub const LINUX_POLLIN: i16 = 0x1;
pub const LINUX_POLLOUT: i16 = 0x4;
pub const LINUX_POLLHUP: i16 = 0x10;
pub const LINUX_POLLERR: i16 = 0x8;
/// FIONREAD (termios ioctl).
pub const LINUX_FIONREAD: isize = 0x541B;
/// Default file creation mode (matches the legacy Rust surface).
pub const LINUX_DEFAULT_MODE: i32 = 0o666;
/// siginfo_t field offsets on x86-64 (si_pid at 12, si_status at 16).
pub const LINUX_SI_PID_OFF: usize = 12;
pub const LINUX_SI_STATUS_OFF: usize = 16;

/// `PROT_READ | PROT_WRITE` for the anonymous private region source.
pub const LINUX_PROT_RW: isize = 0x3;
/// `MAP_PRIVATE | MAP_ANONYMOUS` (anonymous private RW mapping, fd=-1,
/// offset=0, never MAP_FIXED).
pub const LINUX_MAP_PRIVATE_ANON: isize = 0x22;
/// x86-64 raw-syscall error interval is `-4095..=-1` — only those return
/// values are errno, anything else (incl. high pointers) is a success
/// value carried bit-exact.
pub fn linux_is_errno(ret: isize) -> bool {
    (-4095..=-1).contains(&ret)
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
mod linux_asm {
    /// Raw syscall wrappers.
    /// - x86-64 kernel ABI: nr in rax, args rdi/rsi/rdx/r10/r8/r9; rcx/r11 clobbered.
    /// - aarch64 kernel ABI: nr in x8, args x0..x5, return in x0 (`svc #0`).
    /// Stable `core::arch::asm!` — no libc `syscall()`, no errno TLS, ever.
    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall1(nr: isize, a1: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall1(nr: isize, a1: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall2(nr: isize, a1: isize, a2: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1, in("rsi") a2,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall2(nr: isize, a1: isize, a2: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall3(nr: isize, a1: isize, a2: isize, a3: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1, in("rsi") a2, in("rdx") a3,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall3(nr: isize, a1: isize, a2: isize, a3: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2, in("x2") a3,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall4(nr: isize, a1: isize, a2: isize, a3: isize, a4: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1, in("rsi") a2, in("rdx") a3, in("r10") a4,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall4(nr: isize, a1: isize, a2: isize, a3: isize, a4: isize) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2, in("x2") a3, in("x3") a4,
            options(nostack)
        );
        ret
    }

    /// PLAN-973: the 5-arg form (clone/linkat/ppoll/sockopt families).
    #[cfg(target_arch = "x86_64")]
    #[allow(dead_code)]
    #[inline]
    pub unsafe fn syscall5(
        nr: isize,
        a1: isize,
        a2: isize,
        a3: isize,
        a4: isize,
        a5: isize,
    ) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1, in("rsi") a2, in("rdx") a3, in("r10") a4, in("r8") a5,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall5(
        nr: isize,
        a1: isize,
        a2: isize,
        a3: isize,
        a4: isize,
        a5: isize,
    ) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2, in("x2") a3, in("x3") a4, in("x4") a5,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall6(
        nr: isize,
        a1: isize,
        a2: isize,
        a3: isize,
        a4: isize,
        a5: isize,
        a6: isize,
    ) -> isize {
        let ret: isize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1, in("rsi") a2, in("rdx") a3,
            in("r10") a4, in("r8") a5, in("r9") a6,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall6(
        nr: isize,
        a1: isize,
        a2: isize,
        a3: isize,
        a4: isize,
        a5: isize,
        a6: isize,
    ) -> isize {
        let ret: isize;
        core::arch::asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2, in("x2") a3, in("x3") a4, in("x4") a5, in("x5") a6,
            options(nostack)
        );
        ret
    }

    #[inline]
    pub unsafe fn fork() -> isize {
        #[cfg(target_arch = "x86_64")]
        {
            syscall1(super::linux_sysno::FORK, 0)
        }
        #[cfg(target_arch = "aarch64")]
        {
            // SIGCHLD (17) with NULL child_stack mimics POSIX fork(2) on arm64.
            syscall5(super::linux_sysno_aarch64::CLONE, 17, 0, 0, 0, 0)
        }
    }

    #[inline]
    pub unsafe fn dup2(oldfd: isize, newfd: isize) -> isize {
        #[cfg(target_arch = "x86_64")]
        {
            syscall2(super::linux_sysno::DUP2, oldfd, newfd)
        }
        #[cfg(target_arch = "aarch64")]
        {
            // dup3(fd, fd, 0) fails with -EINVAL, whereas dup2(fd, fd) returns fd.
            if oldfd == newfd {
                return newfd;
            }
            syscall3(super::linux_sysno_aarch64::DUP3, oldfd, newfd, 0)
        }
    }

    #[inline]
    pub unsafe fn poll(fds: *mut super::LinuxPollFd, nfds: usize, timeout_ms: i32) -> isize {
        #[cfg(target_arch = "x86_64")]
        {
            syscall3(
                super::linux_sysno::POLL,
                fds as isize,
                nfds as isize,
                timeout_ms as isize,
            )
        }
        #[cfg(target_arch = "aarch64")]
        {
            let ts = if timeout_ms < 0 {
                [0i64; 2]
            } else {
                [
                    (timeout_ms / 1000) as i64,
                    ((timeout_ms % 1000) as i64) * 1_000_000,
                ]
            };
            let tmo_ptr = if timeout_ms < 0 {
                0isize
            } else {
                ts.as_ptr() as isize
            };
            syscall5(
                super::linux_sysno_aarch64::PPOLL,
                fds as isize,
                nfds as isize,
                tmo_ptr,
                0,
                8, // sizeof(sigset_t) in kernel ABI on 64-bit Linux
            )
        }
    }
}

/// PLAN-1040: one raw `write` syscall (the runner's console host uses the
/// same primitive surface as the platform backend — no libc stdio). Only
/// compiled on Linux; returns the raw kernel value (count or -errno).
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
pub fn linux_raw_write(fd: i32, buf: usize, len: usize) -> isize {
    unsafe { linux_asm::syscall3(linux_host_sysno::WRITE, fd as isize, buf as isize, len as isize) }
}

#[cfg(all(target_os = "linux", not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
pub fn linux_raw_write(_fd: i32, _buf: usize, _len: usize) -> isize {
    -38 // -ENOSYS
}

/// Discover the page size from THIS process's auxv (`AT_PAGESZ`, key 6)
/// using only raw syscalls: openat("/proc/self/auxv") + bounded read loop
/// + close. No `std::fs`, no libc `sysconf`, no cross-arch hardcode. A
/// process whose /proc is missing gets `None` — the ledger then rejects
/// mem ops fail-closed instead of guessing.
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn linux_auxv_page_size() -> Option<u32> {
    use std::sync::OnceLock;
    static PAGE: OnceLock<Option<u32>> = OnceLock::new();
    *PAGE.get_or_init(|| {
        const AT_PAGESZ: isize = 6;
        const AUXV_PAIRS: usize = 64; // auxv is a few dozen pairs; bound the loop
        const AT_NULL: isize = 0;
        let path = b"/proc/self/auxv\0";
        let fd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                path.as_ptr() as isize,
                0, // O_RDONLY
                0,
            )
        };
        if linux_is_errno(fd) {
            return None;
        }
        let mut buf = [0u8; 16 * AUXV_PAIRS];
        let mut filled = 0usize;
        while filled < buf.len() {
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    fd,
                    buf.as_mut_ptr().add(filled) as isize,
                    (buf.len() - filled) as isize,
                )
            };
            if linux_is_errno(n) {
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return None;
            }
            if n == 0 {
                break;
            }
            filled += n as usize;
        }
        unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
        for pair in buf[..filled].chunks_exact(16) {
            let key = isize::from_ne_bytes(pair[0..8].try_into().ok()?);
            let val = isize::from_ne_bytes(pair[8..16].try_into().ok()?);
            if key == AT_NULL {
                break;
            }
            if key == AT_PAGESZ {
                return u32::try_from(val)
                    .ok()
                    .filter(|p| *p > 0 && p.is_power_of_two());
            }
        }
        None
    })
}

#[derive(Debug, Clone)]
pub struct LinuxDirCursor {
    pub buf: [u8; 4096],
    pub len: usize,
    pub pos: usize,
    pub eof: bool,
}

impl Default for LinuxDirCursor {
    fn default() -> Self {
        Self {
            buf: [0u8; 4096],
            len: 0,
            pos: 0,
            eof: false,
        }
    }
}

/// PLAN-1040: the Linux leg of `PlatformIoBackend` — direct kernel entry
/// points only (write/mmap/munmap/openat/close via raw syscall), page
/// size from this process's auxv. `std_handle` returns the fixed Linux
/// std fds (0/1/2) — no query call exists or is needed.
#[derive(Debug, Default)]
pub struct LinuxPlatformIo {
    pub dispatches: DispatchCounters,
    /// PLAN-973: wait4 reaps the child, so the raw wait status is cached
    /// here for the follow-up `child_exit_code` query.
    pub last_wait_status: i32,
    /// Buffered getdents64 cursors keyed by directory fd for `dir_next_w16`.
    pub dir_cursors: std::collections::HashMap<usize, LinuxDirCursor>,
    /// Process-scoped env overrides (`Some(v)` = set, `None` = removed).
    pub env_overrides: std::collections::BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    /// Reaped child statuses keyed by pid so wait_child after pipe_read stays idempotent.
    pub reaped_pids: std::collections::HashMap<usize, i32>,
}

impl LinuxPlatformIo {
    /// True when this process can actually serve the Linux backend (raw
    /// syscalls + auxv page size). Hosts use it to fail closed.
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    pub fn available() -> bool {
        linux_auxv_page_size().is_some()
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    pub fn available() -> bool {
        false
    }
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
impl LinuxPlatformIo {
    fn map_open_flags(flags: i32) -> i32 {
        use linux_host_oflags as o;
        let mut native = if flags & OPEN_WRITE != 0 || flags & OPEN_APPEND != 0 {
            if flags & OPEN_READ != 0 {
                o::O_RDWR
            } else {
                o::O_WRONLY
            }
        } else {
            o::O_RDONLY
        };
        if flags & OPEN_CREATE != 0 {
            native |= o::O_CREAT;
        }
        if flags & OPEN_TRUNCATE != 0 {
            native |= o::O_TRUNC;
        }
        if flags & OPEN_EXCLUSIVE != 0 {
            native |= o::O_EXCL;
        }
        if flags & OPEN_APPEND != 0 {
            native |= o::O_APPEND;
        }
        native | o::O_CLOEXEC
    }

    fn path_z(path: &[u8]) -> Result<[u8; MAX_PROBE_PATH_BYTES + 1], u32> {
        if path.len() + 1 > MAX_PROBE_PATH_BYTES + 1 {
            return Err(36); // ENAMETOOLONG
        }
        let mut buf = [0u8; MAX_PROBE_PATH_BYTES + 1];
        buf[..path.len()].copy_from_slice(path);
        Ok(buf)
    }

    /// Read the kernel `struct stat` fields via `fstat` into a stack
    /// buffer; returns (size, mtime_ms) using arch-specific offsets.
    fn fstat_fields(os_handle: usize) -> Result<(u64, i64), u32> {
        let mut st = [0u8; linux_stat_layout::STAT_BUF_LEN];
        let ret = unsafe {
            linux_asm::syscall2(
                linux_host_sysno::FSTAT,
                os_handle as isize,
                st.as_mut_ptr() as isize,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        let size = u64::from_le_bytes(
            st[linux_stat_layout::STAT_SIZE_OFF..linux_stat_layout::STAT_SIZE_OFF + 8]
                .try_into()
                .unwrap(),
        );
        let sec = i64::from_le_bytes(
            st[linux_stat_layout::STAT_MTIM_SEC_OFF..linux_stat_layout::STAT_MTIM_SEC_OFF + 8]
                .try_into()
                .unwrap(),
        );
        let nsec = i64::from_le_bytes(
            st[linux_stat_layout::STAT_MTIM_NSEC_OFF..linux_stat_layout::STAT_MTIM_NSEC_OFF + 8]
                .try_into()
                .unwrap(),
        );
        Ok((size, sec.saturating_mul(1000) + nsec / 1_000_000))
    }

    /// Attribute bits via O_PATH open + fstat (no path content is touched).
    fn attrs_by_open(path: &[u8]) -> Result<i32, u32> {
        let buf = Self::path_z(path)?;
        let fd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                (linux_host_oflags::O_PATH | linux_host_oflags::O_CLOEXEC) as isize,
                0,
            )
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let mut st = [0u8; linux_stat_layout::STAT_BUF_LEN];
        let ret = unsafe {
            linux_asm::syscall2(linux_host_sysno::FSTAT, fd, st.as_mut_ptr() as isize)
        };
        unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
        if linux_is_errno(ret) || ret != 0 {
            return Err(5);
        }
        let mode = u32::from_le_bytes(
            st[linux_stat_layout::STAT_MODE_OFF..linux_stat_layout::STAT_MODE_OFF + 4]
                .try_into()
                .unwrap(),
        );
        let mut bits = 0;
        if mode & 0o170000 == 0o040000 {
            bits |= 1; // S_IFDIR
        }
        if mode & 0o222 == 0 {
            bits |= 2; // write bits clear = read-only
        }
        if mode & 0o170000 == 0o120000 {
            bits |= 4; // S_IFLNK
        }
        Ok(bits)
    }

    fn clock_ms(clk_id: isize) -> Result<i64, u32> {
        // clock_gettime(clk, &timespec{tv_sec i64, tv_nsec i64})
        let mut ts = [0i64; 2];
        let ret = unsafe {
            linux_asm::syscall2(
                linux_host_sysno::CLOCK_GETTIME,
                clk_id,
                ts.as_mut_ptr() as isize,
            )
        };
        if linux_is_errno(ret) || ret != 0 {
            return Err(22);
        }
        Ok(ts[0].saturating_mul(1000) + ts[1] / 1_000_000)
    }

    fn read_proc_environ_raw(&self) -> Result<Vec<u8>, u32> {
        let path = b"/proc/self/environ\0";
        let fd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                path.as_ptr() as isize,
                linux_host_oflags::O_RDONLY as isize,
                0,
            )
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    fd,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                )
            };
            if linux_is_errno(n) {
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return Err((-n) as u32);
            }
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n as usize]);
        }
        unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
        Ok(raw)
    }

    fn resolve_exec_path(prog: &[u8], env_entries: &[Vec<u8>]) -> Result<Vec<u8>, u32> {
        if prog.is_empty() || prog.contains(&0) {
            return Err(22);
        }
        let is_exec_file = |cand_z: &[u8]| -> bool {
            let fd = unsafe {
                linux_asm::syscall4(
                    linux_host_sysno::OPENAT,
                    PROBE_AT_FDCWD as isize,
                    cand_z.as_ptr() as isize,
                    (linux_host_oflags::O_PATH | linux_host_oflags::O_CLOEXEC) as isize,
                    0,
                )
            };
            if linux_is_errno(fd) {
                return false;
            }
            let mut st = [0u8; linux_stat_layout::STAT_BUF_LEN];
            let ret = unsafe {
                linux_asm::syscall2(linux_host_sysno::FSTAT, fd, st.as_mut_ptr() as isize)
            };
            unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
            if linux_is_errno(ret) || ret != 0 {
                return false;
            }
            let mode = u32::from_le_bytes(
                st[linux_stat_layout::STAT_MODE_OFF..linux_stat_layout::STAT_MODE_OFF + 4]
                    .try_into()
                    .unwrap(),
            );
            (mode & 0o170000) == 0o100000 && (mode & 0o111) != 0
        };
        if prog.contains(&b'/') {
            let mut z = Vec::with_capacity(prog.len() + 1);
            z.extend_from_slice(prog);
            z.push(0);
            return Ok(z);
        }
        let path_val = env_entries
            .iter()
            .find_map(|e| e.strip_prefix(b"PATH="))
            .map(|s| s.strip_suffix(b"\0").unwrap_or(s))
            .unwrap_or(b"/bin:/usr/bin");
        for dir in path_val.split(|b| *b == b':') {
            let mut cand = Vec::with_capacity(dir.len() + 1 + prog.len() + 1);
            if dir.is_empty() {
                cand.push(b'.');
            } else {
                cand.extend_from_slice(dir);
            }
            if cand.last() != Some(&b'/') {
                cand.push(b'/');
            }
            cand.extend_from_slice(prog);
            cand.push(0);
            if is_exec_file(&cand) {
                return Ok(cand);
            }
        }
        Err(2) // ENOENT
    }

    fn proc_spawn_inner(
        &mut self,
        argv_blob: &[u8],
        dir: Option<&[u8]>,
        capture: bool,
    ) -> Result<ProcSpawn, u32> {
        self.dispatches.sys += 1;
        let mut args_z: Vec<Vec<u8>> = Vec::new();
        for part in argv_blob.split(|b| *b == 0) {
            if part.is_empty() {
                continue;
            }
            let mut v = Vec::with_capacity(part.len() + 1);
            v.extend_from_slice(part);
            v.push(0);
            args_z.push(v);
        }
        if args_z.is_empty() {
            return Err(22);
        }
        let dir_z = match dir {
            Some(d) => {
                if d.is_empty() || d.contains(&0) {
                    return Err(22);
                }
                let mut v = Vec::with_capacity(d.len() + 1);
                v.extend_from_slice(d);
                v.push(0);
                Some(v)
            }
            None => None,
        };
        let mut merged_env = std::collections::BTreeMap::<Vec<u8>, Vec<u8>>::new();
        if let Ok(raw) = self.read_proc_environ_raw() {
            for entry in raw.split(|b| *b == 0) {
                if let Some(eq) = entry.iter().position(|b| *b == b'=') {
                    merged_env.insert(entry[..eq].to_vec(), entry[eq + 1..].to_vec());
                }
            }
        }
        for (k, v_opt) in &self.env_overrides {
            match v_opt {
                Some(v) => {
                    merged_env.insert(k.clone(), v.clone());
                }
                None => {
                    merged_env.remove(k);
                }
            }
        }
        let mut env_z: Vec<Vec<u8>> = Vec::with_capacity(merged_env.len());
        for (k, v) in merged_env {
            let mut kv = Vec::with_capacity(k.len() + 1 + v.len() + 1);
            kv.extend_from_slice(&k);
            kv.push(b'=');
            kv.extend_from_slice(&v);
            kv.push(0);
            env_z.push(kv);
        }
        let prog_slice = &args_z[0][..args_z[0].len() - 1];
        let prog_z = Self::resolve_exec_path(prog_slice, &env_z)?;
        let mut argv_ptrs: Vec<*const u8> = args_z.iter().map(|a| a.as_ptr()).collect();
        argv_ptrs.push(core::ptr::null());
        let mut envp_ptrs: Vec<*const u8> = env_z.iter().map(|e| e.as_ptr()).collect();
        envp_ptrs.push(core::ptr::null());

        let mut out_pipe = [-1i32; 2];
        let mut err_pipe = [-1i32; 2];
        if capture {
            let r1 = unsafe {
                linux_asm::syscall2(
                    linux_host_sysno::PIPE2,
                    out_pipe.as_mut_ptr() as isize,
                    linux_host_oflags::O_CLOEXEC as isize,
                )
            };
            if linux_is_errno(r1) {
                return Err((-r1) as u32);
            }
            let r2 = unsafe {
                linux_asm::syscall2(
                    linux_host_sysno::PIPE2,
                    err_pipe.as_mut_ptr() as isize,
                    linux_host_oflags::O_CLOEXEC as isize,
                )
            };
            if linux_is_errno(r2) {
                unsafe {
                    linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[0] as isize);
                    linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[1] as isize);
                }
                return Err((-r2) as u32);
            }
        }
        let pid = unsafe { linux_asm::fork() };
        if linux_is_errno(pid) {
            if capture {
                unsafe {
                    linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[0] as isize);
                    linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[1] as isize);
                    linux_asm::syscall1(linux_host_sysno::CLOSE, err_pipe[0] as isize);
                    linux_asm::syscall1(linux_host_sysno::CLOSE, err_pipe[1] as isize);
                }
            }
            return Err((-pid) as u32);
        }
        if pid == 0 {
            unsafe {
                let _ = linux_asm::syscall2(linux_host_sysno::SETPGID, 0, 0);
                if capture {
                    let _ = linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[0] as isize);
                    let _ = linux_asm::syscall1(linux_host_sysno::CLOSE, err_pipe[0] as isize);
                    let _ = linux_asm::dup2(out_pipe[1] as isize, 1);
                    let _ = linux_asm::dup2(err_pipe[1] as isize, 2);
                    if out_pipe[1] > 2 {
                        let _ = linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[1] as isize);
                    }
                    if err_pipe[1] > 2 {
                        let _ = linux_asm::syscall1(linux_host_sysno::CLOSE, err_pipe[1] as isize);
                    }
                } else {
                    let devnull = b"/dev/null\0";
                    let dn = linux_asm::syscall4(
                        linux_host_sysno::OPENAT,
                        PROBE_AT_FDCWD as isize,
                        devnull.as_ptr() as isize,
                        linux_host_oflags::O_RDWR as isize,
                        0,
                    );
                    if dn >= 0 {
                        let _ = linux_asm::dup2(dn, 1);
                        let _ = linux_asm::dup2(dn, 2);
                        if dn > 2 {
                            let _ = linux_asm::syscall1(linux_host_sysno::CLOSE, dn);
                        }
                    }
                }
                if let Some(ref dz) = dir_z {
                    let cr = linux_asm::syscall1(linux_host_sysno::CHDIR, dz.as_ptr() as isize);
                    if linux_is_errno(cr) {
                        linux_asm::syscall1(linux_host_sysno::EXIT_GROUP, 126);
                    }
                }
                linux_asm::syscall3(
                    linux_host_sysno::EXECVE,
                    prog_z.as_ptr() as isize,
                    argv_ptrs.as_ptr() as isize,
                    envp_ptrs.as_ptr() as isize,
                );
                linux_asm::syscall1(linux_host_sysno::EXIT_GROUP, 127);
            }
            unreachable!();
        }
        let (out_r, err_r) = if capture {
            unsafe {
                linux_asm::syscall1(linux_host_sysno::CLOSE, out_pipe[1] as isize);
                linux_asm::syscall1(linux_host_sysno::CLOSE, err_pipe[1] as isize);
            }
            (out_pipe[0] as usize, err_pipe[0] as usize)
        } else {
            (0, 0)
        };
        Ok(ProcSpawn {
            process: pid as usize,
            job: pid as usize,
            out_read: out_r,
            err_read: err_r,
            in_write: 0,
        })
    }
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
#[repr(C)]
#[derive(Clone, Copy)]
struct LinuxPollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

impl PlatformIoBackend for LinuxPlatformIo {
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn std_handle(&mut self, stream: StreamKind) -> Result<usize, u32> {
        self.dispatches.std_handle += 1;
        Ok(match stream {
            StreamKind::Stdin => 0,
            StreamKind::Stdout => 1,
            StreamKind::Stderr => 2,
        })
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn std_handle(&mut self, _stream: StreamKind) -> Result<usize, u32> {
        self.dispatches.std_handle += 1;
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn write_some(
        &mut self,
        _stream: StreamKind,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(125); // ECANCELED
        }
        self.dispatches.write_some += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        // Bounded EINTR retry: the raw write made no progress when it
        // returns -EINTR, so restarting the same call is lossless; every
        // retry re-checks cancellation so the loop cannot spin unbounded.
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125); // ECANCELED
            }
            let ret = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::WRITE,
                    os_handle as isize,
                    bytes.as_ptr() as isize,
                    bytes.len() as isize,
                )
            };
            if ret >= 0 {
                return Ok(ret as usize);
            }
            if linux_is_errno(ret) {
                let errno = (-ret) as u32;
                if errno == 4 {
                    continue; // EINTR with zero progress — retry
                }
                return Err(errno);
            }
            return Err(linux_non_errno_fault(ret));
        }
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn write_some(
        &mut self,
        _stream: StreamKind,
        _os_handle: usize,
        _bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.write_some += 1;
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn system_info(&mut self) -> (u32, u32) {
        self.dispatches.system_info += 1;
        match linux_auxv_page_size() {
            Some(page) => (page, page), // mmap granularity == page size on Linux
            None => (0, 0),
        }
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn system_info(&mut self) -> (u32, u32) {
        self.dispatches.system_info += 1;
        (0, 0)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn virtual_alloc(&mut self, commit_bytes: usize) -> Result<*mut u8, u32> {
        self.dispatches.virtual_alloc += 1;
        let ret = unsafe {
            linux_asm::syscall6(
                linux_host_sysno::MMAP,
                0, // addr: kernel chooses (never MAP_FIXED)
                commit_bytes as isize,
                LINUX_PROT_RW,
                LINUX_MAP_PRIVATE_ANON,
                -1,
                0,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(ret as usize as *mut u8)
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn virtual_alloc(&mut self, _commit_bytes: usize) -> Result<*mut u8, u32> {
        self.dispatches.virtual_alloc += 1;
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn virtual_free(&mut self, base: *mut u8, mapped_len: usize) -> Result<(), u32> {
        self.dispatches.virtual_free += 1;
        let ret = unsafe {
            linux_asm::syscall2(linux_host_sysno::MUNMAP, base as isize, mapped_len as isize)
        };
        if ret == 0 {
            return Ok(());
        }
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Err(linux_non_errno_fault(ret))
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn virtual_free(&mut self, _base: *mut u8, _mapped_len: usize) -> Result<(), u32> {
        self.dispatches.virtual_free += 1;
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn probe_openat(&mut self, dirfd: i32, path: &[u8], flags: i32, mode: i32) -> Result<i32, u32> {
        if path.len() + 1 > MAX_PROBE_PATH_BYTES + 1 {
            return Err(36); // ENAMETOOLONG
        }
        // NUL-terminate on the OS boundary only (fixed kernel-side buffer).
        let mut buf = [0u8; MAX_PROBE_PATH_BYTES + 1];
        buf[..path.len()].copy_from_slice(path);
        let ret = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                dirfd as isize,
                buf.as_ptr() as isize,
                (flags | linux_host_oflags::O_CLOEXEC) as isize,
                mode as isize,
            )
        };
        // Raw syscall result crosses in Ok(): positive fd, or the raw
        // NEGATIVE errno (the probe seam's contract — classification is
        // the guest's oracle, not a host ERR_* code).
        Ok(ret as i32)
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn probe_openat(
        &mut self,
        _dirfd: i32,
        _path: &[u8],
        _flags: i32,
        _mode: i32,
    ) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn probe_write_fd(&mut self, fd: i32, bytes: &[u8]) -> Result<i32, u32> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::WRITE,
                fd as isize,
                bytes.as_ptr() as isize,
                bytes.len() as isize,
            )
        };
        Ok(ret as i32)
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn probe_write_fd(&mut self, _fd: i32, _bytes: &[u8]) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn probe_close(&mut self, fd: i32) -> Result<i32, u32> {
        let ret = unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd as isize) };
        Ok(ret as i32)
    }

    #[cfg(not(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn probe_close(&mut self, _fd: i32) -> Result<i32, u32> {
        Err(PROBE_UNSUPPORTED)
    }

    // PLAN-1041: Linux std streams are always byte sinks (the kernel does
    // not interpret UTF-8 for the terminal); there is no Windows
    // text-console write here — the common algorithm never selects it.
    fn console_kind(&mut self, _os_handle: usize) -> Result<i32, u32> {
        self.dispatches.console_kind += 1;
        Ok(CONSOLE_KIND_BYTE_SINK)
    }

    fn console_write16(
        &mut self,
        _stream: StreamKind,
        _os_handle: usize,
        _units: &[u16],
        _cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.console_write16 += 1;
        Err(CONSOLE_WRITE16_UNSUPPORTED)
    }

    // ---- PLAN-973: Linux raw-syscall system-resource surface ---------------
    // Compiled only on Linux targets; per the 2026-11-15 Linux ruling these
    // arms are CODE-ONLY from Windows development (deferred-required /
    // NOT_RUN, owner = PLAN-1063) — they never silently stand in for the
    // Win32 arms on a Windows host.

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_open_bytes(&mut self, path: &[u8], flags: i32) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let ret = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                Self::map_open_flags(flags) as isize,
                if flags & OPEN_CREATE != 0 {
                    LINUX_DEFAULT_MODE as isize
                } else {
                    0
                },
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(ret as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_read_some(
        &mut self,
        os_handle: usize,
        buf: &mut [u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(125); // ECANCELED
        }
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let ret = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    os_handle as isize,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                )
            };
            if ret >= 0 {
                return Ok(ret as usize);
            }
            if linux_is_errno(ret) {
                let errno = (-ret) as u32;
                if errno == 4 {
                    continue; // EINTR with zero progress
                }
                return Err(errno);
            }
            return Err(linux_non_errno_fault(ret));
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_write_some(
        &mut self,
        os_handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        if CancelCheck::poll(cancel) {
            return Err(125);
        }
        self.dispatches.sys += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        loop {
            let ret = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::WRITE,
                    os_handle as isize,
                    bytes.as_ptr() as isize,
                    bytes.len() as isize,
                )
            };
            if ret >= 0 {
                return Ok(ret as usize);
            }
            if linux_is_errno(ret) {
                let errno = (-ret) as u32;
                if errno == 4 {
                    continue; // EINTR with zero progress
                }
                return Err(errno);
            }
            return Err(linux_non_errno_fault(ret));
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_seek(&mut self, os_handle: usize, origin: i32, offset: i64) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let whence = match origin {
            0 => 0, // SEEK_SET
            1 => 1, // SEEK_CUR
            2 => 2, // SEEK_END
            _ => return Err(22),
        };
        let ret = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::LSEEK,
                os_handle as isize,
                offset as isize,
                whence as isize,
                0,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(ret as i64)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_tell(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        let ret =
            unsafe { linux_asm::syscall4(linux_host_sysno::LSEEK, os_handle as isize, 0, 1, 0) };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(ret as i64)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_size(&mut self, os_handle: usize) -> Result<u64, u32> {
        self.dispatches.sys += 1;
        Self::fstat_fields(os_handle).map(|(s, _)| s)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_mtime_ms(&mut self, os_handle: usize) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        Self::fstat_fields(os_handle).map(|(_, m)| m)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_flush(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ret = unsafe { linux_asm::syscall1(linux_host_sysno::FSYNC, os_handle as isize) };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let ret = unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, os_handle as isize) };
        if linux_is_errno(ret) {
            // A failed close never retries (the fd may already be gone).
            return Err((-ret) as u32);
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn path_attrs_bytes(&mut self, path: &[u8]) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        Self::attrs_by_open(path)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_delete_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::UNLINKAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                0,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_create_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::MKDIRAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                0o777,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_delete_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        // AT_REMOVEDIR = 0x200
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::UNLINKAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                0x200,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_replace_bytes(&mut self, src: &[u8], dst: &[u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let s = Self::path_z(src)?;
        let d = Self::path_z(dst)?;
        let ret = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::RENAMEAT,
                PROBE_AT_FDCWD as isize,
                s.as_ptr() as isize,
                PROBE_AT_FDCWD as isize,
                d.as_ptr() as isize,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    /// Linux canonicalize: NAMED-DEFERRED (PLAN-1063). The no-libc
    /// realpath is a component walk with O_PATH opens + readlinkat on
    /// /proc/self/fd — its absolute-symlink restart and .. interactions
    /// need on-target compile+validation (the arm is cfg(linux), so a
    /// Windows dev host cannot even compile-check it). v1 canonicalizes
    /// syntactically: normalize separators and . / .. against the cwd
    /// WITHOUT symlink resolution, and says so via the plan's handover
    /// table; 1063 delivers the resolved walk and its fixtures.
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn canonical_bytes(&mut self, path: &[u8], out: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let fd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                (linux_host_oflags::O_PATH | linux_host_oflags::O_CLOEXEC) as isize,
                0,
            )
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let proc_fd = format!("/proc/self/fd/{}\0", fd);
        let n = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::READLINKAT,
                PROBE_AT_FDCWD as isize,
                proc_fd.as_ptr() as isize,
                out.as_mut_ptr() as isize,
                out.len() as isize,
            )
        };
        unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
        if linux_is_errno(n) {
            return Err((-n) as u32);
        }
        if n <= 0 {
            return Err(2);
        }
        Ok(n as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_open_bytes(&mut self, path: &[u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let ret = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                buf.as_ptr() as isize,
                (linux_host_oflags::O_RDONLY
                    | linux_host_oflags::O_DIRECTORY
                    | linux_host_oflags::O_CLOEXEC) as isize,
                0,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(ret as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_fill_bytes(&mut self, os_handle: usize, buf: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        loop {
            let ret = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::GETDENTS64,
                    os_handle as isize,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                )
            };
            if ret >= 0 {
                return Ok(ret as usize);
            }
            if linux_is_errno(ret) {
                let errno = (-ret) as u32;
                if errno == 4 {
                    continue;
                }
                return Err(errno);
            }
            return Err(linux_non_errno_fault(ret));
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_next_w16(&mut self, os_handle: usize, out: &mut [u16]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let cur = self.dir_cursors.entry(os_handle).or_default();
        loop {
            if cur.pos + 19 > cur.len {
                if cur.eof {
                    return Ok(0);
                }
                let ret = loop {
                    let r = unsafe {
                        linux_asm::syscall3(
                            linux_host_sysno::GETDENTS64,
                            os_handle as isize,
                            cur.buf.as_mut_ptr() as isize,
                            cur.buf.len() as isize,
                        )
                    };
                    if r >= 0 {
                        break r;
                    }
                    if linux_is_errno(r) {
                        let errno = (-r) as u32;
                        if errno == 4 {
                            continue;
                        }
                        return Err(errno);
                    }
                    return Err(linux_non_errno_fault(r));
                };
                if ret == 0 {
                    cur.eof = true;
                    return Ok(0);
                }
                cur.len = ret as usize;
                cur.pos = 0;
            }
            let pos = cur.pos;
            if pos + 19 > cur.len {
                cur.pos = cur.len;
                continue;
            }
            let reclen = u16::from_le_bytes([cur.buf[pos + 16], cur.buf[pos + 17]]) as usize;
            if reclen < 19 || pos + reclen > cur.len {
                cur.pos = cur.len;
                continue;
            }
            let start = pos + 19;
            let stop = pos + reclen;
            let mut end = start;
            while end < stop && cur.buf[end] != 0 {
                end += 1;
            }
            cur.pos = stop;
            let name_bytes = &cur.buf[start..end];
            if name_bytes.is_empty() || name_bytes == b"." || name_bytes == b".." {
                continue;
            }
            let s = core::str::from_utf8(name_bytes).map_err(|_| 84u32)?; // EILSEQ
            let mut written = 0usize;
            for u in s.encode_utf16() {
                if written >= out.len() {
                    return Err(36);
                }
                out[written] = u;
                written += 1;
            }
            return Ok(written);
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn dir_close(&mut self, os_handle: usize) -> Result<(), u32> {
        self.dir_cursors.remove(&os_handle);
        self.file_close(os_handle)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn env_set_w16(&mut self, name: &[u16], value: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let k = String::from_utf16(name).map_err(|_| 22u32)?.into_bytes();
        let v = String::from_utf16(value).map_err(|_| 22u32)?.into_bytes();
        if k.is_empty() || k.contains(&0) || k.contains(&b'=') || v.contains(&0) {
            return Err(22);
        }
        self.env_overrides.insert(k, Some(v));
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn env_remove_w16(&mut self, name: &[u16]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let k = String::from_utf16(name).map_err(|_| 22u32)?.into_bytes();
        if k.is_empty() || k.contains(&0) || k.contains(&b'=') {
            return Err(22);
        }
        self.env_overrides.insert(k, None);
        Ok(())
    }

    /// /proc/self/environ snapshot (NUL-separated `KEY=VALUE` bytes) merged
    /// with process-scoped `env_overrides`.
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn env_get_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let raw = self.read_proc_environ_raw()?;
        if self.env_overrides.is_empty() {
            let n = raw.len().min(out.len());
            out[..n].copy_from_slice(&raw[..n]);
            return Ok(n);
        }
        let mut merged = std::collections::BTreeMap::<Vec<u8>, Vec<u8>>::new();
        for entry in raw.split(|b| *b == 0) {
            if entry.is_empty() {
                continue;
            }
            if let Some(eq) = entry.iter().position(|b| *b == b'=') {
                merged.insert(entry[..eq].to_vec(), entry[eq + 1..].to_vec());
            }
        }
        for (k, v_opt) in &self.env_overrides {
            match v_opt {
                Some(v) => {
                    merged.insert(k.clone(), v.clone());
                }
                None => {
                    merged.remove(k);
                }
            }
        }
        let mut pos = 0usize;
        for (k, v) in merged {
            let need = k.len() + 1 + v.len() + 1;
            if pos + need > out.len() {
                break;
            }
            out[pos..pos + k.len()].copy_from_slice(&k);
            pos += k.len();
            out[pos] = b'=';
            pos += 1;
            out[pos..pos + v.len()].copy_from_slice(&v);
            pos += v.len();
            out[pos] = 0;
            pos += 1;
        }
        Ok(pos)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn clock_unix_ms(&mut self) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        Self::clock_ms(0) // CLOCK_REALTIME
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn clock_mono_ms(&mut self) -> Result<i64, u32> {
        self.dispatches.sys += 1;
        Self::clock_ms(1) // CLOCK_MONOTONIC
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn sleep_ms(&mut self, ms: u32, cancel: &CancelFlag) -> Result<(), u32> {
        self.dispatches.sys += 1;
        const SLICE_MS: u32 = 50;
        let mut remaining = ms;
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125);
            }
            if remaining == 0 {
                return Ok(());
            }
            let slice = remaining.min(SLICE_MS);
            // nanosleep(&{sec, nsec}, NULL) — EINTR keeps partial progress
            let mut ts = [(slice / 1000) as i64, ((slice % 1000) as i64) * 1_000_000];
            unsafe {
                linux_asm::syscall2(linux_host_sysno::NANOSLEEP, ts.as_mut_ptr() as isize, 0)
            };
            remaining -= slice;
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn rand_fill(&mut self, buf: &mut [u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(());
        }
        let mut filled = 0usize;
        while filled < buf.len() {
            let n = unsafe {
                linux_asm::syscall4(
                    linux_host_sysno::GETRANDOM,
                    buf.as_mut_ptr().add(filled) as isize,
                    (buf.len() - filled) as isize,
                    0,
                    0,
                )
            };
            if linux_is_errno(n) {
                let errno = (-n) as u32;
                if errno == 4 {
                    continue; // EINTR
                }
                return Err(errno);
            }
            filled += n as usize;
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_publish_w16(&mut self, src: &[u16], dst: &[u16], mode: u32) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let s = String::from_utf16(src).map_err(|_| 22u32)?;
        let d = String::from_utf16(dst).map_err(|_| 22u32)?;
        let sz = Self::path_z(s.as_bytes())?;
        let dz = Self::path_z(d.as_bytes())?;
        if mode == 0 {
            let ret = unsafe {
                linux_asm::syscall4(
                    linux_host_sysno::RENAMEAT,
                    PROBE_AT_FDCWD as isize,
                    sz.as_ptr() as isize,
                    PROBE_AT_FDCWD as isize,
                    dz.as_ptr() as isize,
                )
            };
            if linux_is_errno(ret) {
                return Err((-ret) as u32);
            }
            return Ok(());
        }
        let ret = unsafe {
            linux_asm::syscall5(
                linux_host_sysno::LINKAT,
                PROBE_AT_FDCWD as isize,
                sz.as_ptr() as isize,
                PROBE_AT_FDCWD as isize,
                dz.as_ptr() as isize,
                0,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        let uret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::UNLINKAT,
                PROBE_AT_FDCWD as isize,
                sz.as_ptr() as isize,
                0,
            )
        };
        if linux_is_errno(uret) {
            return Err((-uret) as u32);
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_read_some_deadline(
        &mut self,
        os_handle: usize,
        buf: &mut [u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125);
            }
            let now = Self::clock_ms(1)?;
            if now >= deadline_ms {
                return Err(u32::MAX - 1);
            }
            let slice_ms = (deadline_ms - now).min(50) as i32;
            let mut pfd = LinuxPollFd {
                fd: os_handle as i32,
                events: LINUX_POLLIN,
                revents: 0,
            };
            let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, slice_ms) };
            if linux_is_errno(pret) {
                let errno = (-pret) as u32;
                if errno == 4 {
                    continue;
                }
                return Err(errno);
            }
            if pret == 0 {
                continue;
            }
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    os_handle as isize,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                )
            };
            if linux_is_errno(n) {
                let errno = (-n) as u32;
                if errno == 4 || errno == 11 {
                    continue;
                }
                return Err(errno);
            }
            return Ok(n as usize);
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn file_write_some_deadline(
        &mut self,
        os_handle: usize,
        bytes: &[u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125);
            }
            let now = Self::clock_ms(1)?;
            if now >= deadline_ms {
                return Err(u32::MAX - 1);
            }
            let slice_ms = (deadline_ms - now).min(50) as i32;
            let mut pfd = LinuxPollFd {
                fd: os_handle as i32,
                events: LINUX_POLLOUT,
                revents: 0,
            };
            let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, slice_ms) };
            if linux_is_errno(pret) {
                let errno = (-pret) as u32;
                if errno == 4 {
                    continue;
                }
                return Err(errno);
            }
            if pret == 0 {
                continue;
            }
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::WRITE,
                    os_handle as isize,
                    bytes.as_ptr() as isize,
                    bytes.len() as isize,
                )
            };
            if linux_is_errno(n) {
                let errno = (-n) as u32;
                if errno == 4 || errno == 11 {
                    continue;
                }
                return Err(errno);
            }
            return Ok(n as usize);
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn io_stdin_read_some(&mut self, buf: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    0,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                )
            };
            if linux_is_errno(n) {
                let errno = (-n) as u32;
                if errno == 4 {
                    continue;
                }
                return Err(errno);
            }
            return Ok(n as usize);
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn proc_spawn_bytes(&mut self, argv_blob: &[u8], capture: bool) -> Result<ProcSpawn, u32> {
        self.proc_spawn_inner(argv_blob, None, capture)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn proc_spawn_in_dir_bytes(
        &mut self,
        argv_blob: &[u8],
        dir: &[u8],
        capture: bool,
    ) -> Result<ProcSpawn, u32> {
        self.proc_spawn_inner(argv_blob, Some(dir), capture)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn pipe_avail(&mut self, os_handle: usize) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let mut avail: i32 = 0;
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::IOCTL,
                os_handle as isize,
                LINUX_FIONREAD,
                &mut avail as *mut i32 as isize,
            )
        };
        if linux_is_errno(ret) || ret != 0 {
            return Err(5);
        }
        Ok(avail.max(0) as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn wait_child(&mut self, os_handle: usize, timeout_ms: i32) -> Result<bool, u32> {
        self.dispatches.sys += 1;
        if let Some(&st) = self.reaped_pids.get(&os_handle) {
            self.last_wait_status = st;
            return Ok(true);
        }
        let mut status: i32 = 0;
        let deadline = timeout_ms;
        let mut waited = 0i32;
        loop {
            let ret = unsafe {
                linux_asm::syscall4(
                    linux_host_sysno::WAIT4,
                    os_handle as isize,
                    &mut status as *mut i32 as isize,
                    1, // WNOHANG
                    0,
                )
            };
            if linux_is_errno(ret) {
                return Err((-ret) as u32);
            }
            if ret == os_handle as isize {
                self.reaped_pids.insert(os_handle, status);
                self.last_wait_status = status;
                return Ok(true);
            }
            if deadline >= 0 && waited >= deadline {
                return Ok(false);
            }
            let mut ts = [0i64, 20_000_000i64]; // 20 ms
            unsafe {
                linux_asm::syscall2(linux_host_sysno::NANOSLEEP, ts.as_mut_ptr() as isize, 0)
            };
            waited += 20;
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn child_exit_code(&mut self, os_handle: usize) -> Result<i32, u32> {
        self.dispatches.sys += 1;
        let status = self
            .reaped_pids
            .get(&os_handle)
            .copied()
            .unwrap_or(self.last_wait_status);
        if status & 0x7F == 0 {
            return Ok((status >> 8) & 0xFF);
        }
        Ok(-(status & 0x7F)) // signal death: negative signal number
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn kill_tree(&mut self, job_handle: usize) -> Result<(), u32> {
        self.dispatches.sys += 1;
        // kill(-pgid, SIGKILL) — the whole group (grandchildren included
        // unless they detached via setsid).
        let ret =
            unsafe { linux_asm::syscall2(linux_host_sysno::KILL, -(job_handle as isize), 9) };
        if linux_is_errno(ret) && (-ret) as u32 != 3 {
            // ESRCH (3) = already gone — success for our purpose
            return Err((-ret) as u32);
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn close_raw(&mut self, os_handle: usize) -> Result<(), u32> {
        self.file_close(os_handle)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn proc_cmdline_fill_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let path = b"/proc/self/cmdline\0";
        let fd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::OPENAT,
                PROBE_AT_FDCWD as isize,
                path.as_ptr() as isize,
                linux_host_oflags::O_RDONLY as isize,
                0,
            )
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let mut filled = 0usize;
        while filled < out.len() {
            let n = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::READ,
                    fd,
                    out.as_mut_ptr().add(filled) as isize,
                    (out.len() - filled) as isize,
                )
            };
            if linux_is_errno(n) {
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return Err((-n) as u32);
            }
            if n == 0 {
                break;
            }
            filled += n as usize;
        }
        unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
        Ok(filled)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn proc_cwd_bytes(&mut self, out: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.sys += 1;
        let ret = unsafe {
            linux_asm::syscall2(
                linux_host_sysno::GETCWD,
                out.as_mut_ptr() as isize,
                out.len() as isize,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret == 0 {
            return Err(5);
        }
        Ok(ret as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn proc_chdir_bytes(&mut self, path: &[u8]) -> Result<(), u32> {
        self.dispatches.sys += 1;
        let buf = Self::path_z(path)?;
        let ret =
            unsafe { linux_asm::syscall1(linux_host_sysno::CHDIR, buf.as_ptr() as isize) };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        if ret != 0 {
            return Err(linux_non_errno_fault(ret));
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_connect(&mut self, host: &[u8], port: i32) -> Result<u64, u32> {
        self.dispatches.net_connect += 1;
        let host_s = core::str::from_utf8(host).map_err(|_| 22u32)?;
        let port_u16 = u16::try_from(port).map_err(|_| 22u32)?;
        let ip_v4: Option<[u8; 4]> = if host_s.eq_ignore_ascii_case("localhost") {
            Some([127, 0, 0, 1])
        } else {
            host_s.parse::<std::net::Ipv4Addr>().ok().map(|a| a.octets())
        };
        let (fd, sa_ptr, sa_len): (isize, [u8; 28], usize) = if let Some(octets) = ip_v4 {
            let mut sa = [0u8; 28];
            sa[0..2].copy_from_slice(&2u16.to_ne_bytes()); // AF_INET
            sa[2..4].copy_from_slice(&port_u16.to_be_bytes());
            sa[4..8].copy_from_slice(&octets);
            let fd = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::SOCKET,
                    2, // AF_INET
                    1 | (linux_host_oflags::O_CLOEXEC as isize) | 0o4000, // SOCK_STREAM|SOCK_CLOEXEC|SOCK_NONBLOCK
                    6, // IPPROTO_TCP
                )
            };
            (fd, sa, 16)
        } else if let Ok(v6) = host_s.parse::<std::net::Ipv6Addr>() {
            let mut sa = [0u8; 28];
            sa[0..2].copy_from_slice(&10u16.to_ne_bytes()); // AF_INET6
            sa[2..4].copy_from_slice(&port_u16.to_be_bytes());
            sa[8..24].copy_from_slice(&v6.octets());
            let fd = unsafe {
                linux_asm::syscall3(
                    linux_host_sysno::SOCKET,
                    10, // AF_INET6
                    1 | (linux_host_oflags::O_CLOEXEC as isize) | 0o4000,
                    6,
                )
            };
            (fd, sa, 28)
        } else {
            // Fallback for hostnames via std::net::ToSocketAddrs
            use std::net::ToSocketAddrs as _;
            let addr = (host_s, port_u16)
                .to_socket_addrs()
                .map_err(io_err_code)?
                .next()
                .ok_or(22u32)?;
            match addr {
                std::net::SocketAddr::V4(v4) => {
                    let mut sa = [0u8; 28];
                    sa[0..2].copy_from_slice(&2u16.to_ne_bytes());
                    sa[2..4].copy_from_slice(&v4.port().to_be_bytes());
                    sa[4..8].copy_from_slice(&v4.ip().octets());
                    let fd = unsafe {
                        linux_asm::syscall3(
                            linux_host_sysno::SOCKET,
                            2,
                            1 | (linux_host_oflags::O_CLOEXEC as isize) | 0o4000,
                            6,
                        )
                    };
                    (fd, sa, 16)
                }
                std::net::SocketAddr::V6(v6) => {
                    let mut sa = [0u8; 28];
                    sa[0..2].copy_from_slice(&10u16.to_ne_bytes());
                    sa[2..4].copy_from_slice(&v6.port().to_be_bytes());
                    sa[8..24].copy_from_slice(&v6.ip().octets());
                    let fd = unsafe {
                        linux_asm::syscall3(
                            linux_host_sysno::SOCKET,
                            10,
                            1 | (linux_host_oflags::O_CLOEXEC as isize) | 0o4000,
                            6,
                        )
                    };
                    (fd, sa, 28)
                }
            }
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let cret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::CONNECT,
                fd,
                sa_ptr.as_ptr() as isize,
                sa_len as isize,
            )
        };
        if linux_is_errno(cret) {
            let e = (-cret) as u32;
            if e != 115 {
                // EINPROGRESS
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return Err(e);
            }
            let mut pfd = LinuxPollFd {
                fd: fd as i32,
                events: LINUX_POLLOUT,
                revents: 0,
            };
            let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, 5000) };
            if linux_is_errno(pret) || pret <= 0 {
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return Err(if pret == 0 { 110 } else { (-pret) as u32 });
            }
            let mut so_err: i32 = 0;
            let mut optlen: u32 = 4;
            let gret = unsafe {
                linux_asm::syscall5(
                    linux_host_sysno::GETSOCKOPT,
                    fd,
                    1, // SOL_SOCKET
                    4, // SO_ERROR
                    &mut so_err as *mut i32 as isize,
                    &mut optlen as *mut u32 as isize,
                )
            };
            if linux_is_errno(gret) || so_err != 0 {
                unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
                return Err(if so_err != 0 {
                    so_err as u32
                } else {
                    (-gret) as u32
                });
            }
        }
        Ok(fd as u64)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_write_some(
        &mut self,
        socket: u64,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_write += 1;
        if CancelCheck::poll(cancel) {
            return Err(125);
        }
        if bytes.is_empty() {
            return Ok(0);
        }
        let n = unsafe {
            linux_asm::syscall6(
                linux_host_sysno::SENDTO,
                socket as isize,
                bytes.as_ptr() as isize,
                bytes.len() as isize,
                0x4000, // MSG_NOSIGNAL
                0,
                0,
            )
        };
        if linux_is_errno(n) {
            let e = (-n) as u32;
            if e == 11 {
                return Err(u32::MAX);
            }
            return Err(e);
        }
        Ok(n as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_read_some(&mut self, socket: u64, buf: &mut [u8]) -> Result<usize, u32> {
        self.dispatches.net_read += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        let n = unsafe {
            linux_asm::syscall6(
                linux_host_sysno::RECVFROM,
                socket as isize,
                buf.as_mut_ptr() as isize,
                buf.len() as isize,
                0,
                0,
                0,
            )
        };
        if linux_is_errno(n) {
            let e = (-n) as u32;
            if e == 11 {
                return Err(u32::MAX);
            }
            return Err(e);
        }
        Ok(n as usize)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_read_some_deadline(
        &mut self,
        socket: u64,
        buf: &mut [u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_read += 1;
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125);
            }
            let now = Self::clock_ms(1)?;
            if now >= deadline_ms {
                return Err(u32::MAX - 1);
            }
            let n = unsafe {
                linux_asm::syscall6(
                    linux_host_sysno::RECVFROM,
                    socket as isize,
                    buf.as_mut_ptr() as isize,
                    buf.len() as isize,
                    0,
                    0,
                    0,
                )
            };
            if !linux_is_errno(n) {
                return Ok(n as usize);
            }
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            if e != 11 {
                return Err(e);
            }
            let slice_ms = (deadline_ms - now).min(50) as i32;
            let mut pfd = LinuxPollFd {
                fd: socket as i32,
                events: LINUX_POLLIN,
                revents: 0,
            };
            let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, slice_ms) };
            if linux_is_errno(pret) && (-pret) != 4 {
                return Err((-pret) as u32);
            }
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_write_some_deadline(
        &mut self,
        socket: u64,
        bytes: &[u8],
        deadline_ms: i64,
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.dispatches.net_write += 1;
        if bytes.is_empty() {
            return Ok(0);
        }
        loop {
            if CancelCheck::poll(cancel) {
                return Err(125);
            }
            let now = Self::clock_ms(1)?;
            if now >= deadline_ms {
                return Err(u32::MAX - 1);
            }
            let n = unsafe {
                linux_asm::syscall6(
                    linux_host_sysno::SENDTO,
                    socket as isize,
                    bytes.as_ptr() as isize,
                    bytes.len() as isize,
                    0x4000, // MSG_NOSIGNAL
                    0,
                    0,
                )
            };
            if !linux_is_errno(n) {
                return Ok(n as usize);
            }
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            if e != 11 {
                return Err(e);
            }
            let slice_ms = (deadline_ms - now).min(50) as i32;
            let mut pfd = LinuxPollFd {
                fd: socket as i32,
                events: LINUX_POLLOUT,
                revents: 0,
            };
            let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, slice_ms) };
            if linux_is_errno(pret) && (-pret) != 4 {
                return Err((-pret) as u32);
            }
        }
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_close(&mut self, socket: u64) -> Result<(), u32> {
        self.dispatches.net_close += 1;
        let ret = unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, socket as isize) };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(())
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_poll_ready(
        &mut self,
        entries: &mut [(u64, bool, i32, i32)],
        timeout_ms: i32,
    ) -> Result<usize, u32> {
        if entries.is_empty() {
            return Ok(0);
        }
        if entries.len() > 64 {
            return Err(22);
        }
        let mut fds = [LinuxPollFd { fd: -1, events: 0, revents: 0 }; 64];
        for (i, &(id, _, ev, _)) in entries.iter().enumerate() {
            let mut pev: i16 = 0;
            if (ev & 1) != 0 {
                pev |= 0x1;
            }
            if (ev & 2) != 0 {
                pev |= 0x4;
            }
            fds[i] = LinuxPollFd { fd: id as i32, events: pev, revents: 0 };
        }
        let ret = unsafe { linux_asm::poll(fds.as_mut_ptr(), entries.len(), timeout_ms) };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        let mut ready = 0usize;
        for (i, item) in entries.iter_mut().enumerate() {
            let r = fds[i].revents;
            let mut out = 0i32;
            if (r & 0x1) != 0 {
                out |= 1;
            }
            if (r & 0x4) != 0 {
                out |= 2;
            }
            if (r & 0x8) != 0 {
                out |= 4;
            }
            if (r & 0x30) != 0 {
                out |= 8;
            }
            item.3 = out;
            if out != 0 {
                ready += 1;
            }
        }
        Ok(ready)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_listen(&mut self, port: i32) -> Result<u64, u32> {
        let port_u16 = u16::try_from(port).map_err(|_| 22u32)?;
        let fd = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::SOCKET,
                2, // AF_INET
                1 | (linux_host_oflags::O_CLOEXEC as isize) | 0o4000,
                6, // IPPROTO_TCP
            )
        };
        if linux_is_errno(fd) {
            return Err((-fd) as u32);
        }
        let one: i32 = 1;
        let _ = unsafe {
            linux_asm::syscall5(
                linux_host_sysno::SETSOCKOPT,
                fd,
                1, // SOL_SOCKET
                2, // SO_REUSEADDR
                &one as *const i32 as isize,
                4,
            )
        };
        let mut sa = [0u8; 16];
        sa[0..2].copy_from_slice(&2u16.to_ne_bytes());
        sa[2..4].copy_from_slice(&port_u16.to_be_bytes());
        sa[4..8].copy_from_slice(&[127, 0, 0, 1]);
        let bret = unsafe {
            linux_asm::syscall3(linux_host_sysno::BIND, fd, sa.as_ptr() as isize, 16)
        };
        if linux_is_errno(bret) {
            unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
            return Err((-bret) as u32);
        }
        let lret = unsafe { linux_asm::syscall2(linux_host_sysno::LISTEN, fd, 64) };
        if linux_is_errno(lret) {
            unsafe { linux_asm::syscall1(linux_host_sysno::CLOSE, fd) };
            return Err((-lret) as u32);
        }
        Ok(fd as u64)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_accept(&mut self, listener: u64) -> Result<u64, u32> {
        let mut pfd = LinuxPollFd {
            fd: listener as i32,
            events: LINUX_POLLIN,
            revents: 0,
        };
        let pret = unsafe { linux_asm::poll(&mut pfd as *mut LinuxPollFd, 1, 50) };
        if linux_is_errno(pret) {
            return Err((-pret) as u32);
        }
        if pret == 0 {
            return Err(u32::MAX);
        }
        let mut sa = [0u8; 28];
        let mut slen: u32 = 28;
        let cfd = unsafe {
            linux_asm::syscall4(
                linux_host_sysno::ACCEPT4,
                listener as isize,
                sa.as_mut_ptr() as isize,
                &mut slen as *mut u32 as isize,
                (linux_host_oflags::O_CLOEXEC as isize) | 0o4000,
            )
        };
        if linux_is_errno(cfd) {
            let e = (-cfd) as u32;
            if e == 11 {
                return Err(u32::MAX);
            }
            return Err(e);
        }
        Ok(cfd as u64)
    }

    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn net_local_port(&mut self, listener: u64) -> Result<i32, u32> {
        let mut sa = [0u8; 28];
        let mut slen: u32 = 28;
        let ret = unsafe {
            linux_asm::syscall3(
                linux_host_sysno::GETSOCKNAME,
                listener as isize,
                sa.as_mut_ptr() as isize,
                &mut slen as *mut u32 as isize,
            )
        };
        if linux_is_errno(ret) {
            return Err((-ret) as u32);
        }
        Ok(u16::from_be_bytes([sa[2], sa[3]]) as i32)
    }
}

/// A raw syscall returned a negative value outside the errno interval —
/// cannot happen on x86-64/aarch64 Linux; report it as a distinct host fault
/// instead of misclassifying it. (Only reachable from the linux cfg arms.)
#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
fn linux_non_errno_fault(ret: isize) -> u32 {
    let bits = ret as u64;
    u32::try_from(bits & 0xFFFF).unwrap_or(0xFFFF) | 0x0010_4000
}

// PLAN-973 ledger op discriminants (private dispatch helpers).
#[derive(Clone, Copy)]
enum FileQuery {
    Tell,
    Size,
    MtimeMs,
}

#[derive(Clone, Copy)]
enum PathUnitOp {
    Attrs,
    Delete,
    DirCreate,
    DirDelete,
}

#[derive(Clone, Copy)]
enum PathBytesOp {
    Attrs,
    Delete,
    DirCreate,
    DirDelete,
}

#[derive(Clone, Copy)]
enum OutUnitOp {
    Cmdline,
    /// PLAN-982 (Q-982-2 (a) step 1): the host-provided per-run argv line.
    RunArgv,
    Cwd,
}

#[derive(Clone, Copy)]
enum OutBytesOp {
    Cmdline,
    Cwd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerKind {
    GuestAv,
}

#[derive(Debug)]
enum LedgerPayload {
    StdStream {
        stream: StreamKind,
        os_handle: usize,
    },
    OsMemRegion {
        base: *mut u8,
        logical_len: usize,
        mapped_len: usize,
        borrow_count: u32,
        released: bool,
        /// PLAN-1147 T-03: generation of the byte-buffer state below, from
        /// the session-wide counter at allocation and again on every
        /// `mem_buf_reset`; a range records the epoch it was taken under
        /// and every range access re-checks it (`ERR_STALE` on mismatch).
        epoch: u32,
        /// PLAN-1147 T-03: logical byte length of the buffer (<= logical_len
        /// = capacity); the legacy region ops keep reading raw bytes.
        buf_len: usize,
        /// PLAN-1147 T-03: read/write cursor, always <= buf_len.
        cursor: usize,
    },
    /// PLAN-974: the socket lives in the backend; the ledger tracks the
    /// backend id + release state (the single ownership account).
    NetSocket { socket: u64, released: bool },
    /// PLAN-1218: backend-owned streaming TLS session id.
    NetTlsSocket { sid: i32, released: bool },
    /// PLAN-974 inc3: backend-owned listener id.
    NetListener { listener: u64, released: bool },
    /// PLAN-973: an open OS file handle. `last64_hi` keeps the high 32
    /// bits of the last 64-bit result (seek/tell/size/mtime) for the
    /// `file_hi` paired query.
    OsFile {
        os_handle: usize,
        last64_hi: u32,
        closed: bool,
    },
    /// PLAN-973: a directory-enumeration handle. `pending` drains the
    /// `FindFirstFileW` first entry before `FindNextFileW` runs.
    OsDir {
        os_handle: usize,
        pending: Option<Vec<u16>>,
        closed: bool,
    },
    /// PLAN-973: a spawned child with its kill-on-close job tree and the
    /// parent-side capture-pipe read ends.
    OsProcess { spawn: ProcSpawn, released: bool },
}

#[derive(Debug)]
struct LedgerEntry {
    generation: u16,
    owner: OwnerKind,
    session_id: u64,
    payload: LedgerPayload,
}

/// Unified Host Resource Ledger owning BOTH stdio handles and OS virtual memory regions
/// for a single execution session (no parallel ownership ledger).
#[derive(Debug)]
pub struct PlatformResourceLedger {
    session_id: u64,
    next_gen: u16,
    /// PLAN-1147 T-03: the session-wide buffer-generation counter (see
    /// `bump_epoch`).
    next_epoch: u32,
    entries: Vec<LedgerEntry>,
    grants: BTreeSet<String>,
    pub last_os_error: u32,
    pub written_total_bytes: usize,
    pub live_mapped_bytes: usize,
    /// PLAN-1040 probe seam: cumulative probe bytes per run (defensive
    /// mirror of the console run budget; probes are internal, not public).
    pub probe_written_total: usize,
    /// PLAN-974: cumulative net bytes (read + written) this run.
    pub net_bytes_total: usize,
    /// PLAN-973: cumulative bytes read into the guest this run (files,
    /// pipes, directory batches, entropy) under the same per-run budget
    /// as writes.
    pub read_total_bytes: usize,
    /// PLAN-973: high 32 bits of the last clock result (`clock_hi`).
    pub last_clock_hi: u32,
    /// PLAN-1147 T-06: the active explicitly authorized transfer. While one
    /// is open, file and network I/O charge ITS limit (default 16 MiB)
    /// instead of the frozen 1 MiB run budget; the global totals stay
    /// observable. No transfer open = exactly the old behavior.
    transfer: Option<TransferBudget>,
    /// PLAN-1180 T-03: UTF-16LE staging paths registered before publish.
    /// Removed on atomic `file_publish_w16` success or explicit delete; any
    /// remaining entry is unlinked during `cleanup()` AFTER all file/socket
    /// handles are closed, with failures reported to the backend.
    staged_paths: Vec<Vec<u16>>,
    /// PLAN-1233: installed signal bitmask (bit0=SIGINT, bit1=SIGTERM).
    signal_mask: i32,
    /// PLAN-1241: checked atomic slots, OS worker threads & per-tid park state.
    atomic_slots: Vec<AvAtomicSlotEntry>,
    thread_slots: Vec<AvThreadSlotEntry>,
    park_slots: std::sync::Arc<
        std::sync::Mutex<
            std::collections::BTreeMap<i32, std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>>,
        >,
    >,
    /// PLAN-1242: UDP sockets, Named Pipe / AF_UNIX IPC handles, and TLS server handles.
    udp_slots: Vec<AvUdpSlot>,
    ipc_slots: Vec<AvIpcSlot>,
    tls_srv_handles: Vec<i32>,
}

#[derive(Debug)]
struct AvUdpSlot {
    active: bool,
    generation: i32,
    sock: Option<std::net::UdpSocket>,
}

#[derive(Debug)]
struct AvIpcSlot {
    active: bool,
    generation: i32,
    is_listener: bool,
    #[cfg(windows)]
    raw_handle: isize,
    #[cfg(windows)]
    _pipe_name_w16: Vec<u16>,
    #[cfg(unix)]
    listener: Option<std::os::unix::net::UnixListener>,
    #[cfg(unix)]
    stream: Option<std::os::unix::net::UnixStream>,
    #[cfg(unix)]
    unix_path: Option<String>,
}

#[derive(Debug)]
struct AvAtomicSlot {
    val: std::sync::atomic::AtomicI32,
    lock: std::sync::Mutex<u64>,
    cv: std::sync::Condvar,
}

#[derive(Debug)]
struct AvAtomicSlotEntry {
    generation: i32,
    active: bool,
    inner: std::sync::Arc<AvAtomicSlot>,
}

#[derive(Debug)]
struct AvThreadSlotEntry {
    generation: i32,
    active: bool,
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    result: std::sync::Arc<std::sync::atomic::AtomicI32>,
    done_cv: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    handle: Option<std::thread::JoinHandle<()>>,
}

static NEXT_AV_TID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
std::thread_local! {
    static AV_CURRENT_TID: i32 = NEXT_AV_TID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

fn av_current_tid() -> i32 {
    AV_CURRENT_TID.with(|id| *id)
}

/// PLAN-1147 T-06 (ruling 1): one transfer instance — the default payload
/// limit, the bytes moved per kind, and the per-call ceiling the ports
/// already enforce (<= 64 KiB).
#[derive(Clone, Copy, Debug)]
pub struct TransferBudget {
    pub limit: usize,
    pub file_bytes: usize,
    pub net_bytes: usize,
}

impl TransferBudget {
    pub const DEFAULT_LIMIT: usize = 16 << 20;
    pub const MAX_CALL: usize = MAX_PLATFORM_CALL_BYTES;
}

impl PlatformResourceLedger {
    pub fn new(session_id: u64, grants: &[String]) -> Self {
        Self {
            session_id,
            next_gen: 1,
            next_epoch: 1,
            entries: Vec::new(),
            grants: grants.iter().cloned().collect(),
            last_os_error: 0,
            written_total_bytes: 0,
            live_mapped_bytes: 0,
            probe_written_total: 0,
            net_bytes_total: 0,
            read_total_bytes: 0,
            last_clock_hi: 0,
            transfer: None,
            staged_paths: Vec::new(),
            signal_mask: 0,
            atomic_slots: Vec::new(),
            thread_slots: Vec::new(),
            park_slots: std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::new())),
            udp_slots: Vec::new(),
            ipc_slots: Vec::new(),
            tls_srv_handles: Vec::new(),
        }
    }

    pub fn grants(&self) -> &BTreeSet<String> {
        &self.grants
    }

    /// PLAN-974: live (unreleased) sockets in this session.
    pub fn active_sockets(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| {
                matches!(
                    e.payload,
                    LedgerPayload::NetSocket {
                        released: false,
                        ..
                    } | LedgerPayload::NetTlsSocket {
                        released: false,
                        ..
                    }
                )
            })
            .count()
    }

    pub fn active_regions(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| {
                matches!(
                    e.payload,
                    LedgerPayload::OsMemRegion {
                        released: false,
                        ..
                    }
                )
            })
            .count()
    }

    fn bump_gen(&mut self) -> u16 {
        let g = if self.next_gen == 0 { 1 } else { self.next_gen };
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        g
    }

    /// PLAN-1147 T-03: take the next buffer generation. Session-wide (not
    /// per slot), so a range epoch identifies exactly one live buffer
    /// generation: pairing a range with the handle of ANOTHER buffer is a
    /// generation mismatch like a reset or a re-allocation. Monotonic for
    /// 2^32 - 2 events per session (the wrap re-uses 2 onward).
    fn bump_epoch(&mut self) -> u32 {
        let e = self.next_epoch;
        self.next_epoch = self.next_epoch.wrapping_add(1).max(2);
        e
    }

    fn encode_handle(idx: usize, gen: u16) -> Result<i32, i32> {
        if idx >= MAX_LEDGER_HANDLES {
            return Err(ERR_BUDGET);
        }
        // Positive i32: bits 0..15 = (idx + 1), bits 16..30 = gen & 0x7FFF.
        let encoded = (((gen as u32) & 0x7FFF) << 16) | ((idx as u32) + 1);
        Ok(encoded as i32)
    }

    fn decode_handle(&self, handle: i32) -> Result<(usize, u16), i32> {
        if handle <= 0 {
            return Err(ERR_INVALID_HANDLE);
        }
        let raw = handle as u32;
        let idx = ((raw & 0xFFFF) as usize)
            .checked_sub(1)
            .ok_or(ERR_INVALID_HANDLE)?;
        let gen = ((raw >> 16) & 0x7FFF) as u16;
        let entry = self.entries.get(idx).ok_or(ERR_INVALID_HANDLE)?;
        if entry.session_id != self.session_id
            || (entry.generation & 0x7FFF) != gen
            || entry.owner != OwnerKind::GuestAv
        {
            return Err(ERR_INVALID_HANDLE);
        }
        Ok((idx, gen))
    }

    pub fn dispatch(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        spec: &PlatformOpSpec,
        args: &[Value],
        cancel: &CancelFlag,
    ) -> Result<i32, HostError> {
        let _scope = ProviderScope::enter()
            .ok_or_else(|| HostError::Io("host.reentry: reentrant platform host call".into()))?;
        // PLAN-1180 T-03: stop any new platform dispatch once host cancel fires.
        if CancelCheck::poll(cancel) {
            return Err(HostError::Cancelled);
        }
        if !capability_satisfied(&self.grants, spec.capability, spec.symbol) {
            return Ok(ERR_UNAUTHORIZED);
        }
        if args.len() != spec.params.len() {
            return Err(HostError::Io("platform arity mismatch".into()));
        }
        let code = match spec.kind {
            PlatformOpKind::IoStdout => self.op_std_stream(backend, StreamKind::Stdout),
            PlatformOpKind::IoStderr => self.op_std_stream(backend, StreamKind::Stderr),
            PlatformOpKind::IoWriteSome => {
                let handle = as_i32(&args[0])?;
                let bytes = as_str_bytes(&args[1])?;
                self.op_write_some(backend, handle, bytes, 0, bytes.len(), false, cancel)
            }
            PlatformOpKind::IoWriteSomeSlice => {
                let handle = as_i32(&args[0])?;
                let bytes = as_str_bytes(&args[1])?;
                let offset = as_i32(&args[2])?;
                let len = as_i32(&args[3])?;
                if offset < 0 || len < 0 {
                    ERR_INVALID_BOUNDS
                } else {
                    self.op_write_some(
                        backend,
                        handle,
                        bytes,
                        offset as usize,
                        len as usize,
                        true,
                        cancel,
                    )
                }
            }
            PlatformOpKind::IoLastError => i32::try_from(self.last_os_error).unwrap_or(i32::MAX),
            PlatformOpKind::MemPageSize => {
                let (page, _) = backend.system_info();
                i32::try_from(page).unwrap_or(ERR_OS_FAILED)
            }
            PlatformOpKind::MemAllocGranularity => {
                let (_, gran) = backend.system_info();
                i32::try_from(gran).unwrap_or(ERR_OS_FAILED)
            }
            PlatformOpKind::MemAlloc => self.op_mem_alloc(backend, as_i32(&args[0])?),
            PlatformOpKind::MemFree => self.op_mem_free(backend, as_i32(&args[0])?),
            PlatformOpKind::MemLogicalLen => self.op_mem_len(as_i32(&args[0])?, false),
            PlatformOpKind::MemMappedLen => self.op_mem_len(as_i32(&args[0])?, true),
            PlatformOpKind::MemBorrow => self.op_mem_borrow(as_i32(&args[0])?, true),
            PlatformOpKind::MemUnborrow => self.op_mem_borrow(as_i32(&args[0])?, false),
            PlatformOpKind::MemWriteU8 => {
                self.op_mem_write_u8(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::MemReadU8 => self.op_mem_read_u8(as_i32(&args[0])?, as_i32(&args[1])?),
            // ---- PLAN-1147 T-03 byte-buffer / checked-range ops ----------
            PlatformOpKind::MemBufStat => {
                self.op_mem_buf_stat(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::MemBufSetLen => {
                self.op_mem_buf_set_len(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::MemBufSetPos => {
                self.op_mem_buf_set_pos(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::MemBufEpoch => self.op_mem_buf_epoch(as_i32(&args[0])?),
            PlatformOpKind::MemBufReset => self.op_mem_buf_reset(as_i32(&args[0])?),
            PlatformOpKind::MemViewCheck => self.op_mem_view_check(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::MemViewReadU8 => {
                self.op_mem_view_read_u8(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::FilePublishW16 => self.op_file_publish_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                as_i32(&args[6])?,
            ),
            PlatformOpKind::FileReadSomeDeadline => self.op_file_read_some_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::FileWriteSomeDeadline => self.op_file_write_some_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::NetTcpReadIntoDeadline => self.op_net_read_into_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::NetTcpWriteRegionDeadline => self.op_net_write_region_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::FileStageRegisterW16 => self.op_file_stage_register_w16(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::TransferBegin => self.op_transfer_begin(as_i32(&args[0])?),
            PlatformOpKind::TransferEnd => self.op_transfer_end(),
            PlatformOpKind::TransferStat => self.op_transfer_stat(as_i32(&args[0])?),
            PlatformOpKind::MemViewWriteU8 => self.op_mem_view_write_u8(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::ProbeOpenat => self.op_probe_openat(
                backend,
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::ProbeWriteFd => {
                self.op_probe_write_fd(backend, as_i32(&args[0])?, as_str_bytes(&args[1])?)
            }
            PlatformOpKind::ProbeClose => self.op_probe_close(backend, as_i32(&args[0])?),
            PlatformOpKind::IoConsoleKind => self.op_console_kind(backend, as_i32(&args[0])?),
            PlatformOpKind::IoConsoleWrite16 => self.op_console_write16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                cancel,
            ),
            PlatformOpKind::NetTcpConnect => {
                let host = as_str_bytes(&args[0])?;
                self.op_net_connect(backend, host, as_i32(&args[1])?)
            }
            PlatformOpKind::NetTcpWriteSome => {
                let handle = as_i32(&args[0])?;
                let bytes = as_str_bytes(&args[1])?;
                self.op_net_write_some(backend, handle, bytes, cancel)
            }
            PlatformOpKind::NetTcpReadInto => self.op_net_read_into(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            // ---- PLAN-973 system-resource dispatch ------------------------
            PlatformOpKind::IoStdin => self.op_std_stream(backend, StreamKind::Stdin),
            PlatformOpKind::FileOpenW16 => self.op_file_open_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetTcpClose => self.op_net_close(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTcpWriteRegion => self.op_net_write_region(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                cancel,
            ),
            PlatformOpKind::FileOpenBytes => {
                self.op_file_open_bytes(backend, as_str_bytes(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::FileReadSome => self.op_file_read_some(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                cancel,
            ),
            PlatformOpKind::FileWriteSome => self.op_file_write_some(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                cancel,
            ),
            PlatformOpKind::FileSeek => self.op_file_seek(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetTcpListen => self.op_net_listen(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTcpAccept => self.op_net_accept(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTcpLocalPort => self.op_net_local_port(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTlsConnect => self.op_net_tls_connect(
                backend,
                as_str_bytes(&args[0])?,
                as_i32(&args[1])?,
                as_str_bytes(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::NetTlsWriteRegionDeadline => self.op_net_tls_write_region_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::NetTlsReadIntoDeadline => self.op_net_tls_read_into_deadline(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::NetTlsCancel => self.op_net_tls_cancel(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTlsClose => self.op_net_tls_close(backend, as_i32(&args[0])?),
            PlatformOpKind::NetTcpListenerClose => {
                self.op_net_listener_close(backend, as_i32(&args[0])?)
            }
            PlatformOpKind::NetPollReady => self.op_net_poll_ready(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::ProcSpawnInDirW16 => -10,
            PlatformOpKind::IoStdinReadSome => self.op_io_stdin_read_some(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::ProcSpawnInDirBytes => self.op_proc_spawn_in_dir_bytes(
                backend,
                as_str_bytes(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::FileTell => {
                self.op_file_query(backend, as_i32(&args[0])?, FileQuery::Tell)
            }
            PlatformOpKind::FileHi => self.op_file_hi(as_i32(&args[0])?),
            PlatformOpKind::FileSize => {
                self.op_file_query(backend, as_i32(&args[0])?, FileQuery::Size)
            }
            PlatformOpKind::FileMtimeMs => {
                self.op_file_query(backend, as_i32(&args[0])?, FileQuery::MtimeMs)
            }
            PlatformOpKind::FileFlush => {
                self.op_file_flush_close(backend, as_i32(&args[0])?, false)
            }
            PlatformOpKind::FileClose => self.op_file_flush_close(backend, as_i32(&args[0])?, true),
            PlatformOpKind::PathAttrsW16 => self.op_path_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                PathUnitOp::Attrs,
            ),
            PlatformOpKind::PathAttrsBytes => {
                self.op_path_bytes(backend, as_str_bytes(&args[0])?, PathBytesOp::Attrs)
            }
            PlatformOpKind::FileDeleteW16 => self.op_path_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                PathUnitOp::Delete,
            ),
            PlatformOpKind::FileDeleteBytes => {
                self.op_path_bytes(backend, as_str_bytes(&args[0])?, PathBytesOp::Delete)
            }
            PlatformOpKind::DirCreateW16 => self.op_path_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                PathUnitOp::DirCreate,
            ),
            PlatformOpKind::DirCreateBytes => {
                self.op_path_bytes(backend, as_str_bytes(&args[0])?, PathBytesOp::DirCreate)
            }
            PlatformOpKind::DirDeleteW16 => self.op_path_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                PathUnitOp::DirDelete,
            ),
            PlatformOpKind::DirDeleteBytes => {
                self.op_path_bytes(backend, as_str_bytes(&args[0])?, PathBytesOp::DirDelete)
            }
            PlatformOpKind::FileReplaceW16 => self.op_file_replace_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
            ),
            PlatformOpKind::FileReplaceBytes => self.op_file_replace_bytes(
                backend,
                as_str_bytes(&args[0])?,
                as_str_bytes(&args[1])?,
            ),
            PlatformOpKind::CanonicalW16 => self.op_canonical_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::CanonicalBytes => self.op_canonical_bytes(
                backend,
                as_str_bytes(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::DirOpenW16 => self.op_dir_open_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::DirNextW16 => self.op_dir_next_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::DirClose => self.op_dir_close(backend, as_i32(&args[0])?),
            PlatformOpKind::DirOpenBytes => {
                self.op_dir_open_bytes(backend, as_str_bytes(&args[0])?)
            }
            PlatformOpKind::DirFillBytes => self.op_dir_fill_bytes(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::EnvGetW16 => self.op_env_get_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::EnvSetW16 => self.op_env_set_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
            ),
            PlatformOpKind::EnvRemoveW16 => self.op_env_remove_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::EnvGetBytes => self.op_env_get_bytes(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::ClockUnixMs => self.op_clock(backend, false),
            PlatformOpKind::ClockMonoMs => self.op_clock(backend, true),
            PlatformOpKind::ClockHi => self.last_clock_hi as i32,
            PlatformOpKind::SleepMs => self.op_sleep_ms(backend, as_i32(&args[0])?, cancel),
            PlatformOpKind::RandFill => self.op_rand_fill(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::ProcSpawnW16 => self.op_proc_spawn_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::ProcSpawnBytes => {
                self.op_proc_spawn_bytes(backend, as_str_bytes(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::ProcPipeRead => self.op_proc_pipe_read(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
                cancel,
            ),
            PlatformOpKind::ProcWait => {
                self.op_proc_wait(backend, as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::ProcRelease => self.op_proc_release(backend, as_i32(&args[0])?),
            PlatformOpKind::ProcExit => as_i32(&args[0])?, // av.rs turns this into ExecOutcome::Exit
            PlatformOpKind::ProcCmdlineW16 => self.op_out_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                OutUnitOp::Cmdline,
            ),
            PlatformOpKind::ProcRunArgvW16 => self.op_out_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                OutUnitOp::RunArgv,
            ),
            PlatformOpKind::ProcCmdlineFillBytes => self.op_out_bytes_fill(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                OutBytesOp::Cmdline,
            ),
            PlatformOpKind::ProcCwdW16 => self.op_out_units(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                OutUnitOp::Cwd,
            ),
            PlatformOpKind::ProcCwdBytes => self.op_out_bytes_fill(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                OutBytesOp::Cwd,
            ),
            PlatformOpKind::ProcChdirW16 => self.op_chdir_w16(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::ProcChdirBytes => self.op_chdir_bytes(backend, as_str_bytes(&args[0])?),
            PlatformOpKind::ProcSpawnPipedW16 => {
                self.op_proc_spawn_piped_w16(backend, as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::ProcSpawnPipedBytes => {
                self.op_proc_spawn_piped_bytes(backend, as_str_bytes(&args[0])?)
            }
            PlatformOpKind::ProcPipeWrite => self.op_proc_pipe_write(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::ProcPipeClose => {
                self.op_proc_pipe_close(backend, as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::ProcTryWait => self.op_proc_try_wait(backend, as_i32(&args[0])?),
            PlatformOpKind::ProcKill => self.op_proc_kill(backend, as_i32(&args[0])?),
            PlatformOpKind::SignalInstall => self.op_signal_install(backend, as_i32(&args[0])?),
            PlatformOpKind::SignalPoll => self.op_signal_poll(backend),
            PlatformOpKind::SignalRaiseSelf => self.op_signal_raise_self(backend, as_i32(&args[0])?),
            PlatformOpKind::TtyIsTty => match backend.tty_is_tty(as_i32(&args[0])?) {
                Ok(true) => 1,
                Ok(false) => 0,
                Err(err) => self.os_fail(err),
            },
            PlatformOpKind::TtySize => match backend.tty_size(as_i32(&args[0])?) {
                Ok(v) => v,
                Err(err) => self.os_fail(err),
            },
            PlatformOpKind::TtySetRaw => match backend.tty_set_raw(as_i32(&args[0])? != 0) {
                Ok(v) => v,
                Err(err) => self.os_fail(err),
            },
            // ---- PLAN-1241: OS threads, hardware atomics & futex ----
            PlatformOpKind::ThreadQuery => match as_i32(&args[0])? {
                0 => av_current_tid(),
                1 => std::thread::available_parallelism()
                    .map(|n| (n.get().min(i32::MAX as usize)) as i32)
                    .unwrap_or(1),
                2 => {
                    std::thread::yield_now();
                    0
                }
                _ => ERR_INVALID_VALUE,
            },
            PlatformOpKind::ThreadParkTimeout => self.op_thread_park_timeout(as_i32(&args[0])?),
            PlatformOpKind::ThreadUnpark => self.op_thread_unpark(as_i32(&args[0])?),
            PlatformOpKind::ThreadSpawnWork => self.op_thread_spawn_work(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::ThreadJoin => {
                self.op_thread_join(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::ThreadIsFinished => self.op_thread_is_finished(as_i32(&args[0])?),
            PlatformOpKind::ThreadRelease => self.op_thread_release(as_i32(&args[0])?),
            PlatformOpKind::AtomicNew => self.op_atomic_new(as_i32(&args[0])?),
            PlatformOpKind::AtomicLoad => self.op_atomic_load(as_i32(&args[0])?),
            PlatformOpKind::AtomicStore => {
                self.op_atomic_store(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::AtomicSwap => {
                self.op_atomic_swap(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::AtomicCas => {
                self.op_atomic_cas(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::AtomicFetchAdd => {
                self.op_atomic_fetch_add(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::AtomicWait => {
                self.op_atomic_wait(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::AtomicWake => {
                self.op_atomic_wake(as_i32(&args[0])?, as_i32(&args[1])? != 0)
            }
            PlatformOpKind::AtomicRelease => self.op_atomic_release(as_i32(&args[0])?),
            // ---- PLAN-1242: UDP, IPC, DNS, socket options & TLS server ----
            PlatformOpKind::NetUdpBind => {
                self.op_net_udp_bind(as_str_bytes(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::NetUdpSendTo => self.op_net_udp_send_to(
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetUdpRecvFrom => self.op_net_udp_recv_from(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetUdpCtrl => {
                self.op_net_udp_ctrl(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::NetIpcOpen => self.op_net_ipc_open(
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetIpcAccept => {
                self.op_net_ipc_accept(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::NetIpcIo => self.op_net_ipc_io(
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
            ),
            PlatformOpKind::NetDnsResolve => self.op_net_dns_resolve(
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::NetSockOpt => self.op_net_sock_opt(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::NetTlsSrvOpen => self.op_net_tls_srv_open(
                backend,
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
            ),
            PlatformOpKind::NetTlsSrvIo => self.op_net_tls_srv_io(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
                as_i32(&args[5])?,
            ),
            PlatformOpKind::FsLinkOp => self.op_fs_link_op(
                backend,
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_str_bytes(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::FsAttrOp => backend.fs_attr_op(
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::FsLockOp => self.op_fs_lock_op(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::FsMmapOpen => backend.fs_mmap_open(
                as_str_bytes(&args[0])?,
                as_i32(&args[1])?,
            ),
            PlatformOpKind::FsMmapCtrl => self.op_fs_mmap_ctrl(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::FsWatchOp => self.op_fs_watch_op(
                backend,
                as_i32(&args[0])?,
                as_str_bytes(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::SysInfoStr => self.op_sys_info_str(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::SysInfoI32 => backend.sys_info_i32(as_i32(&args[0])?),
            PlatformOpKind::DlOpen => backend.dl_open(as_str_bytes(&args[0])?),
            PlatformOpKind::DlSym => backend.dl_sym(as_i32(&args[0])?, as_str_bytes(&args[1])?),
            PlatformOpKind::DlCall => {
                backend.dl_call(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::DlClose => backend.dl_close(as_i32(&args[0])?),
            PlatformOpKind::SqliteOpen => backend.sqlite_open(as_str_bytes(&args[0])?),
            PlatformOpKind::SqliteClose => backend.sqlite_close(as_i32(&args[0])?),
            PlatformOpKind::SqliteExec => {
                backend.sqlite_exec(as_i32(&args[0])?, as_str_bytes(&args[1])?)
            }
            PlatformOpKind::SqlitePrepare => {
                backend.sqlite_prepare(as_i32(&args[0])?, as_str_bytes(&args[1])?)
            }
            PlatformOpKind::SqliteBindInt => {
                backend.sqlite_bind_int(as_i32(&args[0])?, as_i32(&args[1])?, as_i32(&args[2])?)
            }
            PlatformOpKind::SqliteBindText => backend.sqlite_bind_text(
                as_str_bytes(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
            ),
            PlatformOpKind::SqliteBindNull => {
                backend.sqlite_bind_null(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::SqliteStep => backend.sqlite_step(as_i32(&args[0])?),
            PlatformOpKind::SqliteColumnCount => backend.sqlite_column_count(as_i32(&args[0])?),
            PlatformOpKind::SqliteColumnType => {
                backend.sqlite_column_type(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::SqliteColumnInt => {
                backend.sqlite_column_int(as_i32(&args[0])?, as_i32(&args[1])?)
            }
            PlatformOpKind::SqliteColumnTextInto => self.op_sqlite_column_text_into(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
                as_i32(&args[4])?,
            ),
            PlatformOpKind::SqliteReset => backend.sqlite_reset(as_i32(&args[0])?),
            PlatformOpKind::SqliteFinalize => backend.sqlite_finalize(as_i32(&args[0])?),
            PlatformOpKind::SqliteLastErrorInto => self.op_sqlite_last_error_into(
                backend,
                as_i32(&args[0])?,
                as_i32(&args[1])?,
                as_i32(&args[2])?,
                as_i32(&args[3])?,
            ),
            PlatformOpKind::ViewLen
            | PlatformOpKind::ViewAt
            | PlatformOpKind::ViewSlice
            | PlatformOpKind::ViewShare
            | PlatformOpKind::ViewMaterialize
            | PlatformOpKind::ViewBufAt
            | PlatformOpKind::ViewBufFree
            | PlatformOpKind::ViewClose => {
                return Err(HostError::Io(
                    "view.host: must be dispatched through ForeignViewTable".into(),
                ))
            }
        };
        // PLAN-1180 T-03: propagate in-flight backend cancel (Win32 995 / Linux
        // 125) as `HostError::Cancelled` so AV terminates with `Cancelled`
        // immediately instead of handing `-8` back to guest code.
        if CancelCheck::poll(cancel)
            && code == ERR_OS_FAILED
            && (self.last_os_error == 995 || self.last_os_error == 125)
        {
            return Err(HostError::Cancelled);
        }
        Ok(code)
    }

    /// PLAN-974 inc3: bind a loopback listener. The listener lives in the
    /// backend; `net_tcp_local_port` recalls the actual (ephemeral) port.
    fn op_net_listen(&mut self, backend: &mut dyn PlatformIoBackend, port: i32) -> i32 {
        if port < 0 || port > 65535 {
            return ERR_INVALID_VALUE;
        }
        match backend.net_listen(port) {
            Ok(listener) => {
                let gen = self.bump_gen();
                self.entries.push(LedgerEntry {
                    generation: gen,
                    owner: OwnerKind::GuestAv,
                    session_id: self.session_id,
                    payload: LedgerPayload::NetListener {
                        listener,
                        released: false,
                    },
                });
                let idx = self.entries.len() - 1;
                Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974 inc3: listener-origin decode (accept/local_port share it).
    fn net_listener_of(&self, handle: i32) -> Result<u64, i32> {
        let (idx, _) = self.decode_handle(handle)?;
        match &self.entries[idx].payload {
            LedgerPayload::NetListener {
                listener,
                released: false,
            } => Ok(*listener),
            LedgerPayload::NetListener { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    /// PLAN-974 inc3: accept ONE connection — the accepted socket is a
    /// FRESH ledger entry (the caller owns and closes it separately).
    fn op_net_accept(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        if self.active_sockets() >= MAX_NET_SOCKETS {
            return ERR_BUDGET;
        }
        let Ok(listener) = self.net_listener_of(handle) else {
            return self.net_listener_of(handle).unwrap_err();
        };
        match backend.net_accept(listener) {
            Ok(socket) => {
                let gen = self.bump_gen();
                self.entries.push(LedgerEntry {
                    generation: gen,
                    owner: OwnerKind::GuestAv,
                    session_id: self.session_id,
                    payload: LedgerPayload::NetSocket {
                        socket,
                        released: false,
                    },
                });
                let idx = self.entries.len() - 1;
                Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
            }
            Err(u32::MAX) => ERR_WOULDB_BLOCK,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974 inc3: the listener's actual bound port (ephemeral recall).
    fn op_net_local_port(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok(listener) = self.net_listener_of(handle) else {
            return self.net_listener_of(handle).unwrap_err();
        };
        match backend.net_local_port(listener) {
            Ok(port) => port,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974: connect (host, port). The socket itself lives in the
    /// backend; the ledger entry is the single ownership account (the cap
    /// was checked in dispatch; the concurrent-socket budget is here).
    fn op_net_connect(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        host: &[u8],
        port: i32,
    ) -> i32 {
        if port < 0 || port > 65535 {
            return ERR_INVALID_VALUE;
        }
        if host.is_empty() || host.len() > 256 || host.contains(&0) {
            return ERR_INVALID_VALUE;
        }
        if self.active_sockets() >= MAX_NET_SOCKETS {
            return ERR_BUDGET;
        }
        match backend.net_connect(host, port) {
            Ok(socket) => {
                let gen = self.bump_gen();
                self.entries.push(LedgerEntry {
                    generation: gen,
                    owner: OwnerKind::GuestAv,
                    session_id: self.session_id,
                    payload: LedgerPayload::NetSocket {
                        socket,
                        released: false,
                    },
                });
                let idx = self.entries.len() - 1;
                Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974: socket-origin decode shared by write/read/close. Returns
    /// the backend socket id or the exact negative code (invalid handle /
    /// already released / wrong origin).
    fn net_socket_of(&self, handle: i32) -> Result<u64, i32> {
        let (idx, _) = self.decode_handle(handle)?;
        match &self.entries[idx].payload {
            LedgerPayload::NetSocket {
                socket,
                released: false,
            } => Ok(*socket),
            LedgerPayload::NetSocket { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    fn op_net_tls_connect(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        host: &[u8],
        port: i32,
        trust: &[u8],
        deadline_lo: i32,
        deadline_hi: i32,
    ) -> i32 {
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if port <= 0 || port > 65535 || host.is_empty() || host.len() > 256 || host.contains(&0) {
            return -1;
        }
        if self.active_sockets() >= MAX_NET_SOCKETS {
            return ERR_BUDGET;
        }
        let sid = backend.net_tls_connect(host, port, trust, deadline_ms);
        if sid <= 0 {
            return sid;
        }
        let gen = self.bump_gen();
        self.entries.push(LedgerEntry {
            generation: gen,
            owner: OwnerKind::GuestAv,
            session_id: self.session_id,
            payload: LedgerPayload::NetTlsSocket {
                sid,
                released: false,
            },
        });
        let idx = self.entries.len() - 1;
        Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
    }

    fn net_tls_sid_of(&self, handle: i32) -> Result<i32, i32> {
        let (idx, _) = self.decode_handle(handle)?;
        match &self.entries[idx].payload {
            LedgerPayload::NetTlsSocket {
                sid,
                released: false,
            } => Ok(*sid),
            LedgerPayload::NetTlsSocket { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_net_tls_write_region_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if CancelCheck::poll(cancel) {
            return -14;
        }
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let sid = match self.net_tls_sid_of(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if len == 0 {
            return 0;
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        let data = unsafe { std::slice::from_raw_parts(base.add(off), end - off) };
        let written = backend.net_tls_write_deadline(sid, data, deadline_ms);
        if written > 0 {
            self.net_bytes_total += written as usize;
        }
        written
    }

    #[allow(clippy::too_many_arguments)]
    fn op_net_tls_read_into_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if CancelCheck::poll(cancel) {
            return -14;
        }
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let sid = match self.net_tls_sid_of(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if len == 0 {
            return 0;
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(base.add(off), end - off) };
        let read = backend.net_tls_read_deadline(sid, buf, deadline_ms);
        if read > 0 {
            self.net_bytes_total += read as usize;
        }
        read
    }

    fn op_net_tls_cancel(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let sid = match self.net_tls_sid_of(handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        backend.net_tls_cancel(sid)
    }

    fn op_net_tls_close(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let sid = match &self.entries[idx].payload {
            LedgerPayload::NetTlsSocket {
                sid,
                released: false,
            } => *sid,
            LedgerPayload::NetTlsSocket { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let rc = backend.net_tls_close(sid);
        if let LedgerPayload::NetTlsSocket { released, .. } = &mut self.entries[idx].payload {
            *released = true;
        }
        rc
    }

    fn op_net_write_some(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> i32 {
        if bytes.len() > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok(socket) = self.net_socket_of(handle) else {
            return self.net_socket_of(handle).unwrap_err();
        };
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, bytes.len()) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(bytes.len()) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        match backend.net_write_some(socket, bytes, cancel) {
            Ok(written) => {
                self.net_bytes_total += written;
                i32::try_from(written).unwrap_or(i32::MAX)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974: read into an OS memory region (mixed-origin params, the
    /// console_write16 discipline): both handles ledger-validated, byte
    /// bounds checked against the region's logical length, the net run
    /// budget enforced. Returns bytes read (0 = orderly EOF).
    fn op_net_read_into(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        socket_handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
    ) -> i32 {
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(socket) = self.net_socket_of(socket_handle) else {
            return self.net_socket_of(socket_handle).unwrap_err();
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len as usize) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        // SAFETY: the region stays mapped and exclusively owned by this
        // session for the call; bounds were checked against logical_len.
        let buf = unsafe { std::slice::from_raw_parts_mut(base.add(off), end - off) };
        match backend.net_read_some(socket, buf) {
            Ok(read) => {
                self.net_bytes_total += read;
                i32::try_from(read).unwrap_or(i32::MAX)
            }
            Err(u32::MAX) => ERR_WOULDB_BLOCK,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-974 T-08: write raw region bytes (the read_into mirror):
    /// mixed-origin validation + byte bounds + net budget, then the
    /// backend write with the paced cancel discipline.
    fn op_net_write_region(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        socket_handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(socket) = self.net_socket_of(socket_handle) else {
            return self.net_socket_of(socket_handle).unwrap_err();
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len as usize) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        // SAFETY: region stays mapped and session-owned for the call.
        let buf = unsafe { std::slice::from_raw_parts(base.add(off), end - off) };
        match backend.net_write_some(socket, buf, cancel) {
            Ok(written) => {
                self.net_bytes_total += written;
                i32::try_from(written).unwrap_or(i32::MAX)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_net_read_into_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        socket_handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let socket = match self.net_socket_of(socket_handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if len == 0 {
            return 0;
        }
        if let Ok(now) = backend.clock_mono_ms() {
            if now >= deadline_ms {
                return ERR_TIMEOUT;
            }
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(base.add(off), end - off) };
        match backend.net_read_some_deadline(socket, buf, deadline_ms, cancel) {
            Ok(read) => {
                self.net_bytes_total += read;
                i32::try_from(read).unwrap_or(i32::MAX)
            }
            Err(e) if e == u32::MAX - 1 => ERR_TIMEOUT,
            Err(u32::MAX) => ERR_WOULDB_BLOCK,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_net_write_region_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        socket_handle: i32,
        region_handle: i32,
        byte_off: i32,
        byte_len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if byte_off < 0 || byte_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let socket = match self.net_socket_of(socket_handle) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (off, len) = (byte_off as usize, byte_len as usize);
        let end = match off.checked_add(len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if len == 0 {
            return 0;
        }
        if let Ok(now) = backend.clock_mono_ms() {
            if now >= deadline_ms {
                return ERR_TIMEOUT;
            }
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(2, len) {
                return err;
            }
        } else if self.net_bytes_total.saturating_add(len) > MAX_NET_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { std::slice::from_raw_parts(base.add(off), end - off) };
        match backend.net_write_some_deadline(socket, buf, deadline_ms, cancel) {
            Ok(written) => {
                self.net_bytes_total += written;
                i32::try_from(written).unwrap_or(i32::MAX)
            }
            Err(e) if e == u32::MAX - 1 => ERR_TIMEOUT,
            Err(u32::MAX) => ERR_WOULDB_BLOCK,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_net_close(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let socket = match &self.entries[idx].payload {
            LedgerPayload::NetSocket {
                socket,
                released: false,
            } => *socket,
            LedgerPayload::NetSocket { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        match backend.net_close(socket) {
            Ok(()) => {
                if let LedgerPayload::NetSocket { released, .. } = &mut self.entries[idx].payload {
                    *released = true;
                }
                0
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_net_listener_close(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let listener = match &self.entries[idx].payload {
            LedgerPayload::NetListener {
                listener,
                released: false,
            } => *listener,
            LedgerPayload::NetListener { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        match backend.net_close(listener) {
            Ok(()) => {
                if let LedgerPayload::NetListener { released, .. } = &mut self.entries[idx].payload
                {
                    *released = true;
                }
                0
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-1041: classify a ledger std-stream handle. The stream handle
    /// must exist and carry the stream capability; the OS classification
    /// comes from the backend (Win32 `GetConsoleMode`; Linux is always a
    /// byte sink). Permission failures surface as `ERR_OS_FAILED` with the
    /// raw error recorded for `io_last_error`.
    fn op_console_kind(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (stream, os_handle) = match &self.entries[idx].payload {
            LedgerPayload::StdStream { stream, os_handle } => (*stream, *os_handle),
            LedgerPayload::OsMemRegion { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetTlsSocket { .. }
            | LedgerPayload::NetListener { .. } => return ERR_WRONG_ORIGIN,
            _ => return ERR_WRONG_ORIGIN,
        };
        if !self.grants.contains(stream.capability()) {
            return ERR_UNAUTHORIZED;
        }
        match backend.console_kind(os_handle) {
            // PLAN-1041: a successful classification does not clear the
            // last io error (the freeze: out_last_error reports the last
            // FAILING primitive's raw code).
            Ok(kind) => kind,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-1041: write UTF-16LE units from a ledger OS memory region to a
    /// Windows text console. Mixed-origin params (stream handle + region
    /// handle) are both ledger-validated; the byte budget counts 2×units
    /// (the units cross the OS boundary as bytes); progress is UTF-16
    /// units written so the caller keeps unit-level partial state.
    fn op_console_write16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        stream_handle: i32,
        region_handle: i32,
        unit_off: i32,
        unit_len: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if unit_off < 0 || unit_len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok((sidx, _)) = self.decode_handle(stream_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (stream, os_handle) = match &self.entries[sidx].payload {
            LedgerPayload::StdStream { stream, os_handle } => (*stream, *os_handle),
            LedgerPayload::OsMemRegion { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetTlsSocket { .. }
            | LedgerPayload::NetListener { .. } => return ERR_WRONG_ORIGIN,
            _ => return ERR_WRONG_ORIGIN,
        };
        if !self.grants.contains(stream.capability()) {
            return ERR_UNAUTHORIZED;
        }
        let Ok((ridx, _)) = self.decode_handle(region_handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, logical_len) = match &self.entries[ridx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => (*base, *logical_len),
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetTlsSocket { .. }
            | LedgerPayload::NetListener { .. } => return ERR_WRONG_ORIGIN,
            _ => return ERR_WRONG_ORIGIN,
        };
        let (unit_off, unit_len) = (unit_off as usize, unit_len as usize);
        let byte_off = match unit_off.checked_mul(2) {
            Some(v) => v,
            None => return ERR_INVALID_BOUNDS,
        };
        let byte_len = match unit_len.checked_mul(2) {
            Some(v) => v,
            None => return ERR_INVALID_BOUNDS,
        };
        let byte_end = match byte_off.checked_add(byte_len) {
            Some(e) if e <= logical_len => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        if byte_len == 0 {
            return 0;
        }
        if byte_len > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Some(next_total) = self.written_total_bytes.checked_add(byte_len) else {
            return ERR_BUDGET;
        };
        if next_total > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        // Region memory is page-aligned and 2-byte offsets keep alignment,
        // but read unit-by-unit to stay safe under any future layout.
        let mut units = Vec::with_capacity(unit_len);
        for i in (byte_off..byte_end).step_by(2) {
            let lo = unsafe { core::ptr::read(base.add(i)) };
            let hi = unsafe { core::ptr::read(base.add(i + 1)) };
            units.push(u16::from_le_bytes([lo, hi]));
        }
        match backend.console_write16(stream, os_handle, &units, cancel) {
            Ok(n) => {
                let n = n.min(unit_len);
                self.written_total_bytes += n * 2;
                self.last_os_error = 0;
                n as i32
            }
            Err(CONSOLE_WRITE16_UNSUPPORTED) => ERR_INVALID_VALUE,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    /// PLAN-1040: probe ops bypass the handle ledger (their fds are raw
    /// kernel numbers the guest owns explicitly) but keep the pre-OS
    /// checks: dirfd must be `AT_FDCWD`, the path bounded, the per-run
    /// probe byte budget enforced, and std fds never closed.
    fn op_probe_openat(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        dirfd: i32,
        path: &[u8],
        flags: i32,
        mode: i32,
    ) -> i32 {
        if dirfd != PROBE_AT_FDCWD {
            return ERR_INVALID_VALUE;
        }
        if path.is_empty() || path.len() > MAX_PROBE_PATH_BYTES || path.contains(&0) {
            return ERR_INVALID_BOUNDS;
        }
        if flags == 0 || mode < 0 {
            return ERR_INVALID_VALUE;
        }
        match backend.probe_openat(dirfd, path, flags, mode) {
            Ok(raw) => raw,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_probe_write_fd(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        fd: i32,
        bytes: &[u8],
    ) -> i32 {
        if fd <= 0 {
            return ERR_INVALID_VALUE;
        }
        if bytes.len() > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Some(next) = self.probe_written_total.checked_add(bytes.len()) else {
            return ERR_BUDGET;
        };
        if next > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        match backend.probe_write_fd(fd, bytes) {
            Ok(raw) => {
                self.probe_written_total = next;
                raw
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_probe_close(&mut self, backend: &mut dyn PlatformIoBackend, fd: i32) -> i32 {
        if fd <= 2 {
            // never hand the guest its own std streams to close
            return ERR_INVALID_VALUE;
        }
        match backend.probe_close(fd) {
            Ok(raw) => raw,
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_std_stream(&mut self, backend: &mut dyn PlatformIoBackend, stream: StreamKind) -> i32 {
        if self.entries.len() >= MAX_LEDGER_HANDLES {
            return ERR_BUDGET;
        }
        match backend.std_handle(stream) {
            Ok(os_handle) => {
                let gen = self.bump_gen();
                let idx = self.entries.len();
                self.entries.push(LedgerEntry {
                    generation: gen,
                    owner: OwnerKind::GuestAv,
                    session_id: self.session_id,
                    payload: LedgerPayload::StdStream { stream, os_handle },
                });
                Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_write_some(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        bytes: &[u8],
        offset: usize,
        len: usize,
        slice_mode: bool,
        cancel: &CancelFlag,
    ) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (stream, os_handle) = match &self.entries[idx].payload {
            LedgerPayload::StdStream { stream, os_handle } => (*stream, *os_handle),
            LedgerPayload::OsMemRegion { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetTlsSocket { .. }
            | LedgerPayload::NetListener { .. } => return ERR_WRONG_ORIGIN,
            _ => return ERR_WRONG_ORIGIN,
        };
        if !self.grants.contains(stream.capability()) {
            return ERR_UNAUTHORIZED;
        }
        let end = match offset.checked_add(len) {
            Some(e) if e <= bytes.len() => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        let target = &bytes[offset..end];
        if target.len() > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Some(next_total) = self.written_total_bytes.checked_add(target.len()) else {
            return ERR_BUDGET;
        };
        if next_total > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        if slice_mode && offset > bytes.len() {
            return ERR_INVALID_BOUNDS;
        }
        match backend.write_some(stream, os_handle, target, cancel) {
            Ok(n) => {
                let n = n.min(target.len());
                self.written_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_mem_alloc(&mut self, backend: &mut dyn PlatformIoBackend, len: i32) -> i32 {
        if len <= 0 {
            return ERR_INVALID_BOUNDS;
        }
        if self.entries.len() >= MAX_LEDGER_HANDLES {
            return ERR_BUDGET;
        }
        let logical_len = len as usize;
        let (page_size, _) = backend.system_info();
        if page_size == 0 || !page_size.is_power_of_two() {
            return ERR_OS_FAILED;
        }
        let ps = page_size as usize;
        let Some(aligned) = logical_len.checked_add(ps - 1).map(|x| x & !(ps - 1)) else {
            return ERR_INVALID_BOUNDS;
        };
        let Some(next_live) = self.live_mapped_bytes.checked_add(aligned) else {
            return ERR_BUDGET;
        };
        if next_live > MAX_OS_REGION_BYTES {
            return ERR_BUDGET;
        }
        match backend.virtual_alloc(aligned) {
            Ok(base) => {
                self.live_mapped_bytes = next_live;
                self.last_os_error = 0;
                let gen = self.bump_gen();
                let epoch = self.bump_epoch();
                let idx = self.entries.len();
                self.entries.push(LedgerEntry {
                    generation: gen,
                    owner: OwnerKind::GuestAv,
                    session_id: self.session_id,
                    payload: LedgerPayload::OsMemRegion {
                        base,
                        logical_len,
                        mapped_len: aligned,
                        borrow_count: 0,
                        released: false,
                        epoch,
                        buf_len: 0,
                        cursor: 0,
                    },
                });
                Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
            }
            Err(err) => {
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_mem_free(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, mapped_len) = match &self.entries[idx].payload {
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetTlsSocket { .. }
            | LedgerPayload::NetListener { .. } => return ERR_WRONG_ORIGIN,

            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion { borrow_count, .. } if *borrow_count > 0 => {
                return ERR_BORROWED
            }
            LedgerPayload::OsMemRegion {
                base, mapped_len, ..
            } => (*base, *mapped_len),
            _ => return ERR_WRONG_ORIGIN,
        };
        match backend.virtual_free(base, mapped_len) {
            Ok(()) => {
                if let LedgerPayload::OsMemRegion { released, .. } = &mut self.entries[idx].payload
                {
                    *released = true;
                }
                self.live_mapped_bytes = self.live_mapped_bytes.saturating_sub(mapped_len);
                // PLAN-1041: a successful release is not an OS write/query
                // — keep the last io error observable (an error-path free
                // after a failed write must not erase out_last_error()).
                0
            }
            Err(err) => {
                // OS release failed: preserve original owner, generation, and released=false!
                self.last_os_error = err;
                ERR_OS_FAILED
            }
        }
    }

    fn op_mem_len(&self, handle: i32, mapped: bool) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match &self.entries[idx].payload {
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetListener { .. } => ERR_WRONG_ORIGIN,

            LedgerPayload::OsMemRegion { released: true, .. } => ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion {
                logical_len,
                mapped_len,
                ..
            } => {
                let v = if mapped { *mapped_len } else { *logical_len };
                i32::try_from(v).unwrap_or(ERR_INVALID_BOUNDS)
            }
            _ => ERR_WRONG_ORIGIN,
        }
    }

    fn op_mem_borrow(&mut self, handle: i32, acquire: bool) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match &mut self.entries[idx].payload {
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetListener { .. } => ERR_WRONG_ORIGIN,

            LedgerPayload::OsMemRegion { released: true, .. } => ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion { borrow_count, .. } => {
                if acquire {
                    let Some(next) = borrow_count.checked_add(1) else {
                        return ERR_BUDGET;
                    };
                    *borrow_count = next;
                    *borrow_count as i32
                } else {
                    let Some(prev) = borrow_count.checked_sub(1) else {
                        return ERR_INVALID_BOUNDS;
                    };
                    *borrow_count = prev;
                    *borrow_count as i32
                }
            }
            _ => ERR_WRONG_ORIGIN,
        }
    }

    fn op_mem_write_u8(&mut self, handle: i32, offset: i32, byte: i32) -> i32 {
        if !(0..=255).contains(&byte) {
            return ERR_INVALID_VALUE;
        }
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match &self.entries[idx].payload {
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetListener { .. } => ERR_WRONG_ORIGIN,

            LedgerPayload::OsMemRegion { released: true, .. } => ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion {
                base, logical_len, ..
            } => {
                if offset < 0 || (offset as usize) >= *logical_len {
                    return ERR_INVALID_BOUNDS;
                }
                unsafe {
                    core::ptr::write(base.add(offset as usize), byte as u8);
                }
                0
            }
            _ => ERR_WRONG_ORIGIN,
        }
    }

    fn op_mem_read_u8(&self, handle: i32, offset: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match &self.entries[idx].payload {
            LedgerPayload::StdStream { .. }
            | LedgerPayload::NetSocket { .. }
            | LedgerPayload::NetListener { .. } => ERR_WRONG_ORIGIN,

            LedgerPayload::OsMemRegion { released: true, .. } => ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion {
                base, logical_len, ..
            } => {
                if offset < 0 || (offset as usize) >= *logical_len {
                    return ERR_INVALID_BOUNDS;
                }
                let val = unsafe { core::ptr::read(base.add(offset as usize)) };
                val as i32
            }
            _ => ERR_WRONG_ORIGIN,
        }
    }

    // -----------------------------------------------------------------------
    // PLAN-1147 T-03: byte-buffer ledger state + generation-checked ranges.
    //
    // A byte buffer IS an OS memory region (opaque `int` handle) plus three
    // ledger fields: `epoch` (generation), `buf_len` (logical length, always
    // <= the region's capacity) and `cursor`. A "range" (checked view) is the
    // four-tuple `(handle, epoch, off, len)`; the platform layer re-checks
    // handle validity, release state, origin, generation AND bounds on every
    // access, in that order, before touching a byte:
    //   -2 invalid handle, -6 already released, -3 wrong origin (file /
    //      socket / stream handle), -12 stale (epoch mismatch), -4 bounds,
    //      -7 value. A rejected access never reads or writes a byte.
    // -----------------------------------------------------------------------

    /// The live memory region behind `handle` (released / foreign origin
    /// named before anything else).
    fn live_region(&mut self, handle: i32) -> Result<&mut LedgerPayload, i32> {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return Err(ERR_INVALID_HANDLE);
        };
        let payload = &mut self.entries[idx].payload;
        match payload {
            LedgerPayload::OsMemRegion { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            LedgerPayload::OsMemRegion { .. } => Ok(payload),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    /// The live region behind `handle` whose generation equals `epoch`
    /// (a range access with a range taken under another generation is
    /// `ERR_STALE`).
    fn region_at_epoch(&mut self, handle: i32, epoch: i32) -> Result<&mut LedgerPayload, i32> {
        let payload = self.live_region(handle)?;
        if let LedgerPayload::OsMemRegion { epoch: cur, .. } = payload {
            if epoch <= 0 || *cur != epoch as u32 {
                return Err(ERR_STALE);
            }
        }
        Ok(payload)
    }

    /// Bounds of `[off, off + len)` against the region capacity (a
    /// zero-length range at `off == capacity` is in bounds).
    fn range_in_bounds(cap: usize, off: i32, len: i32) -> bool {
        if off < 0 || len < 0 {
            return false;
        }
        match (off as usize).checked_add(len as usize) {
            Some(end) => end <= cap,
            None => false,
        }
    }

    // ---- PLAN-1147 T-06: the explicitly authorized transfer budget --------

    /// Opens one transfer instance. `limit` 0 selects the default 16 MiB; a
    /// negative limit or a nested open is named refusal. While open, file
    /// and network I/O charge THIS limit instead of the frozen 1 MiB run
    /// budget (the global totals are not consumed by the transfer path).
    fn op_transfer_begin(&mut self, limit: i32) -> i32 {
        if self.transfer.is_some() || limit < 0 {
            return ERR_INVALID_VALUE;
        }
        let limit = if limit == 0 {
            TransferBudget::DEFAULT_LIMIT
        } else {
            limit as usize
        };
        self.transfer = Some(TransferBudget {
            limit,
            file_bytes: 0,
            net_bytes: 0,
        });
        0
    }

    fn op_transfer_end(&mut self) -> i32 {
        if self.transfer.take().is_some() {
            0
        } else {
            ERR_INVALID_VALUE
        }
    }

    /// `what`: 0 = limit, 1 = file bytes moved, 2 = net bytes moved.
    fn op_transfer_stat(&mut self, what: i32) -> i32 {
        let Some(t) = self.transfer.as_ref() else {
            return ERR_INVALID_VALUE;
        };
        let value = match what {
            0 => t.limit,
            1 => t.file_bytes,
            2 => t.net_bytes,
            _ => return ERR_INVALID_VALUE,
        };
        i32::try_from(value).unwrap_or(i32::MAX)
    }

    /// Charges a request against the active transfer; `Some(err)` means the
    /// request must fail. Returns `None` when no transfer is open (the caller
    /// then applies the frozen run budget). `kind`: 0 file read, 1 file
    /// write, 2 network.
    fn transfer_charge(&mut self, kind: u8, requested: usize) -> Option<i32> {
        let t = self.transfer.as_mut()?;
        let used = if kind == 2 { t.net_bytes } else { t.file_bytes };
        let next = used.saturating_add(requested);
        if next > t.limit {
            return Some(ERR_BUDGET);
        }
        if kind == 2 {
            t.net_bytes = next;
        } else {
            t.file_bytes = next;
        }
        None
    }

    /// `what`: 0 = capacity, 1 = length, 2 = cursor.
    fn op_mem_buf_stat(&mut self, handle: i32, what: i32) -> i32 {
        let payload = match self.live_region(handle) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            logical_len: cap,
            buf_len,
            cursor,
            ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        let v = match what {
            0 => *cap,
            1 => *buf_len,
            2 => *cursor,
            _ => return ERR_INVALID_VALUE,
        };
        i32::try_from(v).unwrap_or(ERR_INVALID_BOUNDS)
    }

    fn op_mem_buf_set_len(&mut self, handle: i32, len: i32) -> i32 {
        let payload = match self.live_region(handle) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            base,
            logical_len: cap,
            buf_len,
            cursor,
            ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if len < 0 || len as usize > *cap {
            return ERR_INVALID_BOUNDS;
        }
        let len = len as usize;
        // A shrink zeroes the vacated tail so a later re-growth exposes
        // zeros, never bytes of the previous contents.
        if len < *buf_len {
            // SAFETY: `[len, buf_len)` lies inside the mapped `cap` bytes.
            unsafe {
                core::ptr::write_bytes(base.add(len), 0, *buf_len - len);
            }
        }
        *buf_len = len;
        if *cursor > len {
            *cursor = len;
        }
        0
    }

    fn op_mem_buf_set_pos(&mut self, handle: i32, pos: i32) -> i32 {
        let payload = match self.live_region(handle) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            buf_len, cursor, ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if pos < 0 || pos as usize > *buf_len {
            return ERR_INVALID_BOUNDS;
        }
        *cursor = pos as usize;
        0
    }

    fn op_mem_buf_epoch(&mut self, handle: i32) -> i32 {
        let payload = match self.live_region(handle) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion { epoch, .. } = payload else {
            return ERR_WRONG_ORIGIN;
        };
        *epoch as i32
    }

    fn op_mem_buf_reset(&mut self, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let payload = match &mut self.entries[idx].payload {
            LedgerPayload::OsMemRegion { released: true, .. } => return ERR_ALREADY_RELEASED,
            LedgerPayload::OsMemRegion { .. } => &mut self.entries[idx].payload,
            _ => return ERR_WRONG_ORIGIN,
        };
        let LedgerPayload::OsMemRegion {
            base,
            logical_len: cap,
            borrow_count,
            buf_len,
            cursor,
            ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if *borrow_count > 0 {
            return ERR_BORROWED;
        }
        // SAFETY: the whole `cap` range is mapped for this region.
        unsafe {
            // `*base`: the region's base pointer itself (passing the
            // `&mut *mut u8` binding would coerce to `*mut *mut u8` and
            // zero the LEDGER ENTRY, not the region).
            core::ptr::write_bytes(*base, 0, *cap);
        }
        *buf_len = 0;
        *cursor = 0;
        let next = self.bump_epoch();
        if let LedgerPayload::OsMemRegion { epoch, .. } = &mut self.entries[idx].payload {
            *epoch = next;
        }
        next as i32
    }

    fn op_mem_view_check(&mut self, handle: i32, epoch: i32, off: i32, len: i32) -> i32 {
        let payload = match self.region_at_epoch(handle, epoch) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            logical_len: cap, ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if Self::range_in_bounds(*cap, off, len) {
            0
        } else {
            ERR_INVALID_BOUNDS
        }
    }

    fn op_mem_view_read_u8(&mut self, handle: i32, epoch: i32, off: i32) -> i32 {
        let payload = match self.region_at_epoch(handle, epoch) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            base,
            logical_len: cap,
            ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if off < 0 || off as usize >= *cap {
            return ERR_INVALID_BOUNDS;
        }
        // SAFETY: the region is mapped for `cap` bytes and `off < cap`.
        unsafe { core::ptr::read(base.add(off as usize)) as i32 }
    }

    fn op_mem_view_write_u8(&mut self, handle: i32, epoch: i32, off: i32, byte: i32) -> i32 {
        if !(0..=255).contains(&byte) {
            return ERR_INVALID_VALUE;
        }
        let payload = match self.region_at_epoch(handle, epoch) {
            Ok(p) => p,
            Err(err) => return err,
        };
        let LedgerPayload::OsMemRegion {
            base,
            logical_len: cap,
            ..
        } = payload
        else {
            return ERR_WRONG_ORIGIN;
        };
        if off < 0 || off as usize >= *cap {
            return ERR_INVALID_BOUNDS;
        }
        // SAFETY: the region is mapped for `cap` bytes and `off < cap`.
        unsafe {
            core::ptr::write(base.add(off as usize), byte as u8);
        }
        0
    }

    // -----------------------------------------------------------------------
    // PLAN-973 system-resource ledger ops
    // -----------------------------------------------------------------------

    /// Map a backend error to the guest sentinel: named-unsupported stays
    /// distinct from a real OS failure (V-DETAIL-02 state separation).
    fn os_fail(&mut self, err: u32) -> i32 {
        if err == PROBE_UNSUPPORTED {
            return ERR_UNSUPPORTED;
        }
        self.last_os_error = err;
        ERR_OS_FAILED
    }

    fn insert_entry(&mut self, payload: LedgerPayload) -> i32 {
        if self.entries.len() >= MAX_LEDGER_HANDLES {
            return ERR_BUDGET;
        }
        let gen = self.bump_gen();
        let idx = self.entries.len();
        self.entries.push(LedgerEntry {
            generation: gen,
            owner: OwnerKind::GuestAv,
            session_id: self.session_id,
            payload,
        });
        Self::encode_handle(idx, gen).unwrap_or(ERR_BUDGET)
    }

    /// Borrow the (base, logical_len) of a live OS memory region.
    fn region_base(&self, handle: i32) -> Result<(*mut u8, usize), i32> {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return Err(ERR_INVALID_HANDLE);
        };
        match &self.entries[idx].payload {
            LedgerPayload::OsMemRegion {
                base,
                logical_len,
                released: false,
                ..
            } => Ok((*base, *logical_len)),
            LedgerPayload::OsMemRegion { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    /// Read UTF-16LE units out of a region (paths/values staged by the
    /// shared Auto layer). `reject_nul` enforces the no-NUL path rule
    /// BEFORE any OS call (zero side effects on rejection — V-02).
    fn units_from_region(
        &self,
        handle: i32,
        uoff: i32,
        ulen: i32,
        reject_nul: bool,
    ) -> Result<Vec<u16>, i32> {
        if uoff < 0 || ulen < 0 {
            return Err(ERR_INVALID_BOUNDS);
        }
        let (base, logical) = self.region_base(handle)?;
        let byte_off = (uoff as usize) * 2;
        let byte_len = (ulen as usize) * 2;
        let byte_end = match byte_off.checked_add(byte_len) {
            Some(e) if e <= logical => e,
            _ => return Err(ERR_INVALID_BOUNDS),
        };
        if byte_len > MAX_PLATFORM_CALL_BYTES {
            return Err(ERR_BUDGET);
        }
        let mut units = Vec::with_capacity(ulen as usize);
        for i in (byte_off..byte_end).step_by(2) {
            let lo = unsafe { core::ptr::read(base.add(i)) };
            let hi = unsafe { core::ptr::read(base.add(i + 1)) };
            let u = u16::from_le_bytes([lo, hi]);
            if reject_nul && u == 0 {
                return Err(ERR_INVALID_VALUE);
            }
            units.push(u);
        }
        Ok(units)
    }

    fn write_units_to_region(&mut self, handle: i32, uoff: i32, units: &[u16]) -> Result<(), i32> {
        if uoff < 0 {
            return Err(ERR_INVALID_BOUNDS);
        }
        let (base, logical) = self.region_base(handle)?;
        let byte_off = (uoff as usize) * 2;
        let byte_len = units.len() * 2;
        let byte_end = match byte_off.checked_add(byte_len) {
            Some(e) if e <= logical => e,
            _ => return Err(ERR_INVALID_BOUNDS),
        };
        for (k, i) in (byte_off..byte_end).step_by(2).enumerate() {
            let [lo, hi] = units[k].to_le_bytes();
            unsafe {
                core::ptr::write(base.add(i), lo);
                core::ptr::write(base.add(i + 1), hi);
            }
        }
        Ok(())
    }

    fn write_bytes_to_region(&mut self, handle: i32, off: i32, bytes: &[u8]) -> Result<(), i32> {
        if off < 0 {
            return Err(ERR_INVALID_BOUNDS);
        }
        let (base, logical) = self.region_base(handle)?;
        let end = match (off as usize).checked_add(bytes.len()) {
            Some(e) if e <= logical => e,
            _ => return Err(ERR_INVALID_BOUNDS),
        };
        for (k, i) in (off as usize..end).enumerate() {
            unsafe { core::ptr::write(base.add(i), bytes[k]) };
        }
        Ok(())
    }

    fn op_file_open_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        uoff: i32,
        ulen: i32,
        flags: i32,
    ) -> i32 {
        let units = match self.units_from_region(region, uoff, ulen, true) {
            Ok(u) => u,
            Err(code) => return code,
        };
        if units.is_empty() || units.len() > MAX_PROBE_PATH_BYTES {
            return ERR_INVALID_BOUNDS;
        }
        match backend.file_open_w16(&units, flags) {
            Ok(os_handle) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsFile {
                    os_handle,
                    last64_hi: 0,
                    closed: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_open_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        path: &[u8],
        flags: i32,
    ) -> i32 {
        if path.is_empty() || path.len() > MAX_PROBE_PATH_BYTES || path.contains(&0) {
            return ERR_INVALID_BOUNDS;
        }
        if flags & (OPEN_READ | OPEN_WRITE | OPEN_APPEND) == 0 {
            return ERR_INVALID_VALUE;
        }
        match backend.file_open_bytes(path, flags) {
            Ok(os_handle) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsFile {
                    os_handle,
                    last64_hi: 0,
                    closed: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    /// Decode a file-op target: file handles plus (read ops only) stdin.
    fn file_target(&self, handle: i32, for_read: bool) -> Result<(usize, Option<StreamKind>), i32> {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return Err(ERR_INVALID_HANDLE);
        };
        match &self.entries[idx].payload {
            LedgerPayload::OsFile {
                os_handle,
                closed: false,
                ..
            } => Ok((*os_handle, None)),
            LedgerPayload::OsFile { closed: true, .. } => Err(ERR_ALREADY_RELEASED),
            LedgerPayload::StdStream { stream, os_handle } if for_read => {
                if *stream == StreamKind::Stdin {
                    Ok((*os_handle, Some(*stream)))
                } else {
                    Err(ERR_WRONG_ORIGIN)
                }
            }
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    fn op_file_read_some(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        off: i32,
        len: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if off < 0 || len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let len_us = len as usize;
        if len_us > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok(target) = self.file_target(handle, true) else {
            return ERR_INVALID_HANDLE;
        };
        let (os_handle, stream) = target;
        if let Some(s) = stream {
            if !self.grants.contains(s.capability()) {
                return ERR_UNAUTHORIZED;
            }
        }
        let Ok((base, logical)) = self.region_base(region) else {
            return ERR_WRONG_ORIGIN;
        };
        match (off as usize).checked_add(len_us) {
            Some(e) if e <= logical => {}
            _ => return ERR_INVALID_BOUNDS,
        }
        if len_us == 0 {
            return 0; // a zero-capacity read never implies EOF
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(0, len_us) {
                return err;
            }
        } else {
            let Some(next_total) = self.read_total_bytes.checked_add(len_us) else {
                return ERR_BUDGET;
            };
            if next_total > MAX_PLATFORM_RUN_BYTES {
                return ERR_BUDGET;
            }
        }
        let slice = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), len_us) };
        match backend.file_read_some(os_handle, slice, cancel) {
            Ok(n) => {
                let n = n.min(len_us);
                self.read_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_write_some(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        off: i32,
        len: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if off < 0 || len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let len_us = len as usize;
        if len_us > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok(target) = self.file_target(handle, false) else {
            return ERR_WRONG_ORIGIN;
        };
        let (os_handle, _) = target;
        let Ok((base, logical)) = self.region_base(region) else {
            return ERR_WRONG_ORIGIN;
        };
        match (off as usize).checked_add(len_us) {
            Some(e) if e <= logical => {}
            _ => return ERR_INVALID_BOUNDS,
        }
        if len_us == 0 {
            return 0;
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(1, len_us) {
                return err;
            }
        } else {
            let Some(next_total) = self.written_total_bytes.checked_add(len_us) else {
                return ERR_BUDGET;
            };
            if next_total > MAX_PLATFORM_RUN_BYTES {
                return ERR_BUDGET;
            }
        }
        let slice = unsafe { core::slice::from_raw_parts(base.add(off as usize), len_us) };
        match backend.file_write_some(os_handle, slice, cancel) {
            Ok(n) => {
                let n = n.min(len_us);
                self.written_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_seek(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        origin: i32,
        lo: i32,
        hi: i32,
    ) -> i32 {
        if !(0..=2).contains(&origin) {
            return ERR_INVALID_VALUE;
        }
        let Ok(target) = self.file_target(handle, false) else {
            return ERR_WRONG_ORIGIN;
        };
        let (os_handle, _) = target;
        let offset = ((hi as i64) << 32) | (lo as u32 as u64) as i64;
        match backend.file_seek(os_handle, origin, offset) {
            Ok(pos) => {
                if let Ok((idx, _)) = self.decode_handle(handle) {
                    if let LedgerPayload::OsFile { last64_hi, .. } = &mut self.entries[idx].payload
                    {
                        *last64_hi = (pos as u64 >> 32) as u32;
                    }
                }
                self.last_os_error = 0;
                pos as u32 as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_hi(&self, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match &self.entries[idx].payload {
            LedgerPayload::OsFile { last64_hi, .. } => *last64_hi as i32,
            _ => ERR_WRONG_ORIGIN,
        }
    }

    fn op_file_query(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        query: FileQuery,
    ) -> i32 {
        let Ok(target) = self.file_target(handle, false) else {
            return ERR_WRONG_ORIGIN;
        };
        let (os_handle, _) = target;
        let result = match query {
            FileQuery::Tell => backend.file_tell(os_handle).map(|v| v as u64),
            FileQuery::Size => backend.file_size(os_handle),
            FileQuery::MtimeMs => backend.file_mtime_ms(os_handle).map(|v| v as u64),
        };
        match result {
            Ok(v) => {
                if let Ok((idx, _)) = self.decode_handle(handle) {
                    if let LedgerPayload::OsFile { last64_hi, .. } = &mut self.entries[idx].payload
                    {
                        *last64_hi = (v >> 32) as u32;
                    }
                }
                self.last_os_error = 0;
                v as u32 as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_flush_close(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        close: bool,
    ) -> i32 {
        let Ok(target) = self.file_target(handle, false) else {
            return ERR_WRONG_ORIGIN;
        };
        let (os_handle, _) = target;
        let result = if close {
            backend.file_close(os_handle)
        } else {
            backend.file_flush(os_handle)
        };
        match result {
            Ok(()) => {
                if close {
                    if let Ok((idx, _)) = self.decode_handle(handle) {
                        if let LedgerPayload::OsFile { closed, .. } = &mut self.entries[idx].payload
                        {
                            *closed = true;
                        }
                    }
                }
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn check_path_units(&self, units: &[u16]) -> bool {
        !units.is_empty() && units.len() <= MAX_PROBE_PATH_BYTES
    }

    fn check_path_bytes(&self, path: &[u8]) -> bool {
        !path.is_empty() && path.len() <= MAX_PROBE_PATH_BYTES && !path.contains(&0)
    }

    fn op_path_units(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        uoff: i32,
        ulen: i32,
        op: PathUnitOp,
    ) -> i32 {
        let Ok(units) = self.units_from_region(region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&units) {
            return ERR_INVALID_BOUNDS;
        }
        let result = match op {
            PathUnitOp::Attrs => backend.path_attrs_w16(&units).map(|v| v as u64),
            PathUnitOp::Delete => backend.file_delete_w16(&units).map(|_| {
                self.unmark_staged_w16(&units);
                0
            }),
            PathUnitOp::DirCreate => backend.dir_create_w16(&units).map(|_| 0),
            PathUnitOp::DirDelete => backend.dir_delete_w16(&units).map(|_| 0),
        };
        match result {
            Ok(v) => {
                self.last_os_error = 0;
                v as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_path_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        path: &[u8],
        op: PathBytesOp,
    ) -> i32 {
        if !self.check_path_bytes(path) {
            return ERR_INVALID_BOUNDS;
        }
        let result = match op {
            PathBytesOp::Attrs => backend.path_attrs_bytes(path).map(|v| v as u64),
            PathBytesOp::Delete => backend.file_delete_bytes(path).map(|_| 0),
            PathBytesOp::DirCreate => backend.dir_create_bytes(path).map(|_| 0),
            PathBytesOp::DirDelete => backend.dir_delete_bytes(path).map(|_| 0),
        };
        match result {
            Ok(v) => {
                self.last_os_error = 0;
                v as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_replace_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        s_region: i32,
        s_off: i32,
        s_len: i32,
        d_region: i32,
        d_off: i32,
        d_len: i32,
    ) -> i32 {
        let Ok(src) = self.units_from_region(s_region, s_off, s_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        let Ok(dst) = self.units_from_region(d_region, d_off, d_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&src) || !self.check_path_units(&dst) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.file_replace_w16(&src, &dst) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    /// PLAN-1147 T-07 (ruling 3): publish `src` onto `dst`.
    /// `mode` 0 = overwrite (atomic replace), 1 = fail-if-exists (atomic
    /// no-clobber commit). The source MUST be a staging file next to the
    /// target: publishing across directories is refused (-7), which is what
    /// keeps the commit atomic on one filesystem.
    #[allow(clippy::too_many_arguments)]
    fn op_file_publish_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        s_region: i32,
        s_off: i32,
        s_len: i32,
        d_region: i32,
        d_off: i32,
        d_len: i32,
        mode: i32,
    ) -> i32 {
        if !(0..=1).contains(&mode) {
            return ERR_INVALID_VALUE;
        }
        let Ok(src) = self.units_from_region(s_region, s_off, s_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        let Ok(dst) = self.units_from_region(d_region, d_off, d_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&src) || !self.check_path_units(&dst) {
            return ERR_INVALID_BOUNDS;
        }
        // Same-directory staging: compare the parent directories textually
        // (case-insensitively on Windows, where both spellings are /-free
        // here). A relative/absolute mix is refused, not guessed.
        let parent = |units: &[u16]| -> Option<String> {
            let mut cut = None;
            for (i, unit) in units.iter().enumerate() {
                if *unit == 0 {
                    break;
                }
                if *unit == 92u16 || *unit == u16::from(b'/') {
                    cut = Some(i);
                }
            }
            cut.map(|i| String::from_utf16_lossy(&units[..i]).to_lowercase())
        };
        match (parent(&src), parent(&dst)) {
            (Some(a), Some(b)) if a == b => {}
            _ => return ERR_INVALID_VALUE,
        }
        match backend.file_publish_w16(&src, &dst, mode as u32) {
            Ok(()) => {
                self.unmark_staged_w16(&src);
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    /// PLAN-1180 T-03: register a staging path before writing so post-run /
    /// cancel teardown unlinks it if atomic publish never succeeded.
    fn op_file_stage_register_w16(&mut self, region: i32, uoff: i32, ulen: i32) -> i32 {
        let Ok(units) = self.units_from_region(region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&units) {
            return ERR_INVALID_BOUNDS;
        }
        let key = w16_norm_key(&units);
        if !self.staged_paths.iter().any(|p| w16_norm_key(p) == key) {
            self.staged_paths.push(units);
        }
        0
    }

    fn unmark_staged_w16(&mut self, units: &[u16]) {
        let key = w16_norm_key(units);
        self.staged_paths.retain(|p| w16_norm_key(p) != key);
    }

    #[allow(clippy::too_many_arguments)]
    fn op_file_read_some_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        off: i32,
        len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if len < 0 || len as usize > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok((os_h, _)) = self.file_target(handle, false) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, cap) = match self.region_base(region) {
            Ok(v) => v,
            Err(code) => return code,
        };
        if off < 0 || (off as usize).saturating_add(len as usize) > cap {
            return ERR_INVALID_BOUNDS;
        }
        let rlen = len as usize;
        if rlen == 0 {
            return 0;
        }
        if let Ok(now) = backend.clock_mono_ms() {
            if now >= deadline_ms {
                return ERR_TIMEOUT;
            }
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(0, rlen) {
                return err;
            }
        } else if self.read_total_bytes.saturating_add(rlen) > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), rlen) };
        match backend.file_read_some_deadline(os_h, buf, deadline_ms, cancel) {
            Ok(n) => {
                let n = n.min(rlen);
                if self.transfer.is_none() {
                    self.read_total_bytes += n;
                }
                self.last_os_error = 0;
                n as i32
            }
            Err(e) if e == u32::MAX - 1 => ERR_TIMEOUT,
            Err(err) => self.os_fail(err),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_file_write_some_deadline(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        off: i32,
        len: i32,
        deadline_lo: i32,
        deadline_hi: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
        if deadline_ms < 0 {
            return ERR_INVALID_VALUE;
        }
        if len < 0 || len as usize > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok((os_h, _)) = self.file_target(handle, true) else {
            return ERR_INVALID_HANDLE;
        };
        let (base, cap) = match self.region_base(region) {
            Ok(v) => v,
            Err(code) => return code,
        };
        if off < 0 || (off as usize).saturating_add(len as usize) > cap {
            return ERR_INVALID_BOUNDS;
        }
        let rlen = len as usize;
        if rlen == 0 {
            return 0;
        }
        if let Ok(now) = backend.clock_mono_ms() {
            if now >= deadline_ms {
                return ERR_TIMEOUT;
            }
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(1, rlen) {
                return err;
            }
        } else if self.written_total_bytes.saturating_add(rlen) > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { core::slice::from_raw_parts(base.add(off as usize), rlen) };
        match backend.file_write_some_deadline(os_h, buf, deadline_ms, cancel) {
            Ok(n) => {
                let n = n.min(rlen);
                if self.transfer.is_none() {
                    self.written_total_bytes += n;
                }
                self.last_os_error = 0;
                n as i32
            }
            Err(e) if e == u32::MAX - 1 => ERR_TIMEOUT,
            Err(err) => self.os_fail(err),
        }
    }

    fn op_file_replace_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        src: &[u8],
        dst: &[u8],
    ) -> i32 {
        if !self.check_path_bytes(src) || !self.check_path_bytes(dst) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.file_replace_bytes(src, dst) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_canonical_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        uoff: i32,
        ulen: i32,
        out_region: i32,
        out_cap: i32,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(units) = self.units_from_region(region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&units) {
            return ERR_INVALID_BOUNDS;
        }
        let mut scratch = vec![0u16; (out_cap as usize).min(MAX_PLATFORM_CALL_BYTES / 2)];
        match backend.canonical_w16(&units, &mut scratch) {
            Ok(n) => match self.write_units_to_region(out_region, 0, &scratch[..n]) {
                Ok(()) => {
                    self.last_os_error = 0;
                    n as i32
                }
                Err(code) => code,
            },
            Err(err) => self.os_fail(err),
        }
    }

    fn op_canonical_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        path: &[u8],
        out_region: i32,
        out_cap: i32,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        if !self.check_path_bytes(path) {
            return ERR_INVALID_BOUNDS;
        }
        let mut scratch = vec![0u8; (out_cap as usize).min(MAX_PLATFORM_CALL_BYTES)];
        match backend.canonical_bytes(path, &mut scratch) {
            Ok(n) => match self.write_bytes_to_region(out_region, 0, &scratch[..n]) {
                Ok(()) => {
                    self.last_os_error = 0;
                    n as i32
                }
                Err(code) => code,
            },
            Err(err) => self.os_fail(err),
        }
    }

    fn op_dir_open_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        uoff: i32,
        ulen: i32,
    ) -> i32 {
        let Ok(units) = self.units_from_region(region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&units) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.dir_open_w16(&units) {
            Ok((os_handle, pending)) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsDir {
                    os_handle,
                    pending,
                    closed: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_dir_next_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        out_region: i32,
        out_cap: i32,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (os_handle, pending) = match &mut self.entries[idx].payload {
            LedgerPayload::OsDir {
                os_handle,
                pending,
                closed: false,
            } => (*os_handle, pending.take()),
            LedgerPayload::OsDir { closed: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let name = if let Some(first) = pending {
            first
        } else {
            let mut scratch = vec![0u16; (out_cap as usize).clamp(1, 640)];
            match backend.dir_next_w16(os_handle, &mut scratch) {
                Ok(0) => return 0,
                Ok(n) => scratch.truncate(n),
                Err(err) => return self.os_fail(err),
            }
            scratch
        };
        if name.len() > out_cap as usize {
            return ERR_INVALID_BOUNDS;
        }
        match self.write_units_to_region(out_region, 0, &name) {
            Ok(()) => {
                self.last_os_error = 0;
                name.len() as i32
            }
            Err(code) => code,
        }
    }

    fn op_dir_close(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let os_handle = match &mut self.entries[idx].payload {
            LedgerPayload::OsDir {
                os_handle,
                closed: false,
                ..
            } => *os_handle,
            LedgerPayload::OsDir { closed: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        match backend.dir_close(os_handle) {
            Ok(()) => {
                if let LedgerPayload::OsDir { closed, .. } = &mut self.entries[idx].payload {
                    *closed = true;
                }
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_dir_open_bytes(&mut self, backend: &mut dyn PlatformIoBackend, path: &[u8]) -> i32 {
        if !self.check_path_bytes(path) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.dir_open_bytes(path) {
            Ok(os_handle) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsDir {
                    os_handle,
                    pending: None,
                    closed: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_dir_fill_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        cap: i32,
    ) -> i32 {
        if cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let cap_us = (cap as usize).min(MAX_PLATFORM_CALL_BYTES);
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let os_handle = match &self.entries[idx].payload {
            LedgerPayload::OsDir {
                os_handle,
                closed: false,
                ..
            } => *os_handle,
            LedgerPayload::OsDir { closed: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        let Ok((base, logical)) = self.region_base(region) else {
            return ERR_WRONG_ORIGIN;
        };
        if cap_us == 0 || cap_us > logical {
            return ERR_INVALID_BOUNDS;
        }
        let Some(next_total) = self.read_total_bytes.checked_add(cap_us) else {
            return ERR_BUDGET;
        };
        if next_total > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        let slice = unsafe { core::slice::from_raw_parts_mut(base, cap_us) };
        match backend.dir_fill_bytes(os_handle, slice) {
            Ok(n) => {
                let n = n.min(cap_us);
                self.read_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_env_get_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        name_region: i32,
        n_off: i32,
        n_len: i32,
        out_region: i32,
        out_cap: i32,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(name) = self.units_from_region(name_region, n_off, n_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if name.is_empty() {
            return ERR_INVALID_BOUNDS;
        }
        let mut scratch = vec![0u16; (out_cap as usize).clamp(1, 32_768)];
        match backend.env_get_w16(&name, &mut scratch) {
            Ok(0) => {
                self.last_os_error = 0;
                0
            }
            Ok(n) => match self.write_units_to_region(out_region, 0, &scratch[..n]) {
                Ok(()) => {
                    self.last_os_error = 0;
                    n as i32
                }
                Err(code) => code,
            },
            Err(err) => self.os_fail(err),
        }
    }

    fn op_env_set_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        n_region: i32,
        n_off: i32,
        n_len: i32,
        v_region: i32,
        v_off: i32,
        v_len: i32,
    ) -> i32 {
        let Ok(name) = self.units_from_region(n_region, n_off, n_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if name.is_empty() {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(value) = self.units_from_region(v_region, v_off, v_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        match backend.env_set_w16(&name, &value) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_env_remove_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        n_region: i32,
        n_off: i32,
        n_len: i32,
    ) -> i32 {
        let Ok(name) = self.units_from_region(n_region, n_off, n_len, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if name.is_empty() {
            return ERR_INVALID_BOUNDS;
        }
        match backend.env_remove_w16(&name) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_env_get_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        out_region: i32,
        out_off: i32,
        out_cap: i32,
    ) -> i32 {
        if out_off < 0 || out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let cap_us = (out_cap as usize).min(MAX_PLATFORM_CALL_BYTES);
        let Ok((base, logical)) = self.region_base(out_region) else {
            return ERR_WRONG_ORIGIN;
        };
        match (out_off as usize).checked_add(cap_us) {
            Some(e) if e <= logical => {}
            _ => return ERR_INVALID_BOUNDS,
        }
        if cap_us == 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Some(next_total) = self.read_total_bytes.checked_add(cap_us) else {
            return ERR_BUDGET;
        };
        if next_total > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        let slice = unsafe { core::slice::from_raw_parts_mut(base.add(out_off as usize), cap_us) };
        match backend.env_get_bytes(slice) {
            Ok(n) => {
                let n = n.min(cap_us);
                self.read_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_clock(&mut self, backend: &mut dyn PlatformIoBackend, mono: bool) -> i32 {
        let result = if mono {
            backend.clock_mono_ms()
        } else {
            backend.clock_unix_ms()
        };
        match result {
            Ok(v) => {
                self.last_clock_hi = (v as u64 >> 32) as u32;
                v as u32 as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_sleep_ms(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        ms: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if ms < 0 {
            return ERR_INVALID_VALUE;
        }
        match backend.sleep_ms(ms as u32, cancel) {
            Ok(()) => 0,
            Err(err) => self.os_fail(err),
        }
    }

    fn op_rand_fill(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        off: i32,
        len: i32,
    ) -> i32 {
        if off < 0 || len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let len_us = len as usize;
        if len_us == 0 {
            return 0;
        }
        if len_us > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok((base, logical)) = self.region_base(region) else {
            return ERR_WRONG_ORIGIN;
        };
        match (off as usize).checked_add(len_us) {
            Some(e) if e <= logical => {}
            _ => return ERR_INVALID_BOUNDS,
        }
        if self.transfer.is_some() {
            if let Some(err) = self.transfer_charge(0, len_us) {
                return err;
            }
        } else {
            let Some(next_total) = self.read_total_bytes.checked_add(len_us) else {
                return ERR_BUDGET;
            };
            if next_total > MAX_PLATFORM_RUN_BYTES {
                return ERR_BUDGET;
            }
        }
        let slice = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), len_us) };
        match backend.rand_fill(slice) {
            Ok(()) => {
                self.read_total_bytes += len_us;
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_spawn_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        cmd_region: i32,
        uoff: i32,
        ulen: i32,
        mode: i32,
    ) -> i32 {
        let Ok(units) = self.units_from_region(cmd_region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if units.is_empty() {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_spawn_w16(&units, mode & 1 != 0) {
            Ok(spawn) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsProcess {
                    spawn,
                    released: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_spawn_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        argv_blob: &[u8],
        mode: i32,
    ) -> i32 {
        if argv_blob.is_empty() || argv_blob.len() > MAX_PLATFORM_CALL_BYTES {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_spawn_bytes(argv_blob, mode & 1 != 0) {
            Ok(spawn) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsProcess {
                    spawn,
                    released: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_spawn_in_dir_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        argv_blob: &[u8],
        dir: &[u8],
        mode: i32,
    ) -> i32 {
        if argv_blob.is_empty()
            || argv_blob.len() > MAX_PLATFORM_CALL_BYTES
            || dir.is_empty()
            || dir.len() > MAX_PLATFORM_CALL_BYTES
        {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_spawn_in_dir_bytes(argv_blob, dir, mode & 1 != 0) {
            Ok(spawn) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsProcess {
                    spawn,
                    released: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_io_stdin_read_some(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        off: i32,
        len: i32,
    ) -> i32 {
        if len < 0 || len as usize > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let (base, cap) = match self.region_base(region) {
            Ok(v) => v,
            Err(code) => return code,
        };
        if off < 0 || (off as usize).saturating_add(len as usize) > cap {
            return ERR_INVALID_BOUNDS;
        }
        let rlen = len as usize;
        if rlen == 0 {
            return 0;
        }
        if self.read_total_bytes.saturating_add(rlen) > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        let buf = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), rlen) };
        match backend.io_stdin_read_some(buf) {
            Ok(n) => {
                let n = n.min(rlen);
                self.read_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn proc_target(&self, handle: i32) -> Result<(usize, usize, usize, usize), i32> {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return Err(ERR_INVALID_HANDLE);
        };
        match &self.entries[idx].payload {
            LedgerPayload::OsProcess {
                spawn,
                released: false,
            } => Ok((spawn.process, spawn.job, spawn.out_read, spawn.err_read)),
            LedgerPayload::OsProcess { released: true, .. } => Err(ERR_ALREADY_RELEASED),
            _ => Err(ERR_WRONG_ORIGIN),
        }
    }

    /// Read captured child output with a bounded-wait loop (PeekNamedPipe +
    /// WaitForSingleObject slices — never busy polling). `0` = EOF on that
    /// pipe; `-11` = deadline with no data (the child is NOT killed here —
    /// `proc_wait` owns the kill contract). `timeout_ms < 0` waits forever.
    fn op_proc_pipe_read(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        which: i32,
        region: i32,
        off: i32,
        cap: i32,
        timeout_ms: i32,
        cancel: &CancelFlag,
    ) -> i32 {
        if !(1..=2).contains(&which) || off < 0 || cap <= 0 {
            return ERR_INVALID_VALUE;
        }
        let cap_us = (cap as usize).min(MAX_PLATFORM_CALL_BYTES);
        if cap_us == 0 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok((process, _job, out_read, err_read)) = self.proc_target(handle) else {
            return ERR_WRONG_ORIGIN;
        };
        let pipe = if which == 1 { out_read } else { err_read };
        if pipe == 0 {
            return ERR_INVALID_VALUE; // spawned without capture
        }
        let Ok((base, logical)) = self.region_base(region) else {
            return ERR_WRONG_ORIGIN;
        };
        match (off as usize).checked_add(cap_us) {
            Some(e) if e <= logical => {}
            _ => return ERR_INVALID_BOUNDS,
        }
        const SLICE_MS: i64 = 50;
        let deadline: Option<i64> = if timeout_ms < 0 {
            None
        } else {
            Some(timeout_ms as i64)
        };
        let mut waited: i64 = 0;
        loop {
            if CancelCheck::poll(cancel) {
                return self.os_fail(995);
            }
            let avail = match backend.pipe_avail(pipe) {
                Ok(n) => n,
                Err(err) => return self.os_fail(err),
            };
            if avail > 0 {
                let want = cap_us.min(avail);
                let Some(next_total) = self.read_total_bytes.checked_add(want) else {
                    return ERR_BUDGET;
                };
                if next_total > MAX_PLATFORM_RUN_BYTES {
                    return ERR_BUDGET;
                }
                let slice =
                    unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), want) };
                return match backend.file_read_some(pipe, slice, cancel) {
                    Ok(n) => {
                        let n = n.min(want);
                        self.read_total_bytes += n;
                        self.last_os_error = 0;
                        n as i32
                    }
                    Err(err) => self.os_fail(err),
                };
            }
            if let Some(dl) = deadline {
                if waited >= dl {
                    return ERR_TIMEOUT;
                }
            }
            let slice = SLICE_MS.min(deadline.map_or(SLICE_MS, |dl| (dl - waited).max(1)));
            match backend.wait_child(process, slice as i32) {
                Ok(true) => {
                    // child exited: buffered bytes may still drain
                    let avail = match backend.pipe_avail(pipe) {
                        Ok(n) => n,
                        Err(err) => return self.os_fail(err),
                    };
                    if avail == 0 {
                        return 0; // EOF
                    }
                }
                Ok(false) => {
                    waited += slice;
                }
                Err(err) => return self.os_fail(err),
            }
        }
    }

    /// Wait for the child; on timeout kill the whole job tree
    /// (grandchildren included) and settle before reporting `-11`.
    fn op_proc_wait(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        timeout_ms: i32,
    ) -> i32 {
        let Ok((process, job, _out, _err)) = self.proc_target(handle) else {
            return ERR_WRONG_ORIGIN;
        };
        match backend.wait_child(process, timeout_ms) {
            Ok(true) => match backend.child_exit_code(process) {
                Ok(code) => {
                    self.last_os_error = 0;
                    code
                }
                Err(err) => self.os_fail(err),
            },
            Ok(false) => {
                let _ = backend.kill_tree(job);
                let _ = backend.wait_child(process, -1);
                ERR_TIMEOUT
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_release(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let spawn = match &mut self.entries[idx].payload {
            LedgerPayload::OsProcess {
                spawn,
                released: false,
            } => *spawn,
            LedgerPayload::OsProcess { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        if let Ok(false) = backend.wait_child(spawn.process, 0) {
            let _ = backend.kill_tree(spawn.job);
            let _ = backend.wait_child(spawn.process, -1);
        }
        if spawn.in_write != 0 {
            let _ = backend.close_raw(spawn.in_write);
        }
        if spawn.out_read != 0 {
            let _ = backend.close_raw(spawn.out_read);
        }
        if spawn.err_read != 0 {
            let _ = backend.close_raw(spawn.err_read);
        }
        let _ = backend.close_raw(spawn.job);
        match backend.close_raw(spawn.process) {
            Ok(()) => {
                if let LedgerPayload::OsProcess { released, .. } = &mut self.entries[idx].payload {
                    *released = true;
                }
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_spawn_piped_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        cmd_region: i32,
        cmd_uoff: i32,
        cmd_units: i32,
    ) -> i32 {
        let units = match self.units_from_region(cmd_region, cmd_uoff, cmd_units, true) {
            Ok(u) => u,
            Err(e) => return e,
        };
        if units.is_empty() {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_spawn_piped_w16(&units) {
            Ok(spawn) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsProcess {
                    spawn,
                    released: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_spawn_piped_bytes(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        argv_blob: &[u8],
    ) -> i32 {
        match backend.proc_spawn_piped_bytes(argv_blob) {
            Ok(spawn) => {
                self.last_os_error = 0;
                self.insert_entry(LedgerPayload::OsProcess {
                    spawn,
                    released: false,
                })
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_pipe_write(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        region: i32,
        off: i32,
        len: i32,
        _timeout_ms: i32,
    ) -> i32 {
        if off < 0 || len < 0 {
            return ERR_INVALID_BOUNDS;
        }
        if (len as usize) > MAX_PLATFORM_CALL_BYTES {
            return ERR_BUDGET;
        }
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let in_write = match &self.entries[idx].payload {
            LedgerPayload::OsProcess {
                spawn,
                released: false,
            } => spawn.in_write,
            LedgerPayload::OsProcess { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        if in_write == 0 {
            return ERR_INVALID_VALUE;
        }
        let (base, logical) = match self.region_base(region) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let end = match (off as usize).checked_add(len as usize) {
            Some(e) if e <= logical => e,
            _ => return ERR_INVALID_BOUNDS,
        };
        let bytes = unsafe { core::slice::from_raw_parts(base.add(off as usize), end - (off as usize)) }.to_vec();
        let Some(next_total) = self.written_total_bytes.checked_add(bytes.len()) else {
            return ERR_BUDGET;
        };
        if next_total > MAX_PLATFORM_RUN_BYTES {
            return ERR_BUDGET;
        }
        match backend.proc_pipe_write(in_write, &bytes) {
            Ok(n) => {
                self.written_total_bytes += n;
                self.last_os_error = 0;
                n as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_pipe_close(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        which: i32,
    ) -> i32 {
        if which != 0 {
            return ERR_INVALID_VALUE;
        }
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let in_write = match &mut self.entries[idx].payload {
            LedgerPayload::OsProcess {
                spawn,
                released: false,
            } => {
                let iw = spawn.in_write;
                spawn.in_write = 0;
                iw
            }
            LedgerPayload::OsProcess { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        if in_write == 0 {
            return ERR_INVALID_VALUE;
        }
        match backend.close_raw(in_write) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_try_wait(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((process, _job, _out, _err)) = self.proc_target(handle) else {
            return ERR_WRONG_ORIGIN;
        };
        match backend.wait_child(process, 0) {
            Ok(true) => match backend.child_exit_code(process) {
                Ok(code) => {
                    self.last_os_error = 0;
                    code
                }
                Err(err) => self.os_fail(err),
            },
            Ok(false) => ERR_STILL_RUNNING,
            Err(err) => self.os_fail(err),
        }
    }

    fn op_proc_kill(&mut self, backend: &mut dyn PlatformIoBackend, handle: i32) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let (process, job, in_write) = match &mut self.entries[idx].payload {
            LedgerPayload::OsProcess {
                spawn,
                released: false,
            } => {
                let iw = spawn.in_write;
                spawn.in_write = 0;
                (spawn.process, spawn.job, iw)
            }
            LedgerPayload::OsProcess { released: true, .. } => return ERR_ALREADY_RELEASED,
            _ => return ERR_WRONG_ORIGIN,
        };
        if in_write != 0 {
            let _ = backend.close_raw(in_write);
        }
        let _ = backend.kill_tree(job);
        let _ = backend.wait_child(process, 5000);
        self.last_os_error = 0;
        0
    }

    fn op_signal_install(&mut self, backend: &mut dyn PlatformIoBackend, mask: i32) -> i32 {
        if !(0..=3).contains(&mask) {
            return ERR_INVALID_VALUE;
        }
        match backend.signal_install(mask) {
            Ok(()) => {
                self.signal_mask = mask;
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_signal_poll(&mut self, backend: &mut dyn PlatformIoBackend) -> i32 {
        backend.signal_poll() & self.signal_mask
    }

    fn op_signal_raise_self(&mut self, backend: &mut dyn PlatformIoBackend, sig: i32) -> i32 {
        if sig != 1 && sig != 2 {
            return ERR_INVALID_VALUE;
        }
        match backend.signal_raise_self(sig) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_out_units(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        out_region: i32,
        out_cap: i32,
        op: OutUnitOp,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let mut scratch = vec![0u16; (out_cap as usize).clamp(1, 32_768)];
        let result = match op {
            OutUnitOp::Cmdline => backend.proc_cmdline_w16(&mut scratch).map(|v| v as u64),
            OutUnitOp::RunArgv => backend.proc_run_argv_w16(&mut scratch).map(|v| v as u64),
            OutUnitOp::Cwd => backend.proc_cwd_w16(&mut scratch).map(|v| v as u64),
        };
        match result {
            Ok(n) => {
                let n = n as usize;
                if n > scratch.len() {
                    return ERR_INVALID_BOUNDS;
                }
                match self.write_units_to_region(out_region, 0, &scratch[..n]) {
                    Ok(()) => {
                        self.last_os_error = 0;
                        n as i32
                    }
                    Err(code) => code,
                }
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_out_bytes_fill(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        out_region: i32,
        out_cap: i32,
        op: OutBytesOp,
    ) -> i32 {
        if out_cap < 0 {
            return ERR_INVALID_BOUNDS;
        }
        let cap_us = (out_cap as usize).min(MAX_PLATFORM_CALL_BYTES);
        if cap_us == 0 {
            return ERR_INVALID_BOUNDS;
        }
        let mut scratch = vec![0u8; cap_us];
        let result = match op {
            OutBytesOp::Cmdline => backend
                .proc_cmdline_fill_bytes(&mut scratch)
                .map(|v| v as u64),
            OutBytesOp::Cwd => backend.proc_cwd_bytes(&mut scratch).map(|v| v as u64),
        };
        match result {
            Ok(n) => {
                let n = (n as usize).min(cap_us);
                match self.write_bytes_to_region(out_region, 0, &scratch[..n]) {
                    Ok(()) => {
                        self.last_os_error = 0;
                        n as i32
                    }
                    Err(code) => code,
                }
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_chdir_w16(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        uoff: i32,
        ulen: i32,
    ) -> i32 {
        let Ok(units) = self.units_from_region(region, uoff, ulen, true) else {
            return ERR_INVALID_BOUNDS;
        };
        if !self.check_path_units(&units) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_chdir_w16(&units) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_chdir_bytes(&mut self, backend: &mut dyn PlatformIoBackend, path: &[u8]) -> i32 {
        if !self.check_path_bytes(path) {
            return ERR_INVALID_BOUNDS;
        }
        match backend.proc_chdir_bytes(path) {
            Ok(()) => {
                self.last_os_error = 0;
                0
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn op_net_poll_ready(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        region: i32,
        count: i32,
        timeout_ms: i32,
    ) -> i32 {
        if !(0..=64).contains(&count) {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(region) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let need = (count as usize) * 12;
        if need > logical {
            return ERR_INVALID_BOUNDS;
        }
        if count == 0 {
            return 0;
        }
        let mut items: Vec<(u64, bool, i32, i32)> = Vec::with_capacity(count as usize);
        for i in 0..(count as usize) {
            let off = i * 12;
            let h = unsafe {
                i32::from_le_bytes([
                    *base.add(off),
                    *base.add(off + 1),
                    *base.add(off + 2),
                    *base.add(off + 3),
                ])
            };
            let ev = unsafe {
                i32::from_le_bytes([
                    *base.add(off + 4),
                    *base.add(off + 5),
                    *base.add(off + 6),
                    *base.add(off + 7),
                ])
            };
            let Ok((idx, _)) = self.decode_handle(h) else {
                return ERR_INVALID_HANDLE;
            };
            match &self.entries[idx].payload {
                LedgerPayload::NetSocket { socket, released: false } => {
                    items.push((*socket, false, ev, 0));
                }
                LedgerPayload::NetListener { listener, released: false } => {
                    items.push((*listener, true, ev, 0));
                }
                LedgerPayload::NetSocket { released: true, .. }
                | LedgerPayload::NetListener { released: true, .. } => return ERR_ALREADY_RELEASED,
                _ => return ERR_WRONG_ORIGIN,
            }
        }
        match backend.net_poll_ready(&mut items, timeout_ms) {
            Ok(ready) => {
                for (i, item) in items.iter().enumerate() {
                    let off = i * 12 + 8;
                    let rb = item.3.to_le_bytes();
                    unsafe {
                        *base.add(off) = rb[0];
                        *base.add(off + 1) = rb[1];
                        *base.add(off + 2) = rb[2];
                        *base.add(off + 3) = rb[3];
                    }
                }
                self.last_os_error = 0;
                ready as i32
            }
            Err(err) => self.os_fail(err),
        }
    }

    fn lookup_atomic(&self, handle: i32) -> Option<std::sync::Arc<AvAtomicSlot>> {
        if handle <= 0 {
            return None;
        }
        let idx = ((handle as usize) & 0xFFF).checked_sub(1)?;
        let gen = (handle >> 12) & 0x7FFF;
        let entry = self.atomic_slots.get(idx)?;
        if entry.active && entry.generation == gen {
            Some(entry.inner.clone())
        } else {
            None
        }
    }

    fn op_atomic_new(&mut self, init: i32) -> i32 {
        let mut reuse_idx = None;
        for (i, e) in self.atomic_slots.iter().enumerate() {
            if !e.active {
                reuse_idx = Some(i);
                break;
            }
        }
        let gen = self.next_gen as i32 & 0x7FFF;
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        let gen = gen.max(1);
        let inner = std::sync::Arc::new(AvAtomicSlot {
            val: std::sync::atomic::AtomicI32::new(init),
            lock: std::sync::Mutex::new(0),
            cv: std::sync::Condvar::new(),
        });
        let idx = if let Some(i) = reuse_idx {
            self.atomic_slots[i] = AvAtomicSlotEntry {
                generation: gen,
                active: true,
                inner,
            };
            i
        } else {
            if self.atomic_slots.len() >= MAX_ATOMIC_SLOTS {
                return ERR_BUDGET;
            }
            self.atomic_slots.push(AvAtomicSlotEntry {
                generation: gen,
                active: true,
                inner,
            });
            self.atomic_slots.len() - 1
        };
        (gen << 12) | ((idx + 1) as i32)
    }

    fn op_atomic_load(&self, handle: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        slot.val.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn op_atomic_store(&self, handle: i32, val: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        slot.val.store(val, std::sync::atomic::Ordering::SeqCst);
        0
    }

    fn op_atomic_swap(&self, handle: i32, val: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        slot.val.swap(val, std::sync::atomic::Ordering::SeqCst)
    }

    fn op_atomic_cas(&self, handle: i32, expected: i32, desired: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        match slot.val.compare_exchange(
            expected,
            desired,
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        ) {
            Ok(_) => 1,
            Err(_) => 0,
        }
    }

    fn op_atomic_fetch_add(&self, handle: i32, delta: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        slot.val.fetch_add(delta, std::sync::atomic::Ordering::SeqCst)
    }

    fn op_atomic_wait(&self, handle: i32, expected: i32, timeout_ms: i32) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        Self::atomic_wait_slot(&slot, expected, timeout_ms)
    }

    fn atomic_wait_slot(slot: &AvAtomicSlot, expected: i32, timeout_ms: i32) -> i32 {
        let mut seq = slot.lock.lock().unwrap();
        if slot.val.load(std::sync::atomic::Ordering::SeqCst) != expected {
            return 1;
        }
        if timeout_ms == 0 {
            return ERR_TIMEOUT;
        }
        let start_seq = *seq;
        if timeout_ms < 0 {
            while *seq == start_seq
                && slot.val.load(std::sync::atomic::Ordering::SeqCst) == expected
            {
                seq = slot.cv.wait(seq).unwrap();
            }
            return 0;
        }
        let deadline =
            std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
        while *seq == start_seq && slot.val.load(std::sync::atomic::Ordering::SeqCst) == expected
        {
            let now = std::time::Instant::now();
            if now >= deadline {
                return ERR_TIMEOUT;
            }
            let (next_seq, res) = slot.cv.wait_timeout(seq, deadline - now).unwrap();
            seq = next_seq;
            if res.timed_out()
                && *seq == start_seq
                && slot.val.load(std::sync::atomic::Ordering::SeqCst) == expected
            {
                return ERR_TIMEOUT;
            }
        }
        0
    }

    fn atomic_wake_slot(slot: &AvAtomicSlot, all: bool) {
        let mut seq = slot.lock.lock().unwrap();
        *seq = seq.wrapping_add(1);
        if all {
            slot.cv.notify_all();
        } else {
            slot.cv.notify_one();
        }
    }

    fn op_atomic_wake(&self, handle: i32, all: bool) -> i32 {
        let Some(slot) = self.lookup_atomic(handle) else {
            return ERR_INVALID_HANDLE;
        };
        Self::atomic_wake_slot(&slot, all);
        0
    }

    fn op_atomic_release(&mut self, handle: i32) -> i32 {
        if handle <= 0 {
            return ERR_INVALID_HANDLE;
        }
        let Some(idx) = ((handle as usize) & 0xFFF).checked_sub(1) else {
            return ERR_INVALID_HANDLE;
        };
        let gen = (handle >> 12) & 0x7FFF;
        let Some(entry) = self.atomic_slots.get_mut(idx) else {
            return ERR_INVALID_HANDLE;
        };
        if !entry.active || entry.generation != gen {
            return ERR_INVALID_HANDLE;
        }
        entry.active = false;
        0
    }

    fn get_or_insert_park_slot(
        map: &std::sync::Arc<
            std::sync::Mutex<
                std::collections::BTreeMap<
                    i32,
                    std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
                >,
            >,
        >,
        tid: i32,
    ) -> std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)> {
        let mut guard = map.lock().unwrap();
        guard
            .entry(tid)
            .or_insert_with(|| {
                std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()))
            })
            .clone()
    }

    fn op_thread_park_timeout(&self, timeout_ms: i32) -> i32 {
        let tid = av_current_tid();
        let slot = Self::get_or_insert_park_slot(&self.park_slots, tid);
        let (lock, cv) = &*slot;
        let mut token = lock.lock().unwrap();
        if *token {
            *token = false;
            return 0;
        }
        if timeout_ms == 0 {
            return ERR_TIMEOUT;
        }
        if timeout_ms < 0 {
            while !*token {
                token = cv.wait(token).unwrap();
            }
            *token = false;
            return 0;
        }
        let deadline =
            std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
        while !*token {
            let now = std::time::Instant::now();
            if now >= deadline {
                return ERR_TIMEOUT;
            }
            let (next_token, res) = cv.wait_timeout(token, deadline - now).unwrap();
            token = next_token;
            if res.timed_out() && !*token {
                return ERR_TIMEOUT;
            }
        }
        *token = false;
        0
    }

    fn op_thread_unpark(&self, tid: i32) -> i32 {
        if tid <= 0 {
            return ERR_INVALID_VALUE;
        }
        let slot = Self::get_or_insert_park_slot(&self.park_slots, tid);
        let (lock, cv) = &*slot;
        let mut token = lock.lock().unwrap();
        *token = true;
        cv.notify_all();
        0
    }

    fn op_thread_spawn_work(&mut self, op_kind: i32, ah: i32, arg0: i32, arg1: i32) -> i32 {
        if !(1..=5).contains(&op_kind) {
            return ERR_INVALID_VALUE;
        }
        let primary_slot = if op_kind == 4 {
            if arg0 <= 0 {
                return ERR_INVALID_VALUE;
            }
            None
        } else {
            let Some(s) = self.lookup_atomic(ah) else {
                return ERR_INVALID_HANDLE;
            };
            Some(s)
        };
        let secondary_slot = if op_kind == 5 {
            let Some(s) = self.lookup_atomic(arg0) else {
                return ERR_INVALID_HANDLE;
            };
            Some(s)
        } else {
            None
        };
        let mut reuse_idx = None;
        for (i, e) in self.thread_slots.iter().enumerate() {
            if !e.active {
                reuse_idx = Some(i);
                break;
            }
        }
        if reuse_idx.is_none() && self.thread_slots.len() >= MAX_THREAD_HANDLES {
            return ERR_BUDGET;
        }
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let result = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0));
        let done_cv = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let done_c = done.clone();
        let result_c = result.clone();
        let done_cv_c = done_cv.clone();
        let park_map_c = self.park_slots.clone();
        let handle = std::thread::spawn(move || {
            let out = match op_kind {
                1 => {
                    let s = primary_slot.unwrap();
                    let count = arg0.clamp(1, 1_000_000);
                    let yield_every = arg1;
                    for i in 0..count {
                        s.val.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        if yield_every > 0 && (i + 1) % yield_every == 0 {
                            std::thread::yield_now();
                        }
                    }
                    count
                }
                2 | 3 => {
                    let s = primary_slot.unwrap();
                    let delay = arg1.clamp(0, 5_000);
                    if delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay as u64));
                    }
                    s.val.store(arg0, std::sync::atomic::Ordering::SeqCst);
                    Self::atomic_wake_slot(&s, op_kind == 3);
                    arg0
                }
                4 => {
                    let delay = arg1.clamp(0, 5_000);
                    if delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay as u64));
                    }
                    let slot = Self::get_or_insert_park_slot(&park_map_c, arg0);
                    let (lock, cv) = &*slot;
                    let mut token = lock.lock().unwrap();
                    *token = true;
                    cv.notify_all();
                    arg0
                }
                5 => {
                    let mtx = primary_slot.unwrap();
                    let ctr = secondary_slot.unwrap();
                    let count = arg1.clamp(1, 100_000);
                    for _ in 0..count {
                        if mtx
                            .val
                            .compare_exchange(
                                0,
                                1,
                                std::sync::atomic::Ordering::SeqCst,
                                std::sync::atomic::Ordering::SeqCst,
                            )
                            .is_err()
                        {
                            loop {
                                let prev = mtx.val.swap(2, std::sync::atomic::Ordering::SeqCst);
                                if prev == 0 {
                                    break;
                                }
                                let _ = Self::atomic_wait_slot(&mtx, 2, -1);
                            }
                        }
                        let cur = ctr.val.load(std::sync::atomic::Ordering::SeqCst);
                        ctr.val.store(cur + 1, std::sync::atomic::Ordering::SeqCst);
                        if mtx.val.swap(0, std::sync::atomic::Ordering::SeqCst) == 2 {
                            Self::atomic_wake_slot(&mtx, false);
                        }
                    }
                    count
                }
                _ => ERR_INVALID_VALUE,
            };
            result_c.store(out, std::sync::atomic::Ordering::SeqCst);
            done_c.store(true, std::sync::atomic::Ordering::Release);
            let (lock, cv) = &*done_cv_c;
            let mut flag = lock.lock().unwrap();
            *flag = true;
            cv.notify_all();
        });

        let gen = (self.next_gen as i32 & 0x7FFF).max(1);
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        let entry = AvThreadSlotEntry {
            generation: gen,
            active: true,
            done,
            result,
            done_cv,
            handle: Some(handle),
        };
        let idx = if let Some(i) = reuse_idx {
            self.thread_slots[i] = entry;
            i
        } else {
            self.thread_slots.push(entry);
            self.thread_slots.len() - 1
        };
        (gen << 8) | ((idx + 1) as i32)
    }

    fn lookup_thread_idx(&self, handle: i32) -> Option<usize> {
        if handle <= 0 {
            return None;
        }
        let idx = ((handle as usize) & 0xFF).checked_sub(1)?;
        let gen = (handle >> 8) & 0x7FFF;
        let entry = self.thread_slots.get(idx)?;
        if entry.active && entry.generation == gen {
            Some(idx)
        } else {
            None
        }
    }

    fn op_thread_join(&mut self, handle: i32, timeout_ms: i32) -> i32 {
        let Some(idx) = self.lookup_thread_idx(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let done_cv = self.thread_slots[idx].done_cv.clone();
        let done = self.thread_slots[idx].done.clone();
        let result = self.thread_slots[idx].result.clone();
        if !done.load(std::sync::atomic::Ordering::Acquire) {
            if timeout_ms == 0 {
                return ERR_TIMEOUT;
            }
            let (lock, cv) = &*done_cv;
            let mut flag = lock.lock().unwrap();
            if timeout_ms < 0 {
                while !*flag {
                    flag = cv.wait(flag).unwrap();
                }
            } else {
                let deadline =
                    std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
                while !*flag {
                    let now = std::time::Instant::now();
                    if now >= deadline {
                        return ERR_TIMEOUT;
                    }
                    let (next_flag, res) = cv.wait_timeout(flag, deadline - now).unwrap();
                    flag = next_flag;
                    if res.timed_out() && !*flag {
                        return ERR_TIMEOUT;
                    }
                }
            }
        }
        if let Some(jh) = self.thread_slots[idx].handle.take() {
            let _ = jh.join();
        }
        result.load(std::sync::atomic::Ordering::Acquire)
    }

    fn op_thread_is_finished(&self, handle: i32) -> i32 {
        let Some(idx) = self.lookup_thread_idx(handle) else {
            return ERR_INVALID_HANDLE;
        };
        if self.thread_slots[idx]
            .done
            .load(std::sync::atomic::Ordering::Acquire)
        {
            1
        } else {
            0
        }
    }

    fn op_thread_release(&mut self, handle: i32) -> i32 {
        let Some(idx) = self.lookup_thread_idx(handle) else {
            return ERR_INVALID_HANDLE;
        };
        if let Some(jh) = self.thread_slots[idx].handle.take() {
            let _ = jh.join();
        }
        self.thread_slots[idx].active = false;
        0
    }

    fn lookup_udp_mut(&mut self, handle: i32) -> Option<&mut AvUdpSlot> {
        if handle <= 0 {
            return None;
        }
        let idx = ((handle as usize) & 0xFF).checked_sub(1)?;
        let gen = (handle >> 8) & 0x7FFF;
        let slot = self.udp_slots.get_mut(idx)?;
        if slot.active && slot.generation == gen && slot.sock.is_some() {
            Some(slot)
        } else {
            None
        }
    }

    fn op_net_udp_bind(&mut self, addr_bytes: &[u8], port: i32) -> i32 {
        if !(0..=65535).contains(&port) {
            return ERR_INVALID_VALUE;
        }
        let Ok(addr_str) = core::str::from_utf8(addr_bytes) else {
            return ERR_INVALID_VALUE;
        };
        let Ok(ip) = addr_str.parse::<std::net::IpAddr>() else {
            return ERR_INVALID_VALUE;
        };
        let sa = std::net::SocketAddr::new(ip, port as u16);
        let Ok(sock) = std::net::UdpSocket::bind(sa) else {
            return ERR_OS_FAILED;
        };
        let _ = sock.set_nonblocking(true);
        let mut reuse_idx = None;
        for (i, s) in self.udp_slots.iter().enumerate() {
            if !s.active {
                reuse_idx = Some(i);
                break;
            }
        }
        if reuse_idx.is_none() && self.udp_slots.len() >= MAX_NET_SOCKETS {
            return ERR_BUDGET;
        }
        let gen = (self.next_gen as i32 & 0x7FFF).max(1);
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        let slot = AvUdpSlot {
            active: true,
            generation: gen,
            sock: Some(sock),
        };
        let idx = if let Some(i) = reuse_idx {
            self.udp_slots[i] = slot;
            i
        } else {
            self.udp_slots.push(slot);
            self.udp_slots.len() - 1
        };
        (gen << 8) | ((idx + 1) as i32)
    }

    fn op_net_udp_send_to(&mut self, uh: i32, peer: &[u8], reg: i32, len: i32) -> i32 {
        if len < 0 || len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(peer_str) = core::str::from_utf8(peer) else {
            return ERR_INVALID_VALUE;
        };
        let Ok(sa) = peer_str.parse::<std::net::SocketAddr>() else {
            return ERR_INVALID_VALUE;
        };
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let bytes = unsafe { core::slice::from_raw_parts(base, len as usize) }.to_vec();
        let Some(slot) = self.lookup_udp_mut(uh) else {
            return ERR_INVALID_HANDLE;
        };
        let Some(sock) = slot.sock.as_ref() else {
            return ERR_INVALID_HANDLE;
        };
        match sock.send_to(&bytes, sa) {
            Ok(n) => n as i32,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => -10,
            Err(_) => ERR_OS_FAILED,
        }
    }

    fn op_net_udp_recv_from(&mut self, uh: i32, reg: i32, max_len: i32, timeout_ms: i32) -> i32 {
        if max_len < 0 || max_len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let Some(slot) = self.lookup_udp_mut(uh) else {
            return ERR_INVALID_HANDLE;
        };
        let Some(sock) = slot.sock.as_ref() else {
            return ERR_INVALID_HANDLE;
        };
        let mut buf = vec![0u8; max_len as usize];
        let deadline = if timeout_ms > 0 {
            Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
        } else {
            None
        };
        let (n, peer) = loop {
            match sock.recv_from(&mut buf) {
                Ok(v) => break v,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if timeout_ms == 0 {
                        return ERR_TIMEOUT;
                    }
                    if let Some(dl) = deadline {
                        if std::time::Instant::now() >= dl {
                            return ERR_TIMEOUT;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                Err(_) => return ERR_OS_FAILED,
            }
        };
        let peer_s = peer.ip().to_string();
        let peer_b = peer_s.as_bytes();
        let need = 3 + peer_b.len() + n;
        if need > logical {
            return ERR_INVALID_BOUNDS;
        }
        let port = peer.port();
        unsafe {
            *base = (port & 0xFF) as u8;
            *base.add(1) = ((port >> 8) & 0xFF) as u8;
            *base.add(2) = peer_b.len().min(255) as u8;
            core::ptr::copy_nonoverlapping(peer_b.as_ptr(), base.add(3), peer_b.len());
            core::ptr::copy_nonoverlapping(buf.as_ptr(), base.add(3 + peer_b.len()), n);
        }
        n as i32
    }

    fn op_net_udp_ctrl(&mut self, uh: i32, op: i32, val: i32) -> i32 {
        let Some(slot) = self.lookup_udp_mut(uh) else {
            return ERR_INVALID_HANDLE;
        };
        match op {
            0 => slot
                .sock
                .as_ref()
                .and_then(|s| s.local_addr().ok())
                .map(|a| a.port() as i32)
                .unwrap_or(ERR_OS_FAILED),
            1 => {
                slot.sock = None;
                slot.active = false;
                0
            }
            2 => {
                let Some(sock) = slot.sock.as_ref() else {
                    return ERR_INVALID_HANDLE;
                };
                #[cfg(windows)]
                {
                    use std::os::windows::io::AsRawSocket;
                    #[link(name = "ws2_32")]
                    extern "system" {
                        fn setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
                    }
                    let v: i32 = if val != 0 { 1 } else { 0 };
                    let rc = unsafe {
                        setsockopt(sock.as_raw_socket() as usize, 0xFFFF, 0x0004, &v as *const i32 as *const u8, 4)
                    };
                    if rc == 0 { 0 } else { ERR_OS_FAILED }
                }
                #[cfg(unix)]
                {
                    let _ = (sock, val);
                    0
                }
            }
            3 => {
                let Some(sock) = slot.sock.as_ref() else {
                    return ERR_INVALID_HANDLE;
                };
                if sock.set_broadcast(val != 0).is_ok() {
                    0
                } else {
                    ERR_OS_FAILED
                }
            }
            _ => ERR_INVALID_VALUE,
        }
    }

    fn op_net_ipc_open(&mut self, mode: i32, name: &[u8], timeout_ms: i32, _flags: i32) -> i32 {
        let Ok(name_s) = core::str::from_utf8(name) else {
            return ERR_INVALID_VALUE;
        };
        if name_s.is_empty() || name_s.contains('\0') {
            return ERR_INVALID_VALUE;
        }
        let mut reuse_idx = None;
        for (i, s) in self.ipc_slots.iter().enumerate() {
            if !s.active {
                reuse_idx = Some(i);
                break;
            }
        }
        if reuse_idx.is_none() && self.ipc_slots.len() >= MAX_NET_SOCKETS {
            return ERR_BUDGET;
        }
        let gen = (self.next_gen as i32 & 0x7FFF).max(1);
        self.next_gen = self.next_gen.wrapping_add(1).max(1);

        #[cfg(windows)]
        let slot = {
            #[link(name = "kernel32")]
            extern "system" {
                fn CreateNamedPipeW(
                    name: *const u16,
                    open_mode: u32,
                    pipe_mode: u32,
                    max_instances: u32,
                    out_buf: u32,
                    in_buf: u32,
                    default_timeout: u32,
                    sa: *mut u8,
                ) -> isize;
                fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
            }
            let full = if name_s.starts_with("\\\\.\\pipe\\") {
                name_s.to_string()
            } else {
                format!("\\\\.\\pipe\\{name_s}")
            };
            let mut w16: Vec<u16> = full.encode_utf16().collect();
            w16.push(0);
            if mode == 0 {
                let h = unsafe {
                    CreateNamedPipeW(
                        w16.as_ptr(),
                        0x0000_0003, // PIPE_ACCESS_DUPLEX
                        0x0000_0001, // PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT
                        4,
                        4096,
                        4096,
                        1000,
                        core::ptr::null_mut(),
                    )
                };
                if h == -1 || h == 0 {
                    return ERR_OS_FAILED;
                }
                AvIpcSlot {
                    active: true,
                    generation: gen,
                    is_listener: true,
                    raw_handle: h,
                    _pipe_name_w16: w16,
                }
            } else if mode == 1 {
                let wait = if timeout_ms <= 0 { 1000 } else { timeout_ms as u32 };
                let _ = unsafe { WaitNamedPipeW(w16.as_ptr(), wait) };
                let h = unsafe {
                    win32::CreateFileW(
                        w16.as_ptr(),
                        0xC000_0000, // GENERIC_READ | GENERIC_WRITE
                        0,
                        core::ptr::null_mut(),
                        3, // OPEN_EXISTING
                        0x0000_0080,
                        0,
                    )
                };
                if h == -1 || h == 0 {
                    return ERR_OS_FAILED;
                }
                AvIpcSlot {
                    active: true,
                    generation: gen,
                    is_listener: false,
                    raw_handle: h,
                    _pipe_name_w16: w16,
                }
            } else {
                return ERR_INVALID_VALUE;
            }
        };

        #[cfg(unix)]
        let slot = {
            use std::os::unix::net::{UnixListener, UnixStream};
            let path = if name_s.starts_with('/') {
                name_s.to_string()
            } else {
                format!("/tmp/{name_s}")
            };
            if mode == 0 {
                let _ = std::fs::remove_file(&path);
                let Ok(l) = UnixListener::bind(&path) else {
                    return ERR_OS_FAILED;
                };
                let _ = l.set_nonblocking(true);
                AvIpcSlot {
                    active: true,
                    generation: gen,
                    is_listener: true,
                    listener: Some(l),
                    stream: None,
                    unix_path: Some(path),
                }
            } else if mode == 1 {
                let Ok(s) = UnixStream::connect(&path) else {
                    return ERR_OS_FAILED;
                };
                let _ = s.set_nonblocking(true);
                AvIpcSlot {
                    active: true,
                    generation: gen,
                    is_listener: false,
                    listener: None,
                    stream: Some(s),
                    unix_path: None,
                }
            } else {
                return ERR_INVALID_VALUE;
            }
        };

        let idx = if let Some(i) = reuse_idx {
            self.ipc_slots[i] = slot;
            i
        } else {
            self.ipc_slots.push(slot);
            self.ipc_slots.len() - 1
        };
        (gen << 8) | ((idx + 1) as i32)
    }

    fn op_net_ipc_accept(&mut self, lh: i32, timeout_ms: i32) -> i32 {
        if lh <= 0 {
            return ERR_INVALID_HANDLE;
        }
        let Some(idx) = ((lh as usize) & 0xFF).checked_sub(1) else {
            return ERR_INVALID_HANDLE;
        };
        let gen = (lh >> 8) & 0x7FFF;
        let Some(slot) = self.ipc_slots.get(idx) else {
            return ERR_INVALID_HANDLE;
        };
        if !slot.active || slot.generation != gen || !slot.is_listener {
            return ERR_INVALID_HANDLE;
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn ConnectNamedPipe(h: isize, overlapped: *mut u8) -> i32;
                fn SetNamedPipeHandleState(
                    h: isize,
                    mode: *const u32,
                    max_coll: *const u32,
                    timeout: *const u32,
                ) -> i32;
            }
            let h = slot.raw_handle;
            let deadline = if timeout_ms > 0 {
                Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
            } else {
                None
            };
            loop {
                let ok = unsafe { ConnectNamedPipe(h, core::ptr::null_mut()) };
                let err = unsafe { win32::GetLastError() };
                if ok != 0 || err == 535 {
                    // ERROR_PIPE_CONNECTED (535)
                    let wait_mode: u32 = 0x0000_0000; // PIPE_WAIT | PIPE_READMODE_BYTE
                    unsafe {
                        SetNamedPipeHandleState(h, &wait_mode, core::ptr::null(), core::ptr::null());
                    }
                    return lh;
                }
                if err == 536 {
                    // ERROR_PIPE_LISTENING (536) in PIPE_NOWAIT mode
                    if timeout_ms == 0 {
                        return ERR_TIMEOUT;
                    }
                    if let Some(dl) = deadline {
                        if std::time::Instant::now() >= dl {
                            return ERR_TIMEOUT;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                    continue;
                }
                return ERR_OS_FAILED;
            }
        }
        #[cfg(unix)]
        {
            let Some(l) = slot.listener.as_ref() else {
                return ERR_INVALID_HANDLE;
            };
            let deadline = if timeout_ms > 0 {
                Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
            } else {
                None
            };
            let stream = loop {
                match l.accept() {
                    Ok((s, _)) => break s,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        if timeout_ms == 0 {
                            return ERR_TIMEOUT;
                        }
                        if let Some(dl) = deadline {
                            if std::time::Instant::now() >= dl {
                                return ERR_TIMEOUT;
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    Err(_) => return ERR_OS_FAILED,
                }
            };
            let _ = stream.set_nonblocking(true);
            let mut reuse_idx = None;
            for (i, s) in self.ipc_slots.iter().enumerate() {
                if !s.active {
                    reuse_idx = Some(i);
                    break;
                }
            }
            if reuse_idx.is_none() && self.ipc_slots.len() >= MAX_NET_SOCKETS {
                return ERR_BUDGET;
            }
            let cgen = (self.next_gen as i32 & 0x7FFF).max(1);
            self.next_gen = self.next_gen.wrapping_add(1).max(1);
            let cslot = AvIpcSlot {
                active: true,
                generation: cgen,
                is_listener: false,
                listener: None,
                stream: Some(stream),
                unix_path: None,
            };
            let cidx = if let Some(i) = reuse_idx {
                self.ipc_slots[i] = cslot;
                i
            } else {
                self.ipc_slots.push(cslot);
                self.ipc_slots.len() - 1
            };
            (cgen << 8) | ((cidx + 1) as i32)
        }
    }

    fn op_net_ipc_io(
        &mut self,
        ih: i32,
        op: i32,
        reg: i32,
        off: i32,
        len: i32,
        timeout_ms: i32,
    ) -> i32 {
        if ih <= 0 {
            return ERR_INVALID_HANDLE;
        }
        let Some(idx) = ((ih as usize) & 0xFF).checked_sub(1) else {
            return ERR_INVALID_HANDLE;
        };
        let gen = (ih >> 8) & 0x7FFF;
        if op == 2 {
            let Some(slot) = self.ipc_slots.get_mut(idx) else {
                return ERR_INVALID_HANDLE;
            };
            if !slot.active || slot.generation != gen {
                return ERR_INVALID_HANDLE;
            }
            #[cfg(windows)]
            {
                if slot.raw_handle != 0 && slot.raw_handle != -1 {
                    unsafe { win32::CloseHandle(slot.raw_handle); }
                    slot.raw_handle = 0;
                }
            }
            #[cfg(unix)]
            {
                slot.listener = None;
                slot.stream = None;
                if let Some(p) = slot.unix_path.take() {
                    let _ = std::fs::remove_file(p);
                }
            }
            slot.active = false;
            return 0;
        }
        if off < 0 || len < 0 || len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (off as usize).saturating_add(len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let Some(slot) = self.ipc_slots.get_mut(idx) else {
            return ERR_INVALID_HANDLE;
        };
        if !slot.active || slot.generation != gen {
            return ERR_INVALID_HANDLE;
        }
        #[cfg(windows)]
        {
            let h = slot.raw_handle;
            if op == 0 {
                let deadline = if timeout_ms > 0 {
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
                } else {
                    None
                };
                loop {
                    let mut avail: u32 = 0;
                    let ok = unsafe {
                        win32::PeekNamedPipe(
                            h,
                            core::ptr::null_mut(),
                            0,
                            core::ptr::null_mut(),
                            &mut avail,
                            core::ptr::null_mut(),
                        )
                    };
                    if ok == 0 {
                        let e = unsafe { win32::GetLastError() };
                        if e == 109 {
                            return 0; // ERROR_BROKEN_PIPE => EOF
                        }
                        return ERR_OS_FAILED;
                    }
                    if avail > 0 {
                        break;
                    }
                    if timeout_ms == 0 {
                        return ERR_TIMEOUT;
                    }
                    if let Some(dl) = deadline {
                        if std::time::Instant::now() >= dl {
                            return ERR_TIMEOUT;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                let mut got: u32 = 0;
                let ok = unsafe {
                    win32::ReadFile(h, base.add(off as usize), len as u32, &mut got, core::ptr::null_mut())
                };
                if ok == 0 {
                    let e = unsafe { win32::GetLastError() };
                    if e == 109 {
                        return 0;
                    }
                    return ERR_OS_FAILED;
                }
                return got as i32;
            } else if op == 1 {
                let mut wrote: u32 = 0;
                let ok = unsafe {
                    win32::WriteFile(h, base.add(off as usize), len as u32, &mut wrote, core::ptr::null_mut())
                };
                if ok == 0 {
                    return ERR_OS_FAILED;
                }
                return wrote as i32;
            }
            ERR_INVALID_VALUE
        }
        #[cfg(unix)]
        {
            use std::io::{Read, Write};
            let Some(s) = slot.stream.as_mut() else {
                return ERR_INVALID_HANDLE;
            };
            let slice = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), len as usize) };
            if op == 0 {
                let deadline = if timeout_ms > 0 {
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
                } else {
                    None
                };
                loop {
                    match s.read(slice) {
                        Ok(n) => return n as i32,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            if timeout_ms == 0 {
                                return ERR_TIMEOUT;
                            }
                            if let Some(dl) = deadline {
                                if std::time::Instant::now() >= dl {
                                    return ERR_TIMEOUT;
                                }
                            }
                            std::thread::sleep(std::time::Duration::from_millis(2));
                        }
                        Err(_) => return ERR_OS_FAILED,
                    }
                }
            } else if op == 1 {
                match s.write(slice) {
                    Ok(n) => n as i32,
                    Err(_) => ERR_OS_FAILED,
                }
            } else {
                ERR_INVALID_VALUE
            }
        }
    }

    fn op_net_dns_resolve(&mut self, family_hint: i32, host: &[u8], reg: i32, max_len: i32) -> i32 {
        use std::net::ToSocketAddrs;
        if max_len < 0 || max_len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(host_s) = core::str::from_utf8(host) else {
            return ERR_INVALID_VALUE;
        };
        if host_s.is_empty() || host_s.contains('\0') {
            return ERR_INVALID_VALUE;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (max_len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let Ok(addrs) = (host_s, 0u16).to_socket_addrs() else {
            return ERR_OS_FAILED;
        };
        let mut out = String::new();
        for sa in addrs {
            let matches_family = match family_hint {
                4 => sa.is_ipv4(),
                6 => sa.is_ipv6(),
                _ => true,
            };
            if matches_family {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&sa.ip().to_string());
            }
        }
        let bytes = out.as_bytes();
        let n = bytes.len().min(max_len as usize);
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), base, n);
        }
        n as i32
    }

    fn op_net_sock_opt(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        op: i32,
        val: i32,
    ) -> i32 {
        let Ok((idx, _)) = self.decode_handle(handle) else {
            return ERR_INVALID_HANDLE;
        };
        let socket = match &self.entries[idx].payload {
            LedgerPayload::NetSocket { socket, released } if !*released => *socket,
            _ => return ERR_INVALID_HANDLE,
        };
        backend.net_sock_opt(socket, op, val)
    }

    fn op_net_tls_srv_open(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        port: i32,
        spec: &[u8],
    ) -> i32 {
        let h = backend.net_tls_srv_open(port, spec);
        if h > 0 {
            self.tls_srv_handles.push(h);
        }
        h
    }

    fn op_net_tls_srv_io(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        h: i32,
        op: i32,
        reg: i32,
        off: i32,
        len: i32,
        timeout_ms: i32,
    ) -> i32 {
        if op == 0 || op == 1 || op == 5 {
            let mut empty = [];
            let res = backend.net_tls_srv_io(h, op, &mut empty, timeout_ms);
            if op == 1 && res > 0 {
                self.tls_srv_handles.push(res);
            }
            if op == 5 && res == 0 {
                self.tls_srv_handles.retain(|&x| x != h);
            }
            return res;
        }
        if off < 0 || len < 0 || len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (off as usize).saturating_add(len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let slice = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), len as usize) };
        backend.net_tls_srv_io(h, op, slice, timeout_ms)
    }

    fn op_fs_link_op(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        op: i32,
        a: &[u8],
        b: &[u8],
        reg: i32,
        max_len: i32,
    ) -> i32 {
        if op == 0 || op == 1 {
            let mut empty = [];
            return backend.fs_link_op(op, a, b, reg, &mut empty);
        }
        if max_len < 0 || max_len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (max_len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let out = unsafe { core::slice::from_raw_parts_mut(base, max_len as usize) };
        backend.fs_link_op(op, a, b, 0, out)
    }

    fn op_fs_lock_op(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        handle: i32,
        op: i32,
        flags: i32,
    ) -> i32 {
        let Ok((os_handle, None)) = self.file_target(handle, false) else {
            return ERR_WRONG_ORIGIN;
        };
        backend.fs_lock_op(os_handle as i64, op, flags)
    }

    fn op_fs_mmap_ctrl(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        mh: i32,
        op: i32,
        reg: i32,
        off: i32,
        len: i32,
    ) -> i32 {
        if op == 0 || op == 2 {
            let mut empty = [];
            return backend.fs_mmap_ctrl(mh, op, off, &mut empty);
        }
        if len < 0 || len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let out = unsafe { core::slice::from_raw_parts_mut(base, len as usize) };
        backend.fs_mmap_ctrl(mh, op, off, out)
    }

    fn op_fs_watch_op(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        op: i32,
        path: &[u8],
        wh: i32,
        reg: i32,
    ) -> i32 {
        if op == 0 || op == 2 {
            let mut empty = [];
            return backend.fs_watch_op(op, path, wh, &mut empty);
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let cap = logical.min(MAX_PLATFORM_CALL_BYTES);
        let out = unsafe { core::slice::from_raw_parts_mut(base, cap) };
        backend.fs_watch_op(op, path, wh, out)
    }

    fn op_sys_info_str(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        kind: i32,
        reg: i32,
        max_len: i32,
    ) -> i32 {
        if max_len < 0 || max_len > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if (max_len as usize) > logical {
            return ERR_INVALID_BOUNDS;
        }
        let out = unsafe { core::slice::from_raw_parts_mut(base, max_len as usize) };
        backend.sys_info_str(kind, out)
    }

    fn op_sqlite_column_text_into(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        stmt: i32,
        col: i32,
        reg: i32,
        off: i32,
        cap: i32,
    ) -> i32 {
        if off < 0 || cap < 0 || cap > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let end = match (off as usize).checked_add(cap as usize) {
            Some(v) if v <= logical => v,
            _ => return ERR_INVALID_BOUNDS,
        };
        let _ = end;
        let out = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), cap as usize) };
        backend.sqlite_column_text_into(stmt, col, out)
    }

    fn op_sqlite_last_error_into(
        &mut self,
        backend: &mut dyn PlatformIoBackend,
        conn: i32,
        reg: i32,
        off: i32,
        cap: i32,
    ) -> i32 {
        if off < 0 || cap < 0 || cap > MAX_PLATFORM_CALL_BYTES as i32 {
            return ERR_INVALID_BOUNDS;
        }
        let (base, logical) = match self.region_base(reg) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let end = match (off as usize).checked_add(cap as usize) {
            Some(v) if v <= logical => v,
            _ => return ERR_INVALID_BOUNDS,
        };
        let _ = end;
        let out = unsafe { core::slice::from_raw_parts_mut(base.add(off as usize), cap as usize) };
        backend.sqlite_last_error_into(conn, out)
    }

    pub fn cleanup(&mut self, backend: &mut dyn PlatformIoBackend) {
        for entry in &mut self.entries {
            match &mut entry.payload {
                LedgerPayload::OsMemRegion {
                    base,
                    mapped_len,
                    released,
                    ..
                } => {
                    if !*released {
                        let _ = backend.virtual_free(*base, *mapped_len);
                        *released = true;
                        self.live_mapped_bytes = self.live_mapped_bytes.saturating_sub(*mapped_len);
                    }
                }
                // PLAN-973: owner-terminated handles are closed exactly
                // once here (never double-closed; close errors swallowed
                // at teardown — they were observable on the explicit path).
                LedgerPayload::OsFile {
                    os_handle, closed, ..
                } => {
                    if !*closed {
                        let _ = backend.file_close(*os_handle);
                        *closed = true;
                    }
                }
                LedgerPayload::OsDir {
                    os_handle, closed, ..
                } => {
                    if !*closed {
                        let _ = backend.dir_close(*os_handle);
                        *closed = true;
                    }
                }
                LedgerPayload::OsProcess { spawn, released } => {
                    if !*released {
                        if let Ok(false) = backend.wait_child(spawn.process, 0) {
                            let _ = backend.kill_tree(spawn.job);
                            let _ = backend.wait_child(spawn.process, -1);
                        }
                        if spawn.out_read != 0 {
                            let _ = backend.close_raw(spawn.out_read);
                        }
                        if spawn.err_read != 0 {
                            let _ = backend.close_raw(spawn.err_read);
                        }
                        let _ = backend.close_raw(spawn.job);
                        let _ = backend.close_raw(spawn.process);
                        *released = true;
                    }
                }
                LedgerPayload::StdStream { .. } => {}
                LedgerPayload::NetSocket { socket, released } => {
                    if !*released {
                        let _ = backend.net_close(*socket);
                        *released = true;
                    }
                }
                LedgerPayload::NetTlsSocket { sid, released } => {
                    if !*released {
                        let _ = backend.net_tls_close(*sid);
                        *released = true;
                    }
                }
                LedgerPayload::NetListener { .. } => {}
            }
        }
        for slot in &mut self.thread_slots {
            if slot.active {
                if let Some(jh) = slot.handle.take() {
                    let _ = jh.join();
                }
                slot.active = false;
            }
        }
        for slot in &mut self.udp_slots {
            slot.sock = None;
            slot.active = false;
        }
        #[cfg(windows)]
        for slot in &mut self.ipc_slots {
            if slot.active && slot.raw_handle != 0 && slot.raw_handle != -1 {
                unsafe {
                    win32::CloseHandle(slot.raw_handle);
                }
                slot.raw_handle = 0;
            }
            slot.active = false;
        }
        #[cfg(unix)]
        for slot in &mut self.ipc_slots {
            slot.listener = None;
            slot.stream = None;
            if let Some(p) = slot.unix_path.take() {
                let _ = std::fs::remove_file(p);
            }
            slot.active = false;
        }
        let srv_hs = std::mem::take(&mut self.tls_srv_handles);
        for h in srv_hs {
            let mut empty = [];
            let _ = backend.net_tls_srv_io(h, 5, &mut empty, 0);
        }
        // PLAN-1180 T-03: AFTER every file and socket handle is closed, unlink
        // any registered staging path whose atomic publish did not succeed.
        // Record any non-ENOENT cleanup failure with its traceable path.
        let pending = std::mem::take(&mut self.staged_paths);
        for path_w16 in pending {
            if let Err(err) = backend.file_delete_w16(&path_w16) {
                if err != 2 && err != 3 && err != PROBE_UNSUPPORTED {
                    backend.record_staging_cleanup_error(&path_w16, err);
                }
            }
        }
    }
}

#[cfg(windows)]
fn win32_qpc_mono_ms() -> Option<i64> {
    let mut freq: i64 = 0;
    let mut count: i64 = 0;
    if unsafe { win32::QueryPerformanceFrequency(&mut freq) } == 0 || freq <= 0 {
        return None;
    }
    if unsafe { win32::QueryPerformanceCounter(&mut count) } == 0 {
        return None;
    }
    Some(((count as i128 * 1000) / (freq as i128)) as i64)
}

fn combine_deadline_ms(lo: i32, hi: i32) -> i64 {
    (((hi as u32) as u64) << 32 | ((lo as u32) as u64)) as i64
}

fn w16_norm_key(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
        .replace('\\', "/")
        .to_lowercase()
}

impl Drop for PlatformResourceLedger {
    fn drop(&mut self) {
        let mut fallback = Win32PlatformIo::default();
        self.cleanup(&mut fallback);
    }
}

fn as_i32(v: &Value) -> Result<i32, HostError> {
    match v {
        Value::I32(n) => Ok(*n),
        other => Err(HostError::Io(format!(
            "platform op expected i32, got {}",
            other.type_name()
        ))),
    }
}

/// PLAN-974: map a std io error to the raw OS error code (1 = generic).
fn io_err_code(e: std::io::Error) -> u32 {
    e.raw_os_error().map(|c| c as u32).unwrap_or(1)
}

fn as_str_bytes<'a>(v: &'a Value) -> Result<&'a [u8], HostError> {
    match v {
        Value::StrView(sv) => {
            let raw = match &sv.src {
                crate::contract::StrViewSrc::Share(h) => h.bytes(),
                crate::contract::StrViewSrc::Static { buf } => buf.as_ref(),
            };
            crate::owned_text::view_bytes(raw, sv)
                .map_err(|t| HostError::Io(format!("invalid str view: {t:?}")))
        }
        Value::Str(h) => Ok(h.bytes()),
        other => Err(HostError::Io(format!(
            "platform op expected str, got {}",
            other.type_name()
        ))),
    }
}

/// PLAN-1147 T-03: the byte-buffer ledger contract, exercised on the ledger
/// itself (no Auto program): named classes, generation checks and the
/// "rejected access touches no byte" rule.
#[cfg(all(test, windows))]
mod plan1147_ledger_tests {
    use super::*;
    use crate::contract::Value;

    fn ledger() -> PlatformResourceLedger {
        PlatformResourceLedger::new(7, &[CAP_MEM.to_string(), CAP_STDOUT.to_string()])
    }

    fn call(
        l: &mut PlatformResourceLedger,
        b: &mut dyn PlatformIoBackend,
        symbol: &str,
        args: &[i32],
    ) -> i32 {
        let spec = lookup_symbol(symbol).expect("platform symbol");
        let vals: Vec<Value> = args.iter().map(|v| Value::I32(*v)).collect();
        l.dispatch(b, spec, &vals, &CancelFlag::new(false))
            .expect("ledger dispatch")
    }

    const ALLOC: &str = "auto.platform.mem.alloc.v1";
    const FREE: &str = "auto.platform.mem.free.v1";
    const STAT: &str = "auto.platform.mem.buf_stat.v1";
    const SET_LEN: &str = "auto.platform.mem.buf_set_len.v1";
    const SET_POS: &str = "auto.platform.mem.buf_set_pos.v1";
    const EPOCH: &str = "auto.platform.mem.buf_epoch.v1";
    const RESET: &str = "auto.platform.mem.buf_reset.v1";
    const CHECK: &str = "auto.platform.mem.view_check.v1";
    const READ: &str = "auto.platform.mem.view_read_u8.v1";
    const WRITE: &str = "auto.platform.mem.view_write_u8.v1";

    #[test]
    fn plan1147_ledger_empty_buffer_bounds_and_value_domain() {
        let mut l = ledger();
        let mut b = Win32PlatformIo::default();
        assert_eq!(call(&mut l, &mut b, ALLOC, &[0]), ERR_INVALID_BOUNDS);
        let h = call(&mut l, &mut b, ALLOC, &[16]);
        assert!(h > 0);
        let e = call(&mut l, &mut b, EPOCH, &[h]);
        assert!(e >= 1);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 0]), 16);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 1]), 0);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 2]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 0]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 15]), 0);
        // bounds: [14, 16) and the empty range at 16 are in, [15, 17) is out
        assert_eq!(call(&mut l, &mut b, CHECK, &[h, e, 14, 2]), 0);
        assert_eq!(call(&mut l, &mut b, CHECK, &[h, e, 16, 0]), 0);
        assert_eq!(
            call(&mut l, &mut b, CHECK, &[h, e, 15, 2]),
            ERR_INVALID_BOUNDS
        );
        assert_eq!(
            call(&mut l, &mut b, CHECK, &[h, e, -1, 0]),
            ERR_INVALID_BOUNDS
        );
        assert_eq!(
            call(&mut l, &mut b, WRITE, &[h, e, 16, 1]),
            ERR_INVALID_BOUNDS
        );
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 16]), ERR_INVALID_BOUNDS);
        // the byte domain is named before the offset, and nothing is stored
        assert_eq!(
            call(&mut l, &mut b, WRITE, &[h, e, 0, 256]),
            ERR_INVALID_VALUE
        );
        assert_eq!(
            call(&mut l, &mut b, WRITE, &[h, e, 16, 300]),
            ERR_INVALID_VALUE
        );
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 0]), 0);
        // NUL and 0xFF are ordinary bytes
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e, 3, 0]), 0);
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e, 4, 255]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 4]), 255);
        // length / cursor domain
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 17]), ERR_INVALID_BOUNDS);
        assert_eq!(call(&mut l, &mut b, SET_POS, &[h, 1]), ERR_INVALID_BOUNDS);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 3]), ERR_INVALID_VALUE);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 5]), 0);
        assert_eq!(call(&mut l, &mut b, SET_POS, &[h, 5]), 0);
        assert_eq!(call(&mut l, &mut b, SET_POS, &[h, 6]), ERR_INVALID_BOUNDS);
        // a shrink zeroes exactly the vacated tail [2, 5)
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e, 6, 9]), 0);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 2]), 0);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 2]), 2);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 5]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 4]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 6]), 9);
        assert_eq!(call(&mut l, &mut b, FREE, &[h]), 0);
    }

    #[test]
    fn plan1147_ledger_reset_bumps_the_generation_and_refuses_old_ranges() {
        let mut l = ledger();
        let mut b = Win32PlatformIo::default();
        let h = call(&mut l, &mut b, ALLOC, &[16]);
        let e1 = call(&mut l, &mut b, EPOCH, &[h]);
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e1, 2, 77]), 0);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 4]), 0);
        let e2 = call(&mut l, &mut b, RESET, &[h]);
        assert!(e2 >= 1 && e2 != e1, "reset returns a fresh epoch: {e2}");
        // the SAME handle is a fresh, empty buffer under the new generation
        assert_eq!(call(&mut l, &mut b, EPOCH, &[h]), e2);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 1]), 0);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 2]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e2, 2]), 0);
        // every access of the old generation is refused by name
        assert_eq!(call(&mut l, &mut b, CHECK, &[h, e1, 0, 4]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e1, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e1, 0, 5]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, CHECK, &[h, 0, 0, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, CHECK, &[h, -7, 0, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e2, 0]), 0);
        // and the new generation is writable again
        assert_eq!(call(&mut l, &mut b, WRITE, &[h, e2, 0, 1]), 0);
        assert_eq!(call(&mut l, &mut b, READ, &[h, e2, 0]), 1);
        assert_eq!(call(&mut l, &mut b, FREE, &[h]), 0);
    }

    #[test]
    fn plan1147_ledger_epoch_is_session_wide_so_a_range_of_a_is_stale_on_b() {
        let mut l = ledger();
        let mut b = Win32PlatformIo::default();
        let a = call(&mut l, &mut b, ALLOC, &[8]);
        let bb = call(&mut l, &mut b, ALLOC, &[8]);
        let ea = call(&mut l, &mut b, EPOCH, &[a]);
        let eb = call(&mut l, &mut b, EPOCH, &[bb]);
        assert_ne!(ea, eb, "two live buffers never share a generation");
        assert_eq!(call(&mut l, &mut b, WRITE, &[bb, eb, 0, 5]), 0);
        // a range of A handed to B (or a forged epoch) is refused
        assert_eq!(call(&mut l, &mut b, CHECK, &[bb, ea, 0, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, READ, &[bb, ea, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, WRITE, &[bb, ea, 0, 9]), ERR_STALE);
        // a forged epoch (not B's own consecutive one) is refused too
        assert_eq!(call(&mut l, &mut b, WRITE, &[bb, eb + 1, 0, 9]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, READ, &[bb, eb, 0]), 5);
    }

    #[test]
    fn plan1147_ledger_release_double_release_and_reallocation() {
        let mut l = ledger();
        let mut b = Win32PlatformIo::default();
        let h = call(&mut l, &mut b, ALLOC, &[8]);
        let e = call(&mut l, &mut b, EPOCH, &[h]);
        assert_eq!(call(&mut l, &mut b, FREE, &[h]), 0);
        // use after free and a second free are "already released"
        assert_eq!(call(&mut l, &mut b, FREE, &[h]), ERR_ALREADY_RELEASED);
        assert_eq!(call(&mut l, &mut b, EPOCH, &[h]), ERR_ALREADY_RELEASED);
        assert_eq!(call(&mut l, &mut b, STAT, &[h, 0]), ERR_ALREADY_RELEASED);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[h, 1]), ERR_ALREADY_RELEASED);
        assert_eq!(
            call(&mut l, &mut b, CHECK, &[h, e, 0, 0]),
            ERR_ALREADY_RELEASED
        );
        assert_eq!(call(&mut l, &mut b, READ, &[h, e, 0]), ERR_ALREADY_RELEASED);
        assert_eq!(
            call(&mut l, &mut b, WRITE, &[h, e, 0, 1]),
            ERR_ALREADY_RELEASED
        );
        assert_eq!(call(&mut l, &mut b, RESET, &[h]), ERR_ALREADY_RELEASED);
        // a buffer allocated afterwards is another generation: the old
        // range is stale against it and its bytes are its own
        let h2 = call(&mut l, &mut b, ALLOC, &[8]);
        let e2 = call(&mut l, &mut b, EPOCH, &[h2]);
        assert_ne!(e2, e);
        assert_eq!(call(&mut l, &mut b, CHECK, &[h2, e, 0, 0]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, WRITE, &[h2, e, 0, 1]), ERR_STALE);
        assert_eq!(call(&mut l, &mut b, READ, &[h2, e2, 0]), 0);
    }

    #[test]
    fn plan1147_ledger_foreign_origin_and_unknown_handles() {
        let mut l = ledger();
        let mut b = Win32PlatformIo::default();
        let out = call(&mut l, &mut b, "auto.platform.io.stdout.v1", &[]);
        assert!(out > 0);
        // a stream handle is a foreign instance for every buffer entry point
        assert_eq!(call(&mut l, &mut b, STAT, &[out, 0]), ERR_WRONG_ORIGIN);
        assert_eq!(call(&mut l, &mut b, EPOCH, &[out]), ERR_WRONG_ORIGIN);
        assert_eq!(call(&mut l, &mut b, SET_LEN, &[out, 1]), ERR_WRONG_ORIGIN);
        assert_eq!(
            call(&mut l, &mut b, CHECK, &[out, 1, 0, 0]),
            ERR_WRONG_ORIGIN
        );
        assert_eq!(call(&mut l, &mut b, READ, &[out, 1, 0]), ERR_WRONG_ORIGIN);
        assert_eq!(
            call(&mut l, &mut b, WRITE, &[out, 1, 0, 1]),
            ERR_WRONG_ORIGIN
        );
        assert_eq!(call(&mut l, &mut b, RESET, &[out]), ERR_WRONG_ORIGIN);
        // `free` refuses it, so the stream stays open
        assert_eq!(call(&mut l, &mut b, FREE, &[out]), ERR_WRONG_ORIGIN);
        assert!(call(&mut l, &mut b, "auto.platform.io.stdout.v1", &[]) > 0);
        // numbers that are no handle at all
        for bad in [0, -5, 999_999] {
            assert_eq!(call(&mut l, &mut b, STAT, &[bad, 0]), ERR_INVALID_HANDLE);
            assert_eq!(call(&mut l, &mut b, FREE, &[bad]), ERR_INVALID_HANDLE);
        }
    }
}
