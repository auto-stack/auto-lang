//! Versioned Python 3 runtime helper generator (`a2x_py_runtime.py`).
//!
//! All Auto semantics that Python would otherwise alter (checked 32-bit signed
//! arithmetic, C/Rust truncation-toward-zero `/` and `%`, byte-exact UTF-8 and
//! embedded NUL `str`/`Str`, Unicode scalar `char`, explicit verifier-scheduled
//! release without Python GC reliance, and explicit closeable resource handles +
//! standard-operation port dispatch) live in this single self-contained module.

use ace_core::runtime_contract::sha256_hex;

pub const PY_RUNTIME_VERSION: &str = "a2x-py-runtime/1";

/// Deterministic SHA-256 of the core Python runtime body used to bind port contracts.
pub fn runtime_body_sha256() -> String {
    sha256_hex(RUNTIME_BODY.as_bytes())
}

/// PLAN-1107 T-03: the native Python object-operation helpers. Appended to the
/// runtime only for modules whose verified `py_ops` plan is present.
pub const PY_OBJECT_HELPERS: &str = r#"
# ---- PLAN-1107: native Python object operations -------------------------
# The A2PY lane implements the shared Python op set directly on the running
# interpreter's own objects: no ctypes provider, no second embedded
# interpreter and no token registry.

class A2xPythonError(Exception):
    def __init__(self, name, message, start, end):
        super().__init__(message)
        self.name = name
        self.start = start
        self.end = end
        # The provider's existing Python error classes, independent of its ABI.
        self.category = {
            "ImportError": 1, "ModuleNotFoundError": 1,
            "AttributeError": 2, "TypeError": 3, "IndexError": 4,
            "ValueError": 5, "OverflowError": 6, "KeyError": 7,
            "ZeroDivisionError": 8, "RuntimeError": 9,
        }.get(name, 10)

    def observation(self):
        return {
            "name": self.name, "kind": f"python.{self.category}",
            "start": self.start, "end": self.end,
        }

def a2x_py_op(start, end, operation, *args):
    try:
        return operation(*args)
    except (A2xTrap, A2xPythonError):
        raise
    except Exception as exc:
        raise A2xPythonError(type(exc).__qualname__, str(exc), start, end) from exc

class _A2xPythonErrorText(A2xOwnedStr):
    __slots__ = ("origin",)

    def __init__(self, error):
        super().__init__(f"PyException {error.name}: {error}".encode("utf-8"))
        # Keep the origin across rethrow without retaining Python traceback
        # frames and their live Python objects in the Auto error value.
        self.origin = (error.name, str(error), error.start, error.end)

_a2x_python_observation = None
_a2x_python_handled = 0

def a2x_py_intercept(error):
    global _a2x_python_observation, _a2x_python_handled
    if isinstance(error, A2xTrap):
        # a language `fail`: its carried text is the error value; it is not
        # a Python exception and never enters the Python error observation
        return A2xOwnedStr((error.note or "").encode("utf-8"))
    message = _A2xPythonErrorText(error)
    _a2x_python_observation = error.observation()
    _a2x_python_handled += 1
    return message

def a2x_py_fail(message):
    if isinstance(message, _A2xPythonErrorText):
        raise A2xPythonError(*message.origin)
    # PLAN-1169: a language `fail` is the catchable language error (the
    # language lane's own `LangError` trap), never a bare host exception
    text = a2x_as_bytes(message).decode("utf-8", "replace")
    raise A2xTrap("LangError", text, note=text)

_a2x_run_main_without_py_observation = a2x_run_main

def a2x_run_main(entry_fn):
    global _a2x_python_observation, _a2x_python_handled
    _a2x_python_observation = None
    _a2x_python_handled = 0
    escaped = False
    try:
        return _a2x_run_main_without_py_observation(entry_fn)
    except A2xPythonError as error:
        _a2x_python_observation = error.observation()
        escaped = True
        sys.stderr.write(f"PyException {error.name}: {error}\n")
        return 1
    finally:
        path = os.environ.get("ACE_A2PY_ERROR_OBSERVATION")
        if path and _a2x_python_observation is not None:
            with open(path, "x", encoding="utf-8") as observation:
                json.dump({
                    **_a2x_python_observation,
                    "escaped": escaped, "handled": _a2x_python_handled,
                }, observation)

def a2x_py_import(module: str, member: str):
    _mod = __import__(module, fromlist=[member])
    return getattr(_mod, member)

def a2x_py_getattr(recv, name: str):
    return getattr(recv, name)

def a2x_py_call(recv, member, args, kwargs):
    fn = recv if member is None else getattr(recv, member)
    return fn(*args, **kwargs)

def a2x_py_getitem(recv, idx):
    return recv[idx]

def a2x_py_binop(op: str, lhs, rhs):
    if op == "add":
        return lhs + rhs
    if op == "sub":
        return lhs - rhs
    if op == "mul":
        return lhs * rhs
    if op == "truediv":
        return lhs / rhs
    raise ValueError("a2x py binop: unsupported operator " + str(op))

def a2x_py_to_f64(v) -> float:
    return float(v)

def a2x_py_to_i32(v) -> int:
    return int(v)

def a2x_py_to_bool(v) -> bool:
    return bool(v)

def a2x_py_to_str(v) -> bytes:
    return str(v).encode("utf-8")

def a2x_py_text(v) -> str:
    # An Auto text VALUE reaches Python as the `str` it holds — never as the
    # runtime's own Str wrapper or its raw bytes (PLAN-1129).
    return a2x_as_bytes(v).decode("utf-8")
"#;

pub(crate) const PY_CONSOLE_HELPERS: &str = r#"
# ---- console print lanes (Plan 403 formatting parity) --------------------
# Same spellings the AV console lane uses: NaN/Infinity, whole numbers without
# a decimal part, shortest round-trip otherwise; one line per call.

import struct as _a2x_struct
import sys as _a2x_sys

def _a2x_console_fmt_f64(v) -> str:
    if v != v:
        return "NaN"
    if v == float("inf"):
        return "Infinity"
    if v == float("-inf"):
        return "-Infinity"
    r = round(v)
    if abs(v - r) < 1e-9 and abs(r) < 1e15:
        return str(int(r))
    return repr(float(v))

def _a2x_console_fmt_f32(v) -> str:
    if v != v:
        return "NaN"
    if v == float("inf"):
        return "Infinity"
    if v == float("-inf"):
        return "-Infinity"
    r = round(v)
    if abs(v - r) < 1e-9 and abs(r) < 1e15:
        return str(int(r))
    target = _a2x_struct.unpack("<f", _a2x_struct.pack("<f", v))[0]
    for p in range(1, 10):
        s = format(v, "." + str(p) + "g")
        if _a2x_struct.unpack("<f", _a2x_struct.pack("<f", float(s)))[0] == target:
            return s
    return repr(float(v))

def _a2x_console_write(stream, text):
    # PLAN-1169: the console stream is a BYTE channel — the same `\n` line
    # endings on every target. CPython's text layer would translate to CRLF
    # on Windows, so write the encoded line through the binary buffer.
    buffer = getattr(stream, "buffer", None)
    line = (text + "\n").encode("utf-8")
    if buffer is not None:
        buffer.write(line)
        buffer.flush()
    else:
        stream.write(text + "\n")
        stream.flush()

def a2x_console_print_i32(v):
    _a2x_console_write(_a2x_sys.stdout, str(int(v)))

def a2x_console_print_bool(v):
    _a2x_console_write(_a2x_sys.stdout, "true" if v else "false")

def a2x_console_print_f64(v):
    _a2x_console_write(_a2x_sys.stdout, _a2x_console_fmt_f64(float(v)))

def a2x_console_print_f32(v):
    _a2x_console_write(_a2x_sys.stdout, _a2x_console_fmt_f32(float(v)))

def a2x_console_print_str(v):
    if isinstance(v, (bytes, bytearray)):
        text = bytes(v).decode("utf-8")
    else:
        text = str(v)
    _a2x_console_write(_a2x_sys.stdout, text)

def a2x_console_print_char(v):
    _a2x_console_write(_a2x_sys.stdout, chr(int(v)) if isinstance(v, int) else str(v))

def a2x_console_eprint_i32(v):
    _a2x_console_write(_a2x_sys.stderr, str(int(v)))

def a2x_console_eprint_bool(v):
    _a2x_console_write(_a2x_sys.stderr, "true" if v else "false")

def a2x_console_eprint_f64(v):
    _a2x_console_write(_a2x_sys.stderr, _a2x_console_fmt_f64(float(v)))

def a2x_console_eprint_f32(v):
    _a2x_console_write(_a2x_sys.stderr, _a2x_console_fmt_f32(float(v)))

def a2x_console_eprint_str(v):
    if isinstance(v, (bytes, bytearray)):
        text = bytes(v).decode("utf-8")
    else:
        text = str(v)
    _a2x_console_write(_a2x_sys.stderr, text)

def a2x_console_eprint_char(v):
    _a2x_console_write(_a2x_sys.stderr, chr(int(v)) if isinstance(v, int) else str(v))
"#;

/// The native Python object helpers (PLAN-1107 T-03).
pub fn py_object_helpers_source() -> &'static str {
    PY_OBJECT_HELPERS
}

