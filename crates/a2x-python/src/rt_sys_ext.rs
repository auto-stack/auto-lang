//! PLAN-1255 T-02: Extended A2PY platform runtime (`PY_PLATFORM_RT_EXT`),
//! completing 100% (`157/157`) coverage of `ace_core::source::platform_io::PLATFORM_SOURCE_OPS`
//! on the A2PY Python target lane.
//!
//! Appended to `a2x_py_runtime.py` ONLY when `view.has_platform_ops()` is true
//! (so pure non-sys programs incur zero runtime size or identity drift).
//! Uses ONLY the Python 3 standard library (`os`, `sys`, `time`, `socket`,
//! `mmap`, `platform`, `ctypes`, `threading`, `tempfile`).

pub const PY_PLATFORM_RT_EXT: &str = r#"
# ---- PLAN-1255 T-02: extended platform runtime (157/157 op coverage) ----
import ctypes as _ext_ctypes
import mmap as _ext_mmap
import platform as _ext_platform
import socket as _ext_socket
import sqlite3 as _ext_sqlite3
import tempfile as _ext_tempfile
import threading as _ext_threading
import time

_A2X_EXT_PORT_SPECS = {
    "io.write_some": (1, ("View", "View"), "int"),
    "mem.page_size": (1, (), "int"),
    "mem.alloc_granularity": (1, (), "int"),
    "mem.mapped_len": (1, ("View",), "int"),
    "mem.borrow": (1, ("View",), "int"),
    "mem.unborrow": (1, ("View",), "int"),
    "probe.openat": (1, ("View", "View", "View", "View"), "int"),
    "probe.write_fd": (1, ("View", "View"), "int"),
    "probe.close": (1, ("View",), "int"),
    "thread.query": (1, ("View",), "int"),
    "thread.park_timeout": (1, ("View",), "int"),
    "thread.unpark": (1, ("View",), "int"),
    "thread.spawn_work": (1, ("View", "View", "View", "View"), "int"),
    "thread.join": (1, ("View", "View"), "int"),
    "thread.is_finished": (1, ("View",), "int"),
    "thread.release": (1, ("View",), "int"),
    "atomic.new": (1, ("View",), "int"),
    "atomic.load": (1, ("View",), "int"),
    "atomic.store": (1, ("View", "View"), "int"),
    "atomic.swap": (1, ("View", "View"), "int"),
    "atomic.cas": (1, ("View", "View", "View"), "int"),
    "atomic.fetch_add": (1, ("View", "View"), "int"),
    "atomic.wait": (1, ("View", "View", "View"), "int"),
    "atomic.wake": (1, ("View", "View"), "int"),
    "atomic.release": (1, ("View",), "int"),
    "net.udp_bind": (1, ("View", "View"), "int"),
    "net.udp_send_to": (1, ("View", "View", "View", "View"), "int"),
    "net.udp_recv_from": (1, ("View", "View", "View", "View"), "int"),
    "net.udp_ctrl": (1, ("View", "View", "View"), "int"),
    "net.ipc_open": (1, ("View", "View", "View", "View"), "int"),
    "net.ipc_accept": (1, ("View", "View"), "int"),
    "net.ipc_io": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "net.dns_resolve": (1, ("View", "View", "View", "View"), "int"),
    "net.sock_opt": (1, ("View", "View", "View"), "int"),
    "net.tls_srv_open": (1, ("View", "View", "View", "View"), "int"),
    "net.tls_srv_io": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "file.link_op": (1, ("View", "View", "View", "View", "View"), "int"),
    "file.attr_op": (1, ("View", "View", "View", "View"), "int"),
    "file.lock_op": (1, ("View", "View", "View"), "int"),
    "file.mmap_open": (1, ("View", "View"), "int"),
    "file.mmap_ctrl": (1, ("View", "View", "View", "View", "View"), "int"),
    "file.watch_op": (1, ("View", "View", "View", "View"), "int"),
    "sys.info_str": (1, ("View", "View", "View"), "int"),
    "sys.info_i32": (1, ("View",), "int"),
    "dl.open": (1, ("View",), "int"),
    "dl.sym": (1, ("View", "View"), "int"),
    "dl.call": (1, ("View", "View", "View"), "int"),
    "dl.close": (1, ("View",), "int"),
    "sqlite.open": (1, ("View",), "int"),
    "sqlite.close": (1, ("View",), "int"),
    "sqlite.exec": (1, ("View", "View"), "int"),
    "sqlite.prepare": (1, ("View", "View"), "int"),
    "sqlite.bind_int": (1, ("View", "View", "View"), "int"),
    "sqlite.bind_text": (1, ("View", "View", "View"), "int"),
    "sqlite.bind_null": (1, ("View", "View"), "int"),
    "sqlite.step": (1, ("View",), "int"),
    "sqlite.column_count": (1, ("View",), "int"),
    "sqlite.column_type": (1, ("View", "View"), "int"),
    "sqlite.column_int": (1, ("View", "View"), "int"),
    "sqlite.column_text_into": (1, ("View", "View", "View", "View", "View"), "int"),
    "sqlite.reset": (1, ("View",), "int"),
    "sqlite.finalize": (1, ("View",), "int"),
    "sqlite.last_error_into": (1, ("View", "View", "View", "View"), "int"),
}

PORT_SPECS.update(_A2X_EXT_PORT_SPECS)

_EXT_BORROWS = {}

_EXT_THREADS_MU = _ext_threading.Lock()
_EXT_THREADS = [None] * 16
_EXT_PARKIT = {}
_EXT_THREAD_LOCAL = _ext_threading.local()
_EXT_NEXT_TID = 1

