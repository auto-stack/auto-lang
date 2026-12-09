//! PLAN-1039 typed source platform I/O & OS memory symbols (`platform.io/1`, `platform.mem/1`).
//! No provider or host addresses appear in source or HIR.

use super::resolve::VT;

pub const CAP_STDOUT: &str = "platform.io.stdout";
pub const CAP_STDERR: &str = "platform.io.stderr";
pub const CAP_WRITE: &str = "platform.io.write";
pub const CAP_MEM: &str = "platform.mem";
/// PLAN-1040: the Linux direct-syscall internal probe seam — NOT a public
/// file API (full public File/path stays PLAN-973). Sources reach it only
/// through these internal reserved names.
pub const CAP_PROBE: &str = "platform.probe";
/// PLAN-974 (T-02): the minimal TCP socket face — `platform.net/1`.
/// Full public net/http Auto API stays this package's later tasks; these
/// four primitives are the OS thin adapter the Auto protocol rides.
pub const CAP_NET_CONNECT: &str = "platform.net.connect";
pub const CAP_NET_WRITE: &str = "platform.net.write";
pub const CAP_NET_READ: &str = "platform.net.read";
pub const CAP_NET_CLOSE: &str = "platform.net.close";
/// PLAN-974 (T-02 inc3): the server face — listen + accept share one cap.
pub const CAP_NET_LISTEN: &str = "platform.net.listen";
pub const CAP_NET_UDP: &str = "platform.net.udp";
pub const CAP_NET_IPC: &str = "platform.net.ipc";
pub const CAP_NET_DNS: &str = "platform.net.dns";
pub const CAP_NET_TLS_SERVER: &str = "platform.net.tls_server";
// PLAN-973 system-resource capabilities (one per resource family; stdin
// joins io with its own grant so a session can take output-only).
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
pub const CAP_SIGNAL: &str = "platform.signal";
pub const CAP_THREAD: &str = "platform.thread";
pub const CAP_ATOMIC: &str = "platform.atomic";
pub const CAP_SQLITE: &str = "platform.sqlite";
/// PLAN-1007 T-C03: provider-owned read-only large buffer view primitives.
pub const CAP_VIEW: &str = "platform.view";

#[derive(Clone, Copy, Debug)]
pub struct PlatformSourceOp {
    pub callee: &'static str,
    pub symbol: &'static str,
    pub params: &'static [VT],
    pub result: VT,
    pub capability: &'static str,
}

const P_EMPTY: &[VT] = &[];
const P_I32: &[VT] = &[VT::I32];
const P_I32_NET: &[VT] = &[VT::I32];
const P_4I32: &[VT] = &[VT::I32, VT::I32, VT::I32, VT::I32];
const P_I32_STR: &[VT] = &[VT::I32, VT::Str];
const P_I32_STR_2I32: &[VT] = &[VT::I32, VT::Str, VT::I32, VT::I32];
const P_2I32: &[VT] = &[VT::I32, VT::I32];
const P_3I32: &[VT] = &[VT::I32, VT::I32, VT::I32];
const P_STR_I32: &[VT] = &[VT::Str, VT::I32];
const P_I32_STR_NET: &[VT] = &[VT::I32, VT::Str];
// PLAN-973 shapes.
const P_5I32: &[VT] = &[VT::I32, VT::I32, VT::I32, VT::I32, VT::I32];
const P_6I32: &[VT] = &[VT::I32, VT::I32, VT::I32, VT::I32, VT::I32, VT::I32];
const P_7I32: &[VT] = &[VT::I32; 7];
const P_STR: &[VT] = &[VT::Str];
const P_2STR: &[VT] = &[VT::Str, VT::Str];
const P_STR_2I32: &[VT] = &[VT::Str, VT::I32, VT::I32];
const P_STR_I32_STR_2I32: &[VT] = &[VT::Str, VT::I32, VT::Str, VT::I32, VT::I32];
const P_2STR_I32: &[VT] = &[VT::Str, VT::Str, VT::I32];
const P_I32_2STR_2I32: &[VT] = &[VT::I32, VT::Str, VT::Str, VT::I32, VT::I32];