pub fn python_runtime_source(marks: &[&'static str]) -> String {
    let mut out = String::with_capacity(RUNTIME_BODY.len() + 512);
    out.push_str("# AUTO-GENERATED by auto-a2x-python (PLAN-1042) -- DO NOT EDIT.\n");
    out.push_str(&format!(
        "A2X_PY_RUNTIME_VERSION = {:?}\n",
        PY_RUNTIME_VERSION
    ));
    let body_hash = sha256_hex(RUNTIME_BODY.as_bytes());
    out.push_str(&format!("A2X_PY_RUNTIME_BODY_SHA256 = {:?}\n", body_hash));
    out.push_str(RUNTIME_BODY);
    for &mark in marks {
        let (suffix, val) = if mark == "hir.test.mark_a" {
            ("a", 1i32)
        } else {
            ("b", 2i32)
        };
        out.push_str(&format!(
            "\ndef a2x_mark_{suf}() -> int:\n\
             \x20   _RT.marks.append(\"mark_{suf}\")\n\
             \x20   sys.stderr.buffer.write(b\"mark_{suf}\\n\")\n\
             \x20   return {val}\n",
            suf = suffix,
            val = val
        ));
    }
    out
}

const RUNTIME_BODY: &str = r#"import json
import math
import os
import struct
import sys

A2X_I32_MIN = -2147483648
A2X_I32_MAX = 2147483647
A2X_DEFAULT_BUDGET = 1 << 24


class A2xTrap(Exception):
    def __init__(
        self,
        code: str,
        detail: str = "",
        port_id: str | None = None,
        note: str | None = None,
    ):
        super().__init__(detail or code)
        self.code = code
        self.detail = detail
        self.port_id = port_id
        # PLAN-1169 language lane: the text a protected region's `catch`
        # observes for THIS trap (the Rust lane's language error slot) —
        # `fail(msg)` and the checked index traps carry one, others read "".
        self.note = note


class _RuntimeLedger:
    def __init__(self):
        self.reset()

    def reset(self):
        self.next_id = 1
        self.live_strs = set()
        self.freed_strs = set()
        self.str_free_order = []
        self.live_bytes = 0
        self.alloc_count = 0
        self.free_count = 0
        self.double_free_count = 0
        self.marks = []
        self.events = []
        self.live_handles = set()
        self.closed_handles = set()
        self.handle_trace = []
        # PLAN-1041 platform-op state: conversion buffers + last raw error.
        self.pio_bufs = {}
        self.pio_next = 1000
        # PLAN-1147 T-05: TCP sockets by port handle (1-based ids).
        self.pio_socks = {}
        self.pio_sock_next = 1
        # PLAN-1147 T-06: the open transfer (limit, file_bytes, net_bytes).
        self.pio_xfer = None
        # PLAN-1147 T-03: byte-buffer state per buffer id (generation,
        # logical length, cursor) and the released-id set.
        self.pio_epoch = {}
        self.pio_len = {}
        self.pio_pos = {}
        self.pio_released = set()
        # the session-wide generation counter (one counter for every buffer)
        self.pio_epoch_next = 1
        self.pio_last_error = 0
        # PLAN-973 system-resource state: files/dirs/procs/clock-hi.
        self.sys_next = 2000
        self.sys_files = {}
        self.sys_dirs = {}
        self.sys_procs = {}
        self.sys_clock_hi = 0
        self.budget_left = A2X_DEFAULT_BUDGET
        self.events_enabled = os.environ.get("A2X_RT_EVENTS", "") == "1"
        fault_raw = os.environ.get("A2X_RT_FAULT_ALLOC", "").strip()
        self.alloc_fault_countdown = int(fault_raw) if fault_raw.isdigit() else 0

    def next_token(self) -> int:
        tok = self.next_id
        self.next_id += 1
        return tok

    def charge_alloc(self, nbytes: int):
        if self.alloc_fault_countdown > 0:
            self.alloc_fault_countdown -= 1
            if self.alloc_fault_countdown == 0:
                raise A2xTrap("Resource", "injected allocation fault")
        if nbytes < 0:
            raise A2xTrap("Resource", "negative allocation length")
        self.alloc_count += 1
        self.live_bytes += nbytes

    def bill(self, units: int):
        self.budget_left -= units
        if self.budget_left < 0:
            raise A2xTrap("Budget", "execution budget exhausted")

    def snapshot(self) -> dict:
        return {
            "runtime_version": A2X_PY_RUNTIME_VERSION,
            "body_sha256": A2X_PY_RUNTIME_BODY_SHA256,
            "python_version": sys.version.split()[0],
            "alloc_count": self.alloc_count,
            "free_count": self.free_count,
            "double_free_count": self.double_free_count,
            "live_strs": sorted(self.live_strs),
            "str_free_order": list(self.str_free_order),
            "live_bytes": self.live_bytes,
            "live_handles": sorted(self.live_handles),
            "closed_handles": sorted(self.closed_handles),
            "handle_trace": list(self.handle_trace),
            "marks": list(self.marks),
            "events": list(self.events),
        }


_RT = _RuntimeLedger()


def a2x_rt_reset():
    _RT.reset()


def a2x_rt_snapshot() -> dict:
    return _RT.snapshot()


def a2x_i32(v: int) -> int:
    iv = int(v)
    if iv < A2X_I32_MIN or iv > A2X_I32_MAX:
        raise A2xTrap("Overflow", f"i32 range exceeded: {iv}")
    return iv


a2x_check_i32 = a2x_i32


def a2x_check_range(v: int, lo: int, hi: int) -> int:
    iv = int(v)
    if iv < lo or iv > hi:
        raise A2xTrap("Overflow", f"integer range [{lo}, {hi}] exceeded: {iv}")
    return iv


def a2x_c_trunc_div(a: int, b: int) -> int:
    ia, ib = int(a), int(b)
    if ib == 0:
        raise A2xTrap("DivByZero", "division by zero")
    q = abs(ia) // abs(ib)
    return -q if (ia < 0) != (ib < 0) else q


def a2x_c_trunc_rem(a: int, b: int) -> int:
    ia, ib = int(a), int(b)
    if ib == 0:
        raise A2xTrap("RemByZero", "remainder by zero")
    return ia - a2x_c_trunc_div(ia, ib) * ib


def a2x_shl(a: int, b: int, width: int) -> int:
    ia, ib = int(a), int(b)
    if ib < 0 or ib >= width:
        raise A2xTrap("Overflow", f"shift left amount {ib} out of width {width}")
    return ia << ib


def a2x_shr(a: int, b: int, width: int) -> int:
    ia, ib = int(a), int(b)
    if ib < 0 or ib >= width:
        raise A2xTrap("Overflow", f"shift right amount {ib} out of width {width}")
    return ia >> ib


def a2x_f32_bits(bits: int) -> float:
    return struct.unpack("<f", struct.pack("<I", int(bits) & 0xFFFFFFFF))[0]


def a2x_f64_bits(bits: int) -> float:
    return struct.unpack("<d", struct.pack("<Q", int(bits) & 0xFFFFFFFFFFFFFFFF))[0]


def a2x_cast_f32(v) -> float:
    return a2x_f32_bits(struct.unpack("<I", struct.pack("<f", float(v)))[0])


_A2X_F32_MAX = 3.4028234663852886e38
_A2X_F32_OVERFLOW = 2.0 ** 128 - 2.0 ** 103


def a2x_f32_round(v) -> float:
    x = float(v)
    if x != x:
        return x
    if x >= _A2X_F32_OVERFLOW:
        return math.inf
    if x <= -_A2X_F32_OVERFLOW:
        return -math.inf
    if x > _A2X_F32_MAX:
        return _A2X_F32_MAX
    if x < -_A2X_F32_MAX:
        return -_A2X_F32_MAX
    return struct.unpack("<f", struct.pack("<f", x))[0]


def a2x_fdiv(a: float, b: float) -> float:
    if b == 0.0:
        raise A2xTrap("DivByZero", "float division by zero")
    return float(a) / float(b)


def a2x_add(a: int, b: int) -> int:
    return a2x_i32(int(a) + int(b))


def a2x_sub(a: int, b: int) -> int:
    return a2x_i32(int(a) - int(b))


def a2x_mul(a: int, b: int) -> int:
    return a2x_i32(int(a) * int(b))


def a2x_neg(a: int) -> int:
    if int(a) == A2X_I32_MIN:
        raise A2xTrap("Overflow", "negation of i32 MIN")
    return -int(a)


def a2x_div(a: int, b: int) -> int:
    ia, ib = int(a), int(b)
    if ib == 0:
        raise A2xTrap("DivByZero", "division by zero")
    if ia == A2X_I32_MIN and ib == -1:
        raise A2xTrap("DivOverflow", "i32 MIN / -1 overflow")
    q = abs(ia) // abs(ib)
    if (ia < 0) != (ib < 0):
        q = -q
    return a2x_i32(q)


def a2x_rem(a: int, b: int) -> int:
    ia, ib = int(a), int(b)
    if ib == 0:
        raise A2xTrap("RemByZero", "remainder by zero")
    if ia == A2X_I32_MIN and ib == -1:
        raise A2xTrap("RemOverflow", "i32 MIN % -1 overflow")
    q = abs(ia) // abs(ib)
    if (ia < 0) != (ib < 0):
        q = -q
    return a2x_i32(ia - q * ib)


def _decode_utf8_strict(raw_bytes: bytes) -> str:
    try:
        return raw_bytes.decode("utf-8", "strict")
    except UnicodeDecodeError as err:
        raise A2xTrap("InvalidScalar", f"invalid UTF-8 sequence: {err}")


class A2xOwnedStr:
    __slots__ = ("id", "data", "freed")

    def __init__(self, raw: bytes):
        if not isinstance(raw, (bytes, bytearray)):
            raise A2xTrap("InvalidScalar", "text backing must be UTF-8 bytes")
        raw_bytes = bytes(raw)
        # Validate UTF-8 fidelity without normalizing away embedded NUL.
        _decode_utf8_strict(raw_bytes)
        _RT.charge_alloc(len(raw_bytes))
        self.id = _RT.next_token()
        self.data = bytearray(raw_bytes)
        self.freed = False
        _RT.live_strs.add(self.id)
        if _RT.events_enabled:
            _RT.events.append(f"str:alloc#{self.id}:{len(raw_bytes)}")

    def as_bytes(self) -> bytes:
        if self.freed:
            raise A2xTrap("Resource", f"use-after-free on Str#{self.id}")
        return bytes(self.data)

    def explicit_free(self):
        if self.freed:
            _RT.double_free_count += 1
            return
        self.freed = True
        n = len(self.data)
        self.data.clear()
        _RT.live_strs.discard(self.id)
        _RT.freed_strs.add(self.id)
        _RT.str_free_order.append(self.id)
        _RT.free_count += 1
        _RT.live_bytes = max(0, _RT.live_bytes - n)
        if _RT.events_enabled:
            _RT.events.append(f"str:free#{self.id}:{n}")


def a2x_as_bytes(v) -> bytes:
    if isinstance(v, A2xOwnedStr):
        return v.as_bytes()
    if isinstance(v, (bytes, bytearray)):
        b = bytes(v)
        _decode_utf8_strict(b)
        return b
    raise A2xTrap("InvalidScalar", "expected bytes/A2xOwnedStr text value")


def _xfer_charge(kind: int, n: int):
    """PLAN-1147 T-06: charge an I/O request to the open transfer.

    Returns None when no transfer is open (the caller keeps its fixed
    behavior) or the negative status the caller must return.
    """
    if n < 0:
        return -4
    if _RT.pio_xfer is None:
        return None
    used = _RT.pio_xfer[2] if kind == 2 else _RT.pio_xfer[1]
    nxt = used + n
    if nxt > _RT.pio_xfer[0]:
        return -9
    if kind == 2:
        _RT.pio_xfer[2] = nxt
    else:
        _RT.pio_xfer[1] = nxt
    return None


def a2x_str_view_lit(b: bytes) -> bytes:
    _decode_utf8_strict(b)
    return b


def a2x_str_from_lit(b: bytes) -> A2xOwnedStr:
    return A2xOwnedStr(b)


def a2x_str_to_owned(v) -> A2xOwnedStr:
    return A2xOwnedStr(a2x_as_bytes(v))


def a2x_str_to_borrowed(v) -> bytes:
    return a2x_as_bytes(v)


def a2x_str_clone(v) -> A2xOwnedStr:
    return A2xOwnedStr(a2x_as_bytes(v))


def a2x_str_len_bytes(v) -> int:
    return a2x_i32(len(a2x_as_bytes(v)))


def a2x_str_len(v) -> int:
    return a2x_i32(len(_decode_utf8_strict(a2x_as_bytes(v))))


def a2x_str_char_at(v, idx: int) -> int:
    s = _decode_utf8_strict(a2x_as_bytes(v))
    i = int(idx)
    if i < 0 or i >= len(s):
        raise A2xTrap("TextIndex", f"char index {i} out of bounds {len(s)}")
    return ord(s[i])


def a2x_str_slice(v, start: int, end: int) -> bytes:
    s = _decode_utf8_strict(a2x_as_bytes(v))
    st, en = int(start), int(end)
    if st < 0 or en < st or en > len(s):
        raise A2xTrap("TextIndex", f"slice {st}..{en} out of bounds {len(s)}")
    return s[st:en].encode("utf-8")


def a2x_str_concat(lhs, rhs) -> A2xOwnedStr:
    return A2xOwnedStr(a2x_as_bytes(lhs) + a2x_as_bytes(rhs))


def a2x_str_eq(lhs, rhs) -> bool:
    return a2x_as_bytes(lhs) == a2x_as_bytes(rhs)


def a2x_str_ne(lhs, rhs) -> bool:
    return a2x_as_bytes(lhs) != a2x_as_bytes(rhs)


def a2x_str_free(v):
    if v is None:
        return
    if isinstance(v, A2xOwnedStr):
        v.explicit_free()


# Unicode White_Space (what Rust's `char::is_whitespace` admits) — Python's
# `str.strip()` whitespace set is wider (it also strips U+001C..U+001F).
_A2X_WHITE_SPACE = frozenset(
    [chr(c) for c in (0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0x85, 0xA0, 0x1680,
                      0x2028, 0x2029, 0x202F, 0x205F, 0x3000)]
    + [chr(c) for c in range(0x2000, 0x200B)]
)


def a2x_str_find(s, sub, start: int) -> int:
    """PLAN-1169: the checked text-scan helper — scalar indices, -1 = absent,
    an out-of-range start traps TextIndex (the Rust lane's rule)."""
    text = _decode_utf8_strict(a2x_as_bytes(s))
    needle = _decode_utf8_strict(a2x_as_bytes(sub))
    st = int(start)
    if st < 0 or st > len(text):
        raise A2xTrap("TextIndex", f"find start {st} out of bounds {len(text)}")
    hit = text.find(needle, st)
    return -1 if hit < 0 else a2x_i32(hit)


def _a2x_str_trim_view(s) -> str:
    text = _decode_utf8_strict(a2x_as_bytes(s))
    # Unicode White_Space (Rust `char::is_whitespace`), not Python's wider set
    start, end = 0, len(text)
    while start < end and text[start] in _A2X_WHITE_SPACE:
        start += 1
    while end > start and text[end - 1] in _A2X_WHITE_SPACE:
        end -= 1
    return text[start:end]


def a2x_str_trim(s) -> A2xOwnedStr:
    return A2xOwnedStr(_a2x_str_trim_view(s).encode("utf-8"))


def a2x_str_trim_len(s) -> int:
    return a2x_i32(len(_a2x_str_trim_view(s)))


def a2x_str_upper(s) -> A2xOwnedStr:
    return A2xOwnedStr(_decode_utf8_strict(a2x_as_bytes(s)).upper().encode("utf-8"))


def a2x_str_lower(s) -> A2xOwnedStr:
    return A2xOwnedStr(_decode_utf8_strict(a2x_as_bytes(s)).lower().encode("utf-8"))


def a2x_char_to_codepoint(cp: int) -> int:
    return a2x_i32(cp)


def a2x_char_from_codepoint(cp: int) -> int:
    ic = int(cp)
    if ic < 0 or ic > 0x10FFFF or (0xD800 <= ic <= 0xDFFF):
        raise A2xTrap("InvalidScalar", f"invalid Unicode scalar {ic}")
    return ic


def a2x_str_from_char(cp: int) -> A2xOwnedStr:
    # PLAN-975 B1: char materialized as a fresh owned 1-scalar Str (the
    # decode/parse substring-materialization primitive; `c.to(Str)`).
    ic = int(cp)
    if ic < 0 or ic > 0x10FFFF or (0xD800 <= ic <= 0xDFFF):
        raise A2xTrap("InvalidScalar", f"invalid Unicode scalar {ic}")
    return A2xOwnedStr(chr(ic).encode("utf-8"))


class A2xList:
    __slots__ = ("id", "elems", "elem_kind", "freed", "fixed")

    def __init__(self, elem_kind: str):
        _RT.bill(2)
        self.id = _RT.next_token()
        self.elems = []
        self.elem_kind = elem_kind
        self.freed = False
        self.fixed = False

    def len(self) -> int:
        if self.freed:
            raise A2xTrap("Resource", "use of freed list")
        return a2x_i32(len(self.elems))

    def push(self, val):
        if self.freed:
            raise A2xTrap("Resource", "push to freed list")
        if self.fixed:
            raise A2xTrap("Resource", "cannot change length of fixed-length array")
        _RT.bill(2)
        self.elems.append(val)

    def insert(self, idx: int, val):
        if self.fixed:
            raise A2xTrap("Resource", "cannot change length of fixed-length array")
        if self.freed:
            raise A2xTrap("Resource", "insert on freed list")
        i = int(idx)
        if i < 0 or i > len(self.elems):
            raise A2xTrap(
                "ListIndex",
                f"insert index {i} out of bounds",
                note=f"IndexError: index {i} out of range",
            )
        _RT.bill(2)
        self.elems.insert(i, val)

    def set(self, idx: int, val):
        if self.freed:
            raise A2xTrap("Resource", "set on freed list")
        i = int(idx)
        if i < 0 or i >= len(self.elems):
            raise A2xTrap(
                "ListIndex",
                f"set index {i} out of bounds",
                note=f"IndexError: index {i} out of range",
            )
        self.elems[i] = val

    def get(self, idx: int):
        if self.freed:
            raise A2xTrap("Resource", "get on freed list")
        i = int(idx)
        if i < 0 or i >= len(self.elems):
            raise A2xTrap(
                "ListIndex",
                f"get index {i} out of bounds",
                note=f"IndexError: index {i} out of range",
            )
        return self.elems[i]

    def remove(self, idx: int):
        if self.fixed:
            raise A2xTrap("Resource", "cannot change length of fixed-length array")
        if self.freed:
            raise A2xTrap("Resource", "remove on freed list")
        i = int(idx)
        if i < 0 or i >= len(self.elems):
            raise A2xTrap(
                "ListIndex",
                f"remove index {i} out of bounds",
                note=f"IndexError: index {i} out of range",
            )
        return self.elems.pop(i)

    def clear(self):
        if self.fixed:
            raise A2xTrap("Resource", "cannot change length of fixed-length array")
        if self.freed:
            raise A2xTrap("Resource", "clear on freed list")
        for e in reversed(self.elems):
            a2x_coll_free_any(e)
        self.elems.clear()

    def explicit_free(self):
        if self.freed:
            return
        self.freed = True
        for e in reversed(self.elems):
            a2x_coll_free_any(e)
        self.elems.clear()


class A2xVariant:
    __slots__ = ("name", "disc", "payload", "freed")

    def __init__(self, disc: int, payload=None, name: str = ""):
        _RT.bill(1)
        self.name = name
        self.disc = disc
        self.payload = payload
        self.freed = False

    @property
    def tag(self) -> int:
        return self.disc

    def project(self, expected_disc: int):
        if self.freed:
            raise A2xTrap("Resource", "project on freed variant")
        if self.disc != expected_disc:
            raise A2xTrap("VariantBranch", f"expected arm {expected_disc}, got {self.disc}")
        p = self.payload
        self.payload = None
        self.disc = -1
        return p

    def view(self, expected_disc: int):
        """PLAN-1169 language lane: the NON-consuming arm read (a pattern
        binding or a spec receiver borrows the payload; the scrutinee stays
        live for the next test)."""
        if self.freed:
            raise A2xTrap("Resource", "project on freed variant")
        if self.disc != expected_disc:
            raise A2xTrap("VariantBranch", f"expected arm {expected_disc}, got {self.disc}")
        return self.payload

    def explicit_free(self):
        if self.freed:
            return
        self.freed = True
        a2x_coll_free_any(self.payload)
        self.payload = None


def a2x_array_new(elems, elem_kind: str = "any") -> A2xList:
    lst = A2xList(elem_kind)
    lst.elems = list(elems)
    lst.fixed = True
    return lst


def a2x_list_new(elem_kind: str = "any") -> A2xList:
    return A2xList(elem_kind)


def a2x_list_len(lst: A2xList) -> int:
    return lst.len()


def a2x_list_push(lst: A2xList, val):
    lst.push(val)


def a2x_list_insert(lst: A2xList, idx: int, val):
    lst.insert(idx, val)


def a2x_list_set(lst: A2xList, idx: int, val):
    lst.set(idx, val)


def a2x_list_get(lst: A2xList, idx: int):
    return lst.get(idx)


def a2x_list_remove(lst: A2xList, idx: int):
    return lst.remove(idx)


def a2x_list_clear(lst: A2xList):
    lst.clear()


def a2x_variant_project(var: A2xVariant, expected_disc: int):
    return var.project(expected_disc)


def a2x_variant_view(var: A2xVariant, expected_disc: int):
    """PLAN-1169 language lane: read one arm's payload without consuming it."""
    return var.view(expected_disc)


def a2x_coll_poll():
    _RT.bill(1)
    if os.environ.get("A2X_RT_CANCEL", "") == "1":
        raise A2xTrap("Cancelled", "execution cancelled")


def a2x_coll_charge_ctor():
    _RT.bill(1)


def a2x_coll_free_any(v):
    if v is None:
        return
    if isinstance(v, A2xOwnedStr):
        v.explicit_free()
    elif isinstance(v, A2xList):
        v.explicit_free()
    elif isinstance(v, A2xVariant):
        v.explicit_free()
    elif hasattr(v, "_a2x_explicit_free"):
        v._a2x_explicit_free()


class A2xResourceHandle:
    __slots__ = ("id", "_buf", "_pos", "closed")

    def __init__(self, initial: bytes):
        self.id = _RT.next_token()
        self._buf = a2x_as_bytes(initial)
        self._pos = 0
        self.closed = False
        _RT.live_handles.add(self.id)
        _RT.handle_trace.append(("open", self.id, "io.open_buffer"))

    def read_line_opt(self):
        if self.closed:
            raise A2xTrap("ResourceClosed", f"read on closed handle#{self.id}", "io.read_line_handle")
        _RT.handle_trace.append(("read", self.id, "io.read_line_handle"))
        if self._pos >= len(self._buf):
            return None
        nl = self._buf.find(b"\n", self._pos)
        if nl < 0:
            line = self._buf[self._pos:]
            self._pos = len(self._buf)
            return line
        line = self._buf[self._pos:nl]
        if line.endswith(b"\r"):
            line = line[:-1]
        self._pos = nl + 1
        return line

    def close(self):
        if self.closed:
            raise A2xTrap("DoubleClose", f"double close on handle#{self.id}", "io.close_handle")
        self.closed = True
        self._buf = b""
        _RT.live_handles.discard(self.id)
        _RT.closed_handles.add(self.id)
        _RT.handle_trace.append(("close", self.id, "io.close_handle"))


PORT_SPECS = {
    "io.stdout": (1, (), "int"),
    "io.stderr": (1, (), "int"),
    "io.console_kind": (1, ("View",), "int"),
    "io.write_some_slice": (1, ("View", "View", "View", "View"), "int"),
    "io.console_write16": (1, ("View", "View", "View", "View"), "int"),
    "io.last_error": (1, (), "int"),
    "io.stdin": (1, (), "int"),
    "io.stdin_read_some": (1, ("View", "View", "View"), "int"),
    "mem.alloc": (1, ("View",), "int"),
    # PLAN-1147 T-04: the allocated length of a region (the AV ledger shape).
    "mem.logical_len": (1, ("View",), "int"),
    # PLAN-1147 T-05: the TCP ports. `host` is a TEXT parameter: it arrives as
    # the lowered text view (bytes / A2xOwnedStr) and is decoded strictly by
    # the handler — this is the Str-parameter port ABI for A2PY (see ports.rs).
    "net.tcp_connect": (1, ("View", "View"), "int"),
    "net.tcp_write_some": (1, ("View", "View"), "int"),
    "net.tcp_write_region": (1, ("View", "View", "View", "View"), "int"),
    "net.tcp_read_into": (1, ("View", "View", "View", "View"), "int"),
    "net.tcp_close": (1, ("View",), "int"),
    "net.tcp_listen": (1, ("View",), "int"),
    "net.tcp_local_port": (1, ("View",), "int"),
    "net.tcp_accept": (1, ("View",), "int"),
    "net.tcp_listener_close": (1, ("View",), "int"),
    "net.poll_ready": (1, ("View", "View", "View"), "int"),
    "net.tls_connect": (1, ("View", "View", "View", "View", "View"), "int"),
    "net.tls_write_region_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "net.tls_read_into_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "net.tls_cancel": (1, ("View",), "int"),
    "net.tls_close": (1, ("View",), "int"),
    # PLAN-1147 T-07: publish a same-directory staging file (mode 0/1).
    "file.publish_w16": (1, ("View", "View", "View", "View", "View", "View", "View"), "int"),
    # PLAN-1180 T-03: absolute monotonic deadline I/O + staging register.
    "file.read_some_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "file.write_some_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "net.tcp_read_into_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "net.tcp_write_region_deadline": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "file.stage_register_w16": (1, ("View", "View", "View"), "int"),
    # PLAN-1147 T-06: the transfer budget (ledger state).
    "transfer.begin": (1, ("View",), "int"),
    "transfer.end": (1, (), "int"),
    "transfer.stat": (1, ("View",), "int"),
    "mem.write_u8": (1, ("View", "View", "View"), "int"),
    "mem.read_u8": (1, ("View", "View"), "int"),
    "mem.free": (1, ("View",), "int"),
    # PLAN-1147 T-03: byte-buffer state / generation-checked ranges.
    "mem.buf_stat": (1, ("View", "View"), "int"),
    "mem.buf_set_len": (1, ("View", "View"), "int"),
    "mem.buf_set_pos": (1, ("View", "View"), "int"),
    "mem.buf_epoch": (1, ("View",), "int"),
    "mem.buf_reset": (1, ("View",), "int"),
    "mem.view_check": (1, ("View", "View", "View", "View"), "int"),
    "mem.view_read_u8": (1, ("View", "View", "View"), "int"),
    "mem.view_write_u8": (1, ("View", "View", "View", "View"), "int"),
    # PLAN-973 system-resource families (python target runtime)
    "file.open_w16": (1, ("View", "View", "View", "View"), "int"),
    "file.open_bytes": (1, ("View", "View"), "int"),
    "file.read_some": (1, ("View", "View", "View", "View"), "int"),
    "file.write_some": (1, ("View", "View", "View", "View"), "int"),
    "file.seek": (1, ("View", "View", "View", "View"), "int"),
    "file.tell": (1, ("View",), "int"),
    "file.hi": (1, ("View",), "int"),
    "file.size": (1, ("View",), "int"),
    "file.mtime_ms": (1, ("View",), "int"),
    "file.flush": (1, ("View",), "int"),
    "file.close": (1, ("View",), "int"),
    "file.path_attrs_w16": (1, ("View", "View", "View"), "int"),
    "file.path_attrs_bytes": (1, ("View",), "int"),
    "file.delete_w16": (1, ("View", "View", "View"), "int"),
    "file.delete_bytes": (1, ("View",), "int"),
    "file.dir_create_w16": (1, ("View", "View", "View"), "int"),
    "file.dir_create_bytes": (1, ("View",), "int"),
    "file.dir_delete_w16": (1, ("View", "View", "View"), "int"),
    "file.dir_delete_bytes": (1, ("View",), "int"),
    "file.replace_w16": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "file.replace_bytes": (1, ("View", "View"), "int"),
    "file.canonical_w16": (1, ("View", "View", "View", "View", "View"), "int"),
    "file.canonical_bytes": (1, ("View", "View", "View"), "int"),
    "file.dir_open_w16": (1, ("View", "View", "View"), "int"),
    "file.dir_next_w16": (1, ("View", "View", "View"), "int"),
    "file.dir_close": (1, ("View",), "int"),
    "file.dir_open_bytes": (1, ("View",), "int"),
    "file.dir_fill_bytes": (1, ("View", "View", "View"), "int"),
    "env.get_w16": (1, ("View", "View", "View", "View", "View"), "int"),
    "env.set_w16": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "env.remove_w16": (1, ("View", "View", "View"), "int"),
    "env.get_bytes": (1, ("View", "View", "View"), "int"),
    "clock.unix_ms": (1, (), "int"),
    "clock.mono_ms": (1, (), "int"),
    "clock.hi": (1, (), "int"),
    "clock.sleep_ms": (1, ("View",), "int"),
    "entropy.rand_fill": (1, ("View", "View", "View"), "int"),
    "process.spawn_w16": (1, ("View", "View", "View", "View"), "int"),
    "process.spawn_bytes": (1, ("View", "View"), "int"),
    "process.spawn_in_dir_w16": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "process.spawn_in_dir_bytes": (1, ("View", "View", "View"), "int"),
    "process.pipe_read": (1, ("View", "View", "View", "View", "View", "View"), "int"),
    "process.wait": (1, ("View", "View"), "int"),
    "process.release": (1, ("View",), "int"),
    "process.exit": (1, ("View",), "int"),
    "process.cmdline_w16": (1, ("View", "View"), "int"),
    "process.run_argv_w16": (1, ("View", "View"), "int"),
    "process.cmdline_fill_bytes": (1, ("View", "View", "View"), "int"),
    "process.cwd_w16": (1, ("View", "View"), "int"),
    "process.cwd_bytes": (1, ("View", "View"), "int"),
    "process.chdir_w16": (1, ("View", "View", "View"), "int"),
    "process.chdir_bytes": (1, ("View",), "int"),
    "process.spawn_piped_w16": (1, ("View", "View", "View"), "int"),
    "process.spawn_piped_bytes": (1, ("View",), "int"),
    "process.pipe_write": (1, ("View", "View", "View", "View", "View"), "int"),
    "process.pipe_close": (1, ("View", "View"), "int"),
    "process.try_wait": (1, ("View",), "int"),
    "process.kill": (1, ("View",), "int"),
    "signal.install": (1, ("View",), "int"),
    "signal.poll": (1, (), "int"),
    "signal.raise_self": (1, ("View",), "int"),
    "tty.is_tty": (1, ("View",), "int"),
    "tty.size": (1, ("View",), "int"),
    "tty.set_raw": (1, ("View",), "int"),
    "math.private_square": (1, ("View",), "int"),
    "math.private_cube": (1, ("View",), "int"),
    "text.byte_length": (1, ("View",), "int"),
    "text.equal": (1, ("View", "View"), "bool"),
    "text.clone": (1, ("View",), "Str"),
    "console.say": (1, ("View",), "unit"),
    "io.read_line": (1, (), "str"),
    "io.read_line_opt": (1, (), "Option<str>"),
    "io.open_buffer": (1, ("View",), "Handle<BufferReader>"),
    "io.read_line_handle": (1, ("Mut",), "Option<str>"),
    "io.close_handle": (1, ("Move",), "unit"),
}


def a2x_port_call(op_id: str, sem_ver: int, modes: tuple, dep_sha: str, *args, stdin_lines=None):
    expected_dep = f"{A2X_PY_RUNTIME_VERSION}@{A2X_PY_RUNTIME_BODY_SHA256}"
    if dep_sha != expected_dep:
        raise A2xTrap("PortContract", f"dependency identity mismatch for {op_id}", op_id)
    spec = PORT_SPECS.get(op_id)
    if spec is None:
        raise A2xTrap("PortContract", f"unknown operation {op_id}", op_id)
    exp_ver, exp_modes, _ = spec
    if sem_ver != exp_ver or tuple(modes) != exp_modes or len(args) != len(exp_modes):
        raise A2xTrap("PortContract", f"contract mismatch for {op_id}", op_id)

    # PLAN-1041 platform-operation ports: deterministic negative i32
    # error codes (the AV/AC backend contract), never traps.
    if op_id == "io.stdout":
        return 1
    if op_id == "io.stderr":
        return 2
    if op_id == "io.console_kind":
        if sys.platform == "win32":
            st = sys.stdout if a2x_i32(args[0]) == 1 else sys.stderr
            return 1 if st.isatty() else 2
        return 2
    if op_id == "io.write_some_slice":
        h = a2x_i32(args[0])
        data = a2x_as_bytes(args[1])
        off = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        if off < 0 or ln < 0 or off + ln > len(data):
            return -4
        chunk = data[off:off + ln]
        st = sys.stdout if h == 1 else sys.stderr
        try:
            st.buffer.write(chunk)
            st.buffer.flush()
            _RT.pio_last_error = 0
            return ln
        except OSError as e:
            _RT.pio_last_error = 32 if isinstance(e, BrokenPipeError) else 5
            return -8
    if op_id == "io.console_write16":
        h = a2x_i32(args[0])
        b = a2x_i32(args[1])
        uoff = a2x_i32(args[2])
        ulen = a2x_i32(args[3])
        buf = _RT.pio_bufs.get(b)
        if buf is None:
            return -2
        end = 2 * (uoff + ulen)
        if uoff < 0 or ulen < 0 or end > len(buf):
            return -4
        if ulen == 0:
            return 0
        text = bytes(buf[2 * uoff:end]).decode("utf-16-le")
        st = sys.stdout if h == 1 else sys.stderr
        try:
            # PEP 528: on a real Windows console sys.stdout writes through
            # WriteConsoleW — the console text contract; redirected runs
            # never reach this port (console_kind is 2 there).
            st.write(text)
            st.flush()
            _RT.pio_last_error = 0
            return ulen
        except OSError:
            _RT.pio_last_error = 5
            return -8
    if op_id == "io.last_error":
        return _RT.pio_last_error
    if op_id == "mem.alloc":
        n = a2x_i32(args[0])
        if n < 0:
            return -4
        _RT.pio_next += 1
        bid = _RT.pio_next
        _RT.pio_bufs[bid] = bytearray(n)
        # PLAN-1147 T-03: a fresh buffer takes the next session-wide
        # generation and starts empty.
        _RT.pio_epoch[bid] = _RT.pio_epoch_next
        _RT.pio_epoch_next = 2 if _RT.pio_epoch_next >= 2147483647 else _RT.pio_epoch_next + 1
        _RT.pio_len[bid] = 0
        _RT.pio_pos[bid] = 0
        return bid
    # PLAN-1147 T-05: TCP ports (non-blocking; WOULD-BLOCK is -10).
    if op_id == "net.tcp_connect":
        import socket as _sock
        host = a2x_as_bytes(args[0]).decode("utf-8")
        port = a2x_i32(args[1])
        if port < 0 or port > 65535:
            return -4
        try:
            s = _sock.create_connection((host, port), timeout=5.0)
        except OSError:
            return -8
        try:
            s.setblocking(False)
        except OSError:
            try:
                s.close()
            except OSError:
                pass
            return -8
        sid = _RT.pio_sock_next
        _RT.pio_sock_next += 1
        _RT.pio_socks[sid] = s
        return sid
    if op_id == "net.tcp_write_some":
        sid = a2x_i32(args[0])
        data = a2x_as_bytes(args[1])
        s = _RT.pio_socks.get(sid)
        if s is None:
            return -2
        fail = _xfer_charge(2, len(data))
        if fail is not None:
            return fail
        if not data:
            return 0
        try:
            return s.send(data)
        except BlockingIOError:
            return -10
        except OSError:
            return -8
    if op_id == "net.tcp_write_region":
        import socket as _sock
        sid = a2x_i32(args[0])
        region = a2x_i32(args[1])
        off = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        s = _RT.pio_socks.get(sid)
        buf = _RT.pio_bufs.get(region)
        if s is None:
            return -2
        if buf is None:
            return -2
        if off < 0 or ln < 0 or off + ln > len(buf):
            return -4
        fail = _xfer_charge(2, ln)
        if fail is not None:
            return fail
        try:
            return s.send(bytes(buf[off:off + ln]))
        except BlockingIOError:
            return -10
        except OSError:
            return -8
    if op_id == "net.tcp_read_into":
        import socket as _sock
        sid = a2x_i32(args[0])
        region = a2x_i32(args[1])
        off = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        s = _RT.pio_socks.get(sid)
        buf = _RT.pio_bufs.get(region)
        if s is None:
            return -2
        if buf is None:
            return -2
        if off < 0 or ln < 0 or off + ln > len(buf):
            return -4
        fail = _xfer_charge(2, ln)
        if fail is not None:
            return fail
        try:
            data = s.recv(ln)
        except BlockingIOError:
            return -10
        except OSError:
            return -8
        buf[off:off + len(data)] = data
        grown = off + len(data)
        cur = _RT.pio_len.get(region, 0)
        if grown > cur:
            _RT.pio_len[region] = grown
        return len(data)
    if op_id == "net.tcp_close":
        sid = a2x_i32(args[0])
        s = _RT.pio_socks.get(sid)
        if s is None:
            return -6
        del _RT.pio_socks[sid]
        try:
            s.close()
        except OSError:
            return -8
        return 0
    if op_id == "net.tcp_listen":
        import socket as _sock
        port = a2x_i32(args[0])
        if port < 0 or port > 65535:
            return -7
        try:
            srv = _sock.socket(_sock.AF_INET, _sock.SOCK_STREAM)
            srv.setsockopt(_sock.SOL_SOCKET, _sock.SO_REUSEADDR, 1)
            srv.bind(("127.0.0.1", port))
            srv.listen(64)
            srv.settimeout(0.05)
        except OSError:
            return -8
        lid = _RT.pio_sock_next
        _RT.pio_sock_next += 1
        if not hasattr(_RT, "pio_listeners"):
            _RT.pio_listeners = {}
        _RT.pio_listeners[lid] = srv
        return lid
    if op_id == "net.tcp_local_port":
        lid = a2x_i32(args[0])
        srv = getattr(_RT, "pio_listeners", {}).get(lid)
        if srv is None:
            return -2
        try:
            return srv.getsockname()[1]
        except OSError:
            return -8
    if op_id == "net.poll_ready":
        import select as _sel
        reg = a2x_i32(args[0])
        count = a2x_i32(args[1])
        timeout_ms = a2x_i32(args[2])
        if count < 0 or count > 64:
            return -4
        buf = _RT.pio_bufs.get(reg)
        if buf is None:
            return -2
        need = count * 12
        if need > len(buf):
            return -4
        if count == 0:
            return 0
        socks = []
        rlist = []
        wlist = []
        xlist = []
        for i in range(count):
            off = i * 12
            h = int.from_bytes(buf[off:off + 4], "little", signed=True)
            ev = int.from_bytes(buf[off + 4:off + 8], "little", signed=True)
            s = _RT.pio_socks.get(h)
            if s is None:
                return -2
            socks.append((off, s, ev))
            if (ev & 1) != 0:
                rlist.append(s)
            if (ev & 2) != 0:
                wlist.append(s)
            xlist.append(s)
        tsec = None if timeout_ms < 0 else max(0.0, timeout_ms / 1000.0)
        try:
            rr, wr, xr = _sel.select(rlist, wlist, xlist, tsec)
        except OSError:
            return -8
        rset = set(id(x) for x in rr)
        wset = set(id(x) for x in wr)
        xset = set(id(x) for x in xr)
        ready = 0
        for off, s, _ev in socks:
            out = 0
            if id(s) in rset:
                out |= 1
            if id(s) in wset:
                out |= 2
            if id(s) in xset:
                out |= 4
            buf[off + 8:off + 12] = int(out).to_bytes(4, "little", signed=True)
            if out != 0:
                ready += 1
        return ready
    if op_id == "net.tcp_accept":
        lid = a2x_i32(args[0])
        srv = getattr(_RT, "pio_listeners", {}).get(lid)
        if srv is None:
            return -2
        try:
            conn, _ = srv.accept()
            conn.setblocking(False)
        except TimeoutError:
            return -10
        except BlockingIOError:
            return -10
        except OSError:
            return -8
        sid = _RT.pio_sock_next
        _RT.pio_sock_next += 1
        _RT.pio_socks[sid] = conn
        return sid
    if op_id == "net.tcp_listener_close":
        lid = a2x_i32(args[0])
        listeners = getattr(_RT, "pio_listeners", {})
        srv = listeners.get(lid)
        if srv is None:
            return -2
        del listeners[lid]
        try:
            srv.close()
        except OSError:
            return -8
        return 0
    if op_id in ("net.tls_connect", "net.tls_write_region_deadline", "net.tls_read_into_deadline", "net.tls_cancel", "net.tls_close"):
        return -10
    # PLAN-1147 T-06: the explicitly authorized per-transfer budget.
    if op_id == "transfer.begin":
        limit = a2x_i32(args[0])
        if limit < 0 or _RT.pio_xfer is not None:
            return -7
        _RT.pio_xfer = [16 << 20 if limit == 0 else limit, 0, 0]
        return 0
    if op_id == "transfer.end":
        if _RT.pio_xfer is None:
            return -7
        _RT.pio_xfer = None
        return 0
    if op_id == "transfer.stat":
        if _RT.pio_xfer is None:
            return -7
        what = a2x_i32(args[0])
        if what not in (0, 1, 2):
            return -7
        return _RT.pio_xfer[what]
    if op_id == "file.stage_register_w16":
        import os as _os
        reg = a2x_i32(args[0])
        off = a2x_i32(args[1])
        sn = a2x_i32(args[2])
        path = _region_w16_to_path(reg, off, sn)
        if path is None:
            return -4
        jpath = _os.environ.get("ACE_STAGE_JOURNAL", "")
        if jpath:
            try:
                with open(jpath, "a", encoding="utf-8") as _jf:
                    _jf.write(f"STAGE {path}\n")
                    _jf.flush()
            except OSError:
                pass
        return 0
    if op_id == "file.publish_w16":
        import os as _os
        import pathlib as _pl
        sreg = a2x_i32(args[0])
        soff = a2x_i32(args[1])
        sn = a2x_i32(args[2])
        dreg = a2x_i32(args[3])
        doff = a2x_i32(args[4])
        dn = a2x_i32(args[5])
        mode = a2x_i32(args[6])
        if mode not in (0, 1):
            return -7
        src = _region_w16_to_path(sreg, soff, sn)
        dst = _region_w16_to_path(dreg, doff, dn)
        if src is None or dst is None:
            return -4
        sp = str(_pl.Path(src).parent).replace("\\", "/").lower()
        dp = str(_pl.Path(dst).parent).replace("\\", "/").lower()
        if sp != dp:
            return -7
        try:
            if mode == 0:
                _os.replace(src, dst)
            else:
                _os.link(src, dst)
                _os.unlink(src)
            jpath = _os.environ.get("ACE_STAGE_JOURNAL", "")
            if jpath:
                try:
                    with open(jpath, "a", encoding="utf-8") as _jf:
                        _jf.write(f"COMMIT {src}\n")
                        _jf.flush()
                except OSError:
                    pass
            return 0
        except OSError:
            return -8
    if op_id in ("net.tcp_read_into_deadline", "net.tcp_write_region_deadline"):
        import select as _sel
        import time as _tm
        sid = a2x_i32(args[0])
        region = a2x_i32(args[1])
        off = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        dlo = a2x_i32(args[4]) & 0xFFFFFFFF
        dhi = a2x_i32(args[5]) & 0xFFFFFFFF
        raw_dl = (dhi << 32) | dlo
        if raw_dl >= (1 << 63):
            raw_dl -= (1 << 64)
        if raw_dl < 0:
            return -7
        s = _RT.pio_socks.get(sid)
        buf = _RT.pio_bufs.get(region)
        if s is None or buf is None:
            return -2
        if off < 0 or ln < 0 or off + ln > len(buf):
            return -4
        if ln == 0:
            return 0
        if int(_tm.monotonic() * 1000) >= raw_dl:
            return -11
        fail = _xfer_charge(2, ln)
        if fail is not None:
            return fail
        if op_id == "net.tcp_read_into_deadline":
            while True:
                try:
                    data = s.recv(ln)
                    buf[off:off + len(data)] = data
                    grown = off + len(data)
                    if grown > _RT.pio_len.get(region, 0):
                        _RT.pio_len[region] = grown
                    return len(data)
                except BlockingIOError:
                    now_ms = int(_tm.monotonic() * 1000)
                    if now_ms >= raw_dl:
                        return -11
                    wait_s = min((raw_dl - now_ms) / 1000.0, 0.025)
                    try:
                        _sel.select([s], [], [], max(wait_s, 0.001))
                    except OSError:
                        return -8
                except OSError:
                    return -8
        else:
            payload = bytes(buf[off:off + ln])
            written = 0
            while written < len(payload):
                try:
                    n = s.send(payload[written:])
                    if n <= 0:
                        return written if written > 0 else -8
                    written += n
                except BlockingIOError:
                    now_ms = int(_tm.monotonic() * 1000)
                    if now_ms >= raw_dl:
                        return written if written > 0 else -11
                    wait_s = min((raw_dl - now_ms) / 1000.0, 0.025)
                    try:
                        _sel.select([], [s], [], max(wait_s, 0.001))
                    except OSError:
                        return written if written > 0 else -8
                except OSError:
                    return written if written > 0 else -8
            return written
    if op_id in ("file.read_some_deadline", "file.write_some_deadline"):
        import sys as _sys
        import time as _tm
        hid = a2x_i32(args[0])
        region = a2x_i32(args[1])
        off = a2x_i32(args[2])
        ln = a2x_i32(args[3])
        dlo = a2x_i32(args[4]) & 0xFFFFFFFF
        dhi = a2x_i32(args[5]) & 0xFFFFFFFF
        raw_dl = (dhi << 32) | dlo
        if raw_dl >= (1 << 63):
            raw_dl -= (1 << 64)
        if raw_dl < 0:
            return -7
        rec = _RT.sys_files.get(hid)
        if rec is None:
            return -2
        handle = rec["f"]
        buf = _RT.pio_bufs.get(region)
        if buf is None or off < 0 or ln < 0 or off + ln > len(buf):
            return -4
        if ln == 0:
            return 0
        if int(_tm.monotonic() * 1000) >= raw_dl:
            return -11
        fail = _xfer_charge(0 if op_id == "file.read_some_deadline" else 1, ln)
        if fail is not None:
            return fail
        if op_id == "file.read_some_deadline":
            want = ln
            if _sys.platform == "win32":
                import ctypes as _ct
                import msvcrt as _ms
                k32 = _ct.windll.kernel32
                k32.PeekNamedPipe.argtypes = [
                    _ct.c_void_p, _ct.c_void_p, _ct.c_uint32,
                    _ct.c_void_p, _ct.POINTER(_ct.c_uint32), _ct.c_void_p,
                ]
                k32.PeekNamedPipe.restype = _ct.c_int
                os_h = _ms.get_osfhandle(handle.fileno())
                while True:
                    avail = _ct.c_uint32(0)
                    ok = k32.PeekNamedPipe(os_h, None, 0, None, _ct.byref(avail), None)
                    if ok != 0:
                        if avail.value > 0:
                            want = min(ln, int(avail.value))
                            break
                        now_ms = int(_tm.monotonic() * 1000)
                        if now_ms >= raw_dl:
                            return -11
                        _tm.sleep(min((raw_dl - now_ms) / 1000.0, 0.005))
                        continue
                    if k32.GetLastError() == 109:
                        return 0
                    break
            try:
                data = handle.read(want)
                buf[off:off + len(data)] = data
                _RT.pio_last_error = 0
                return len(data)
            except OSError as e:
                return _sys_io_error(e)
        else:
            data = bytes(buf[off:off + ln])
            while True:
                try:
                    w = handle.write(data)
                    if w > 0:
                        _RT.pio_last_error = 0
                        return w
                    now_ms = int(_tm.monotonic() * 1000)
                    if now_ms >= raw_dl:
                        return -11
                    _tm.sleep(min((raw_dl - now_ms) / 1000.0, 0.005))
                except BlockingIOError:
                    now_ms = int(_tm.monotonic() * 1000)
                    if now_ms >= raw_dl:
                        return -11
                    _tm.sleep(min((raw_dl - now_ms) / 1000.0, 0.005))
                except OSError as e:
                    if getattr(e, "winerror", None) in (231, 232):
                        now_ms = int(_tm.monotonic() * 1000)
                        if now_ms >= raw_dl:
                            return -11
                        _tm.sleep(min((raw_dl - now_ms) / 1000.0, 0.005))
                        continue
                    return _sys_io_error(e)
    if op_id == "mem.logical_len":
        b = a2x_i32(args[0])
        buf = _RT.pio_bufs.get(b)
        if buf is None:
            return -2
        return len(buf)
    if op_id == "mem.write_u8":
        b = a2x_i32(args[0])
        off = a2x_i32(args[1])
        v = a2x_i32(args[2])
        buf = _RT.pio_bufs.get(b)
        if buf is None:
            return -2
        if off < 0 or off >= len(buf):
            return -4
        buf[off] = v & 0xFF
        return 0
    if op_id == "mem.free":
        b = a2x_i32(args[0])
        # PLAN-1147 T-03: a live sys handle is a foreign instance (-3)
        if b not in _RT.pio_bufs and (b in _RT.sys_files or b in _RT.sys_dirs or b in _RT.sys_procs):
            return -3
        if _RT.pio_bufs.pop(b, None) is None:
            # PLAN-1147 T-03: a second release names "already released" (-6,
            # the AV ledger's class) instead of a never-seen handle.
            if b in _RT.pio_released:
                return -6
            return -2
        _RT.pio_released.add(b)
        _RT.pio_len.pop(b, None)
        _RT.pio_pos.pop(b, None)
        return 0


    # ---- PLAN-1147 T-03: byte-buffer state + generation-checked ranges ----
    # Mirrors the AV ledger contract (av-core platform_io.rs): a buffer is a
    # region id plus (epoch, len, cursor) with a SESSION-wide epoch counter;
    # a range is (handle, epoch, off,
    # len) re-checked on every access in the order -2 invalid handle, -6
    # already released, -12 stale, -4 bounds, -7 value. A rejected access
    # touches no byte.
    def _pio_buf_named(b):
        if b in _RT.pio_bufs:
            return b
        # a live sys handle (file/dir/process) is a foreign instance (-3)
        if b in _RT.sys_files or b in _RT.sys_dirs or b in _RT.sys_procs:
            return -3
        return -6 if b in _RT.pio_released else -2

    if op_id == "mem.buf_stat":
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        what = a2x_i32(args[1])
        if what == 0:
            return len(_RT.pio_bufs[i])
        if what == 1:
            return _RT.pio_len.get(i, 0)
        if what == 2:
            return _RT.pio_pos.get(i, 0)
        return -7
    if op_id == "mem.buf_set_len":
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        n = a2x_i32(args[1])
        if n < 0 or n > len(_RT.pio_bufs[i]):
            return -4
        # a shrink zeroes the vacated tail so a later re-growth sees zeros
        buf = _RT.pio_bufs[i]
        old = _RT.pio_len.get(i, 0)
        if n < old:
            buf[n:old] = bytes(old - n)
        _RT.pio_len[i] = n
        if _RT.pio_pos.get(i, 0) > n:
            _RT.pio_pos[i] = n
        return 0
    if op_id == "mem.buf_set_pos":
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        pos = a2x_i32(args[1])
        if pos < 0 or pos > _RT.pio_len.get(i, 0):
            return -4
        _RT.pio_pos[i] = pos
        return 0
    if op_id == "mem.buf_epoch":
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        return _RT.pio_epoch.get(i, 0)
    if op_id == "mem.buf_reset":
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        _RT.pio_bufs[i][:] = bytes(len(_RT.pio_bufs[i]))
        _RT.pio_len[i] = 0
        _RT.pio_pos[i] = 0
        e = _RT.pio_epoch_next
        _RT.pio_epoch_next = 2 if _RT.pio_epoch_next >= 2147483647 else _RT.pio_epoch_next + 1
        _RT.pio_epoch[i] = e
        return e
    if op_id in ("mem.view_check", "mem.view_read_u8", "mem.view_write_u8"):
        i = _pio_buf_named(a2x_i32(args[0]))
        if i < 0:
            return i
        if op_id == "mem.view_write_u8" and not 0 <= a2x_i32(args[3]) <= 255:
            return -7
        if a2x_i32(args[1]) != _RT.pio_epoch.get(i, 0):
            return -12
        cap = len(_RT.pio_bufs[i])
        off = a2x_i32(args[2])
        if op_id == "mem.view_check":
            n = a2x_i32(args[3])
            if off < 0 or n < 0 or off + n > cap:
                return -4
            return 0
        if off < 0 or off >= cap:
            return -4
        if op_id == "mem.view_read_u8":
            return _RT.pio_bufs[i][off]
        _RT.pio_bufs[i][off] = a2x_i32(args[3])
        return 0

    # ---- PLAN-973 system-resource ports (python target runtime) --------
    if op_id == "io.stdin":
        return 0
    if op_id == "io.stdin_read_some":
        b = a2x_i32(args[0])
        off = a2x_i32(args[1])
        ln = a2x_i32(args[2])
        buf = _RT.pio_bufs.get(b)
        if buf is None:
            return -2
        if off < 0 or ln < 0 or off + ln > len(buf):
            return -4
        if ln == 0:
            return 0
        raw = sys.stdin.buffer.read(min(ln, 65536))
        if not raw:
            return 0
        buf[off:off + len(raw)] = raw
        return len(raw)
    if op_id == "mem.read_u8":
        b = a2x_i32(args[0])
        off = a2x_i32(args[1])
        buf = _RT.pio_bufs.get(b)
        if buf is None:
            return -2
        if off < 0 or off >= len(buf):
            return -4
        return buf[off]
    if op_id in _SYS_FILE_OPEN:
        return _sys_file_open(op_id, args)
    if op_id in ("file.read_some", "file.write_some"):
        return _sys_file_io(op_id, args)
    if op_id in _SYS_FILE_QUERY:
        return _sys_file_query(op_id, args)
    if op_id in _SYS_PATH_BYTES or op_id in _SYS_PATH_W16:
        return _sys_path_op(op_id, args)
    if op_id in _SYS_DIR:
        return _sys_dir_op(op_id, args)
    if op_id in _SYS_ENV:
        return _sys_env_op(op_id, args)
    if op_id in _SYS_CLOCK:
        return _sys_clock_op(op_id, args)
    if op_id == "entropy.rand_fill":
        return _sys_rand_fill(args)
    if op_id in _SYS_PROC:
        return _sys_proc_op(op_id, args)
    if op_id == "math.private_square":
        x = a2x_i32(args[0])
        return a2x_mul(x, x)
    if op_id == "math.private_cube":
        x = a2x_i32(args[0])
        return a2x_mul(a2x_mul(x, x), x)
    if op_id == "text.byte_length":
        return a2x_str_len_bytes(args[0])
    if op_id == "text.equal":
        return a2x_str_eq(args[0], args[1])
    if op_id == "text.clone":
        return a2x_str_clone(args[0])
    if op_id == "console.say":
        payload = a2x_as_bytes(args[0])
        sys.stdout.buffer.write(payload + b"\n")
        sys.stdout.buffer.flush()
        _RT.events.append(f"port:console.say:{len(payload)}")
        return None
    if op_id == "io.read_line":
        raw = sys.stdin.buffer.readline() if stdin_lines is None else stdin_lines.pop(0)
        raw = raw[:-1] if raw.endswith(b"\n") else raw
        raw = raw[:-1] if raw.endswith(b"\r") else raw
        return a2x_str_view_lit(raw)
    if op_id == "io.read_line_opt":
        if stdin_lines is not None:
            if not stdin_lines:
                return None
            raw = stdin_lines.pop(0)
        else:
            raw = sys.stdin.buffer.readline()
            if raw == b"":
                return None
        raw = raw[:-1] if raw.endswith(b"\n") else raw
        raw = raw[:-1] if raw.endswith(b"\r") else raw
        return a2x_str_view_lit(raw)
    if op_id == "io.open_buffer":
        return A2xResourceHandle(args[0])
    if op_id == "io.read_line_handle":
        return args[0].read_line_opt()
    if op_id == "io.close_handle":
        args[0].close()
        return None
    raise A2xTrap("PortContract", f"unhandled port {op_id}", op_id)


def a2x_key_of(v):
    """PLAN-1169: an object key is TAGGED so `1`, `true` and `"1"` stay
    distinct (int / bool / text / nil families)."""
    if isinstance(v, bool):
        return ("b", v)
    if isinstance(v, int):
        return ("i", v)
    if isinstance(v, A2xOwnedStr):
        # the key holds the bytes (an owned buffer is a bytearray, unhashable)
        return ("s", bytes(v.data))
    if isinstance(v, (bytes, bytearray)):
        return ("s", bytes(v))
    if isinstance(v, str):
        return ("s", v.encode("utf-8"))
    if v is None:
        return ("n",)
    raise A2xTrap("ObjectKey", "object key is not int, bool, text or nil")


def a2x_obj_init(obj, key, value):
    obj[a2x_key_of(key)] = value


def a2x_obj_get(obj, key):
    if isinstance(obj, A2xList):
        return a2x_list_get(obj, key)
    hit = obj.get(a2x_key_of(key), _A2X_MISSING)
    if hit is _A2X_MISSING:
        raise A2xTrap("ObjectMissing", "object key is missing")
    return hit


def _a2x_container_reaches(value, target) -> bool:
    """Whether the dynamic `value` is `target` or reaches it through its
    fields / elements (the A2R lane's `a2x_dyn_reaches_*`)."""
    seen = set()
    stack = [value]
    while stack:
        cur = stack.pop()
        if cur is target:
            return True
        if id(cur) in seen:
            continue
        seen.add(id(cur))
        if isinstance(cur, dict):
            stack.extend(cur.values())
        elif isinstance(cur, A2xList):
            stack.extend(cur.elems)
    return False


def a2x_obj_set(obj, key, value):
    # a self-referential insert (a container into itself or into anything it
    # already reaches) is the runtime object-cycle trap
    if isinstance(value, (dict, A2xList)) and _a2x_container_reaches(value, obj):
        raise A2xTrap("ObjectCycle", "object cycle: a container stored into itself")
    if isinstance(obj, A2xList):
        return a2x_list_set(obj, key, value)
    obj[a2x_key_of(key)] = value


_A2X_MISSING = object()


def a2x_dyn_is_nil(v) -> bool:
    return v is None


def a2x_dyn_as_int(v) -> int:
    if isinstance(v, bool) or not isinstance(v, int):
        raise A2xTrap("DynType", "dynamic value is not an int")
    return v


def a2x_dyn_as_bool(v) -> bool:
    if not isinstance(v, bool):
        raise A2xTrap("DynType", "dynamic value is not a bool")
    return v


def a2x_dyn_as_char(v) -> int:
    return a2x_dyn_as_int(v)


def a2x_dyn_as_str(v) -> A2xOwnedStr:
    if isinstance(v, A2xOwnedStr):
        return A2xOwnedStr(v.data)
    if isinstance(v, (bytes, bytearray)):
        return A2xOwnedStr(bytes(v))
    raise A2xTrap("DynType", "dynamic value is not text")


def _a2x_dyn_tag(v):
    if v is None:
        return ("nil", None)
    if isinstance(v, bool):
        return ("bool", v)
    if isinstance(v, int):
        return ("int", v)
    if isinstance(v, A2xOwnedStr):
        return ("text", v.data)
    if isinstance(v, (bytes, bytearray)):
        return ("text", bytes(v))
    return ("ref", id(v))


def a2x_dyn_eq(a, b) -> bool:
    return _a2x_dyn_tag(a) == _a2x_dyn_tag(b)


def a2x_dyn_ne(a, b) -> bool:
    return _a2x_dyn_tag(a) != _a2x_dyn_tag(b)


def _a2x_key_text(key) -> str:
    """The source spelling of an object/record key: a tagged text key, an
    int/bool key, or a record's plain field name."""
    if isinstance(key, tuple):
        family, raw = key[0], key[1]
        if family == "s":
            return bytes(raw).decode("utf-8", "replace")
        if family == "b":
            return "true" if raw else "false"
        return str(raw)
    return str(key)


def a2x_render_value(v, quote_str: bool = False) -> str:
    """PLAN-1169: the language lane's value rendering — scalars as display
    text, containers in the AV lane's literal shape (`[a, "b"]`, `{k: 1}`);
    text is quoted inside a container and bare at the top level."""
    if v is None:
        return "null"
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, A2xOwnedStr):
        text = v.as_bytes().decode("utf-8", "replace")
    elif isinstance(v, (bytes, bytearray)):
        text = bytes(v).decode("utf-8", "replace")
    elif isinstance(v, A2xList):
        return "[" + ", ".join(a2x_render_value(e, True) for e in v.elems) + "]"
    elif isinstance(v, dict):
        return (
            "{"
            + ", ".join(
                f"{_a2x_key_text(k)}: {a2x_render_value(item, True)}"
                for k, item in v.items()
            )
            + "}"
        )
    elif isinstance(v, A2xVariant):
        name = v.name if v.name else str(v.disc)
        if v.payload is None:
            return name
        return f"{name}({a2x_render_value(v.payload, True)})"
    else:
        return str(v)
    return f'"{text}"' if quote_str else text