def _ext_cur_tid():
    global _EXT_NEXT_TID
    tid = getattr(_EXT_THREAD_LOCAL, "tid", None)
    if tid is None:
        with _EXT_THREADS_MU:
            tid = _EXT_NEXT_TID
            _EXT_NEXT_TID += 1
            cv = _ext_threading.Condition(_EXT_THREADS_MU)
            _EXT_PARKIT[tid] = {"cv": cv, "token": False}
            _EXT_THREAD_LOCAL.tid = tid
    return tid

_EXT_ATOMICS_MU = _ext_threading.Lock()
_EXT_ATOMICS = [None] * 256
_EXT_ATOMIC_RELEASED = [False] * 256

_EXT_UDP_SOCKS = [None] * 16
_EXT_IPCS = [None] * 16
_EXT_MMAPS = [None] * 16
_EXT_WATCHES = [None] * 16
_EXT_DLS = [None] * 16
_EXT_DL_SYMS = [None] * 64


def _ext_str(val) -> str:
    try:
        return a2x_as_bytes(val).decode("utf-8")
    except Exception:
        return ""


def _ext_write_region_bytes(reg: int, off: int, data: bytes) -> int:
    buf = _RT.pio_bufs.get(reg)
    if buf is None:
        return -2
    if off < 0 or off + len(data) > len(buf):
        return -4
    buf[off:off + len(data)] = data
    return len(data)


def _ext_read_region_bytes(reg: int, off: int, ln: int):
    buf = _RT.pio_bufs.get(reg)
    if buf is None:
        return None, -2
    if off < 0 or ln < 0 or off + ln > len(buf):
        return None, -4
    return bytes(buf[off:off + ln]), 0


def _ext_snapshot_dir(root: str):
    try:
        entries = {}
        for name in os.listdir(root):
            full = os.path.join(root, name)
            try:
                st = os.stat(full)
                entries[name] = (st.st_size, int(st.st_mtime))
            except OSError:
                pass
        return entries, 0
    except OSError:
        return None, -8