pub const PLATFORM_SOURCE_OPS: &[PlatformSourceOp] = &[
    PlatformSourceOp {
        callee: "io_stdout",
        symbol: "auto.platform.io.stdout.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_STDOUT,
    },
    PlatformSourceOp {
        callee: "io_stderr",
        symbol: "auto.platform.io.stderr.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_STDERR,
    },
    PlatformSourceOp {
        callee: "io_write_some",
        symbol: "auto.platform.io.write_some.v1",
        params: P_I32_STR,
        result: VT::I32,
        capability: CAP_WRITE,
    },
    PlatformSourceOp {
        callee: "io_write_some_slice",
        symbol: "auto.platform.io.write_some_slice.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_WRITE,
    },
    PlatformSourceOp {
        callee: "io_last_error",
        symbol: "auto.platform.io.last_error.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_WRITE,
    },
    // PLAN-1041: classify a std stream — 1 = Windows text console, 2 =
    // byte sink (file/pipe/Linux stream); negative error on real
    // classification failures.
    PlatformSourceOp {
        callee: "io_console_kind",
        symbol: "auto.platform.io.console_kind.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_WRITE,
    },
    // PLAN-1041: write UTF-16LE code units from an OS memory region to a
    // Windows text console (`WriteConsoleW`); params (stream handle,
    // region handle, unit offset, unit count); returns units written.
    PlatformSourceOp {
        callee: "io_console_write16",
        symbol: "auto.platform.io.console_write16.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_WRITE,
    },
    PlatformSourceOp {
        callee: "mem_page_size",
        symbol: "auto.platform.mem.page_size.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_alloc_granularity",
        symbol: "auto.platform.mem.alloc_granularity.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_alloc",
        symbol: "auto.platform.mem.alloc.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_free",
        symbol: "auto.platform.mem.free.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_logical_len",
        symbol: "auto.platform.mem.logical_len.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_mapped_len",
        symbol: "auto.platform.mem.mapped_len.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_borrow",
        symbol: "auto.platform.mem.borrow.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_unborrow",
        symbol: "auto.platform.mem.unborrow.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_write_u8",
        symbol: "auto.platform.mem.write_u8.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_read_u8",
        symbol: "auto.platform.mem.read_u8.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    // PLAN-1147 T-03: byte-buffer ledger state and generation-checked
    // range access (i32 in/out; see av-core platform_io.rs for the contract:
    // a range is (handle, epoch, off, len); epoch mismatch is ERR_STALE).
    PlatformSourceOp {
        callee: "mem_buf_stat",
        symbol: "auto.platform.mem.buf_stat.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_buf_set_len",
        symbol: "auto.platform.mem.buf_set_len.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_buf_set_pos",
        symbol: "auto.platform.mem.buf_set_pos.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_buf_epoch",
        symbol: "auto.platform.mem.buf_epoch.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_buf_reset",
        symbol: "auto.platform.mem.buf_reset.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_view_check",
        symbol: "auto.platform.mem.view_check.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_view_read_u8",
        symbol: "auto.platform.mem.view_read_u8.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    // PLAN-1147 T-06 (ruling 1): the explicitly authorized per-transfer
    // budget path. `transfer_begin(limit)` = 0 for the default 16 MiB,
    // otherwise the caller's byte limit; while open, file and network I/O
    // charge THAT limit instead of the frozen 1 MiB run budget.
    PlatformSourceOp {
        callee: "transfer_begin",
        symbol: "auto.platform.transfer.begin.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "transfer_end",
        symbol: "auto.platform.transfer.end.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_MEM,
    },
    // `what`: 0 = limit, 1 = file bytes moved, 2 = net bytes moved.
    PlatformSourceOp {
        callee: "transfer_stat",
        symbol: "auto.platform.transfer.stat.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    PlatformSourceOp {
        callee: "mem_view_write_u8",
        symbol: "auto.platform.mem.view_write_u8.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_MEM,
    },
    // ---- PLAN-1040 Linux direct-syscall internal probe seam -------------
    PlatformSourceOp {
        callee: "probe_openat",
        symbol: "auto.platform.probe.openat.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_PROBE,
    },
    PlatformSourceOp {
        callee: "probe_write_fd",
        symbol: "auto.platform.probe.write_fd.v1",
        params: P_I32_STR,
        result: VT::I32,
        capability: CAP_PROBE,
    },
    PlatformSourceOp {
        callee: "probe_close",
        symbol: "auto.platform.probe.close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PROBE,
    },
    PlatformSourceOp {
        callee: "net_tcp_connect",
        symbol: "auto.platform.net.tcp_connect.v1",
        params: P_STR_I32,
        result: VT::I32,
        capability: CAP_NET_CONNECT,
    },
    PlatformSourceOp {
        callee: "net_tcp_write_region",
        symbol: "auto.platform.net.tcp_write_region.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_NET_WRITE,
    },
    PlatformSourceOp {
        callee: "net_tcp_write_some",
        symbol: "auto.platform.net.tcp_write_some.v1",
        params: P_I32_STR_NET,
        result: VT::I32,
        capability: CAP_NET_WRITE,
    },
    PlatformSourceOp {
        callee: "net_tcp_read_into",
        symbol: "auto.platform.net.tcp_read_into.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_NET_READ,
    },
    PlatformSourceOp {
        callee: "net_tcp_listen",
        symbol: "auto.platform.net.tcp_listen.v1",
        params: P_I32_NET,
        result: VT::I32,
        capability: CAP_NET_LISTEN,
    },
    PlatformSourceOp {
        callee: "net_tcp_accept",
        symbol: "auto.platform.net.tcp_accept.v1",
        params: P_I32_NET,
        result: VT::I32,
        capability: CAP_NET_LISTEN,
    },
    PlatformSourceOp {
        callee: "net_tcp_local_port",
        symbol: "auto.platform.net.tcp_local_port.v1",
        params: P_I32_NET,
        result: VT::I32,
        capability: CAP_NET_LISTEN,
    },
    PlatformSourceOp {
        callee: "net_tcp_close",
        symbol: "auto.platform.net.tcp_close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_NET_CLOSE,
    },
    // ---- PLAN-973 system-resource reserved names --------------------
    PlatformSourceOp {
        callee: "io_stdin",
        symbol: "auto.platform.io.stdin.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_STDIN,
    },
    PlatformSourceOp {
        callee: "file_open_w16",
        symbol: "auto.platform.file.open_w16.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_open_bytes",
        symbol: "auto.platform.file.open_bytes.v1",
        params: P_STR_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_read_some",
        symbol: "auto.platform.file.read_some.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_write_some",
        symbol: "auto.platform.file.write_some.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_seek",
        symbol: "auto.platform.file.seek.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_tell",
        symbol: "auto.platform.file.tell.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_hi",
        symbol: "auto.platform.file.hi.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_size",
        symbol: "auto.platform.file.size.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_mtime_ms",
        symbol: "auto.platform.file.mtime_ms.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_flush",
        symbol: "auto.platform.file.flush.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_close",
        symbol: "auto.platform.file.close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "path_attrs_w16",
        symbol: "auto.platform.file.path_attrs_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "path_attrs_bytes",
        symbol: "auto.platform.file.path_attrs_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "file_delete_w16",
        symbol: "auto.platform.file.delete_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "file_delete_bytes",
        symbol: "auto.platform.file.delete_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_create_w16",
        symbol: "auto.platform.file.dir_create_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_create_bytes",
        symbol: "auto.platform.file.dir_create_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_delete_w16",
        symbol: "auto.platform.file.dir_delete_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_delete_bytes",
        symbol: "auto.platform.file.dir_delete_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "file_replace_w16",
        symbol: "auto.platform.file.replace_w16.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "file_publish_w16",
        symbol: "auto.platform.file.publish_w16.v1",
        params: P_7I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    // PLAN-1180 T-03 (D-1147-03 ruling B): absolute monotonic-clock deadline
    // I/O primitives (deadline_lo, deadline_hi in monotonic ms -> -11 on
    // expiry) and staging registration for post-run / cancel cleanup.
    PlatformSourceOp {
        callee: "file_read_some_deadline",
        symbol: "auto.platform.file.read_some_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "file_write_some_deadline",
        symbol: "auto.platform.file.write_some_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_FILE,
    },
    PlatformSourceOp {
        callee: "net_tcp_read_into_deadline",
        symbol: "auto.platform.net.tcp_read_into_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_READ,
    },
    PlatformSourceOp {
        callee: "net_tcp_write_region_deadline",
        symbol: "auto.platform.net.tcp_write_region_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_WRITE,
    },
    PlatformSourceOp {
        callee: "file_stage_register_w16",
        symbol: "auto.platform.file.stage_register_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "file_replace_bytes",
        symbol: "auto.platform.file.replace_bytes.v1",
        params: P_2STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "canonical_w16",
        symbol: "auto.platform.file.canonical_w16.v1",
        params: P_5I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "canonical_bytes",
        symbol: "auto.platform.file.canonical_bytes.v1",
        params: P_STR_2I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_open_w16",
        symbol: "auto.platform.file.dir_open_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_next_w16",
        symbol: "auto.platform.file.dir_next_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_close",
        symbol: "auto.platform.file.dir_close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_open_bytes",
        symbol: "auto.platform.file.dir_open_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "dir_fill_bytes",
        symbol: "auto.platform.file.dir_fill_bytes.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PATH,
    },
    PlatformSourceOp {
        callee: "env_get_w16",
        symbol: "auto.platform.env.get_w16.v1",
        params: P_5I32,
        result: VT::I32,
        capability: CAP_ENV,
    },
    PlatformSourceOp {
        callee: "env_set_w16",
        symbol: "auto.platform.env.set_w16.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_ENV,
    },
    PlatformSourceOp {
        callee: "env_remove_w16",
        symbol: "auto.platform.env.remove_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_ENV,
    },
    PlatformSourceOp {
        callee: "env_get_bytes",
        symbol: "auto.platform.env.get_bytes.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_ENV,
    },
    PlatformSourceOp {
        callee: "clock_unix_ms",
        symbol: "auto.platform.clock.unix_ms.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_CLOCK,
    },
    PlatformSourceOp {
        callee: "clock_mono_ms",
        symbol: "auto.platform.clock.mono_ms.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_CLOCK,
    },
    PlatformSourceOp {
        callee: "clock_hi",
        symbol: "auto.platform.clock.hi.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_CLOCK,
    },
    PlatformSourceOp {
        callee: "sleep_ms",
        symbol: "auto.platform.clock.sleep_ms.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_CLOCK,
    },
    PlatformSourceOp {
        callee: "rand_fill",
        symbol: "auto.platform.entropy.rand_fill.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_ENTROPY,
    },
    PlatformSourceOp {
        callee: "proc_spawn_w16",
        symbol: "auto.platform.process.spawn_w16.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_spawn_bytes",
        symbol: "auto.platform.process.spawn_bytes.v1",
        params: P_STR_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_pipe_read",
        symbol: "auto.platform.process.pipe_read.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_wait",
        symbol: "auto.platform.process.wait.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_release",
        symbol: "auto.platform.process.release.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_exit",
        symbol: "auto.platform.process.exit.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_cmdline_w16",
        symbol: "auto.platform.process.cmdline_w16.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    /// PLAN-982 (Q-982-2 (a) step 1): the host-provided per-run argv line
    /// (narrow argv-read grant — never carries the spawn family).
    PlatformSourceOp {
        callee: "proc_run_argv_w16",
        symbol: "auto.platform.process.run_argv_w16.v1",
        params: P_2I32,
        result: VT::I32,
        capability: "platform.process.argv",
    },
    PlatformSourceOp {
        callee: "proc_cmdline_fill_bytes",
        symbol: "auto.platform.process.cmdline_fill_bytes.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_cwd_w16",
        symbol: "auto.platform.process.cwd_w16.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_cwd_bytes",
        symbol: "auto.platform.process.cwd_bytes.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_chdir_w16",
        symbol: "auto.platform.process.chdir_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_spawn_piped_w16",
        symbol: "auto.platform.process.spawn_piped_w16.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_spawn_piped_bytes",
        symbol: "auto.platform.process.spawn_piped_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_pipe_write",
        symbol: "auto.platform.process.pipe_write.v1",
        params: P_5I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_pipe_close",
        symbol: "auto.platform.process.pipe_close.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_try_wait",
        symbol: "auto.platform.process.try_wait.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_kill",
        symbol: "auto.platform.process.kill.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "signal_install",
        symbol: "auto.platform.signal.install.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SIGNAL,
    },
    PlatformSourceOp {
        callee: "signal_poll",
        symbol: "auto.platform.signal.poll.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: CAP_SIGNAL,
    },
    PlatformSourceOp {
        callee: "signal_raise_self",
        symbol: "auto.platform.signal.raise_self.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SIGNAL,
    },
    PlatformSourceOp {
        callee: "tty_is_tty",
        symbol: "auto.platform.tty.is_tty.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_STDOUT,
    },
    PlatformSourceOp {
        callee: "tty_size",
        symbol: "auto.platform.tty.size.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_STDOUT,
    },
    PlatformSourceOp {
        callee: "tty_set_raw",
        symbol: "auto.platform.tty.set_raw.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_STDIN,
    },
    PlatformSourceOp {
        callee: "proc_chdir_bytes",
        symbol: "auto.platform.process.chdir_bytes.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_PROC,
    },
    // ---- PLAN-1195 streaming TLS, listener close, stdin read, proc in dir ----
    PlatformSourceOp {
        callee: "net_tls_connect",
        symbol: "auto.platform.net.tls_connect.v1",
        params: P_STR_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_NET_CONNECT,
    },
    PlatformSourceOp {
        callee: "net_tls_write_region_deadline",
        symbol: "auto.platform.net.tls_write_region_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_WRITE,
    },
    PlatformSourceOp {
        callee: "net_tls_read_into_deadline",
        symbol: "auto.platform.net.tls_read_into_deadline.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_READ,
    },
    PlatformSourceOp {
        callee: "net_tls_cancel",
        symbol: "auto.platform.net.tls_cancel.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_NET_CLOSE,
    },
    PlatformSourceOp {
        callee: "net_tls_close",
        symbol: "auto.platform.net.tls_close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_NET_CLOSE,
    },
    PlatformSourceOp {
        callee: "net_tcp_listener_close",
        symbol: "auto.platform.net.tcp_listener_close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_NET_LISTEN,
    },
    PlatformSourceOp {
        callee: "net_poll_ready",
        symbol: "auto.platform.net.poll_ready.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_NET_READ,
    },
    PlatformSourceOp {
        callee: "io_stdin_read_some",
        symbol: "auto.platform.io.stdin_read_some.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_STDIN,
    },
    PlatformSourceOp {
        callee: "proc_spawn_in_dir_w16",
        symbol: "auto.platform.process.spawn_in_dir_w16.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    PlatformSourceOp {
        callee: "proc_spawn_in_dir_bytes",
        symbol: "auto.platform.process.spawn_in_dir_bytes.v1",
        params: P_2STR_I32,
        result: VT::I32,
        capability: CAP_PROC,
    },
    // ---- PLAN-1241: OS threads, hardware atomics & futex ----
    PlatformSourceOp {
        callee: "thread_query",
        symbol: "auto.platform.thread.query.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_park_timeout",
        symbol: "auto.platform.thread.park_timeout.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_unpark",
        symbol: "auto.platform.thread.unpark.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_spawn_work",
        symbol: "auto.platform.thread.spawn_work.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_join",
        symbol: "auto.platform.thread.join.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_is_finished",
        symbol: "auto.platform.thread.is_finished.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "thread_release",
        symbol: "auto.platform.thread.release.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_THREAD,
    },
    PlatformSourceOp {
        callee: "atomic_new",
        symbol: "auto.platform.atomic.new.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_load",
        symbol: "auto.platform.atomic.load.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_store",
        symbol: "auto.platform.atomic.store.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_swap",
        symbol: "auto.platform.atomic.swap.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_cas",
        symbol: "auto.platform.atomic.cas.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_fetch_add",
        symbol: "auto.platform.atomic.fetch_add.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_wait",
        symbol: "auto.platform.atomic.wait.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_wake",
        symbol: "auto.platform.atomic.wake.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    PlatformSourceOp {
        callee: "atomic_release",
        symbol: "auto.platform.atomic.release.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_ATOMIC,
    },
    // ---- PLAN-1242: UDP, IPC, DNS, socket options & TLS server ----
    PlatformSourceOp {
        callee: "net_udp_bind",
        symbol: "auto.platform.net.udp_bind.v1",
        params: P_STR_I32,
        result: VT::I32,
        capability: CAP_NET_UDP,
    },
    PlatformSourceOp {
        callee: "net_udp_send_to",
        symbol: "auto.platform.net.udp_send_to.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_NET_UDP,
    },
    PlatformSourceOp {
        callee: "net_udp_recv_from",
        symbol: "auto.platform.net.udp_recv_from.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_NET_UDP,
    },
    PlatformSourceOp {
        callee: "net_udp_ctrl",
        symbol: "auto.platform.net.udp_ctrl.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_NET_UDP,
    },
    PlatformSourceOp {
        callee: "net_ipc_open",
        symbol: "auto.platform.net.ipc_open.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_NET_IPC,
    },
    PlatformSourceOp {
        callee: "net_ipc_accept",
        symbol: "auto.platform.net.ipc_accept.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_NET_IPC,
    },
    PlatformSourceOp {
        callee: "net_ipc_io",
        symbol: "auto.platform.net.ipc_io.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_IPC,
    },
    PlatformSourceOp {
        callee: "net_dns_resolve",
        symbol: "auto.platform.net.dns_resolve.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_NET_DNS,
    },
    PlatformSourceOp {
        callee: "net_sock_opt",
        symbol: "auto.platform.net.sock_opt.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_NET_WRITE,
    },
    PlatformSourceOp {
        callee: "net_tls_srv_open",
        symbol: "auto.platform.net.tls_srv_open.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_NET_TLS_SERVER,
    },
    PlatformSourceOp {
        callee: "net_tls_srv_io",
        symbol: "auto.platform.net.tls_srv_io.v1",
        params: P_6I32,
        result: VT::I32,
        capability: CAP_NET_TLS_SERVER,
    },
    PlatformSourceOp {
        callee: "fs_link_op",
        symbol: "auto.platform.file.link_op.v1",
        params: P_I32_2STR_2I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "fs_attr_op",
        symbol: "auto.platform.file.attr_op.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "fs_lock_op",
        symbol: "auto.platform.file.lock_op.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "fs_mmap_open",
        symbol: "auto.platform.file.mmap_open.v1",
        params: P_STR_I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "fs_mmap_ctrl",
        symbol: "auto.platform.file.mmap_ctrl.v1",
        params: P_5I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "fs_watch_op",
        symbol: "auto.platform.file.watch_op.v1",
        params: P_I32_STR_2I32,
        result: VT::I32,
        capability: CAP_FS_ADV,
    },
    PlatformSourceOp {
        callee: "sys_info_str",
        symbol: "auto.platform.sys.info_str.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_SYS_INFO,
    },
    PlatformSourceOp {
        callee: "sys_info_i32",
        symbol: "auto.platform.sys.info_i32.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SYS_INFO,
    },
    PlatformSourceOp {
        callee: "dl_open",
        symbol: "auto.platform.dl.open.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_DL,
    },
    PlatformSourceOp {
        callee: "dl_sym",
        symbol: "auto.platform.dl.sym.v1",
        params: P_I32_STR,
        result: VT::I32,
        capability: CAP_DL,
    },
    PlatformSourceOp {
        callee: "dl_call",
        symbol: "auto.platform.dl.call.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_DL,
    },
    PlatformSourceOp {
        callee: "dl_close",
        symbol: "auto.platform.dl.close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_DL,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_open",
        symbol: "auto.platform.sqlite.open.v1",
        params: P_STR,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_close",
        symbol: "auto.platform.sqlite.close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_exec",
        symbol: "auto.platform.sqlite.exec.v1",
        params: P_I32_STR,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_prepare",
        symbol: "auto.platform.sqlite.prepare.v1",
        params: P_I32_STR,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_bind_int",
        symbol: "auto.platform.sqlite.bind_int.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_bind_text",
        symbol: "auto.platform.sqlite.bind_text.v1",
        params: P_STR_2I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_bind_null",
        symbol: "auto.platform.sqlite.bind_null.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_step",
        symbol: "auto.platform.sqlite.step.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_column_count",
        symbol: "auto.platform.sqlite.column_count.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_column_type",
        symbol: "auto.platform.sqlite.column_type.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_column_int",
        symbol: "auto.platform.sqlite.column_int.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_column_text_into",
        symbol: "auto.platform.sqlite.column_text_into.v1",
        params: P_5I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_reset",
        symbol: "auto.platform.sqlite.reset.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_finalize",
        symbol: "auto.platform.sqlite.finalize.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "pio_sqlite_last_error_into",
        symbol: "auto.platform.sqlite.last_error_into.v1",
        params: P_4I32,
        result: VT::I32,
        capability: CAP_SQLITE,
    },
    PlatformSourceOp {
        callee: "view_len",
        symbol: "auto.platform.view.len.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_at",
        symbol: "auto.platform.view.at.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_slice",
        symbol: "auto.platform.view.slice.v1",
        params: P_3I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_share",
        symbol: "auto.platform.view.share.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_materialize",
        symbol: "auto.platform.view.materialize.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_buf_at",
        symbol: "auto.platform.view.buf_at.v1",
        params: P_2I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_buf_free",
        symbol: "auto.platform.view.buf_free.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
    PlatformSourceOp {
        callee: "view_close",
        symbol: "auto.platform.view.close.v1",
        params: P_I32,
        result: VT::I32,
        capability: CAP_VIEW,
    },
];

pub fn lookup_callee(callee: &str) -> Option<&'static PlatformSourceOp> {
    PLATFORM_SOURCE_OPS.iter().find(|op| op.callee == callee)
}

pub fn signature(symbol: &str) -> Option<(&'static [VT], VT, &'static str)> {
    PLATFORM_SOURCE_OPS
        .iter()
        .find(|op| op.symbol == symbol)
        .map(|op| (op.params, op.result, op.capability))
}

pub fn is_reserved_name(name: &str) -> bool {
    lookup_callee(name).is_some()
}