def a2x_display_i32(v) -> A2xOwnedStr:
    """PLAN-1169: TextDisplay of a checked i32."""
    return A2xOwnedStr(str(int(v)).encode("ascii"))


def a2x_display_option(v) -> A2xOwnedStr:
    """PLAN-1169: the `?int` display — `Some` renders its payload, `None`
    renders `None` (the A2R lane's option display helper)."""
    if v.tag == 0:
        return a2x_display_i32(v.payload)
    return A2xOwnedStr(b"None")


def a2x_display_f64(v) -> A2xOwnedStr:
    return A2xOwnedStr(_a2x_console_fmt_f64(v).encode("ascii"))


def a2x_display_f32(v) -> A2xOwnedStr:
    return A2xOwnedStr(_a2x_console_fmt_f32(v).encode("ascii"))


def a2x_deep_clone(v):
    """PLAN-1169: an independent copy of an owned aggregate (record / list /
    variant / Str); scalars pass through."""
    if isinstance(v, A2xOwnedStr):
        return A2xOwnedStr(v.data)
    if isinstance(v, A2xList):
        out = A2xList(v.elem_kind)
        out.elems.extend(a2x_deep_clone(item) for item in v.elems)
        return out
    if isinstance(v, A2xVariant):
        return A2xVariant(v.disc, a2x_deep_clone(v.payload), v.name)
    if isinstance(v, dict):
        return {k: a2x_deep_clone(item) for k, item in v.items()}
    if isinstance(v, list):
        return [a2x_deep_clone(item) for item in v]
    return v