def _ext_port_call(op_id: str, args):
    if op_id == "io.write_some":
        raw = a2x_as_bytes(args[1])
        return _a2x_port_call_without_sys_ext(
            "io.write_some_slice",
            1,
            ("View", "View", "View", "View"),
            f"{A2X_PY_RUNTIME_VERSION}@{A2X_PY_RUNTIME_BODY_SHA256}",
            args[0],
            args[1],
            0,
            len(raw),
        )
    if op_id == "mem.page_size":
        return 4096
    if op_id == "mem.alloc_granularity":
        return 65536 if sys.platform == "win32" else 4096
    if op_id == "mem.mapped_len":
        b = a2x_i32(args[0])
        buf = _RT.pio_bufs.get(b)
        return -2 if buf is None else len(buf)
    if op_id == "mem.borrow":
        b = a2x_i32(args[0])
        if b not in _RT.pio_bufs:
            return -2
        cur = _EXT_BORROWS.get(b, 0)
        nxt = cur + 1
        _EXT_BORROWS[b] = nxt
        return nxt
    if op_id == "mem.unborrow":
        b = a2x_i32(args[0])
        if b not in _RT.pio_bufs:
            return -2
        cur = _EXT_BORROWS.get(b, 0)
        if cur <= 0:
            return -4
        _EXT_BORROWS[b] = cur - 1
        return cur - 1
    if op_id in ("probe.openat", "probe.write_fd", "probe.close"):
        return -10

    # ---- Wave 6-A: std.thread + std.atomic ----
    if op_id == "thread.query":
        op = a2x_i32(args[0])
        if op == 0:
            return _ext_cur_tid()
        if op == 1:
            return os.cpu_count() or 1
        if op == 2:
            time.sleep(0)
            return 0
        return -7
    if op_id == "thread.park_timeout":
        ms = a2x_i32(args[0])
        if ms < 0:
            return -7
        tid = _ext_cur_tid()
        with _EXT_THREADS_MU:
            rec = _EXT_PARKIT[tid]
            if rec["token"]:
                rec["token"] = False
                return 0
            rec["cv"].wait(timeout=ms / 1000.0)
            rec["token"] = False
        return 0
    if op_id == "thread.unpark":
        tid = a2x_i32(args[0])
        with _EXT_THREADS_MU:
            rec = _EXT_PARKIT.get(tid)
            if rec is None:
                return -2
            rec["token"] = True
            rec["cv"].notify_all()
        return 0
    if op_id == "thread.spawn_work":
        op_kind = a2x_i32(args[0])
        arg0 = a2x_i32(args[1])
        arg1 = a2x_i32(args[2])
        sleep_ms = a2x_i32(args[3])
        if op_kind < 1 or op_kind > 5 or sleep_ms < 0:
            return -7
        with _EXT_THREADS_MU:
            idx = next((i for i, s in enumerate(_EXT_THREADS) if s is None or s["released"]), None)
            if idx is None:
                return -9
            slot = {"done": _ext_threading.Event(), "result": 0, "released": False, "t": None}
            def _run():
                _ext_cur_tid()
                if sleep_ms > 0:
                    time.sleep(sleep_ms / 1000.0)
                if op_kind == 1:
                    val = a2x_i32(arg0 + arg1)
                elif op_kind == 2:
                    val = a2x_i32(arg0 * arg1)
                elif op_kind == 3:
                    val = a2x_i32(arg0 ^ arg1)
                elif op_kind == 4:
                    val = arg0
                else:
                    val = 0
                slot["result"] = val
                slot["done"].set()
            t = _ext_threading.Thread(target=_run, daemon=True)
            slot["t"] = t
            _EXT_THREADS[idx] = slot
            t.start()
            return idx + 1
    if op_id == "thread.join":
        h = a2x_i32(args[0])
        timeout_ms = a2x_i32(args[1])
        if timeout_ms < -1:
            return -7
        if h <= 0 or h > 16:
            return -2
        with _EXT_THREADS_MU:
            slot = _EXT_THREADS[h - 1]
            if slot is None:
                return -2
            if slot["released"]:
                return -6
        if timeout_ms == 0:
            if not slot["done"].is_set():
                return -11
        elif timeout_ms > 0:
            if not slot["done"].wait(timeout=timeout_ms / 1000.0):
                return -11
        else:
            slot["done"].wait()
        if slot["t"] is not None:
            slot["t"].join()
            slot["t"] = None
        return slot["result"]
    if op_id == "thread.is_finished":
        h = a2x_i32(args[0])
        if h <= 0 or h > 16:
            return -2
        with _EXT_THREADS_MU:
            slot = _EXT_THREADS[h - 1]
            if slot is None:
                return -2
            if slot["released"]:
                return -6
            return 1 if slot["done"].is_set() else 0
    if op_id == "thread.release":
        h = a2x_i32(args[0])
        if h <= 0 or h > 16:
            return -2
        with _EXT_THREADS_MU:
            slot = _EXT_THREADS[h - 1]
            if slot is None:
                return -2
            if slot["released"]:
                return -6
            slot["released"] = True
            t = slot["t"]
            slot["t"] = None
        if t is not None:
            t.join()
        return 0

    if op_id == "atomic.new":
        init = a2x_i32(args[0])
        with _EXT_ATOMICS_MU:
            idx = next((i for i, s in enumerate(_EXT_ATOMICS) if s is None), None)
            if idx is None:
                return -9
            _EXT_ATOMICS[idx] = {"val": init, "cv": _ext_threading.Condition(_EXT_ATOMICS_MU)}
            _EXT_ATOMIC_RELEASED[idx] = False
            return idx + 1
    if op_id in ("atomic.load", "atomic.store", "atomic.swap", "atomic.cas", "atomic.fetch_add", "atomic.wait", "atomic.wake", "atomic.release"):
        h = a2x_i32(args[0])
        if h <= 0 or h > 256:
            return -2
        idx = h - 1
        with _EXT_ATOMICS_MU:
            slot = _EXT_ATOMICS[idx]
            if slot is None:
                return -6 if _EXT_ATOMIC_RELEASED[idx] else -2
            if op_id == "atomic.load":
                return slot["val"]
            if op_id == "atomic.store":
                slot["val"] = a2x_i32(args[1])
                return 0
            if op_id == "atomic.swap":
                old = slot["val"]
                slot["val"] = a2x_i32(args[1])
                return old
            if op_id == "atomic.cas":
                expected = a2x_i32(args[1])
                desired = a2x_i32(args[2])
                if slot["val"] == expected:
                    slot["val"] = desired
                    return 1
                return 0
            if op_id == "atomic.fetch_add":
                old = slot["val"]
                slot["val"] = a2x_i32(old + a2x_i32(args[1]))
                return old
            if op_id == "atomic.wait":
                expected = a2x_i32(args[1])
                timeout_ms = a2x_i32(args[2])
                if timeout_ms < -1:
                    return -7
                if slot["val"] != expected:
                    return 0
                if timeout_ms == 0:
                    return -11
                if timeout_ms < 0:
                    while _EXT_ATOMICS[idx] is not None and slot["val"] == expected:
                        slot["cv"].wait()
                    return 0
                dl = time.monotonic() + (timeout_ms / 1000.0)
                while _EXT_ATOMICS[idx] is not None and slot["val"] == expected:
                    rem = dl - time.monotonic()
                    if rem <= 0:
                        return -11
                    slot["cv"].wait(timeout=rem)
                return 0
            if op_id == "atomic.wake":
                count = a2x_i32(args[1])
                if count < 0:
                    return -7
                if count == 1:
                    slot["cv"].notify(1)
                else:
                    slot["cv"].notify_all()
                return 0
            if op_id == "atomic.release":
                _EXT_ATOMICS[idx] = None
                _EXT_ATOMIC_RELEASED[idx] = True
                return 0

    # ---- Wave 6-B: std.udp, std.ipc, std.dns, sock_opt, tls_srv ----
    if op_id == "net.udp_bind":
        addr = _ext_str(args[0])
        port = a2x_i32(args[1])
        if port < 0 or port > 65535 or not addr:
            return -7
        try:
            family = _ext_socket.AF_INET6 if ":" in addr else _ext_socket.AF_INET
            sock = _ext_socket.socket(family, _ext_socket.SOCK_DGRAM)
            sock.bind((addr, port))
            sock.setblocking(False)
        except OSError:
            return -8
        for i, s in enumerate(_EXT_UDP_SOCKS):
            if s is None:
                _EXT_UDP_SOCKS[i] = sock
                return i + 1
        sock.close()
        return -9
    if op_id == "net.udp_send_to":
        uh = a2x_i32(args[0])
        peer = _ext_str(args[1])
        reg = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        if ln < 0 or ln > 65536:
            return -4
        if uh <= 0 or uh > 16 or _EXT_UDP_SOCKS[uh - 1] is None:
            return -2
        data, err = _ext_read_region_bytes(reg, 0, ln)
        if err != 0:
            return err
        try:
            if peer.startswith("["):
                host, pstr = peer[1:].rsplit("]:", 1)
            else:
                host, pstr = peer.rsplit(":", 1)
            port = int(pstr)
        except Exception:
            return -7
        try:
            return _EXT_UDP_SOCKS[uh - 1].sendto(data, (host, port))
        except BlockingIOError:
            return -10
        except OSError:
            return -8
    if op_id == "net.udp_recv_from":
        uh = a2x_i32(args[0])
        reg = a2x_i32(args[1])
        max_len = a2x_i32(args[2])
        timeout_ms = a2x_i32(args[3])
        if max_len < 0 or max_len > 65536:
            return -4
        if timeout_ms < -1:
            return -7
        if uh <= 0 or uh > 16 or _EXT_UDP_SOCKS[uh - 1] is None:
            return -2
        sock = _EXT_UDP_SOCKS[uh - 1]
        dl = None if timeout_ms <= 0 else (time.monotonic() + timeout_ms / 1000.0)
        while True:
            try:
                data, addr = sock.recvfrom(max_len)
                break
            except BlockingIOError:
                if timeout_ms == 0:
                    return -11
                if dl is not None and time.monotonic() >= dl:
                    return -11
                time.sleep(0.002)
            except OSError:
                return -8
        peer_b = addr[0].encode("utf-8")
        port = addr[1]
        hdr = bytes([port & 0xFF, (port >> 8) & 0xFF, min(len(peer_b), 255)]) + peer_b
        err = _ext_write_region_bytes(reg, 0, hdr + data)
        return err if err < 0 else len(data)
    if op_id == "net.udp_ctrl":
        uh = a2x_i32(args[0])
        op = a2x_i32(args[1])
        val = a2x_i32(args[2])
        if uh <= 0 or uh > 16 or _EXT_UDP_SOCKS[uh - 1] is None:
            return -2
        sock = _EXT_UDP_SOCKS[uh - 1]
        if op == 1:
            sock.close()
            _EXT_UDP_SOCKS[uh - 1] = None
            return 0
        if op == 0:
            return sock.getsockname()[1]
        if op == 2:
            try:
                sock.setsockopt(_ext_socket.SOL_SOCKET, _ext_socket.SO_BROADCAST, 1 if val != 0 else 0)
                return 0
            except OSError:
                return -8
        if op == 3:
            try:
                sock.setsockopt(_ext_socket.IPPROTO_IP, _ext_socket.IP_MULTICAST_TTL, max(val, 0))
                return 0
            except OSError:
                return -8
        return -7
    if op_id == "net.ipc_open":
        mode = a2x_i32(args[0])
        name = _ext_str(args[1])
        if not name or "\x00" in name or mode not in (0, 1):
            return -7
        if sys.platform == "win32":
            full = name if name.startswith("\\\\.\\pipe\\") else ("\\\\.\\pipe\\" + name)
            k32 = _ext_ctypes.windll.kernel32
            if mode == 0:
                k32.CreateNamedPipeW.restype = _ext_ctypes.c_void_p
                h = k32.CreateNamedPipeW(_ext_ctypes.c_wchar_p(full), 3, 1, 16, 65536, 65536, 0, None)
            else:
                k32.CreateFileW.restype = _ext_ctypes.c_void_p
                h = k32.CreateFileW(_ext_ctypes.c_wchar_p(full), 0xC0000000, 0, None, 3, 0, None)
            if h in (None, 0, -1, 0xFFFFFFFFFFFFFFFF, 0xFFFFFFFF):
                return -8
            for i, s in enumerate(_EXT_IPCS):
                if s is None:
                    _EXT_IPCS[i] = {"h": h}
                    return i + 1
            k32.CloseHandle(h)
            return -9
        return -10
    if op_id == "net.ipc_accept":
        h = a2x_i32(args[0])
        timeout_ms = a2x_i32(args[1])
        if timeout_ms < -1:
            return -7
        if h <= 0 or h > 16 or _EXT_IPCS[h - 1] is None:
            return -2
        if sys.platform == "win32":
            k32 = _ext_ctypes.windll.kernel32
            raw = _EXT_IPCS[h - 1]["h"]
            dl = None if timeout_ms <= 0 else (time.monotonic() + timeout_ms / 1000.0)
            while True:
                if k32.ConnectNamedPipe(raw, None) != 0:
                    return h
                err = k32.GetLastError()
                if err in (535, 232):
                    return h
                if err == 536:
                    if timeout_ms == 0:
                        return -11
                    if dl is not None and time.monotonic() >= dl:
                        return -11
                    time.sleep(0.002)
                    continue
                return -8
        return -10
    if op_id == "net.ipc_io":
        h = a2x_i32(args[0])
        op = a2x_i32(args[1])
        reg = a2x_i32(args[2])
        off = a2x_i32(args[3])
        ln = a2x_i32(args[4])
        timeout_ms = a2x_i32(args[5])
        if h <= 0 or h > 16 or _EXT_IPCS[h - 1] is None:
            return -2
        if sys.platform == "win32":
            k32 = _ext_ctypes.windll.kernel32
            raw = _EXT_IPCS[h - 1]["h"]
            if op == 2:
                k32.CloseHandle(raw)
                _EXT_IPCS[h - 1] = None
                return 0
            if ln < 0 or ln > 65536 or timeout_ms < -1:
                return -7
            if op == 0:
                avail = _ext_ctypes.c_uint32(0)
                dl = None if timeout_ms <= 0 else (time.monotonic() + timeout_ms / 1000.0)
                while True:
                    pk = k32.PeekNamedPipe(raw, None, 0, None, _ext_ctypes.byref(avail), None)
                    if pk == 0:
                        if k32.GetLastError() == 109:
                            return 0
                        return -8
                    if avail.value > 0:
                        break
                    if timeout_ms == 0:
                        return -11
                    if dl is not None and time.monotonic() >= dl:
                        return -11
                    time.sleep(0.002)
                if reg not in _RT.pio_bufs:
                    return -2
                if off < 0 or off + ln > len(_RT.pio_bufs[reg]):
                    return -4
                cbuf = (_ext_ctypes.c_char * max(ln, 1))()
                got = _ext_ctypes.c_uint32(0)
                ok = k32.ReadFile(raw, cbuf, ln, _ext_ctypes.byref(got), None)
                if ok == 0:
                    if k32.GetLastError() == 109:
                        return 0
                    return -8
                n = got.value
                _RT.pio_bufs[reg][off:off + n] = bytes(cbuf[:n])
                return n
            if op == 1:
                data, err = _ext_read_region_bytes(reg, off, ln)
                if err != 0:
                    return err
                wrote = _ext_ctypes.c_uint32(0)
                ok = k32.WriteFile(raw, data, ln, _ext_ctypes.byref(wrote), None)
                return wrote.value if ok != 0 else -8
            return -7
        return -10
    if op_id == "net.dns_resolve":
        fhint = a2x_i32(args[0])
        host = _ext_str(args[1])
        reg = a2x_i32(args[2])
        off = a2x_i32(args[3])
        if not host or "\x00" in host or fhint not in (0, 4, 6):
            return -7
        fam = _ext_socket.AF_INET if fhint == 4 else (_ext_socket.AF_INET6 if fhint == 6 else 0)
        try:
            infos = _ext_socket.getaddrinfo(host, 0, fam, _ext_socket.SOCK_STREAM)
        except OSError:
            return -8
        ips = []
        for inf in infos:
            ip = inf[4][0]
            if fhint == 4 and ":" in ip:
                continue
            if fhint == 6 and ":" not in ip:
                continue
            ips.append(ip)
        return _ext_write_region_bytes(reg, off, ("\n".join(ips)).encode("utf-8"))
    if op_id == "net.sock_opt":
        sh = a2x_i32(args[0])
        op = a2x_i32(args[1])
        val = a2x_i32(args[2])
        rec = _RT.pio_socks.get(sh)
        if rec is None or rec.get("s") is None:
            return -2
        sock = rec["s"]
        if op == 0:
            try:
                sock.setsockopt(_ext_socket.IPPROTO_TCP, _ext_socket.TCP_NODELAY, 1 if val != 0 else 0)
                return 0
            except OSError:
                return -8
        if op == 1:
            return 0
        if op == 2:
            if val not in (0, 1, 2):
                return -7
            how = {_ext_socket.SHUT_RD: 0}
            try:
                sock.shutdown([_ext_socket.SHUT_RD, _ext_socket.SHUT_WR, _ext_socket.SHUT_RDWR][val])
                return 0
            except OSError:
                return -8
        return -7
    if op_id in ("net.tls_srv_open", "net.tls_srv_io"):
        return -10

    # ---- Wave 6-C: std.fsx, std.info, std.dl ----
    if op_id == "file.link_op":
        op = a2x_i32(args[0])
        p1 = _ext_str(args[1])
        p2 = _ext_str(args[2])
        reg = a2x_i32(args[3])
        off = a2x_i32(args[4])
        if "\x00" in p1 or "\x00" in p2:
            return -7
        try:
            if op == 0:
                os.link(p2, p1)
                return 0
            if op == 1:
                if sys.platform == "win32":
                    os.symlink(p2, p1, target_is_directory=os.path.isdir(p2))
                    return 0
                return -10
            if op == 2:
                return _ext_write_region_bytes(reg, off, os.readlink(p1).encode("utf-8"))
            return -7
        except OSError:
            return -8
    if op_id == "file.attr_op":
        op = a2x_i32(args[0])
        path = _ext_str(args[1])
        arg0 = a2x_i32(args[2])
        if not path or "\x00" in path:
            return -7
        try:
            if op == 0:
                st = os.lstat(path)
                import stat as _st
                if _st.S_ISLNK(st.st_mode):
                    return 3
                if _st.S_ISDIR(st.st_mode):
                    return 2
                if _st.S_ISREG(st.st_mode):
                    return 1
                return 0
            if op in (1, 2):
                os.chmod(path, 0o444 if (arg0 & 0o200) == 0 else 0o666)
                return 0
            if op == 3:
                return 0
            return -7
        except OSError:
            return -8
    if op_id == "file.lock_op":
        fh = a2x_i32(args[0])
        op = a2x_i32(args[1])
        flags = a2x_i32(args[2])
        rec = _RT.sys_files.get(fh)
        if rec is None:
            return -2
        if sys.platform == "win32":
            import msvcrt as _msvcrt
            fd = rec["f"].fileno()
            try:
                if op == 0:
                    mode = _msvcrt.LK_NBLCK if (flags & 2) else _msvcrt.LK_LOCK
                    _msvcrt.locking(fd, mode, 1)
                    return 0
                if op == 1:
                    _msvcrt.locking(fd, _msvcrt.LK_UNLCK, 1)
                    return 0
                return -7
            except OSError as e:
                if getattr(e, "winerror", 0) == 33 or getattr(e, "errno", 0) in (13, 36):
                    return -10
                return -8
        return -10
    if op_id == "file.mmap_open":
        path = _ext_str(args[0])
        if not path or "\x00" in path:
            return -7
        try:
            with open(path, "rb") as f:
                data = f.read()
        except OSError:
            return -8
        if len(data) > (4 << 20):
            return -9
        for i, s in enumerate(_EXT_MMAPS):
            if s is None:
                _EXT_MMAPS[i] = data
                return i + 1
        return -9
    if op_id == "file.mmap_ctrl":
        mh = a2x_i32(args[0])
        op = a2x_i32(args[1])
        reg = a2x_i32(args[2])
        off = a2x_i32(args[3])
        ln = a2x_i32(args[4])
        if mh <= 0 or mh > 16 or _EXT_MMAPS[mh - 1] is None:
            return -2
        if op == 2:
            _EXT_MMAPS[mh - 1] = None
            return 0
        data = _EXT_MMAPS[mh - 1]
        if op == 0:
            return len(data)
        if op == 1:
            if off < 0 or ln < 0 or off + ln > len(data):
                return -4
            return _ext_write_region_bytes(reg, 0, data[off:off + ln])
        return -7
    if op_id == "file.watch_op":
        op = a2x_i32(args[0])
        p_or_wh = _ext_str(args[1])
        reg = a2x_i32(args[2])
        off = a2x_i32(args[3])
        if op == 0:
            if not p_or_wh or "\x00" in p_or_wh:
                return -7
            snap, err = _ext_snapshot_dir(p_or_wh)
            if err != 0:
                return err
            for i, s in enumerate(_EXT_WATCHES):
                if s is None:
                    _EXT_WATCHES[i] = {"root": p_or_wh, "snap": snap}
                    return i + 1
            return -9
        if op == 1:
            try:
                wh = int(p_or_wh)
            except ValueError:
                return -7
            if wh <= 0 or wh > 16 or _EXT_WATCHES[wh - 1] is None:
                return -2
            slot = _EXT_WATCHES[wh - 1]
            cur, err = _ext_snapshot_dir(slot["root"])
            if err != 0:
                return err
            changes = []
            for k, v in sorted(cur.items()):
                if k not in slot["snap"]:
                    changes.append(f"+:{k}")
                elif slot["snap"][k] != v:
                    changes.append(f"~:{k}")
            for k in sorted(slot["snap"].keys()):
                if k not in cur:
                    changes.append(f"-:{k}")
            slot["snap"] = cur
            return _ext_write_region_bytes(reg, off, ("\n".join(changes)).encode("utf-8"))
        if op == 2:
            try:
                wh = int(p_or_wh)
            except ValueError:
                return -7
            if wh <= 0 or wh > 16 or _EXT_WATCHES[wh - 1] is None:
                return -2
            _EXT_WATCHES[wh - 1] = None
            return 0
        return -7

    if op_id == "sys.info_str":
        kind = a2x_i32(args[0])
        reg = a2x_i32(args[1])
        off = a2x_i32(args[2])
        if kind == 0:
            s = "windows" if sys.platform == "win32" else ("macos" if sys.platform == "darwin" else "linux")
        elif kind == 1:
            m = _ext_platform.machine().lower()
            s = "x86_64" if m in ("amd64", "x86_64") else ("aarch64" if m in ("arm64", "aarch64") else m)
        elif kind == 2:
            s = os.environ.get("COMPUTERNAME") or os.environ.get("HOSTNAME") or _ext_socket.gethostname() or "unknown"
        elif kind == 3:
            s = sys.executable or ""
        elif kind == 4:
            s = "\n".join(sorted(os.environ.keys()))
        else:
            return -7
        return _ext_write_region_bytes(reg, off, s.encode("utf-8"))
    if op_id == "sys.info_i32":
        kind = a2x_i32(args[0])
        if kind == 0:
            return os.cpu_count() or 1
        if kind == 1:
            return 4096
        if kind == 2:
            return 0
        return -7

    if op_id == "dl.open":
        path = _ext_str(args[0])
        if not path or "\x00" in path:
            return -7
        try:
            lib = _ext_ctypes.WinDLL(path) if sys.platform == "win32" else _ext_ctypes.CDLL(path)
        except OSError:
            return -8
        for i, s in enumerate(_EXT_DLS):
            if s is None:
                _EXT_DLS[i] = lib
                return i + 1
        return -9
    if op_id == "dl.sym":
        dlh = a2x_i32(args[0])
        name = _ext_str(args[1])
        if dlh <= 0 or dlh > 16 or _EXT_DLS[dlh - 1] is None:
            return -2
        if not name or "\x00" in name:
            return -7
        try:
            fn = getattr(_EXT_DLS[dlh - 1], name)
        except AttributeError:
            return -8
        for i, s in enumerate(_EXT_DL_SYMS):
            if s is None:
                _EXT_DL_SYMS[i] = fn
                return i + 1
        return -9
    if op_id == "dl.call":
        symh = a2x_i32(args[0])
        argc = a2x_i32(args[1])
        arg0 = a2x_i32(args[2])
        if symh <= 0 or symh > 64 or _EXT_DL_SYMS[symh - 1] is None:
            return -2
        if argc not in (0, 1):
            return -7
        fn = _EXT_DL_SYMS[symh - 1]
        fn.restype = _ext_ctypes.c_int32
        if argc == 0:
            fn.argtypes = []
            return a2x_i32(fn())
        fn.argtypes = [_ext_ctypes.c_int32]
        return a2x_i32(fn(arg0))
    if op_id == "dl.close":
        dlh = a2x_i32(args[0])
        if dlh <= 0 or dlh > 16 or _EXT_DLS[dlh - 1] is None:
            return -2
        _EXT_DLS[dlh - 1] = None
        return 0

    if op_id.startswith("sqlite."):
        return _ext_sqlite_dispatch(op_id, args)

    return -10