A2X_GLOBAL_MOVED = object()


def a2x_global_read(cell):
    """PLAN-1169: read a module-scope global's cell; a `move`d-out global
    (a take) leaves this marker and every later read traps."""
    if cell is A2X_GLOBAL_MOVED:
        raise A2xTrap("GlobalMoved", "read of a moved module global")
    return cell


def a2x_ret_keep(*values) -> frozenset:
    """PLAN-1169 language lane: the identities of every owned node reachable
    from the given value(s). A frame's exit sweep exempts them all — a local
    can still own a string that the returned aggregate (or a module global
    it just wrote) carries."""
    seen = set()
    stack = list(values)
    while stack:
        cur = stack.pop()
        if cur is None or isinstance(cur, (int, float, bool, str, bytes, bytearray)):
            continue
        ident = id(cur)
        if ident in seen:
            continue
        seen.add(ident)
        if isinstance(cur, A2xOwnedStr):
            continue
        if isinstance(cur, A2xList):
            stack.extend(cur.elems)
        elif isinstance(cur, dict):
            stack.extend(cur.values())
        elif isinstance(cur, A2xVariant):
            stack.append(cur.payload)
        elif isinstance(cur, (list, tuple)):
            stack.extend(cur)
    return frozenset(seen)


def a2x_lang_catch(error):
    """PLAN-1169 language lane: a protected region records every language
    trap as kind 4 with the trap's carried text (an owned Str) — `fail(msg)`
    and the checked index traps carry one, any other trap reads ""."""
    return A2xOwnedStr((error.note or "").encode("utf-8"))