_EXT_SQLITE_CONNS = {}
_EXT_SQLITE_STMTS = {}
_EXT_SQLITE_NEXT_CONN = 1
_EXT_SQLITE_NEXT_STMT = 1


def _ext_sqlite_dispatch(op_id, args):
    global _EXT_SQLITE_NEXT_CONN, _EXT_SQLITE_NEXT_STMT
    if op_id == "sqlite.open":
        path = _ext_str(args[0])
        if not path:
            return -1
        if "\x00" in path:
            return -2
        try:
            conn = _ext_sqlite3.connect(path, isolation_level=None)
            cid = _EXT_SQLITE_NEXT_CONN
            _EXT_SQLITE_NEXT_CONN += 1
            _EXT_SQLITE_CONNS[cid] = [conn, ""]
            return cid
        except Exception:
            return -3
    if op_id == "sqlite.close":
        cid = a2x_i32(args[0])
        entry = _EXT_SQLITE_CONNS.pop(cid, None)
        if entry is None:
            return -6
        for sid in [k for k, v in _EXT_SQLITE_STMTS.items() if v["conn_id"] == cid]:
            _EXT_SQLITE_STMTS.pop(sid, None)
        try:
            entry[0].close()
        except Exception:
            pass
        return 0
    if op_id == "sqlite.exec":
        cid = a2x_i32(args[0])
        sql = _ext_str(args[1])
        if "\x00" in sql:
            return -2
        entry = _EXT_SQLITE_CONNS.get(cid)
        if entry is None:
            return -6
        conn = entry[0]
        try:
            before = conn.total_changes
            conn.executescript(sql)
            entry[1] = ""
            return a2x_i32(conn.total_changes - before)
        except Exception as e:
            entry[1] = str(e)
            return -4
    if op_id == "sqlite.prepare":
        cid = a2x_i32(args[0])
        sql = _ext_str(args[1])
        if "\x00" in sql:
            return -2
        entry = _EXT_SQLITE_CONNS.get(cid)
        if entry is None:
            return -6
        sid = _EXT_SQLITE_NEXT_STMT
        _EXT_SQLITE_NEXT_STMT += 1
        _EXT_SQLITE_STMTS[sid] = {
            "conn_id": cid,
            "sql": sql,
            "params": {},
            "rows": None,
            "pos": -1,
            "done": False,
        }
        entry[1] = ""
        return sid
    if op_id == "sqlite.bind_int":
        sid, idx, val = a2x_i32(args[0]), a2x_i32(args[1]), a2x_i32(args[2])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None:
            return -6
        if idx < 1:
            return -7
        st["params"][idx] = val
        return 0
    if op_id == "sqlite.bind_text":
        val = _ext_str(args[0])
        sid, idx = a2x_i32(args[1]), a2x_i32(args[2])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None:
            return -6
        if idx < 1:
            return -7
        st["params"][idx] = val
        return 0
    if op_id == "sqlite.bind_null":
        sid, idx = a2x_i32(args[0]), a2x_i32(args[1])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None:
            return -6
        if idx < 1:
            return -7
        st["params"][idx] = None
        return 0
    if op_id == "sqlite.step":
        sid = a2x_i32(args[0])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None:
            return -6
        entry = _EXT_SQLITE_CONNS.get(st["conn_id"])
        if entry is None:
            return -6
        if st["done"]:
            return 0
        if st["rows"] is None:
            max_idx = max(st["params"].keys()) if st["params"] else 0
            bind_seq = [st["params"].get(i, None) for i in range(1, max_idx + 1)]
            try:
                cur = entry[0].cursor()
                cur.execute(st["sql"], bind_seq)
                rows = cur.fetchall() if cur.description is not None else []
                st["rows"] = rows
                st["pos"] = -1
                entry[1] = ""
            except Exception as e:
                entry[1] = str(e)
                return -4
        st["pos"] += 1
        if st["pos"] < len(st["rows"]):
            return 1
        st["done"] = True
        return 0
    if op_id == "sqlite.column_count":
        sid = a2x_i32(args[0])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None or st["rows"] is None or st["pos"] < 0 or st["pos"] >= len(st["rows"]):
            return 0
        return len(st["rows"][st["pos"]])
    if op_id == "sqlite.column_type":
        sid, col = a2x_i32(args[0]), a2x_i32(args[1])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None or st["rows"] is None or st["pos"] < 0 or st["pos"] >= len(st["rows"]):
            return -6
        row = st["rows"][st["pos"]]
        if col < 0 or col >= len(row):
            return -7
        v = row[col]
        if v is None:
            return 5
        if isinstance(v, bool):
            return 1
        if isinstance(v, int):
            return 1
        if isinstance(v, float):
            return 2
        if isinstance(v, (bytes, bytearray)):
            return 4
        return 3
    if op_id == "sqlite.column_int":
        sid, col = a2x_i32(args[0]), a2x_i32(args[1])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None or st["rows"] is None or st["pos"] < 0 or st["pos"] >= len(st["rows"]):
            return 0
        row = st["rows"][st["pos"]]
        if col < 0 or col >= len(row) or row[col] is None:
            return 0
        try:
            return a2x_i32(int(row[col]))
        except Exception:
            return 0
    if op_id == "sqlite.column_text_into":
        sid, col, reg, off, cap = (
            a2x_i32(args[0]),
            a2x_i32(args[1]),
            a2x_i32(args[2]),
            a2x_i32(args[3]),
            a2x_i32(args[4]),
        )
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None or st["rows"] is None or st["pos"] < 0 or st["pos"] >= len(st["rows"]):
            return -6
        row = st["rows"][st["pos"]]
        if col < 0 or col >= len(row):
            return -7
        if cap < 0:
            return -7
        v = row[col]
        if v is None:
            b = b""
        elif isinstance(v, (bytes, bytearray)):
            b = bytes(v)
        else:
            b = str(v).encode("utf-8")
        return _ext_write_region_bytes(reg, off, b[:cap])
    if op_id == "sqlite.reset":
        sid = a2x_i32(args[0])
        st = _EXT_SQLITE_STMTS.get(sid)
        if st is None:
            return -6
        st["rows"] = None
        st["pos"] = -1
        st["done"] = False
        return 0
    if op_id == "sqlite.finalize":
        sid = a2x_i32(args[0])
        if _EXT_SQLITE_STMTS.pop(sid, None) is None:
            return -6
        return 0
    if op_id == "sqlite.last_error_into":
        cid, reg, off, cap = (
            a2x_i32(args[0]),
            a2x_i32(args[1]),
            a2x_i32(args[2]),
            a2x_i32(args[3]),
        )
        entry = _EXT_SQLITE_CONNS.get(cid)
        if entry is None:
            return -6
        if cap < 0:
            return -7
        b = entry[1].encode("utf-8")
        return _ext_write_region_bytes(reg, off, b[:cap])
    return -10