def a2x_lang_fail(message):
    """PLAN-1169 language lane: `fail(msg)` and the re-raise path unwind as
    the catchable LangError trap; the message keeps its exact bytes."""
    text = a2x_as_bytes(message).decode("utf-8", "replace")
    raise A2xTrap("LangError", text, note=text)


def a2x_run_main(entry_fn):
    a2x_rt_reset()
    exit_code = 0
    # PLAN-1169 language lane: a unit entry is observed through its prints
    # only (the A2R lane's own protocol); the product channels keep their
    # frozen `value:0` line.
    unit_silent = os.environ.get("ACE_A2PY_LANG_UNIT_SILENT", "") == "1"
    try:
        res = entry_fn()
        # PLAN-1169: the scheduler's orderly drain runs BEFORE the entry's
        # value is reported (buffered messages and stop hooks observe first)
        if "_A2X_SCHED" in globals():
            a2x_sched_drain_if_used()
        if isinstance(res, bool):
            out_line = f"value:{1 if res else 0}\n".encode("utf-8")
        elif res is None:
            out_line = b"" if unit_silent else b"value:0\n"
        elif unit_silent and isinstance(res, A2xOwnedStr):
            # the language lane reports a text entry result as its text
            out_line = b"value:" + res.data + b"\n"
        elif unit_silent and isinstance(res, (bytes, bytearray)):
            out_line = b"value:" + bytes(res) + b"\n"
        elif unit_silent and isinstance(res, (A2xList, dict, A2xVariant)):
            # a container entry result reports the lane's literal rendering
            out_line = b"value:" + a2x_render_value(res).encode("utf-8") + b"\n"
        else:
            out_line = f"value:{int(res)}\n".encode("utf-8")
        sys.stdout.buffer.write(out_line)
        sys.stdout.buffer.flush()
    except A2xTrap as t:
        sys.stdout.buffer.write(f"trap:{t.code}\n".encode("utf-8"))
        sys.stdout.buffer.flush()
        if t.port_id is not None:
            sys.stderr.buffer.write(f"port_error:{t.port_id}:{t.code}:{t.detail}\n".encode("utf-8"))
            sys.stderr.buffer.flush()
    trace_path = os.environ.get("A2X_PY_TRACE_JSON", "").strip()
    if trace_path:
        with open(trace_path, "wb") as fh:
            fh.write(json.dumps(_RT.snapshot(), sort_keys=True).encode("utf-8"))
    if "_A2X_SCHED" in globals():
        a2x_sched_finish(exit_code)