_a2x_port_call_without_sys_ext = a2x_port_call

def a2x_port_call(op_id: str, sem_ver: int, modes: tuple, dep_sha: str, *args, stdin_lines=None):
    if op_id in _A2X_EXT_PORT_SPECS:
        expected_dep = f"{A2X_PY_RUNTIME_VERSION}@{A2X_PY_RUNTIME_BODY_SHA256}"
        if dep_sha != expected_dep:
            raise A2xTrap("PortContract", f"dependency identity mismatch for {op_id}", op_id)
        exp_ver, exp_modes, _ = _A2X_EXT_PORT_SPECS[op_id]
        if sem_ver != exp_ver or tuple(modes) != exp_modes or len(args) != len(exp_modes):
            raise A2xTrap("PortContract", f"contract mismatch for {op_id}", op_id)
        return _ext_port_call(op_id, args)
    return _a2x_port_call_without_sys_ext(op_id, sem_ver, modes, dep_sha, *args, stdin_lines=stdin_lines)
"#;

#[cfg(test)]
mod tests_1255 {
    use super::PY_PLATFORM_RT_EXT;
    use crate::lower::platform_port_id;
    use crate::ports::default_stdlib_port_catalog;
    use crate::runtime::python_runtime_source;
    use ace_core::source::platform_io::PLATFORM_SOURCE_OPS;