# ---- PLAN-973 system-resource helpers (python target runtime) ----
# Windows paths stage through pio buffers as UTF-16LE; byte paths arrive
# as bytes. Deterministic negative i32 error codes mirror the AV/AC
# contract. Linux behaviors land with PLAN-1063 validation.

_SYS_FILE_OPEN = {"file.open_w16", "file.open_bytes"}
_SYS_PATH_BYTES = {
    "file.path_attrs_bytes", "file.delete_bytes", "file.dir_create_bytes",
    "file.dir_delete_bytes", "file.replace_bytes", "file.canonical_bytes",
}
_SYS_PATH_W16 = {
    "file.path_attrs_w16", "file.delete_w16", "file.dir_create_w16",
    "file.dir_delete_w16", "file.replace_w16", "file.canonical_w16",
}
_SYS_DIR = {
    "file.dir_open_w16", "file.dir_next_w16", "file.dir_close",
    "file.dir_open_bytes", "file.dir_fill_bytes",
}
_SYS_ENV = {"env.get_w16", "env.set_w16", "env.remove_w16", "env.get_bytes"}
_SYS_CLOCK = {"clock.unix_ms", "clock.mono_ms", "clock.hi", "clock.sleep_ms"}
_SYS_PROC = {
    "process.spawn_w16", "process.spawn_bytes",
    "process.spawn_in_dir_w16", "process.spawn_in_dir_bytes",
    "process.pipe_read",
    "process.wait", "process.release", "process.exit",
    "process.cmdline_w16", "process.cmdline_fill_bytes", "process.run_argv_w16",
    "process.cwd_w16", "process.cwd_bytes", "process.chdir_w16",
    "process.chdir_bytes",
    "process.spawn_piped_w16", "process.spawn_piped_bytes",
    "process.pipe_write", "process.pipe_close",
    "process.try_wait", "process.kill",
    "signal.install", "signal.poll", "signal.raise_self",
    "tty.is_tty", "tty.size", "tty.set_raw",
}