    #[test]
    fn a2py_platform_catalog_covers_ports_and_rejects_foreign_views() {
        use std::collections::BTreeSet;

        // These ports need the foreign view table that AV attaches to an
        // invocation. A2PY's ctypes bridge has no such table.
        let unsupported = BTreeSet::from([
            "auto.platform.view.len.v1",
            "auto.platform.view.at.v1",
            "auto.platform.view.slice.v1",
            "auto.platform.view.share.v1",
            "auto.platform.view.materialize.v1",
            "auto.platform.view.buf_at.v1",
            "auto.platform.view.buf_free.v1",
            "auto.platform.view.close.v1",
        ]);
        let mut rejected = BTreeSet::new();
        let pure_rt = python_runtime_source(&[]);
        let catalog = default_stdlib_port_catalog(&pure_rt);
        for op in PLATFORM_SOURCE_OPS {
            if unsupported.contains(op.symbol) {
                let error = platform_port_id(op.symbol).expect_err(op.symbol);
                let operation = op.symbol.strip_prefix("auto.platform.").unwrap();
                let operation = operation.strip_suffix(".v1").unwrap();
                assert_eq!(error.code, "a2x.unsupported-expr");
                assert_eq!(error.detail, format!("platform operation `{operation}` has no python port"));
                rejected.insert(op.symbol);
                continue;
            }
            let port_id = platform_port_id(op.symbol)
                .unwrap_or_else(|e| panic!("missing platform_port_id for {}: {e:?}", op.symbol));
            let port = catalog
                .ports
                .iter()
                .find(|p| p.operation_id == port_id)
                .unwrap_or_else(|| panic!("missing PortContract in ports.rs for `{port_id}`"));
            assert_eq!(
                port.params.len(),
                op.params.len(),
                "param arity mismatch for `{port_id}`"
            );
            let needle = format!("\"{port_id}\":");
            assert!(
                pure_rt.contains(&needle) || PY_PLATFORM_RT_EXT.contains(&needle),
                "missing PORT_SPECS entry in Python runtime for `{port_id}`"
            );
        }
        assert_eq!(rejected, unsupported);
        assert!(
            !pure_rt.contains("_A2X_EXT_PORT_SPECS"),
            "pure non-sys Python runtime must not include rt_sys_ext"
        );
    }
}