def _sys_io_error(exc):
    _RT.pio_last_error = getattr(exc, "winerror", None) or getattr(exc, "errno", None) or 5
    return -8


def _region_w16_to_path(region, uoff, ulen):
    buf = _RT.pio_bufs.get(a2x_i32(region))
    if buf is None:
        return None
    uoff = a2x_i32(uoff)
    ulen = a2x_i32(ulen)
    if uoff < 0 or ulen < 0 or 2 * (uoff + ulen) > len(buf):
        return None
    try:
        return bytes(buf[2 * uoff:2 * (uoff + ulen)]).decode("utf-16-le")
    except UnicodeDecodeError:
        return None


def _w16_path_op_path(op_id, args):
    if op_id.endswith("_w16"):
        return _region_w16_to_path(args[0], args[1], args[2])
    raw = a2x_as_bytes(args[0])
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return None


def _sys_file_open(op_id, args):
    if op_id == "file.open_w16":
        path = _region_w16_to_path(args[0], args[1], args[2])
        flags = a2x_i32(args[3])
    else:
        raw = a2x_as_bytes(args[0])
        try:
            path = raw.decode("utf-8")
        except UnicodeDecodeError:
            return -4
        flags = a2x_i32(args[1])
    if not path:
        return -4
    read = flags & 1
    write = flags & 2
    create = flags & 4
    trunc = flags & 8
    excl = flags & 16
    append = flags & 32
    if create and excl:
        mode = "xb"
    elif append:
        mode = "ab"
    elif read and (write or trunc):
        mode = "r+b"
    elif write or trunc or create:
        mode = "wb" if (create or trunc) else "r+b"
    else:
        mode = "rb"
    try:
        f = open(path, mode)
    except OSError as e:
        return _sys_io_error(e)
    _RT.sys_next += 1
    hid = _RT.sys_next
    _RT.sys_files[hid] = {"f": f, "hi": 0}
    _RT.pio_last_error = 0
    return hid

def _sys_path_op(op_id, args):
    if op_id in ("file.replace_w16",):
        src = _region_w16_to_path(args[0], args[1], args[2])
        dst = _region_w16_to_path(args[3], args[4], args[5])
    elif op_id == "file.replace_bytes":
        try:
            src = a2x_as_bytes(args[0]).decode("utf-8")
            dst = a2x_as_bytes(args[1]).decode("utf-8")
        except UnicodeDecodeError:
            return -4
    else:
        src = _w16_path_op_path(op_id, args)
        dst = None
    if src is None or (op_id.startswith("file.replace") and dst is None):
        return -4
    import os
    try:
        if op_id.startswith("file.path_attrs"):
            import stat
            st = os.lstat(src)
            bits = 0
            fa = getattr(st, "st_file_attributes", None)
            if fa is not None:
                if fa & 0x10:
                    bits |= 1
                if fa & 0x01:
                    bits |= 2
                if fa & 0x0400:
                    bits |= 4
            else:
                if stat.S_ISDIR(st.st_mode):
                    bits |= 1
                if (st.st_mode & 0o200) == 0:
                    bits |= 2
                if stat.S_ISLNK(st.st_mode):
                    bits |= 4
            return bits
        if op_id.startswith("file.delete"):
            os.remove(src)
            return 0
        if op_id.startswith("file.dir_create"):
            os.mkdir(src)
            return 0
        if op_id.startswith("file.dir_delete"):
            os.rmdir(src)
            return 0
        if op_id.startswith("file.replace"):
            os.replace(src, dst)
            return 0
        if op_id.startswith("file.canonical"):
            os.stat(src)
            out = os.path.realpath(src).replace("\\", "/")
            if op_id.endswith("_w16"):
                data = out.encode("utf-16-le")
                buf = _RT.pio_bufs.get(a2x_i32(args[3]))
                cap = a2x_i32(args[4])
                if buf is None:
                    return -2
                if len(data) > 2 * cap or len(data) > cap * 2:
                    return -122
                buf[: len(data)] = data
                return len(data) // 2
            data = out.encode("utf-8")
            buf = _RT.pio_bufs.get(a2x_i32(args[1]))
            cap = a2x_i32(args[2])
            if buf is None:
                return -2
            if len(data) > cap:
                return -122
            buf[: len(data)] = data
            return len(data)
    except OSError as e:
        return _sys_io_error(e)
    return -10

def _sys_dir_op(op_id, args):
    import os
    if op_id in ("file.dir_open_w16", "file.dir_open_bytes"):
        path = _w16_path_op_path(op_id, args)
        if not path:
            return -4
        try:
            it = iter(sorted(os.listdir(path)))
        except OSError as e:
            return _sys_io_error(e)
        _RT.sys_next += 1
        did = _RT.sys_next
        _RT.sys_dirs[did] = it
        return did
    if op_id == "file.dir_next_w16":
        did = a2x_i32(args[0])
        it = _RT.sys_dirs.get(did)
        if it is None:
            return -2
        try:
            name = next(it)
        except StopIteration:
            return 0
        data = name.encode("utf-16-le")
        buf = _RT.pio_bufs.get(a2x_i32(args[1]))
        cap = a2x_i32(args[2])
        if buf is None:
            return -2
        if len(data) > 2 * cap:
            return -122
        buf[: len(data)] = data
        return len(data) // 2
    if op_id == "file.dir_close":
        did = a2x_i32(args[0])
        if _RT.sys_dirs.pop(did, None) is None:
            return -2
        return 0
    if op_id == "file.dir_fill_bytes":
        did = a2x_i32(args[0])
        it = _RT.sys_dirs.get(did)
        buf = _RT.pio_bufs.get(a2x_i32(args[1]))
        cap = a2x_i32(args[2])
        if it is None or buf is None or cap <= 0:
            return -4
        blob = bytearray()
        for name in it:
            nb = name.encode("utf-8")
            reclen = (19 + len(nb) + 1 + 7) & ~7
            if len(blob) + reclen > cap:
                break
            rec = bytearray(reclen)
            rec[16] = reclen & 0xFF
            rec[17] = (reclen >> 8) & 0xFF
            rec[19 : 19 + len(nb)] = nb
            blob += rec
        buf[: len(blob)] = bytes(blob)
        return len(blob)
    return -10

def _sys_env_op(op_id, args):
    import os
    if op_id == "env.get_w16":
        key = _region_w16_to_path(args[0], args[1], args[2])
        if not key:
            return -4
        val = os.environ.get(key)
        if val is None:
            return -203
        data = val.encode("utf-16-le")
        buf = _RT.pio_bufs.get(a2x_i32(args[3]))
        cap = a2x_i32(args[4])
        if buf is None:
            return -2
        if len(data) > 2 * cap:
            return -234
        buf[: len(data)] = data
        return len(data) // 2
    if op_id == "env.set_w16":
        key = _region_w16_to_path(args[0], args[1], args[2])
        val = _region_w16_to_path(args[3], args[4], args[5])
        if not key or val is None:
            return -4
        os.environ[key] = val
        return 0
    if op_id == "env.remove_w16":
        key = _region_w16_to_path(args[0], args[1], args[2])
        if not key:
            return -4
        os.environ.pop(key, None)
        return 0
    if op_id == "env.get_bytes":
        buf = _RT.pio_bufs.get(a2x_i32(args[0]))
        off = a2x_i32(args[1])
        cap = a2x_i32(args[2])
        if buf is None or off < 0 or cap <= 0 or off + cap > len(buf):
            return -4
        blob = bytearray()
        for k, v in os.environ.items():
            blob += k.encode("utf-8") + b"=" + v.encode("utf-8") + b"\x00"
            if len(blob) >= cap:
                blob = blob[:cap]
                break
        buf[off : off + len(blob)] = bytes(blob)
        return len(blob)
    return -10

def _sys_clock_op(op_id, args):
    import time
    if op_id == "clock.unix_ms":
        ms = int(time.time() * 1000) & 0xFFFFFFFFFFFFFFFF
        _RT.sys_clock_hi = ms >> 32
        return ms & 0xFFFFFFFF
    if op_id == "clock.mono_ms":
        ms = int(time.monotonic() * 1000) & 0xFFFFFFFFFFFFFFFF
        _RT.sys_clock_hi = ms >> 32
        return ms & 0xFFFFFFFF
    if op_id == "clock.hi":
        return _RT.sys_clock_hi
    if op_id == "clock.sleep_ms":
        n = a2x_i32(args[0])
        if n < 0:
            return -7
        time.sleep(n / 1000.0)
        return 0
    return -10

def _sys_rand_fill(args):
    import secrets
    buf = _RT.pio_bufs.get(a2x_i32(args[0]))
    off = a2x_i32(args[1])
    n = a2x_i32(args[2])
    if buf is None or off < 0 or n < 0 or off + n > len(buf):
        return -4
    if n == 0:
        return 0
    data = secrets.token_bytes(n)
    buf[off:off + n] = data
    return 0

def _win32_quote_arg(arg):
    if arg and not any(c in arg for c in (" ", "\t", "\n", '"')):
        return arg
    out = ['"']
    bs = 0
    for ch in arg:
        if ch == "\\":
            bs += 1
        elif ch == '"':
            out.append("\\" * (bs * 2 + 1))
            out.append('"')
            bs = 0
        else:
            out.append("\\" * bs)
            bs = 0
            out.append(ch)
    out.append("\\" * (bs * 2))
    out.append('"')
    return "".join(out)

def _split_win32_cmdline(cmd):
    n = len(cmd)
    parts = []
    i = 0
    while i < n:
        while i < n and cmd[i] in (" ", "\t"):
            i += 1
        if i >= n:
            break
        cur = []
        in_q = False
        while i < n:
            ch = cmd[i]
            if ch == "\\":
                bs = 0
                while i < n and cmd[i] == "\\":
                    bs += 1
                    i += 1
                if i < n and cmd[i] == '"':
                    cur.append("\\" * (bs // 2))
                    if bs % 2 == 1:
                        cur.append('"')
                        i += 1
                else:
                    cur.append("\\" * bs)
                continue
            if ch == '"':
                if in_q and i + 1 < n and cmd[i + 1] == '"':
                    cur.append('"')
                    i += 2
                else:
                    in_q = not in_q
                    i += 1
                continue
            if not in_q and ch in (" ", "\t"):
                break
            cur.append(ch)
            i += 1
        parts.append("".join(cur))
    return parts

def _sys_proc_op(op_id, args):
    import subprocess
    if op_id in ("process.spawn_w16", "process.spawn_bytes", "process.spawn_in_dir_w16", "process.spawn_in_dir_bytes"):
        cwd = None
        if op_id == "process.spawn_w16":
            cmd = _region_w16_to_path(args[0], args[1], args[2])
        elif op_id == "process.spawn_in_dir_w16":
            cmd = _region_w16_to_path(args[0], args[1], args[2])
            cwd = _region_w16_to_path(args[0], args[3], args[4]) or None
        elif op_id == "process.spawn_in_dir_bytes":
            try:
                cmd = a2x_as_bytes(args[0]).decode("utf-8")
                cwd = a2x_as_bytes(args[1]).decode("utf-8") or None
            except UnicodeDecodeError:
                return -4
        else:
            try:
                cmd = a2x_as_bytes(args[0]).decode("utf-8")
            except UnicodeDecodeError:
                return -4
        if not cmd:
            return -4
        parts = [p for p in cmd.split("\x00") if p] if "\x00" in cmd else _split_win32_cmdline(cmd)
        if not parts:
            return -4
        capture = a2x_i32(args[-1]) & 1
        try:
            if capture:
                p = subprocess.Popen(
                    parts,
                    cwd=cwd,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    stdin=subprocess.DEVNULL,
                )
                _RT.sys_next += 1
                pid = _RT.sys_next
                _RT.sys_procs[pid] = {"p": p, "hi": 0}
                return pid
            p = subprocess.Popen(
                parts,
                cwd=cwd,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                stdin=subprocess.DEVNULL,
            )
        except OSError as e:
            return _sys_io_error(e)
        _RT.sys_next += 1
        pid = _RT.sys_next
        _RT.sys_procs[pid] = {"p": p, "hi": 0}
        return pid
    if op_id == "process.pipe_read":
        pid = a2x_i32(args[0])
        which = a2x_i32(args[1])
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        p = rec["p"]
        stream = p.stdout if which == 1 and p.stdout else (p.stderr if which == 2 and p.stderr else None)
        buf = _RT.pio_bufs.get(a2x_i32(args[2]))
        off = a2x_i32(args[3])
        cap = a2x_i32(args[4])
        if stream is None or buf is None or off < 0 or cap <= 0:
            return -4
        data = stream.read1(cap) if hasattr(stream, "read1") else stream.read(cap)
        if not data:
            return 0
        n = min(len(data), cap)
        buf[off:off + n] = data[:n]
        return n
    if op_id == "process.wait":
        pid = a2x_i32(args[0])
        timeout_ms = a2x_i32(args[1])
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        p = rec["p"]
        try:
            if timeout_ms < 0:
                code = p.wait()
            else:
                code = p.wait(timeout=timeout_ms / 1000.0)
            return code
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
            return -11
    if op_id == "process.release":
        pid = a2x_i32(args[0])
        rec = _RT.sys_procs.pop(pid, None)
        if rec is None:
            return -2
        p = rec["p"]
        if p.poll() is None:
            p.kill()
            p.wait()
        return 0
    if op_id == "process.exit":
        import sys as _sys
        _sys.exit(a2x_i32(args[0]))
    if op_id == "process.run_argv_w16":
        # PLAN-982 (Q-982-2 (a) step 1 / B): standalone marker — no host
        # injected an argv line; the stdlib falls back to sys.argv.
        return -10
    if op_id in ("process.cmdline_w16", "process.cwd_w16"):
        import sys as _sys
        if op_id == "process.cmdline_w16":
            val = " ".join(_win32_quote_arg(a) for a in _sys.argv)
        else:
            val = os.getcwd().replace("\\", "/")
        data = val.encode("utf-16-le")
        buf = _RT.pio_bufs.get(a2x_i32(args[0]))
        cap = a2x_i32(args[1])
        if buf is None:
            return -2
        if len(data) > 2 * cap:
            return -122
        buf[: len(data)] = data
        return len(data) // 2
    if op_id in ("process.cmdline_fill_bytes", "process.cwd_bytes"):
        import sys as _sys
        if op_id == "process.cmdline_fill_bytes":
            val = "\x00".join(_sys.argv)
        else:
            val = os.getcwd()
        data = val.encode("utf-8")
        buf = _RT.pio_bufs.get(a2x_i32(args[0]))
        cap = a2x_i32(args[1])
        if buf is None:
            return -2
        n = min(len(data), cap)
        buf[:n] = data[:n]
        return n
    if op_id == "process.chdir_w16":
        path = _region_w16_to_path(args[0], args[1], args[2])
        if not path:
            return -4
        try:
            os.chdir(path)
            return 0
        except OSError as e:
            return _sys_io_error(e)
    if op_id == "process.chdir_bytes":
        try:
            path = a2x_as_bytes(args[0]).decode("utf-8")
            os.chdir(path)
            return 0
        except (UnicodeDecodeError, OSError) as e:
            if isinstance(e, OSError):
                return _sys_io_error(e)
            return -4
    if op_id in ("process.spawn_piped_w16", "process.spawn_piped_bytes"):
        if op_id == "process.spawn_piped_w16":
            cmd = _region_w16_to_path(args[0], args[1], args[2])
        else:
            try:
                cmd = a2x_as_bytes(args[0]).decode("utf-8")
            except UnicodeDecodeError:
                return -4
        if not cmd:
            return -4
        parts = [p for p in cmd.split("\x00") if p] if "\x00" in cmd else _split_win32_cmdline(cmd)
        if not parts:
            return -4
        try:
            p = subprocess.Popen(
                parts,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
        except OSError as e:
            return _sys_io_error(e)
        _RT.sys_next += 1
        pid = _RT.sys_next
        _RT.sys_procs[pid] = {"p": p, "hi": 0, "stdin_closed": False}
        return pid
    if op_id == "process.pipe_write":
        pid = a2x_i32(args[0])
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        p = rec["p"]
        if rec.get("stdin_closed") or p.stdin is None:
            return -3
        buf = _RT.pio_bufs.get(a2x_i32(args[1]))
        off = a2x_i32(args[2])
        n = a2x_i32(args[3])
        if buf is None or off < 0 or n < 0 or off + n > len(buf):
            return -4
        if n == 0:
            return 0
        try:
            p.stdin.write(bytes(buf[off:off + n]))
            p.stdin.flush()
            return n
        except OSError as e:
            return _sys_io_error(e)
    if op_id == "process.pipe_close":
        pid = a2x_i32(args[0])
        which = a2x_i32(args[1])
        if which != 0:
            return -4
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        p = rec["p"]
        if rec.get("stdin_closed") or p.stdin is None:
            return -3
        rec["stdin_closed"] = True
        try:
            p.stdin.close()
        except OSError:
            pass
        return 0
    if op_id == "process.try_wait":
        pid = a2x_i32(args[0])
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        rc = rec["p"].poll()
        return -12 if rc is None else int(rc)
    if op_id == "process.kill":
        pid = a2x_i32(args[0])
        rec = _RT.sys_procs.get(pid)
        if rec is None:
            return -2
        p = rec["p"]
        if not rec.get("stdin_closed") and p.stdin is not None:
            rec["stdin_closed"] = True
            try:
                p.stdin.close()
            except OSError:
                pass
        if p.poll() is None:
            p.kill()
            p.wait()
        return 0
    if op_id == "signal.install":
        mask = a2x_i32(args[0])
        if mask < 0 or mask > 3:
            return -4
        _RT.sig_mask = mask
        return 0
    if op_id == "signal.poll":
        mask = getattr(_RT, "sig_mask", 0)
        latch = getattr(_RT, "sig_latch", 0)
        _RT.sig_latch = 0
        return latch & mask
    if op_id == "signal.raise_self":
        sig = a2x_i32(args[0])
        if sig not in (1, 2):
            return -4
        _RT.sig_latch = getattr(_RT, "sig_latch", 0) | sig
        return 0
    if op_id == "tty.is_tty":
        import sys as _sys
        sid = a2x_i32(args[0])
        if sid == 0:
            return 1 if _sys.stdin.isatty() else 0
        if sid == 1:
            return 1 if _sys.stdout.isatty() else 0
        if sid == 2:
            return 1 if _sys.stderr.isatty() else 0
        return -4
    if op_id == "tty.size":
        sid = a2x_i32(args[0])
        if sid not in (0, 1, 2):
            return -4
        return 0
    if op_id == "tty.set_raw":
        return -14
    return -10



_SYS_FILE_QUERY = {
    "file.seek", "file.tell", "file.hi", "file.size", "file.mtime_ms",
    "file.flush", "file.close",
}


def _sys_file_io(op_id, args):
    hid = a2x_i32(args[0])
    rec = _RT.sys_files.get(hid)
    if rec is None:
        return -2
    handle = rec["f"]
    buf = _RT.pio_bufs.get(a2x_i32(args[1]))
    off = a2x_i32(args[2])
    n = a2x_i32(args[3])
    if buf is None or off < 0 or n < 0 or off + n > len(buf):
        return -4
    if n == 0:
        return 0
    fail = _xfer_charge(0 if op_id == "file.read_some" else 1, n)
    if fail is not None:
        return fail
    try:
        if op_id == "file.read_some":
            data = handle.read(n)
            buf[off:off + len(data)] = data
            _RT.pio_last_error = 0
            return len(data)
        data = bytes(buf[off:off + n])
        written = handle.write(data)
        _RT.pio_last_error = 0
        return written
    except OSError as e:
        return _sys_io_error(e)


def _sys_file_query(op_id, args):
    hid = a2x_i32(args[0])
    rec = _RT.sys_files.get(hid)
    if rec is None:
        return -2
    handle = rec["f"]
    try:
        if op_id == "file.seek":
            origin = a2x_i32(args[1])
            lo = a2x_i32(args[2])
            hi = a2x_i32(args[3])
            pos = ((hi & 0xFFFFFFFF) << 32) | (lo & 0xFFFFFFFF)
            if origin == 1 and pos >= (1 << 63):
                pos = pos - (1 << 64)
            whence = {0: 0, 1: 1, 2: 2}[origin]
            newpos = handle.seek(pos, whence)
            rec["hi"] = (newpos >> 32) & 0xFFFFFFFF
            return newpos & 0xFFFFFFFF
        if op_id == "file.tell":
            pos = handle.tell()
            rec["hi"] = (pos >> 32) & 0xFFFFFFFF
            return pos & 0xFFFFFFFF
        if op_id == "file.hi":
            return rec["hi"]
        if op_id == "file.size":
            pos = handle.tell()
            sz = handle.seek(0, 2)
            handle.seek(pos)
            rec["hi"] = (sz >> 32) & 0xFFFFFFFF
            return sz & 0xFFFFFFFF
        if op_id == "file.mtime_ms":
            import os
            st = os.fstat(handle.fileno())
            rec["hi"] = 0
            return int(st.st_mtime * 1000) & 0x7FFFFFFF
        if op_id == "file.flush":
            handle.flush()
            _RT.pio_last_error = 0
            return 0
        if op_id == "file.close":
            handle.close()
            _RT.sys_files.pop(hid, None)
            _RT.pio_last_error = 0
            return 0
    except OSError as e:
        return _sys_io_error(e)
    return -10
"#;

#[cfg(test)]
mod plan1129_tests {
    /// Which section each PLAN-1129 helper lives in decides the identity
    /// axis its changes turn over, so neither may drift into the other:
    ///
    /// * `a2x_f32_round` is in the runtime BODY. Its SHA-256 is what every
    ///   generated fragment binds as its runtime dependency
    ///   (`a2x-py-runtime/1@<digest>`), so a cached fragment produced against
    ///   an older body is refused by the newer runtime.
    /// * `a2x_py_text` is one of the object helpers, appended to the runtime
    ///   of a `use.py` module only (a plain module keeps the body's bytes and
    ///   identity). The engineering build identity hashes them as their own
    ///   axis, `python-object-runtime` (`py_project_1107`).
    #[test]
    fn each_float_helper_sits_in_the_section_whose_hash_binds_its_identity() {
        let (body, helpers) = (super::RUNTIME_BODY, super::PY_OBJECT_HELPERS);
        assert!(
            body.contains(
                "
def a2x_f32_round("
            ) && !helpers.contains("a2x_f32_round"),
            "the f32 rounding helper belongs to the runtime body alone"
        );
        assert!(
            helpers.contains(
                "
def a2x_py_text("
            ) && !body.contains("def a2x_py_text"),
            "the text boundary helper belongs to the object helpers alone"
        );
        let plain = super::python_runtime_source(&[]);
        assert!(
            plain.contains(&format!(
                "A2X_PY_RUNTIME_BODY_SHA256 = {:?}
",
                super::runtime_body_sha256()
            )),
            "the emitted runtime declares the body digest the fragment depends on"
        );
        assert!(plain.contains("def a2x_f32_round("));
        assert!(
            !plain.contains("def a2x_py_text("),
            "a module without use.py never carries the object helpers"
        );
        let with_py = plain + super::py_object_helpers_source();
        assert!(with_py.contains("def a2x_py_text("));
    }
}
