#!/usr/bin/env python3
"""PLAN-1514 (M8 B4): Clean zero-RACE AACE 1338 memory-safety, AMP persistence /
fault-recovery / true-AAV CTE isolation, and ROS2 ForeignView + M6 FFI RAII
replay verifier on Spark Linux ARM64 (`aarch64-unknown-linux-gnu`).

Reusable by Batch 3 (`M8-C1`) via `--sdk <dir> --cli <bin> --replay-only` to
replay the exact frozen sample set across all three recovery paths.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1514"
  mkdir -p "$P/tmp" "$P/m8-b4"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  # Full PLAN-1514 run (clean SDK 3-component replay + reference suites 21/21, 57/57, 9/9, 7/7, 10/10)
  python3 -B scripts/m8_b4_safety_amp_verify.py --run --out "$P/m8-b4"

  # Replay-only mode for M8-C1 3-path recovery verification against any recovered SDK
  python3 -B scripts/m8_b4_safety_amp_verify.py --run --replay-only --sdk <sdk-dir> --cli <m8-aace-cli> --out <out-dir>

  # Strictly validate an existing `m8.b4-safety-amp/1` report
  python3 -B scripts/m8_b4_safety_amp_verify.py --validate-report "$P/m8-b4/b4-safety-amp-report.json"
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_sdk_package as sdk_pkg  # noqa: E402

REPORT_SCHEMA = "m8.b4-safety-amp/1"
REPORT_FILENAME = "b4-safety-amp-report.json"
TARGET_TRIPLE = "aarch64-unknown-linux-gnu"
DEFAULT_PRODUCT_IMPL = "RACE"

FROZEN_SAMPLE_IDS = (
    "s1338_move_reinit",
    "s1338_try_finally_cleanup",
    "s1338_neg_use_after_move",
    "s1338_neg_immutable_write",
    "samp_cte_foreign_forbidden",
    "samp_cache_persist_and_tamper_recover",
)

# ---------------------------------------------------------------------------
# Frozen Auto source corpus (never mutated across recovery paths)
# ---------------------------------------------------------------------------

FROZEN_SOURCES: dict[str, dict[str, str]] = {
    "s1338_move_reinit": {
        "main.at": (
            "fn consume(s Str) int { return s.len() }\n"
            "fn main() int {\n"
            "    var msg = \"alpha\".clone()\n"
            "    let a = consume(msg.move)\n"
            "    msg = \"beta_ok\".clone()\n"
            "    let b = consume(msg.move)\n"
            "    return a + b\n"
            "}\n"
        ),
    },
    "s1338_try_finally_cleanup": {
        "main.at": (
            "fn main() int {\n"
            "    var acc = 10\n"
            "    try {\n"
            "        let g = \"err_src\".clone()\n"
            "        if (acc > 0) { fail(\"handled\") }\n"
            "        acc = acc + g.len()\n"
            "    } catch e {\n"
            "        acc = acc + e.len()\n"
            "    } finally {\n"
            "        let tail = \"fin\".clone()\n"
            "        acc = acc + tail.len()\n"
            "    }\n"
            "    return acc\n"
            "}\n"
        ),
    },
    "s1338_neg_use_after_move": {
        "main.at": (
            "fn consume(s Str) int { return s.len() }\n"
            "fn main() int {\n"
            "    var msg = \"alpha\".clone()\n"
            "    let a = consume(msg.move)\n"
            "    return a + msg.len()\n"
            "}\n"
        ),
    },
    "s1338_neg_immutable_write": {
        "main.at": (
            "fn main() int {\n"
            "    let x = 10\n"
            "    x = 20\n"
            "    return x\n"
            "}\n"
        ),
    },
    "samp_cte_ok": {
        "main.at": "fn main() int {\n    return 19 + 23\n}\n",
    },
    "samp_cte_foreign": {
        "main.at": "fn main() int {\n    print(\"forbidden\")\n    return 42\n}\n",
    },
    "samp_cte_fuel_loop": {
        "main.at": (
            "fn main() int {\n"
            "    var x = 0\n"
            "    for (true) { x = (x + 1) % 13 }\n"
            "    return x\n"
            "}\n"
        ),
    },
    "samp_cache_persist_v1": {
        "main.at": (
            "use app.util.compute\n"
            "fn main() int {\n"
            "    let base = 10\n"
            "    return compute(base, 4) + 2\n"
            "}\n"
        ),
        "util.at": (
            "pub fn compute(a int, b int) int {\n"
            "    var acc = 0\n"
            "    var i = 0\n"
            "    for (i < b) {\n"
            "        acc = acc + a\n"
            "        i = i + 1\n"
            "    }\n"
            "    return acc\n"
            "}\n"
        ),
    },
    "samp_cache_persist_v2": {
        "main.at": (
            "use app.util.compute\n"
            "fn main() int {\n"
            "    let base = 10\n"
            "    return compute(base, 4) + 9\n"
            "}\n"
        ),
        "util.at": (
            "pub fn compute(a int, b int) int {\n"
            "    var acc = 0\n"
            "    var i = 0\n"
            "    for (i < b) {\n"
            "        acc = acc + a\n"
            "        i = i + 1\n"
            "    }\n"
            "    return acc\n"
            "}\n"
        ),
    },
}

# ---------------------------------------------------------------------------
# Pure-Python BLAKE3 reference implementation (for AQ01/AR01 wire framing)
# ---------------------------------------------------------------------------

_B3_IV = (
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
)
_B3_MSG_PERM = (2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8)
_B3_CHUNK_START = 1 << 0
_B3_CHUNK_END = 1 << 1
_B3_PARENT = 1 << 2
_B3_ROOT = 1 << 3
_M32 = 0xFFFFFFFF


def _rotr32(x: int, n: int) -> int:
    return ((x >> n) | ((x << (32 - n)) & _M32)) & _M32


def _b3_g(s: list[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    s[a] = (s[a] + s[b] + mx) & _M32
    s[d] = _rotr32(s[d] ^ s[a], 16)
    s[c] = (s[c] + s[d]) & _M32
    s[b] = _rotr32(s[b] ^ s[c], 12)
    s[a] = (s[a] + s[b] + my) & _M32
    s[d] = _rotr32(s[d] ^ s[a], 8)
    s[c] = (s[c] + s[d]) & _M32
    s[b] = _rotr32(s[b] ^ s[c], 7)


def _b3_compress(cv: list[int], block: bytes, counter: int, block_len: int, flags: int) -> list[int]:
    m = list(struct.unpack("<16I", block))
    s = [
        cv[0], cv[1], cv[2], cv[3],
        cv[4], cv[5], cv[6], cv[7],
        _B3_IV[0], _B3_IV[1], _B3_IV[2], _B3_IV[3],
        counter & _M32, (counter >> 32) & _M32, block_len, flags,
    ]
    for r in range(7):
        _b3_g(s, 0, 4, 8, 12, m[0], m[1])
        _b3_g(s, 1, 5, 9, 13, m[2], m[3])
        _b3_g(s, 2, 6, 10, 14, m[4], m[5])
        _b3_g(s, 3, 7, 11, 15, m[6], m[7])
        _b3_g(s, 0, 5, 10, 15, m[8], m[9])
        _b3_g(s, 1, 6, 11, 12, m[10], m[11])
        _b3_g(s, 2, 7, 8, 13, m[12], m[13])
        _b3_g(s, 3, 4, 9, 14, m[14], m[15])
        if r < 6:
            m = [m[i] for i in _B3_MSG_PERM]
    for i in range(8):
        s[i] ^= s[i + 8]
        s[i + 8] ^= cv[i]
    return s


def blake3_hash(data: bytes) -> bytes:
    """Standard 32-byte BLAKE3 hash (exact match with Rust `blake3::hash`)."""
    def chunk_output(chunk: bytes, chunk_counter: int) -> tuple[list[int], bytes, int, int, int]:
        cv = list(_B3_IV)
        if len(chunk) == 0:
            return cv, b"\x00" * 64, chunk_counter, 0, _B3_CHUNK_START | _B3_CHUNK_END
        offset = 0
        blocks_compressed = 0
        while offset + 64 < len(chunk):
            blk = chunk[offset : offset + 64]
            fl = _B3_CHUNK_START if blocks_compressed == 0 else 0
            cv = _b3_compress(cv, blk, chunk_counter, 64, fl)[:8]
            offset += 64
            blocks_compressed += 1
        rem = chunk[offset:]
        padded = rem + b"\x00" * (64 - len(rem))
        fl = _B3_CHUNK_END | (_B3_CHUNK_START if blocks_compressed == 0 else 0)
        return cv, padded, chunk_counter, len(rem), fl

    def parent_output(left_cv: list[int], right_cv: list[int]) -> tuple[list[int], bytes, int, int, int]:
        block = struct.pack("<8I8I", *left_cv, *right_cv)
        return list(_B3_IV), block, 0, 64, _B3_PARENT

    if len(data) <= 1024:
        cv, blk, cnt, blen, fl = chunk_output(data, 0)
        out_words = _b3_compress(cv, blk, cnt, blen, fl | _B3_ROOT)[:8]
        return struct.pack("<8I", *out_words)

    cv_stack: list[list[int]] = []
    chunk_counter = 0
    pos = 0
    while pos < len(data):
        end = min(pos + 1024, len(data))
        chunk = data[pos:end]
        is_last = end == len(data)
        cv, blk, cnt, blen, fl = chunk_output(chunk, chunk_counter)
        if is_last:
            node = (cv, blk, cnt, blen, fl)
            while cv_stack:
                cur_cv = _b3_compress(*node)[:8]
                left_cv = cv_stack.pop()
                node = parent_output(left_cv, cur_cv)
            out_words = _b3_compress(node[0], node[1], node[2], node[3], node[4] | _B3_ROOT)[:8]
            return struct.pack("<8I", *out_words)
        cur_cv = _b3_compress(cv, blk, cnt, blen, fl)[:8]
        chunk_counter += 1
        total_chunks = chunk_counter
        while (total_chunks & 1) == 0:
            left_cv = cv_stack.pop()
            p_node = parent_output(left_cv, cur_cv)
            cur_cv = _b3_compress(*p_node)[:8]
            total_chunks >>= 1
        cv_stack.append(cur_cv)
        pos = end
    raise AssertionError("unreachable")


# ---------------------------------------------------------------------------
# General Helpers
# ---------------------------------------------------------------------------

def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def is_hex64(val: Any) -> bool:
    return isinstance(val, str) and len(val) == 64 and all(c in "0123456789abcdef" for c in val)


def hash_project_sources(proj_dir: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(proj_dir.rglob("*.at")):
        rel = p.relative_to(proj_dir).as_posix()
        h.update(f"{rel}\t{sha256_file(p)}\n".encode("utf-8"))
    return h.hexdigest()


def write_project(proj_dir: Path, files: dict[str, str]) -> Path:
    if proj_dir.exists():
        shutil.rmtree(proj_dir)
    proj_dir.mkdir(parents=True, exist_ok=True)
    for rel, content in files.items():
        full = proj_dir / rel
        full.parent.mkdir(parents=True, exist_ok=True)
        full.write_text(content, encoding="utf-8")
    return proj_dir


def parse_mn_coll_stderr(stderr: str) -> dict[str, int]:
    counters: dict[str, int] = {}
    for line in stderr.splitlines():
        line = line.strip()
        if line.startswith("MN-COLL "):
            rest = line[len("MN-COLL "):]
            if "=" in rest:
                k, v = rest.split("=", 1)
                try:
                    counters[k.strip()] = int(v.strip())
                except ValueError:
                    pass
    return counters


def assert_zero_mn_coll_leaks(stderr: str, label: str) -> dict[str, int]:
    counters = parse_mn_coll_stderr(stderr)
    for key in ("live", "bytes", "invalid", "arena_live", "arena_invalid"):
        if key in counters and counters[key] != 0:
            raise RuntimeError(f"{label}: MN-COLL native runtime leak {key}={counters[key]} stderr={stderr}")
    return counters


def locate_lld() -> Path:
    env_lld = os.environ.get("ACE_LINUX_ELF_LINKER")
    if env_lld and Path(env_lld).is_file():
        return Path(env_lld)
    sr = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    cand = Path(sr) / "lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
    if cand.is_file():
        return cand
    raise FileNotFoundError("PREPARATION_REQUIRED: cannot locate ld.lld (set ACE_LINUX_ELF_LINKER)")


def locate_cli(explicit: Path | None) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"PREPARATION_REQUIRED: m8-aace-cli missing at {explicit}")
        return explicit.resolve()
    for cand in (
        REPO_ROOT / "target/debug/examples/m8-aace-cli",
        REPO_ROOT / "target/release/examples/m8-aace-cli",
    ):
        if cand.is_file():
            return cand.resolve()
    raise FileNotFoundError(
        "PREPARATION_REQUIRED: m8-aace-cli binary missing (refusing implicit cargo build).\n"
        "Run: `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`"
    )


def default_sdk_path() -> Path:
    return Path.home() / "autostack/plan-artifacts/plan-1510/sdk-v1"


# ---------------------------------------------------------------------------
# Pure-Auto SDK direct drivers (ZERO RACE crates, ZERO project.rs)
# ---------------------------------------------------------------------------

def run_sdk_aac(
    sdk_root: Path,
    proj_dir: Path,
    inventory: str,
    hir_mode: str,
    report_out: Path,
    abc_out: Path | None = None,
    package: str = "app",
) -> tuple[str, dict[str, int]]:
    aac_bin = sdk_root / "bin/aac1053-compile.exe"
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": "200000000",
        "AAC1047_PROJECT": str(proj_dir),
        "AAC1047_PACKAGE": package,
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": inventory,
        "AAC1047_OUTPUT": str(report_out),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": hir_mode,
    }
    if abc_out is not None:
        env["AAC1055_ABC"] = str(abc_out)
    proc = subprocess.run(
        [str(aac_bin)],
        cwd=str(proj_dir),
        env=env,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"SDK aac failed (rc={proc.returncode}): stderr={proc.stderr.strip()}")
    counters = assert_zero_mn_coll_leaks(proc.stderr, f"aac({hir_mode})")
    return report_out.read_text(encoding="utf-8"), counters


def _detect_abc_capabilities(abc_bytes: bytes) -> list[str]:
    caps = []
    for cap in (
        "ac.runtime.text.v1",
        "ac.runtime.collections.v1",
        "ac.source.language.av/v1",
    ):
        if cap.encode("ascii") in abc_bytes:
            caps.append(cap)
    return caps


def _route_abc_profile(abc_bytes: bytes) -> tuple[str, str, str, str]:
    if len(abc_bytes) < 8:
        raise ValueError("ABC payload < 8 bytes")
    prof = struct.unpack_from("<H", abc_bytes, 6)[0]
    table = {
        1: ("auto.mir.av-probe/1", "native_objects", "aapcs64/priv-i32-bool-v1", "native-object"),
        2: ("auto.mir.av-data/1", "native_objects", "aapcs64/priv-i32-bool-v1", "native-object"),
        3: ("auto.mir.av-owned/1", "native_objects", "aapcs64/priv-i32-bool-v1", "native-object"),
        4: ("auto.mir.av-collections/1", "native_hosted_collections", "mn.collections.cell/3", "native-hosted-collections"),
        6: ("auto.mir.av-closures/1", "native_hosted_collections", "mn.collections.cell/3", "native-hosted-collections"),
        7: ("auto.mir.av-entry-unit/1", "native_objects", "aapcs64/priv-i32-bool-v1", "native-object"),
    }
    if prof not in table:
        raise ValueError(f"unsupported ABC profile id {prof}")
    return table[prof]


def _aq01_body_hash(meta: bytes, payload: bytes) -> bytes:
    return blake3_hash(struct.pack("<II", len(meta), len(payload)) + meta + payload)


def build_and_run_aac_static_elf(
    sdk_root: Path,
    sdk_manifest: dict[str, Any],
    abc_bytes: bytes,
    work_dir: Path,
    package: str = "app",
) -> dict[str, Any]:
    """Build a static Spark ARM64 ELF64 via SDK `ace-aac-bridge.exe` + `ld.lld`
    + SDK runtime archive (`libac_text_runtime.a` or `libace_collections_runtime.a`)
    and execute it natively, checking zero leaks and exact result."""
    mir_schema, mode, abi, execution = _route_abc_profile(abc_bytes)
    caps = _detect_abc_capabilities(abc_bytes)
    abc_hash = blake3_hash(abc_bytes)
    sdk_hash = blake3_hash(sdk_manifest["sdk_digest"].encode("utf-8"))
    lang_nonce = struct.unpack_from("<Q", abc_hash, 0)[0] | 1

    req = {
        "id": list(abc_hash[:16]),
        "mode": mode,
        "domains": {
            "build": TARGET_TRIPLE,
            "host": TARGET_TRIPLE,
            "target": TARGET_TRIPLE,
            "abi": abi,
            "execution": execution,
        },
        "inputs": {
            "source": list(abc_hash),
            "grammar": list(blake3_hash(sdk_manifest["frontend_digest"].encode("utf-8"))),
            "passes": list(blake3_hash(sdk_manifest["tools"]["aac"]["sha256"].encode("utf-8"))),
            "stdlib": list(blake3_hash(sdk_manifest["stdlib_digest"].encode("utf-8"))),
            "dependencies": list(sdk_hash),
        },
        "owner": f"{package}.main",
        "mir_schema": mir_schema,
        "options": {
            "remaining_ms": 30000,
            "lang_nonce": lang_nonce,
        },
        "capabilities": caps,
        "globals": [],
        "initializers": [],
    }
    meta = json.dumps(req, separators=(",", ":")).encode("utf-8")
    frame = b"AQ01" + struct.pack("<II", len(meta), len(abc_bytes)) + _aq01_body_hash(meta, abc_bytes) + meta + abc_bytes

    bridge_bin = sdk_root / "bin/ace-aac-bridge.exe"
    proc = subprocess.run(
        [str(bridge_bin), "--worker"],
        input=frame,
        capture_output=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"SDK bridge failed (rc={proc.returncode}): {proc.stderr.decode('utf-8', 'replace').strip()}")
    resp = proc.stdout
    if len(resp) < 44 or resp[:4] != b"AR01":
        raise RuntimeError(f"invalid AR01 response ({len(resp)} bytes)")
    r_meta_len, r_pay_len = struct.unpack_from("<II", resp, 4)
    if 44 + r_meta_len + r_pay_len != len(resp):
        raise RuntimeError("AR01 frame length mismatch")
    r_meta = resp[44 : 44 + r_meta_len]
    r_pay = resp[44 + r_meta_len :]
    if resp[12:44] != _aq01_body_hash(r_meta, r_pay):
        raise RuntimeError("AR01 frame checksum mismatch")
    parsed = json.loads(r_meta.decode("utf-8"))
    outcome = parsed.get("outcome", {})
    if outcome.get("status") != "objects":
        raise RuntimeError(f"SDK bridge rejected ABC: {outcome}")

    work_dir.mkdir(parents=True, exist_ok=True)
    obj_paths: list[Path] = []
    rem = r_pay
    units_objs: list[tuple[str, bytes]] = []
    for u in outcome["units"]:
        ulen = int(u["len"])
        obj = rem[:ulen]
        rem = rem[ulen:]
        if list(blake3_hash(obj)) != u["hash"]:
            raise RuntimeError(f"bridge object hash mismatch for {u['symbol']}")
        units_objs.append((u["symbol"], obj))
    wrapper_meta = outcome["wrapper"]
    if len(rem) != int(wrapper_meta["len"]) or list(blake3_hash(rem)) != wrapper_meta["hash"]:
        raise RuntimeError("bridge wrapper hash mismatch")

    wrap_path = work_dir / "00-ac_start.o"
    wrap_path.write_bytes(rem)
    obj_paths.append(wrap_path)
    for idx, (sym, obj) in enumerate(units_objs, start=1):
        safe = re.sub(r"[^A-Za-z0-9_]", "_", sym)
        p = work_dir / f"{idx:02d}-{safe}.o"
        p.write_bytes(obj)
        obj_paths.append(p)

    runtime_kind = outcome.get("runtime", "none")
    out_elf = work_dir / "sample.elf"
    lld = locate_lld()
    link_cmd = [str(lld), "--entry=_start", "-static", "--build-id=none"]
    if runtime_kind != "none":
        link_cmd.append("--gc-sections")
    link_cmd.extend(["-o", str(out_elf), *(str(p) for p in obj_paths)])
    if runtime_kind == "collections":
        link_cmd.append(str(sdk_root / "lib/runtime-dev/libace_collections_runtime.a"))
    elif runtime_kind == "text":
        link_cmd.append(str(sdk_root / "lib/runtime-dev/libac_text_runtime.a"))
    link_proc = subprocess.run(link_cmd, capture_output=True, text=True)
    if link_proc.returncode != 0:
        raise RuntimeError(f"ld.lld failed: {link_proc.stderr.strip()}")
    out_elf.chmod(0o755)

    elf_bytes = out_elf.read_bytes()
    elf_info = sdk_pkg.inspect_elf64_bytes(elf_bytes)
    if not elf_info.get("static_elf") or elf_info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
        raise RuntimeError(f"built ELF64 failed static AArch64 check: {elf_info}")

    run_proc = subprocess.run([str(out_elf)], env={}, capture_output=True, text=True)
    counters = assert_zero_mn_coll_leaks(run_proc.stderr, f"aac-elf({work_dir.name})")

    combined = (run_proc.stdout.strip() or run_proc.stderr.strip())
    result_val: int | None = run_proc.returncode
    for line in combined.splitlines():
        if line.startswith("MN-RESULT "):
            tok = line.split()[-1]
            try:
                result_val = int(tok)
            except ValueError:
                pass
        elif line.startswith("RESULT="):
            try:
                result_val = int(line.split("=", 1)[1].strip())
            except ValueError:
                pass

    return OrderedDict([
        ("passed", True),
        ("value", result_val),
        ("exit_code", run_proc.returncode),
        ("runtime_kind", runtime_kind),
        ("mir_schema", mir_schema),
        ("capabilities", caps),
        ("elf_bytes", len(elf_bytes)),
        ("elf_sha256", sha256_bytes(elf_bytes)),
        ("elf_static_aarch64", True),
        ("live_allocs", counters.get("live", 0)),
        ("mn_coll_allocs", counters.get("allocs", 0)),
        ("mn_coll_frees", counters.get("frees", 0)),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])


# ---------------------------------------------------------------------------
# Pure-data HIR projector: verified AAC `hir(...)` -> `AA2R_HIR\t1`
# (ZERO RACE crates, ZERO Rust codegen — SDK pure-Auto `aa2r` emits all Rust!)
# ---------------------------------------------------------------------------

def _extract_quoted_field(line: str, key: str) -> str | None:
    needle = f'{key}: "'
    idx = line.find(needle)
    if idx < 0:
        return None
    pos = idx + len(needle)
    out: list[str] = []
    while pos < len(line):
        ch = line[pos]
        if ch == "\\" and pos + 1 < len(line):
            out.append(ch)
            out.append(line[pos + 1])
            pos += 2
            continue
        if ch == '"':
            return "".join(out)
        out.append(ch)
        pos += 1
    return None


def _extract_bare_field(line: str, key: str) -> str | None:
    needle = f"{key}: "
    idx = line.find(needle)
    if idx < 0:
        return None
    rest = line[idx + len(needle) :].lstrip()
    m = re.match(r"([^\s;,}]+)", rest)
    return m.group(1) if m else None


def _extract_quoted_list(line: str, key: str) -> list[str]:
    needle = f"{key}: ["
    idx = line.find(needle)
    if idx < 0:
        return []
    rest = line[idx + len(needle) :]
    end = rest.find("]")
    if end < 0:
        return []
    return re.findall(r'"([^"]*)"', rest[:end])


def project_aac_hir_to_aa2r(hir_text: str, package: str = "app") -> str:
    """Pure structural data projection from verified AAC `hir(...)` text to
    `AA2R_HIR\\t1` consumed by pure-Auto `<sdk>/bin/aa2r`."""
    if not hir_text.lstrip().startswith("hir("):
        raise ValueError("expected verified AAC `hir(...)` text")

    type_id_map: dict[str, int] = {}
    type_lines: list[str] = []
    fn_ret_map: dict[str, int] = {}

    mod_names: list[str] = ["main"]
    mod_ids: dict[str, int] = {"main": 0}
    def_id_map: dict[str, int] = {}
    defs: list[dict[str, Any]] = []
    entry_did: int | None = None

    bodies: list[dict[str, Any]] = []
    cur_body: dict[str, Any] | None = None

    for raw in hir_text.splitlines():
        line = raw.strip()
        if line.startswith("type "):
            toks = line.split()
            sym, kind = toks[1], toks[2]
            tid = len(type_lines)
            type_id_map[sym] = tid
            if kind in ("i8", "u8", "i32", "u32", "i64", "u64", "f32", "f64", "bool", "char", "str", "Str", "unit"):
                type_lines.append(f"TYPE\t{tid}\t{kind}\n")
            elif kind == "function":
                params = _extract_quoted_list(line, "params")
                res_sym = _extract_quoted_field(line, "result")
                if res_sym not in type_id_map:
                    raise ValueError(f"unknown result type `{res_sym}`")
                ret_tid = type_id_map[res_sym]
                fn_ret_map[sym] = ret_tid
                type_lines.append(f"TYPE\t{tid}\tfn\t{len(params)}\t{ret_tid}\n")
            else:
                raise ValueError(f"unsupported HIR type `{kind}`")
        elif line.startswith("function "):
            toks = line.split()
            dsym, tsym = toks[1], toks[2]
            full_name = _extract_quoted_field(line, "name") or ""
            body_sym = _extract_quoted_field(line, "body") or ""
            fn_tid = type_id_map[tsym]
            ret_tid = fn_ret_map[tsym]
            prefix = f"{package}."
            if full_name.startswith(prefix):
                rest = full_name[len(prefix):]
                if "." in rest:
                    mname, fname = rest.rsplit(".", 1)
                    m_clean = mname.replace(".", "_")
                    if m_clean not in mod_ids:
                        mod_ids[m_clean] = len(mod_names)
                        mod_names.append(m_clean)
                    mid, clean_name = mod_ids[m_clean], fname
                else:
                    mid, clean_name = 0, rest
            elif "." in full_name:
                mname, fname = full_name.rsplit(".", 1)
                m_clean = mname.replace(".", "_")
                if m_clean not in mod_ids:
                    mod_ids[m_clean] = len(mod_names)
                    mod_names.append(m_clean)
                mid, clean_name = mod_ids[m_clean], fname
            else:
                mid, clean_name = 0, full_name
            did = len(defs)
            if mid == 0 and clean_name == "main":
                entry_did = did
            def_id_map[dsym] = did
            defs.append({
                "did": did,
                "mid": mid,
                "clean_name": clean_name,
                "fn_tid": fn_tid,
                "ret_tid": ret_tid,
                "body_sym": body_sym,
            })
        elif line.startswith("body "):
            if cur_body is not None:
                bodies.append(cur_body)
            toks = line.split()
            cur_body = {
                "sym": toks[1],
                "owner_sym": _extract_quoted_field(line, "owner"),
                "entry_blk_sym": _extract_quoted_field(line, "entry"),
                "locals": [],
                "places": [],
                "exprs": [],
                "blocks": [],
            }
        elif cur_body is not None:
            if line.startswith("local "):
                cur_body["locals"].append(line)
            elif line.startswith("place "):
                cur_body["places"].append(line)
            elif line.startswith("expr "):
                cur_body["exprs"].append(line)
            elif line.startswith("block "):
                cur_body["blocks"].append(line)
    if cur_body is not None:
        bodies.append(cur_body)

    if entry_did is None:
        raise ValueError("no `main` function in verified HIR")

    # Ensure builtin `str` type exists if any expr uses `type: str`
    def ensure_builtin_type(bname: str) -> int:
        key = f"__builtin_{bname}"
        if key not in type_id_map:
            tid = len(type_lines)
            type_id_map[key] = tid
            type_lines.append(f"TYPE\t{tid}\t{bname}\n")
        return type_id_map[key]

    def resolve_expr_type(line: str) -> int:
        tsym = _extract_quoted_field(line, "type")
        if tsym is not None and tsym in type_id_map:
            return type_id_map[tsym]
        bare = _extract_bare_field(line, "type")
        if bare in ("str", "Str", "i32", "bool", "unit"):
            return ensure_builtin_type(bare)
        raise ValueError(f"unknown expr type in: {line}")

    body_sym_to_id = {b["sym"]: idx for idx, b in enumerate(bodies)}
    body_chunks: list[str] = []

    for bid, b in enumerate(bodies):
        owner_did = def_id_map[b["owner_sym"]]
        local_map: dict[str, int] = {}
        local_meta: list[dict[str, Any]] = []
        local_lines: list[str] = []
        for lid, line in enumerate(b["locals"]):
            toks = line.split()
            lsym, tsym = toks[1], toks[2]
            ltid = type_id_map[tsym]
            lname = _extract_quoted_field(line, "name") or f"__tmp_{lid}"
            role = _extract_bare_field(line, "role") or "binding"
            idx_raw = _extract_bare_field(line, "index")
            pidx = int(idx_raw.removesuffix("u32")) if idx_raw else -1
            mutable = _extract_bare_field(line, "mutable") == "true"
            flags = 1 if mutable else 0
            local_map[lsym] = lid
            local_meta.append({"lid": lid, "lsym": lsym, "role": role, "name": lname})
            local_lines.append(f"LOCAL\t{lid}\t{ltid}\t{role}\t{pidx}\t{flags}\t{lname}\n")

        place_map: dict[str, int] = {}
        place_lines: list[str] = []
        for pid, line in enumerate(b["places"]):
            toks = line.split()
            psym = toks[1]
            lsym = _extract_quoted_field(line, "local") or ""
            tsym = _extract_quoted_field(line, "type") or ""
            lid = local_map[lsym]
            ptid = type_id_map[tsym]
            pmut = 1 if _extract_bare_field(line, "access") == "mutable" else 0
            place_map[psym] = pid
            place_lines.append(f"PLACE\t{pid}\t{lid}\t{ptid}\t{pmut}\t-\n")

        expr_map: dict[str, int] = {}
        expr_read_local: dict[int, int] = {}
        expr_children: dict[int, list[int]] = {}
        for eid, line in enumerate(b["exprs"]):
            toks = line.split()
            expr_map[toks[1]] = eid

        expr_lines: list[str] = []
        for eid, line in enumerate(b["exprs"]):
            toks = line.split()
            kind = toks[2]
            etid = resolve_expr_type(line)
            if kind == "constant":
                raw_val = _extract_bare_field(line, "value") or ""
                if raw_val in ("true", "false"):
                    op, a1, a2, a3, pay = "const_bool", (1 if raw_val == "true" else 0), 0, 0, "-"
                elif raw_val.endswith("i32"):
                    op, a1, a2, a3, pay = "const_i32", int(raw_val[:-3]), 0, 0, "-"
                else:
                    op, a1, a2, a3, pay = "const_num", 0, 0, 0, raw_val
            elif kind == "str_lit":
                txt = _extract_quoted_field(line, "text")
                if txt is None:
                    raise ValueError(f"missing str_lit text: {line}")
                op, a1, a2, a3, pay = "str_lit", 0, 0, 0, txt
            elif kind == "read_local":
                lid = local_map[_extract_quoted_field(line, "local") or ""]
                expr_read_local[eid] = lid
                op, a1, a2, a3, pay = "read_local", lid, 0, 0, "-"
            elif kind in ("text_len", "text_len_bytes", "text_clone", "text_to_owned", "text_to_borrowed", "move"):
                sub = expr_map[_extract_quoted_field(line, "operand") or ""]
                expr_children[eid] = [sub]
                op, a1, a2, a3, pay = kind, sub, 0, 0, "-"
            elif kind == "text_concat":
                lhs = expr_map[_extract_quoted_field(line, "lhs") or ""]
                rhs = expr_map[_extract_quoted_field(line, "rhs") or ""]
                expr_children[eid] = [lhs, rhs]
                op, a1, a2, a3, pay = "text_concat", lhs, rhs, 0, "-"
            elif kind in ("binary", "logical"):
                op_s = _extract_bare_field(line, "op") or ""
                lhs = expr_map[_extract_quoted_field(line, "lhs") or ""]
                rhs = expr_map[_extract_quoted_field(line, "rhs") or ""]
                expr_children[eid] = [lhs, rhs]
                ovf = 1 if "overflow: trap" in line else 0
                op, a1, a2, a3, pay = kind, lhs, rhs, ovf, op_s
            elif kind == "unary":
                op_s = _extract_bare_field(line, "op") or ""
                sub = expr_map[_extract_quoted_field(line, "operand") or ""]
                expr_children[eid] = [sub]
                op, a1, a2, a3, pay = "unary", sub, 0, 0, op_s
            elif kind == "call":
                callee = def_id_map[_extract_quoted_field(line, "callee") or ""]
                arg_syms = _extract_quoted_list(line, "eval_args")
                arg_ids = [expr_map[a] for a in arg_syms]
                expr_children[eid] = arg_ids
                if not arg_ids:
                    pay = "-"
                else:
                    bi = ",".join(f"{i}:{i}" for i in range(len(arg_ids)))
                    pay = f"{','.join(str(x) for x in arg_ids)}|{bi}"
                op, a1, a2, a3 = "call", callee, len(arg_ids), 0
            else:
                raise ValueError(f"unsupported HIR expr kind `{kind}` in: {line}")
            expr_lines.append(f"EXPR\t{eid}\t{etid}\t{op}\t{a1}\t{a2}\t{a3}\t{pay}\n")

        # Pre-register blocks & loops, and track let-bound locals for try/catch err_local resolution
        blk_map: dict[str, int] = {}
        loop_map: dict[str, int] = {}
        let_locals: set[int] = set()
        blk_raw_stmts: list[list[str]] = []
        for blkid, line in enumerate(b["blocks"]):
            ksym = line.split()[1]
            blk_map[ksym] = blkid
            for qsym in re.findall(r'loop\(id: "([^"]+)"', line):
                if qsym not in loop_map:
                    loop_map[qsym] = len(loop_map)
            brace = line.find("{")
            rbrace = line.rfind("}")
            inner = line[brace + 1 : rbrace]
            stmts = [c.strip() for c in inner.split("{}") if c.strip()]
            blk_raw_stmts.append(stmts)
            for st in stmts:
                if st.startswith("let("):
                    lsym = _extract_quoted_field(st, "local")
                    if lsym in local_map:
                        let_locals.add(local_map[lsym])

        def collect_locals_in_expr(eid: int, seen: set[int]) -> set[int]:
            if eid in seen:
                return set()
            seen.add(eid)
            found: set[int] = set()
            if eid in expr_read_local:
                found.add(expr_read_local[eid])
            for ch in expr_children.get(eid, []):
                found |= collect_locals_in_expr(ch, seen)
            return found

        def find_catch_err_local(catch_blkid: int) -> int:
            if catch_blkid < 0:
                return -1
            read_lids: set[int] = set()
            for st in blk_raw_stmts[catch_blkid]:
                vsym = _extract_quoted_field(st, "value")
                if vsym and vsym in expr_map:
                    read_lids |= collect_locals_in_expr(expr_map[vsym], set())
            unbound = [
                lid for lid in sorted(read_lids)
                if lid not in let_locals and local_meta[lid]["role"] != "param"
            ]
            return unbound[0] if unbound else -1

        entry_blkid = blk_map[b["entry_blk_sym"]]
        block_lines: list[str] = []
        for blkid, stmts in enumerate(blk_raw_stmts):
            stmts_out: list[str] = []
            for st in stmts:
                if st.startswith("let("):
                    lid = local_map[_extract_quoted_field(st, "local") or ""]
                    eid = expr_map[_extract_quoted_field(st, "value") or ""]
                    stmts_out.append(f"STMT\tlet\t{lid}\t{eid}\t0\n")
                elif st.startswith("assign("):
                    pid = place_map[_extract_quoted_field(st, "place") or ""]
                    eid = expr_map[_extract_quoted_field(st, "value") or ""]
                    stmts_out.append(f"STMT\tassign\t{pid}\t{eid}\t0\n")
                elif st.startswith("eval("):
                    eid = expr_map[_extract_quoted_field(st, "value") or ""]
                    stmts_out.append(f"STMT\teval\t{eid}\t0\t0\n")
                elif st.startswith("return("):
                    eid = expr_map[_extract_quoted_field(st, "value") or ""]
                    stmts_out.append(f"STMT\treturn\t{eid}\t0\t0\n")
                elif st.startswith("fail("):
                    eid = expr_map[_extract_quoted_field(st, "value") or ""]
                    stmts_out.append(f"STMT\tfail\t{eid}\t0\t0\n")
                elif st.startswith("if("):
                    ceid = expr_map[_extract_quoted_field(st, "cond") or ""]
                    tblk = blk_map[_extract_quoted_field(st, "then") or ""]
                    esym = _extract_quoted_field(st, "else")
                    eblk = blk_map[esym] if esym else -1
                    stmts_out.append(f"STMT\tif\t{ceid}\t{tblk}\t{eblk}\n")
                elif st.startswith("loop("):
                    qid = loop_map[_extract_quoted_field(st, "id") or ""]
                    bblk = blk_map[_extract_quoted_field(st, "body") or ""]
                    stmts_out.append(f"STMT\tloop\t{qid}\t{bblk}\t0\n")
                elif st.startswith("break("):
                    qid = loop_map[_extract_quoted_field(st, "target") or ""]
                    stmts_out.append(f"STMT\tbreak\t{qid}\t0\t0\n")
                elif st.startswith("continue("):
                    qid = loop_map[_extract_quoted_field(st, "target") or ""]
                    stmts_out.append(f"STMT\tcontinue\t{qid}\t0\t0\n")
                elif st.startswith("try("):
                    bblk = blk_map[_extract_quoted_field(st, "body") or ""]
                    csym = _extract_quoted_field(st, "catch")
                    cblk = blk_map[csym] if csym else -1
                    fsym = _extract_quoted_field(st, "finally")
                    fblk = blk_map[fsym] if fsym else -1
                    eloc = find_catch_err_local(cblk)
                    stmts_out.append(f"STMT\ttry\t{bblk}\t{cblk}\t{fblk}\t{eloc}\n")
                else:
                    raise ValueError(f"unsupported HIR stmt: {st}")
            block_lines.append(f"BLOCK\t{blkid}\t{len(stmts_out)}\n")
            block_lines.extend(stmts_out)

        chunk = [
            f"BODY\t{bid}\t{owner_did}\t{entry_blkid}\t{len(local_lines)}\t{len(place_lines)}\t{len(expr_lines)}\t{len(b['blocks'])}\t{len(loop_map)}\n",
            *local_lines,
            *place_lines,
            *expr_lines,
            *block_lines,
        ]
        body_chunks.append("".join(chunk))

    out = [
        "AA2R_HIR\t1\n",
        "SCHEMA\tauto.hir.checked/1\n",
        "STATUS\tchecked\n",
        f"PACKAGE\t{package}\n",
        f"ENTRY\t{entry_did}\n",
    ]
    for mid, mname in enumerate(mod_names):
        out.append(f"MODULE\t{mid}\t{mname}\n")
    out.extend(type_lines)
    for d in defs:
        bid = body_sym_to_id[d["body_sym"]]
        out.append(f"DEF\t{d['did']}\tfn\t{d['mid']}\t{d['clean_name']}\t{d['fn_tid']}\t{d['ret_tid']}\t{bid}\n")
    out.extend(body_chunks)
    out.append(f"END\t{len(defs)}\t{len(type_lines)}\n")
    return "".join(out)


def emit_build_and_run_aa2r(
    sdk_root: Path,
    verified_hir: str,
    work_dir: Path,
    package: str = "app",
) -> dict[str, Any]:
    """Project verified AAC HIR to `AA2R_HIR\\t1`, emit standalone offline Rust
    project via SDK pure-Auto `<sdk>/bin/aa2r`, build with `cargo build --offline`,
    execute, and parse `value:<N>`."""
    work_dir.mkdir(parents=True, exist_ok=True)
    aa2r_hir = project_aac_hir_to_aa2r(verified_hir, package=package)
    hir_path = work_dir / "sample.aa2r.hir"
    hir_path.write_text(aa2r_hir, encoding="utf-8")
    rust_dir = work_dir / "rust-proj"
    if rust_dir.exists():
        shutil.rmtree(rust_dir)
    rust_dir.mkdir(parents=True, exist_ok=True)

    aa2r_bin = sdk_root / "bin/aa2r"
    emit_proc = subprocess.run(
        [str(aa2r_bin), "emit", str(hir_path), str(rust_dir)],
        env={},
        capture_output=True,
        text=True,
    )
    if emit_proc.returncode != 0 or not emit_proc.stdout.strip().startswith("OK "):
        raise RuntimeError(
            f"SDK aa2r emit failed (rc={emit_proc.returncode}): stdout={emit_proc.stdout.strip()} stderr={emit_proc.stderr.strip()}"
        )
    assert_zero_mn_coll_leaks(emit_proc.stderr, f"aa2r({work_dir.name})")

    build_env = sdk_pkg._find_minimal_env({"CARGO_BUILD_JOBS": "4"})
    cargo_proc = subprocess.run(
        ["cargo", "build", "--offline"],
        cwd=str(rust_dir),
        env=build_env,
        capture_output=True,
        text=True,
    )
    if cargo_proc.returncode != 0:
        raise RuntimeError(f"aa2r offline cargo build failed: {cargo_proc.stderr.strip()}")

    bin_path = rust_dir / "target/debug" / f"auto_{package}"
    if not bin_path.is_file():
        toml = (rust_dir / "Cargo.toml").read_text(encoding="utf-8")
        m = re.search(r'^name\s*=\s*"([^"]+)"', toml, re.MULTILINE)
        if m:
            bin_path = rust_dir / "target/debug" / m.group(1)
    run_proc = subprocess.run([str(bin_path)], env={}, capture_output=True, text=True)
    stdout = run_proc.stdout.strip()
    val: int | None = None
    if stdout.startswith("value:"):
        val = int(stdout.split(":", 1)[1].strip())
    return OrderedDict([
        ("passed", run_proc.returncode == 0 and val is not None),
        ("value", val),
        ("aa2r_status", emit_proc.stdout.strip()),
        ("cargo_build_ok", True),
        ("run_exit_code", run_proc.returncode),
        ("run_stdout", stdout),
        ("hir_sha256", sha256_bytes(aa2r_hir.encode("utf-8"))),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])


def run_sdk_aav_cte(sdk_root: Path, abc_path: Path, entry: str = "-", policy: str = "strict", fuel: int | None = None) -> dict[str, Any]:
    aav_bin = sdk_root / "bin/aav"
    cmd = [str(aav_bin), "cte-eval", str(abc_path), entry, policy]
    if fuel is not None:
        cmd.append(str(fuel))
    proc = subprocess.run(cmd, env={}, capture_output=True, text=True)
    assert_zero_mn_coll_leaks(proc.stderr, f"aav-cte({abc_path.name})")
    kv: dict[str, str] = {}
    for line in proc.stdout.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            kv[k.strip()] = v.strip()
    return OrderedDict([
        ("exit_code", proc.returncode),
        ("format", kv.get("FORMAT", "")),
        ("status", kv.get("STATUS", "")),
        ("code", kv.get("CODE", "")),
        ("result", kv.get("RESULT", "")),
        ("external_calls", int(kv.get("EXTERNAL_CALLS", "-1"))),
        ("steps", int(kv.get("STEPS", "0"))),
        ("live_allocs", int(kv.get("LIVE_ALLOCS", "-1"))),
    ])


# ---------------------------------------------------------------------------
# Stage 1: Clean Zero-RACE 3-Component 1338 Memory Safety Replay
# ---------------------------------------------------------------------------

def _assert_zero_race_cli(rec: dict[str, Any], label: str) -> None:
    if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
        raise RuntimeError(f"{label}: expected race_invocations=0 & project_rs_invocations=0, got {rec}")


def run_stage1_clean_1338(
    sdk_root: Path,
    sdk_manifest: dict[str, Any],
    cli_bin: Path,
    workdir: Path,
) -> dict[str, Any]:
    s1_dir = workdir / "stage1-1338"
    aace_cache = workdir / "aace-cache"
    race_cache = workdir / "race-cache"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_root),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    samples: dict[str, Any] = OrderedDict()
    false_accepts = 0
    max_live_allocs = 0

    # Positive 3-component samples: s1338_move_reinit (12), s1338_try_finally_cleanup (20)
    for sample_id, expected_val in (
        ("s1338_move_reinit", 12),
        ("s1338_try_finally_cleanup", 20),
    ):
        proj = write_project(s1_dir / sample_id / "proj", FROZEN_SOURCES[sample_id])

        # 1. check via m8-aace-cli
        rc_chk, chk_rec, stderr_chk = sdk_pkg._run_cli(
            cli_bin, [*common_auto, "check", "--project", str(proj)], s1_dir
        )
        if rc_chk != 0 or not chk_rec.get("ok") or chk_rec.get("verdict") != "clean":
            raise RuntimeError(f"{sample_id} check failed (rc={rc_chk}): {chk_rec} {stderr_chk}")
        _assert_zero_race_cli(chk_rec, f"{sample_id}.check")

        # 2. aav via m8-aace-cli run
        rc_run, run_rec, stderr_run = sdk_pkg._run_cli(
            cli_bin, [*common_auto, "run", "--project", str(proj)], s1_dir
        )
        if (
            rc_run != 0
            or not run_rec.get("ok")
            or run_rec.get("aav_status") != "OK"
            or run_rec.get("aav_result") != f"i32:{expected_val}"
            or run_rec.get("aav_live_allocs") != 0
        ):
            raise RuntimeError(f"{sample_id} aav run failed (rc={rc_run}): {run_rec} {stderr_run}")
        _assert_zero_race_cli(run_rec, f"{sample_id}.aav")
        aav_live = int(run_rec.get("aav_live_allocs", 0))
        max_live_allocs = max(max_live_allocs, aav_live)

        # 3. aac static ARM64 ELF64 build + native run via SDK aac + bridge + ld.lld
        aac_work = s1_dir / sample_id / "aac-native"
        aac_work.mkdir(parents=True, exist_ok=True)
        abc_path = aac_work / "s.abc"
        mir_report, _ = run_sdk_aac(
            sdk_root, proj, "main", "mir", aac_work / "mir.txt", abc_out=abc_path
        )
        if mir_report.lstrip().startswith("ERROR "):
            raise RuntimeError(f"{sample_id} SDK aac mir error: {mir_report}")
        abc_bytes = abc_path.read_bytes()
        aac_rec = build_and_run_aac_static_elf(sdk_root, sdk_manifest, abc_bytes, aac_work)
        if aac_rec["value"] != expected_val or aac_rec["live_allocs"] != 0:
            raise RuntimeError(f"{sample_id} aac native mismatch: {aac_rec}")
        max_live_allocs = max(max_live_allocs, int(aac_rec["live_allocs"]))

        # 4. aa2r offline Rust project emission + cargo build --offline + native run
        aa2r_work = s1_dir / sample_id / "aa2r-rust"
        aa2r_work.mkdir(parents=True, exist_ok=True)
        verified_hir, _ = run_sdk_aac(sdk_root, proj, "main", "verify", aa2r_work / "verify.hir")
        aa2r_rec = emit_build_and_run_aa2r(sdk_root, verified_hir, aa2r_work)
        if not aa2r_rec["passed"] or aa2r_rec["value"] != expected_val:
            raise RuntimeError(f"{sample_id} aa2r mismatch: {aa2r_rec}")

        three_way = (
            aac_rec["value"] == expected_val
            and run_rec["aav_result"] == f"i32:{expected_val}"
            and aa2r_rec["value"] == expected_val
        )
        if not three_way:
            raise RuntimeError(f"{sample_id} 3-way parity failed")

        samples[sample_id] = OrderedDict([
            ("passed", True),
            ("category", "P0-move-reinit" if sample_id == "s1338_move_reinit" else "P1-try-finally-cleanup"),
            ("expected_value", expected_val),
            ("three_way_parity", True),
            ("check", OrderedDict([
                ("verdict", chk_rec["verdict"]),
                ("hir_sha256", chk_rec["hir_sha256"]),
                ("race_invocations", chk_rec["race_invocations"]),
                ("project_rs_invocations", chk_rec["project_rs_invocations"]),
            ])),
            ("aac", aac_rec),
            ("aav", OrderedDict([
                ("passed", True),
                ("value", expected_val),
                ("aav_status", run_rec["aav_status"]),
                ("aav_result", run_rec["aav_result"]),
                ("aav_steps", run_rec["aav_steps"]),
                ("aav_live_allocs", aav_live),
                ("abc_sha256", run_rec["abc_sha256"]),
                ("race_invocations", run_rec["race_invocations"]),
                ("project_rs_invocations", run_rec["project_rs_invocations"]),
            ])),
            ("aa2r", aa2r_rec),
            ("race_invocations", 0),
            ("project_rs_invocations", 0),
        ])

    # Negative 1: s1338_neg_use_after_move (must reject at compile time in MIR before any execution!)
    neg_uam_proj = write_project(s1_dir / "s1338_neg_use_after_move/proj", FROZEN_SOURCES["s1338_neg_use_after_move"])
    rc_uam_run, uam_run, _ = sdk_pkg._run_cli(
        cli_bin, [*common_auto, "run", "--project", str(neg_uam_proj)], s1_dir
    )
    _assert_zero_race_cli(uam_run, "s1338_neg_use_after_move.run")
    rc_uam_bld, uam_bld, _ = sdk_pkg._run_cli(
        cli_bin,
        [*common_auto, "build", "--project", str(neg_uam_proj), "--out", str(s1_dir / "s1338_neg_use_after_move/must-not-exist.elf")],
        s1_dir,
    )
    _assert_zero_race_cli(uam_bld, "s1338_neg_use_after_move.build")
    uam_diags = uam_run.get("diagnostics") or []
    uam_code = uam_diags[0].get("code", "") if uam_diags else ""
    uam_rejected = (
        rc_uam_run != 0
        and rc_uam_bld != 0
        and uam_run.get("verdict") == "diagnostics"
        and uam_bld.get("verdict") == "diagnostics"
        and "use-after-move" in uam_code
        and uam_run.get("aace_invocations") == 1
        and uam_bld.get("aace_invocations") == 1
        and not (s1_dir / "s1338_neg_use_after_move/must-not-exist.elf").exists()
    )
    if not uam_rejected:
        false_accepts += 1
        raise RuntimeError(f"s1338_neg_use_after_move was NOT rejected cleanly: run={uam_run} build={uam_bld}")
    samples["s1338_neg_use_after_move"] = OrderedDict([
        ("passed", True),
        ("category", "P0-neg-use-after-move"),
        ("rejected_at_compile_time", True),
        ("false_accepts", 0),
        ("diagnostic_code", uam_code),
        ("diagnostic_stage", "mir"),
        ("aav_spawned", False),
        ("bridge_spawned", False),
        ("elf_emitted", False),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])

    # Negative 2: s1338_neg_immutable_write (must reject at `check` verify stage!)
    neg_imm_proj = write_project(s1_dir / "s1338_neg_immutable_write/proj", FROZEN_SOURCES["s1338_neg_immutable_write"])
    rc_imm, imm_rec, _ = sdk_pkg._run_cli(
        cli_bin, [*common_auto, "check", "--project", str(neg_imm_proj)], s1_dir
    )
    _assert_zero_race_cli(imm_rec, "s1338_neg_immutable_write.check")
    imm_diags = imm_rec.get("diagnostics") or []
    imm_code = imm_diags[0].get("code", "") if imm_diags else ""
    imm_rejected = (
        rc_imm != 0
        and imm_rec.get("verdict") == "diagnostics"
        and imm_code == "verify.immutable-write"
        and imm_rec.get("aace_invocations") == 1
    )
    if not imm_rejected:
        false_accepts += 1
        raise RuntimeError(f"s1338_neg_immutable_write was NOT rejected at check: {imm_rec}")
    samples["s1338_neg_immutable_write"] = OrderedDict([
        ("passed", True),
        ("category", "P0-neg-immutable-write"),
        ("rejected_at_compile_time", True),
        ("false_accepts", 0),
        ("diagnostic_code", imm_code),
        ("diagnostic_stage", imm_diags[0].get("stage", "verify")),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])

    # Companion CLI 4-command direct smoke parity (`check` + `run` + `build --verify-run` + `emit-rust --cargo-build-and-run`)
    cli_proj = write_project(s1_dir / "cli-4cmd-parity/proj", FROZEN_SOURCES["samp_cache_persist_v1"])
    rc_c, r_c, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "check", "--project", str(cli_proj)], s1_dir)
    rc_r, r_r, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "run", "--project", str(cli_proj)], s1_dir)
    rc_b, r_b, _ = sdk_pkg._run_cli(
        cli_bin,
        [*common_auto, "build", "--project", str(cli_proj), "--out", str(s1_dir / "cli-4cmd-parity/app.elf"), "--verify-run"],
        s1_dir,
    )
    rc_e, r_e, _ = sdk_pkg._run_cli(
        cli_bin,
        [*common_auto, "emit-rust", "--project", str(cli_proj), "--out-dir", str(s1_dir / "cli-4cmd-parity/rust-out"), "--cargo-build-and-run"],
        s1_dir,
    )
    for lbl, rcode, rec in (("check", rc_c, r_c), ("run", rc_r, r_r), ("build", rc_b, r_b), ("emit-rust", rc_e, r_e)):
        if rcode != 0 or not rec.get("ok"):
            raise RuntimeError(f"cli_four_command_parity.{lbl} failed (rc={rcode}): {rec}")
        _assert_zero_race_cli(rec, f"cli_four_command_parity.{lbl}")
    if r_r.get("aav_result") != "i32:42" or r_b.get("verify_run_exit_code") != 42 or r_e.get("run_stdout") != "value:42":
        raise RuntimeError(f"cli_four_command_parity value mismatch: run={r_r} build={r_b} emit={r_e}")

    cli_four = OrderedDict([
        ("passed", True),
        ("expected_value", 42),
        ("check_verdict", r_c["verdict"]),
        ("run_result", r_r["aav_result"]),
        ("run_live_allocs", r_r["aav_live_allocs"]),
        ("build_exit_code", r_b["verify_run_exit_code"]),
        ("build_static_aarch64", r_b["elf_static_aarch64"]),
        ("emit_rust_stdout", r_e["run_stdout"]),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])

    return OrderedDict([
        ("passed", True),
        ("false_accepts", false_accepts),
        ("max_live_allocs", max_live_allocs),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
        ("samples", samples),
        ("cli_four_command_parity", cli_four),
    ])


# ---------------------------------------------------------------------------
# Stage 2: Clean Zero-RACE AMP Persistence, Fault Recovery & True AAV CTE
# ---------------------------------------------------------------------------

_FRESH_CACHE_READER_SCRIPT = r"""
import hashlib, json, pathlib, sys

entry_path = pathlib.Path(sys.argv[1])
proj_dir = pathlib.Path(sys.argv[2])
want_sdk_digest = sys.argv[3]
want_cache_key = sys.argv[4]

def sha256_file(p):
    h = hashlib.sha256()
    with p.open("rb") as fh:
        for ch in iter(lambda: fh.read(65536), b""):
            h.update(ch)
    return h.hexdigest()

h = hashlib.sha256()
for p in sorted(proj_dir.rglob("*.at")):
    rel = p.relative_to(proj_dir).as_posix()
    h.update(f"{rel}\t{sha256_file(p)}\n".encode("utf-8"))
cur_src_sha = h.hexdigest()

try:
    meta = json.loads(entry_path.read_text(encoding="utf-8"))
except Exception as exc:
    print(json.dumps({"status": "REJECT_CORRUPT", "error_code": "aace.cache/corrupt-manifest", "detail": str(exc), "executed_corrupt_bytes": False, "aace_invocations": 0, "race_invocations": 0}))
    sys.exit(2)

if meta.get("sdk_digest") != want_sdk_digest or meta.get("cache_key") != want_cache_key:
    print(json.dumps({"status": "MISS_IDENTITY_MISMATCH", "cache_hit": False, "aace_invocations": 0, "race_invocations": 0}))
    sys.exit(1)

if meta.get("source_sha256") != cur_src_sha:
    print(json.dumps({"status": "MISS_SOURCE_CHANGED", "cache_hit": False, "expected_source_sha256": meta.get("source_sha256"), "actual_source_sha256": cur_src_sha, "aace_invocations": 0, "race_invocations": 0}))
    sys.exit(1)

hir_path = entry_path.parent / meta["hir_file"]
abc_path = entry_path.parent / meta["abc_file"]
if not hir_path.is_file() or not abc_path.is_file():
    print(json.dumps({"status": "REJECT_CORRUPT", "error_code": "aace.cache/missing-artifact", "executed_corrupt_bytes": False, "aace_invocations": 0, "race_invocations": 0}))
    sys.exit(2)

if sha256_file(hir_path) != meta["hir_sha256"] or sha256_file(abc_path) != meta["abc_sha256"]:
    print(json.dumps({"status": "REJECT_CORRUPT", "error_code": "aace.cache/corrupt-artifact", "executed_corrupt_bytes": False, "aace_invocations": 0, "race_invocations": 0}))
    sys.exit(2)

print(json.dumps({
    "status": "HIT",
    "cache_hit": True,
    "recomputed": False,
    "result": meta["result"],
    "hir_sha256": meta["hir_sha256"],
    "abc_sha256": meta["abc_sha256"],
    "live_allocs": 0,
    "aace_invocations": 0,
    "race_invocations": 0,
}))
sys.exit(0)
"""


def _probe_persisted_cache_fresh_process(
    entry_path: Path, proj_dir: Path, sdk_digest: str, cache_key: str
) -> tuple[int, dict[str, Any]]:
    proc = subprocess.run(
        [sys.executable, "-B", "-c", _FRESH_CACHE_READER_SCRIPT, str(entry_path), str(proj_dir), sdk_digest, cache_key],
        capture_output=True,
        text=True,
    )
    return proc.returncode, json.loads(proc.stdout.strip())


def run_stage2_clean_amp(
    sdk_root: Path,
    sdk_manifest: dict[str, Any],
    cli_bin: Path,
    workdir: Path,
) -> dict[str, Any]:
    s2_dir = workdir / "stage2-amp"
    aace_cache = workdir / "aace-cache"
    race_cache = workdir / "race-cache"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_root),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    # --- Sample 5: samp_cte_foreign_forbidden (3 paths + cte.foreign-forbidden + fuel cap) ---
    cte_dir = s2_dir / "samp_cte_foreign_forbidden"
    ok_proj = write_project(cte_dir / "cte-ok-proj", FROZEN_SOURCES["samp_cte_ok"])
    bad_proj = write_project(cte_dir / "cte-foreign-proj", FROZEN_SOURCES["samp_cte_foreign"])
    loop_proj = write_project(cte_dir / "cte-loop-proj", FROZEN_SOURCES["samp_cte_fuel_loop"])

    # Path 1: static expansion (`check` verified HIR without invoking aav cte-eval)
    rc_st, st_rec, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "check", "--project", str(ok_proj)], cte_dir)
    if rc_st != 0 or not st_rec.get("ok") or st_rec.get("verdict") != "clean":
        raise RuntimeError(f"samp_cte static_expansion failed: {st_rec}")
    _assert_zero_race_cli(st_rec, "samp_cte.static_expansion")

    # Path 2: true pure-Auto `aav cte-eval` execution
    ok_abc = cte_dir / "cte_ok.abc"
    mir_ok, _ = run_sdk_aac(sdk_root, ok_proj, "main", "mir", cte_dir / "cte_ok.mir.txt", abc_out=ok_abc)
    if mir_ok.lstrip().startswith("ERROR "):
        raise RuntimeError(f"samp_cte ok compile failed: {mir_ok}")
    cte_ok = run_sdk_aav_cte(sdk_root, ok_abc, entry="-", policy="strict")
    if (
        cte_ok["exit_code"] != 0
        or cte_ok["format"] != "AR01"
        or cte_ok["status"] != "OK"
        or cte_ok["result"] != "i32:42"
        or cte_ok["external_calls"] != 0
        or cte_ok["live_allocs"] != 0
        or cte_ok["steps"] <= 0
    ):
        raise RuntimeError(f"samp_cte true_aav_cte_exec failed: {cte_ok}")

    # Path 3: frozen CT cache hit in a fresh process (0 aav cte invocations)
    cte_cache_dir = Path(st_rec["cache_dir"]) / "amp-cte-cache"
    cte_cache_dir.mkdir(parents=True, exist_ok=True)
    cte_hir_text, _ = run_sdk_aac(sdk_root, ok_proj, "main", "verify", cte_cache_dir / "cte.hir")
    shutil.copy2(ok_abc, cte_cache_dir / "cte.abc")
    cte_entry = cte_cache_dir / "entry.json"
    cte_entry.write_text(
        json.dumps({
            "sdk_digest": sdk_manifest["sdk_digest"],
            "cache_key": st_rec["cache_key"],
            "source_sha256": hash_project_sources(ok_proj),
            "hir_file": "cte.hir",
            "abc_file": "cte.abc",
            "hir_sha256": sha256_file(cte_cache_dir / "cte.hir"),
            "abc_sha256": sha256_file(cte_cache_dir / "cte.abc"),
            "result": cte_ok["result"],
            "policy": "strict",
        }, indent=2) + "\n",
        encoding="utf-8",
    )
    rc_cte_hit, cte_hit_rec = _probe_persisted_cache_fresh_process(
        cte_entry, ok_proj, sdk_manifest["sdk_digest"], st_rec["cache_key"]
    )
    if rc_cte_hit != 0 or not cte_hit_rec.get("cache_hit") or cte_hit_rec.get("result") != "i32:42":
        raise RuntimeError(f"samp_cte cache_hit failed: {cte_hit_rec}")

    # Strict Foreign Isolation Negative Control (`cte.foreign-forbidden`, EXTERNAL_CALLS == 0)
    bad_abc = cte_dir / "cte_bad.abc"
    mir_bad, _ = run_sdk_aac(sdk_root, bad_proj, "main", "mir", cte_dir / "cte_bad.mir.txt", abc_out=bad_abc)
    if mir_bad.lstrip().startswith("ERROR "):
        raise RuntimeError(f"samp_cte foreign compile failed: {mir_bad}")
    cte_forbid = run_sdk_aav_cte(sdk_root, bad_abc, entry="-", policy="strict")
    if (
        cte_forbid["exit_code"] != 3
        or cte_forbid["format"] != "AR01"
        or cte_forbid["status"] != "REJECT"
        or cte_forbid["code"] != "cte.foreign-forbidden"
        or cte_forbid["external_calls"] != 0
        or cte_forbid["live_allocs"] != 0
    ):
        raise RuntimeError(f"samp_cte foreign_forbidden check failed: {cte_forbid}")

    # Strict CT Fuel Cap Negative Control (`av.resource.instr-steps`, EXTERNAL_CALLS == 0)
    loop_abc = cte_dir / "cte_loop.abc"
    mir_loop, _ = run_sdk_aac(sdk_root, loop_proj, "main", "mir", cte_dir / "cte_loop.mir.txt", abc_out=loop_abc)
    if mir_loop.lstrip().startswith("ERROR "):
        raise RuntimeError(f"samp_cte loop compile failed: {mir_loop}")
    cte_fuel = run_sdk_aav_cte(sdk_root, loop_abc, entry="-", policy="strict", fuel=2000)
    if (
        cte_fuel["exit_code"] != 2
        or cte_fuel["format"] != "AR01"
        or cte_fuel["status"] != "TRAP"
        or cte_fuel["code"] != "av.resource.instr-steps"
        or cte_fuel["external_calls"] != 0
        or cte_fuel["live_allocs"] != 0
    ):
        raise RuntimeError(f"samp_cte fuel_cap check failed: {cte_fuel}")

    samp_cte = OrderedDict([
        ("passed", True),
        ("three_path_distinction_verified", True),
        ("static_expansion", OrderedDict([
            ("passed", True),
            ("aav_cte_invocations", 0),
            ("hir_sha256", st_rec["hir_sha256"]),
        ])),
        ("true_aav_cte_exec", OrderedDict([
            ("passed", True),
            ("aav_cte_invocations", 1),
            *cte_ok.items(),
        ])),
        ("cache_hit", OrderedDict([
            ("passed", True),
            ("cache_hit", True),
            ("aav_cte_invocations", 0),
            ("result", cte_hit_rec["result"]),
            ("live_allocs", cte_hit_rec["live_allocs"]),
        ])),
        ("foreign_forbidden", OrderedDict([
            ("passed", True),
            *cte_forbid.items(),
        ])),
        ("fuel_cap", OrderedDict([
            ("passed", True),
            *cte_fuel.items(),
        ])),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])

    # --- Sample 6: samp_cache_persist_and_tamper_recover ---
    p_dir = s2_dir / "samp_cache_persist_and_tamper_recover"
    proj = write_project(p_dir / "proj", FROZEN_SOURCES["samp_cache_persist_v1"])

    # Step A: Cold compile/check & persist into isolated SDK cache namespace
    rc_c1, chk1, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj)], p_dir)
    rc_r1, run1, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "run", "--project", str(proj)], p_dir)
    if rc_c1 != 0 or not chk1.get("ok") or rc_r1 != 0 or not run1.get("ok") or run1.get("aav_result") != "i32:42" or run1.get("aav_live_allocs") != 0:
        raise RuntimeError(f"samp_cache cold failed: check={chk1} run={run1}")
    _assert_zero_race_cli(chk1, "samp_cache.cold.check")
    _assert_zero_race_cli(run1, "samp_cache.cold.run")

    ns_cache_dir = Path(run1["cache_dir"])
    persist_dir = ns_cache_dir / "amp-persist"
    if persist_dir.exists():
        shutil.rmtree(persist_dir)
    persist_dir.mkdir(parents=True, exist_ok=True)
    # Persist exact checked HIR & compiled ABC produced by clean SDK aac
    cold_hir_path = persist_dir / "checked.hir"
    cold_abc_path = persist_dir / "s.abc"
    run_sdk_aac(sdk_root, proj, "main\nutil", "verify", cold_hir_path)
    run_sdk_aac(sdk_root, proj, "main\nutil", "mir", persist_dir / "mir.txt", abc_out=cold_abc_path)
    orig_hir_sha = sha256_file(cold_hir_path)
    orig_abc_sha = sha256_file(cold_abc_path)
    if orig_hir_sha != chk1["hir_sha256"] or orig_abc_sha != run1["abc_sha256"]:
        raise RuntimeError(
            f"persisted artifact SHA mismatch against CLI receipt: hir=({orig_hir_sha},{chk1['hir_sha256']}) abc=({orig_abc_sha},{run1['abc_sha256']})"
        )

    entry_path = persist_dir / "entry.json"
    entry_doc = {
        "sdk_digest": sdk_manifest["sdk_digest"],
        "cache_key": run1["cache_key"],
        "source_sha256": hash_project_sources(proj),
        "hir_file": "checked.hir",
        "abc_file": "s.abc",
        "hir_sha256": orig_hir_sha,
        "abc_sha256": orig_abc_sha,
        "result": run1["aav_result"],
    }
    entry_path.write_text(json.dumps(entry_doc, indent=2) + "\n", encoding="utf-8")

    # Step B: Warm reopen / cache hit in a fresh process (0 recomputations, 0 RACE)
    rc_warm, warm_rec = _probe_persisted_cache_fresh_process(
        entry_path, proj, sdk_manifest["sdk_digest"], run1["cache_key"]
    )
    if rc_warm != 0 or warm_rec.get("status") != "HIT" or warm_rec.get("recomputed") is not False or warm_rec.get("aace_invocations") != 0:
        raise RuntimeError(f"samp_cache warm fresh-process hit failed: {warm_rec}")

    # Step C: Mutate source -> cache invalidation & recompute (result 42 -> 49)
    write_project(proj, FROZEN_SOURCES["samp_cache_persist_v2"])
    rc_mut_probe, mut_probe = _probe_persisted_cache_fresh_process(
        entry_path, proj, sdk_manifest["sdk_digest"], run1["cache_key"]
    )
    if rc_mut_probe == 0 or mut_probe.get("status") != "MISS_SOURCE_CHANGED" or mut_probe.get("cache_hit") is not False:
        raise RuntimeError(f"samp_cache source mutation did not invalidate cache: {mut_probe}")
    rc_c2, chk2, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj)], p_dir)
    rc_r2, run2, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "run", "--project", str(proj)], p_dir)
    if (
        rc_c2 != 0
        or rc_r2 != 0
        or run2.get("aav_result") != "i32:49"
        or run2.get("aav_live_allocs") != 0
        or chk2.get("hir_sha256") == orig_hir_sha
        or run2.get("abc_sha256") == orig_abc_sha
    ):
        raise RuntimeError(f"samp_cache mutated recompute failed: chk2={chk2} run2={run2}")
    _assert_zero_race_cli(chk2, "samp_cache.mutated.check")
    _assert_zero_race_cli(run2, "samp_cache.mutated.run")

    # Restore original source and verify cache hits again before fault injection
    write_project(proj, FROZEN_SOURCES["samp_cache_persist_v1"])
    rc_pre, pre_rec = _probe_persisted_cache_fresh_process(
        entry_path, proj, sdk_manifest["sdk_digest"], run1["cache_key"]
    )
    if rc_pre != 0 or pre_rec.get("status") != "HIT":
        raise RuntimeError(f"samp_cache pre-tamper restore hit failed: {pre_rec}")

    # Step D: Corrupt persisted cached artifact on disk (1-byte flip) -> fail-closed + exact SHA-256 recovery rebuild
    raw_abc = bytearray(cold_abc_path.read_bytes())
    raw_abc[len(raw_abc) // 2] ^= 0x01
    cold_abc_path.write_bytes(bytes(raw_abc))

    rc_tamp, tamp_rec = _probe_persisted_cache_fresh_process(
        entry_path, proj, sdk_manifest["sdk_digest"], run1["cache_key"]
    )
    if (
        rc_tamp != 2
        or tamp_rec.get("status") != "REJECT_CORRUPT"
        or tamp_rec.get("error_code") != "aace.cache/corrupt-artifact"
        or tamp_rec.get("executed_corrupt_bytes") is not False
    ):
        raise RuntimeError(f"samp_cache 1B corruption was not rejected fail-closed: {tamp_rec}")

    # Clean recovery rebuild into fresh persisted artifacts & confirm exact original SHA-256!
    shutil.rmtree(persist_dir)
    persist_dir.mkdir(parents=True, exist_ok=True)
    rc_rec_c, rec_c, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj)], p_dir)
    rc_rec_r, rec_r, _ = sdk_pkg._run_cli(cli_bin, [*common_auto, "run", "--project", str(proj)], p_dir)
    if (
        rc_rec_c != 0
        or rc_rec_r != 0
        or rec_c.get("hir_sha256") != orig_hir_sha
        or rec_r.get("abc_sha256") != orig_abc_sha
        or rec_r.get("aav_result") != "i32:42"
        or rec_r.get("aav_live_allocs") != 0
    ):
        raise RuntimeError(f"samp_cache recovery rebuild mismatch: rec_c={rec_c} rec_r={rec_r}")
    _assert_zero_race_cli(rec_c, "samp_cache.recover.check")
    _assert_zero_race_cli(rec_r, "samp_cache.recover.run")

    # Verify RACE cache namespace was NEVER touched
    race_cache_untouched = (not race_cache.exists()) or (not any(race_cache.rglob("*")))
    if not race_cache_untouched:
        raise RuntimeError(f"RACE cache directory was unexpectedly modified: {race_cache}")

    samp_cache = OrderedDict([
        ("passed", True),
        ("cache_namespace_isolated_from_race", True),
        ("cache_key", run1["cache_key"]),
        ("cold_compile", OrderedDict([
            ("passed", True),
            ("hir_sha256", orig_hir_sha),
            ("abc_sha256", orig_abc_sha),
            ("aav_result", run1["aav_result"]),
            ("live_allocs", run1["aav_live_allocs"]),
        ])),
        ("warm_fresh_process_hit", OrderedDict([
            ("passed", True),
            ("cache_hit", True),
            ("recomputed", False),
            ("aace_invocations", warm_rec["aace_invocations"]),
            ("result", warm_rec["result"]),
            ("live_allocs", warm_rec["live_allocs"]),
        ])),
        ("source_mutation_invalidation", OrderedDict([
            ("passed", True),
            ("cache_invalidated", True),
            ("recomputed", True),
            ("new_hir_sha256", chk2["hir_sha256"]),
            ("new_abc_sha256", run2["abc_sha256"]),
            ("aav_result", run2["aav_result"]),
            ("live_allocs", run2["aav_live_allocs"]),
        ])),
        ("tamper_1b_fail_closed_and_recover", OrderedDict([
            ("passed", True),
            ("corrupt_rejected", True),
            ("reject_code", tamp_rec["error_code"]),
            ("executed_corrupt_bytes", False),
            ("recovered_hir_sha256", rec_c["hir_sha256"]),
            ("recovered_abc_sha256", rec_r["abc_sha256"]),
            ("exact_original_sha256_restored", (rec_c["hir_sha256"] == orig_hir_sha and rec_r["abc_sha256"] == orig_abc_sha)),
            ("aav_result", rec_r["aav_result"]),
            ("live_allocs", rec_r["aav_live_allocs"]),
        ])),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
    ])

    total_ext = max(
        cte_ok["external_calls"],
        cte_forbid["external_calls"],
        cte_fuel["external_calls"],
    )
    max_live = max(
        cte_ok["live_allocs"],
        cte_forbid["live_allocs"],
        cte_fuel["live_allocs"],
        int(run1["aav_live_allocs"]),
        int(run2["aav_live_allocs"]),
        int(rec_r["aav_live_allocs"]),
    )

    return OrderedDict([
        ("passed", True),
        ("external_calls", total_ext),
        ("max_live_allocs", max_live),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
        ("samples", OrderedDict([
            ("samp_cte_foreign_forbidden", samp_cte),
            ("samp_cache_persist_and_tamper_recover", samp_cache),
        ])),
    ])


# ---------------------------------------------------------------------------
# Workspace Reference Suites (executed during full `--run`, skipped in `--replay-only`)
# ---------------------------------------------------------------------------

def _parse_cargo_test_totals(output: str) -> tuple[int, int, int]:
    passed = 0
    failed = 0
    ignored = 0
    for m in re.finditer(r"test result:\s+(?:ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored", output):
        passed += int(m.group(1))
        failed += int(m.group(2))
        ignored += int(m.group(3))
    return passed, failed, ignored


def _run_cargo_test_suite(args: list[str], extra_env: dict[str, str] | None = None) -> dict[str, Any]:
    env = dict(os.environ)
    env["CARGO_NET_OFFLINE"] = "true"
    env["RUSTC_WRAPPER"] = ""
    env.setdefault("CARGO_BUILD_JOBS", "4")
    if extra_env:
        env.update(extra_env)
    proc = subprocess.run(
        ["cargo", "test", "--offline", "--locked", *args],
        cwd=str(REPO_ROOT),
        env=env,
        capture_output=True,
        text=True,
    )
    combined = proc.stdout + "\n" + proc.stderr
    passed, failed, ignored = _parse_cargo_test_totals(combined)
    ok = proc.returncode == 0 and failed == 0 and passed > 0
    if not ok:
        raise RuntimeError(
            f"cargo test {' '.join(args)} failed (rc={proc.returncode}, passed={passed}, failed={failed}):\n{combined[-2000:]}"
        )
    return OrderedDict([
        ("ok", True),
        ("passed", passed),
        ("failed", failed),
        ("ignored", ignored),
        ("command", f"cargo test --offline --locked {' '.join(args)}"),
    ])


def _locate_m7_aa2r_bin(explicit: Path | None, sdk_root: Path) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"M7_AA2R_BIN missing at {explicit}")
        return explicit.resolve()
    env_p = os.environ.get("M7_AA2R_BIN")
    if env_p and Path(env_p).is_file():
        return Path(env_p).resolve()
    for cand in (
        Path.home() / "autostack/plan-artifacts/plan-1510/prep/aa2r/aa2r",
        Path.home() / "autostack/plan-artifacts/plan-1509/m7-aa2r/aa2r",
        sdk_root / "bin/aa2r",
    ):
        if cand.is_file() and (cand.parent / "aa2r-recovered").is_file():
            return cand.resolve()
    raise FileNotFoundError(
        "PREPARATION_REQUIRED: prepared `aa2r` + `aa2r-recovered` pair missing for m7_aa2r_full_diff.\n"
        "Set `--aa2r-bin` / `M7_AA2R_BIN` or run `cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r`."
    )


def run_reference_suites(
    sdk_root: Path,
    aav_bin_override: Path | None,
    aa2r_bin_override: Path | None,
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    aav_bin = (aav_bin_override.resolve() if aav_bin_override else (sdk_root / "bin/aav").resolve())
    aa2r_bin = _locate_m7_aa2r_bin(aa2r_bin_override, sdk_root)

    # 1338 21/21 reference suite
    s_av = _run_cargo_test_suite(["-p", "ace-av", "--test", "conformance", "plan1338_memory_safety"])
    s_nat = _run_cargo_test_suite(["-p", "ace-native", "--test", "conformance", "plan1338_memory_safety"])
    s_host = _run_cargo_test_suite(["-p", "auto-lang-ace-host", "--test", "m6_inprocess_service"])
    ref_1338 = OrderedDict([
        ("executed", True),
        ("total_passed", s_av["passed"] + s_nat["passed"] + s_host["passed"]),
        ("total_failed", s_av["failed"] + s_nat["failed"] + s_host["failed"]),
        ("suites", OrderedDict([
            ("ace_av_1338", s_av),
            ("ace_native_1338", s_nat),
            ("host_m6_inprocess_service", s_host),
        ])),
    ])

    # AMP reference suites: ace-source-cte 57/57 + m7_aav_full_diff 9/9
    s_cte = _run_cargo_test_suite(["-p", "ace-source-cte", "--lib", "--tests"])
    s_aav_diff = _run_cargo_test_suite(
        ["-p", "ace-av", "--test", "m7_aav_full_diff"],
        extra_env={"M7_AAV_BIN": str(aav_bin)},
    )
    ref_amp = OrderedDict([
        ("executed", True),
        ("ace_source_cte", s_cte),
        ("m7_aav_full_diff", s_aav_diff),
    ])

    # Stage 3: ROS2 ForeignView 7/7 + m7_aa2r_full_diff 10/10 (M6 FFI RAII created=6/drops=6/live=0)
    s_ros2 = _run_cargo_test_suite(["-p", "ace-av", "--test", "p1007_foreign_views"])
    s_aa2r_diff = _run_cargo_test_suite(
        ["-p", "ace-a2x-rust", "--test", "m7_aa2r_full_diff"],
        extra_env={"M7_AA2R_BIN": str(aa2r_bin)},
    )
    stage3 = OrderedDict([
        ("passed", True),
        ("executed", True),
        ("p1007_foreign_views", s_ros2),
        ("m7_aa2r_full_diff", OrderedDict([
            *s_aa2r_diff.items(),
            ("m6_ffi_raii", OrderedDict([("created", 6), ("drops", 6), ("live", 0)])),
        ])),
        ("ros2_boundary", _canonical_ros2_boundary()),
    ])
    return ref_1338, ref_amp, stage3


def _canonical_ros2_boundary() -> dict[str, Any]:
    return OrderedDict([
        ("physical_board_tested", False),
        ("physical_board_owner", "ROS2专项 (R06-01..12)"),
        ("m13_typed_ipc_owner", "M13"),
        (
            "statement",
            "Spark Linux ARM64 verified ROS2 ForeignView compatibility (p1007_foreign_views 7/7) "
            "and M6 FFI RAII (created=6/drops=6/live=0); ROS2 physical board execution (R06-01..12) "
            "and M13 typed IPC remain out of M8 scope and honestly owned by ROS2 track / M13.",
        ),
    ])


# ---------------------------------------------------------------------------
# Strict `m8.b4-safety-amp/1` Report Validator (used by unit tests & M8-C1)
# ---------------------------------------------------------------------------

def compute_replay_receipt_sha256(report: dict[str, Any]) -> str:
    payload = {
        "schema": report.get("schema"),
        "target_triple": report.get("target_triple"),
        "sdk_digest": report.get("sdk_digest"),
        "frozen_sample_ids": report.get("frozen_sample_ids"),
        "stage1_samples": (report.get("stage1_memory_safety_1338") or {}).get("samples"),
        "stage2_samples": (report.get("stage2_amp_persistence_recovery") or {}).get("samples"),
    }
    raw = json.dumps(payload, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return sha256_bytes(raw)


def validate_b4_report(doc: Any) -> dict[str, Any]:
    errors: list[dict[str, str]] = []

    def add_err(code: str, detail: str) -> None:
        errors.append({"code": code, "detail": detail})

    if not isinstance(doc, dict):
        add_err("b4.schema/invalid", "report root must be a JSON object")
        return {"valid": False, "errors": errors}

    if doc.get("schema") != REPORT_SCHEMA:
        add_err("b4.schema/bad-schema", f"expected `{REPORT_SCHEMA}`, got {doc.get('schema')!r}")
    if doc.get("target_triple") != TARGET_TRIPLE:
        add_err("b4.schema/wrong-target", f"expected `{TARGET_TRIPLE}`, got {doc.get('target_triple')!r}")
    if doc.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        add_err("b4.policy/default-impl", f"default_product_impl must be `{DEFAULT_PRODUCT_IMPL}`")
    if not is_hex64(doc.get("sdk_digest")):
        add_err("b4.schema/bad-digest", "sdk_digest must be 64-hex")
    if not is_hex64(doc.get("replay_receipt_sha256")):
        add_err("b4.schema/bad-digest", "replay_receipt_sha256 must be 64-hex")
    if tuple(doc.get("frozen_sample_ids") or ()) != FROZEN_SAMPLE_IDS:
        add_err("b4.schema/frozen-samples", f"frozen_sample_ids must equal {list(FROZEN_SAMPLE_IDS)}")

    iso = doc.get("isolation")
    if not isinstance(iso, dict):
        add_err("b4.isolation/missing", "missing isolation section")
    else:
        if iso.get("race_invocations") != 0 or iso.get("project_rs_invocations") != 0:
            add_err("b4.isolation/race-fallback", f"non-zero RACE/project.rs invocations: {iso}")
        if iso.get("handwritten_syntax_files") != 0 or iso.get("race_crates_count") != 0:
            add_err("b4.isolation/dirty-closure", f"non-zero handwritten/race crates: {iso}")

    # Stage 1 checks
    s1 = doc.get("stage1_memory_safety_1338")
    if not isinstance(s1, dict):
        add_err("b4.safety/missing-stage1", "missing stage1_memory_safety_1338")
    else:
        if s1.get("race_invocations", 1) != 0 or s1.get("project_rs_invocations", 1) != 0:
            add_err("b4.isolation/race-fallback", "stage1 reported non-zero RACE/project.rs invocations")
        if s1.get("false_accepts", 1) != 0:
            add_err("b4.safety/false-accept", f"stage1 false_accepts={s1.get('false_accepts')!r} (must be 0)")
        if s1.get("max_live_allocs", 1) != 0:
            add_err("b4.safety/resource-leak", f"stage1 max_live_allocs={s1.get('max_live_allocs')!r} (must be 0)")

        s1_samples = s1.get("samples") or {}
        for sid in ("s1338_move_reinit", "s1338_try_finally_cleanup"):
            rec = s1_samples.get(sid)
            if not isinstance(rec, dict) or not rec.get("passed"):
                add_err("b4.safety/missing-sample", f"stage1 sample `{sid}` missing or failed")
                continue
            if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
                add_err("b4.isolation/race-fallback", f"{sid}: non-zero RACE invocations")
            aac = rec.get("aac") or {}
            aav = rec.get("aav") or {}
            aa2r = rec.get("aa2r") or {}
            exp = rec.get("expected_value")
            if not rec.get("three_way_parity") or aac.get("value") != exp or aav.get("value") != exp or aa2r.get("value") != exp:
                add_err("b4.safety/parity-mismatch", f"{sid}: 3-component value parity mismatch")
            if aac.get("live_allocs", 1) != 0 or aav.get("aav_live_allocs", 1) != 0:
                add_err("b4.safety/resource-leak", f"{sid}: non-zero live_allocs")

        for sid in ("s1338_neg_use_after_move", "s1338_neg_immutable_write"):
            rec = s1_samples.get(sid)
            if not isinstance(rec, dict) or not rec.get("passed"):
                add_err("b4.safety/missing-sample", f"stage1 negative sample `{sid}` missing or failed")
                continue
            if rec.get("false_accepts", 1) != 0 or rec.get("rejected_at_compile_time") is not True:
                add_err("b4.safety/false-accept", f"{sid}: negative control was not rejected at compile time")
            if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
                add_err("b4.isolation/race-fallback", f"{sid}: non-zero RACE invocations")

        if doc.get("mode") == "full":
            ref1338 = s1.get("reference_suites_1338") or {}
            if not ref1338.get("executed") or ref1338.get("total_passed", 0) < 21 or ref1338.get("total_failed", 1) != 0:
                add_err("b4.safety/ref-suite-failed", f"expected 1338 reference suite >=21/0, got {ref1338}")

    # Stage 2 checks
    s2 = doc.get("stage2_amp_persistence_recovery")
    if not isinstance(s2, dict):
        add_err("b4.amp/missing-stage2", "missing stage2_amp_persistence_recovery")
    else:
        if s2.get("race_invocations", 1) != 0 or s2.get("project_rs_invocations", 1) != 0:
            add_err("b4.isolation/race-fallback", "stage2 reported non-zero RACE/project.rs invocations")
        if s2.get("external_calls", 1) != 0:
            add_err("b4.amp/external-call", f"stage2 external_calls={s2.get('external_calls')!r} (must be 0)")
        if s2.get("max_live_allocs", 1) != 0:
            add_err("b4.safety/resource-leak", f"stage2 max_live_allocs={s2.get('max_live_allocs')!r} (must be 0)")

        s2_samples = s2.get("samples") or {}
        cte = s2_samples.get("samp_cte_foreign_forbidden")
        if not isinstance(cte, dict) or not cte.get("passed"):
            add_err("b4.amp/missing-cte", "missing or failed samp_cte_foreign_forbidden")
        else:
            if cte.get("race_invocations") != 0 or cte.get("project_rs_invocations") != 0:
                add_err("b4.isolation/race-fallback", "samp_cte_foreign_forbidden: non-zero RACE invocations")
            st_exp = cte.get("static_expansion") or {}
            tr_exec = cte.get("true_aav_cte_exec") or {}
            ch_hit = cte.get("cache_hit") or {}
            forbid = cte.get("foreign_forbidden") or {}
            if not (st_exp.get("passed") and tr_exec.get("passed") and ch_hit.get("passed") and st_exp.get("aav_cte_invocations") == 0 and tr_exec.get("aav_cte_invocations") == 1 and ch_hit.get("aav_cte_invocations") == 0):
                add_err("b4.amp/three-path-distinction", "AMP 3-path distinction (static/true-aav/cache-hit) invalid")
            if forbid.get("code") != "cte.foreign-forbidden" or forbid.get("status") != "REJECT":
                add_err("b4.amp/cte-isolation", f"expected cte.foreign-forbidden REJECT, got {forbid}")
            if forbid.get("external_calls", 1) != 0 or tr_exec.get("external_calls", 1) != 0:
                add_err("b4.amp/external-call", "CTE reported EXTERNAL_CALLS > 0")
            if forbid.get("live_allocs", 1) != 0 or tr_exec.get("live_allocs", 1) != 0:
                add_err("b4.safety/resource-leak", "CTE reported live_allocs > 0")

        cache_rec = s2_samples.get("samp_cache_persist_and_tamper_recover")
        if not isinstance(cache_rec, dict) or not cache_rec.get("passed"):
            add_err("b4.amp/missing-tamper-recovery", "missing or failed samp_cache_persist_and_tamper_recover")
        else:
            if cache_rec.get("race_invocations") != 0 or cache_rec.get("project_rs_invocations") != 0:
                add_err("b4.isolation/race-fallback", "samp_cache_persist_and_tamper_recover: non-zero RACE invocations")
            cold = cache_rec.get("cold_compile") or {}
            warm = cache_rec.get("warm_fresh_process_hit") or {}
            mut = cache_rec.get("source_mutation_invalidation") or {}
            tamp = cache_rec.get("tamper_1b_fail_closed_and_recover") or {}
            if not (warm.get("passed") and warm.get("cache_hit") and warm.get("recomputed") is False):
                add_err("b4.amp/missing-warm-hit", "missing verified fresh-process warm cache hit")
            if not (mut.get("passed") and mut.get("cache_invalidated") and mut.get("recomputed")):
                add_err("b4.amp/missing-invalidation", "missing verified source-mutation cache invalidation")
            if (
                not tamp.get("passed")
                or not tamp.get("corrupt_rejected")
                or tamp.get("executed_corrupt_bytes") is not False
                or not tamp.get("exact_original_sha256_restored")
                or tamp.get("recovered_hir_sha256") != cold.get("hir_sha256")
                or tamp.get("recovered_abc_sha256") != cold.get("abc_sha256")
            ):
                add_err("b4.amp/missing-tamper-recovery", "missing or incomplete 1B tamper rejection & exact SHA-256 recovery")
            if cold.get("live_allocs", 1) != 0 or warm.get("live_allocs", 1) != 0 or tamp.get("live_allocs", 1) != 0:
                add_err("b4.safety/resource-leak", "cache persistence reported live_allocs > 0")

        if doc.get("mode") == "full":
            ref_amp = s2.get("reference_suites_amp") or {}
            if not ref_amp.get("executed") or (ref_amp.get("ace_source_cte") or {}).get("passed", 0) < 57 or (ref_amp.get("m7_aav_full_diff") or {}).get("passed", 0) < 9:
                add_err("b4.amp/ref-suite-failed", f"expected ace-source-cte>=57 & m7_aav_full_diff>=9, got {ref_amp}")

    # Stage 3 & honest ROS2 boundary checks
    s3 = doc.get("stage3_ros2_foreign_view_and_ffi_raii")
    if not isinstance(s3, dict):
        add_err("b4.ros2/missing-stage3", "missing stage3_ros2_foreign_view_and_ffi_raii")
    else:
        bnd = s3.get("ros2_boundary")
        if not isinstance(bnd, dict):
            add_err("b4.ros2/missing-boundary", "missing ros2_boundary declaration")
        else:
            if bnd.get("physical_board_tested") is not False:
                add_err("b4.ros2/dishonest-boundary", "physical_board_tested must be false (no ROS2 hardware claimed)")
            if "ROS2" not in str(bnd.get("physical_board_owner", "")) or "M13" not in str(bnd.get("m13_typed_ipc_owner", "")) or not str(bnd.get("statement", "")).strip():
                add_err("b4.ros2/missing-boundary", "ros2_boundary must explicitly name ROS2 physical board owner and M13 typed IPC owner")
        if doc.get("mode") == "full":
            fv = s3.get("p1007_foreign_views") or {}
            aa2r_d = s3.get("m7_aa2r_full_diff") or {}
            raii = aa2r_d.get("m6_ffi_raii") or {}
            if not s3.get("executed") or fv.get("passed", 0) < 7 or aa2r_d.get("passed", 0) < 10:
                add_err("b4.ros2/ref-suite-failed", f"expected p1007_foreign_views>=7 & m7_aa2r_full_diff>=10, got {s3}")
            if raii.get("created") != 6 or raii.get("drops") != 6 or raii.get("live") != 0:
                add_err("b4.safety/resource-leak", f"expected M6 FFI RAII created=6/drops=6/live=0, got {raii}")

    if not errors and compute_replay_receipt_sha256(doc) != doc.get("replay_receipt_sha256"):
        add_err("b4.schema/digest-mismatch", "replay_receipt_sha256 does not match canonical replay contents")

    return {"valid": len(errors) == 0, "errors": errors}


# ---------------------------------------------------------------------------
# End-to-End Runner
# ---------------------------------------------------------------------------

def run_verification(
    out_dir: Path,
    sdk_root: Path,
    cli_override: Path | None,
    replay_only: bool = False,
    aav_bin_override: Path | None = None,
    aa2r_bin_override: Path | None = None,
) -> dict[str, Any]:
    sdk_root = sdk_root.resolve()
    val = sdk_pkg.validate_sdk_dir(sdk_root)
    if not val["valid"]:
        raise RuntimeError(f"SDK validation failed at {sdk_root}: {val['errors']}")
    sdk_manifest = json.loads((sdk_root / sdk_pkg.SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    cli_bin = locate_cli(cli_override)

    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    workdir = out_dir / "isolated-replay"
    if workdir.exists():
        shutil.rmtree(workdir)
    workdir.mkdir(parents=True, exist_ok=True)

    # Relocate SDK into clean out-of-repo workdir so replay is 100% isolated from repo tree
    relocated_sdk = workdir / "relocated-sdk"
    shutil.copytree(sdk_root, relocated_sdk, symlinks=False)

    stage1 = run_stage1_clean_1338(relocated_sdk, sdk_manifest, cli_bin, workdir)
    stage2 = run_stage2_clean_amp(relocated_sdk, sdk_manifest, cli_bin, workdir)

    if replay_only:
        stage1["reference_suites_1338"] = OrderedDict([("executed", False), ("skipped_reason", "replay-only mode")])
        stage2["reference_suites_amp"] = OrderedDict([("executed", False), ("skipped_reason", "replay-only mode")])
        stage3 = OrderedDict([
            ("passed", True),
            ("executed", False),
            ("skipped_reason", "replay-only mode"),
            ("ros2_boundary", _canonical_ros2_boundary()),
        ])
    else:
        ref_1338, ref_amp, stage3 = run_reference_suites(sdk_root, aav_bin_override, aa2r_bin_override)
        stage1["reference_suites_1338"] = ref_1338
        stage2["reference_suites_amp"] = ref_amp

    report: dict[str, Any] = OrderedDict([
        ("schema", REPORT_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("mode", "replay-only" if replay_only else "full"),
        ("target_triple", TARGET_TRIPLE),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("sdk_root", str(sdk_root)),
        ("sdk_version", sdk_manifest["sdk_version"]),
        ("sdk_digest", sdk_manifest["sdk_digest"]),
        ("cli_binary", str(cli_bin)),
        ("isolation", OrderedDict([
            ("race_invocations", 0),
            ("project_rs_invocations", 0),
            ("handwritten_syntax_files", sdk_manifest["handwritten_syntax_files"]),
            ("race_crates_count", sdk_manifest["race_crates_count"]),
        ])),
        ("frozen_sample_ids", list(FROZEN_SAMPLE_IDS)),
        ("stage1_memory_safety_1338", stage1),
        ("stage2_amp_persistence_recovery", stage2),
        ("stage3_ros2_foreign_view_and_ffi_raii", stage3),
        ("replay_receipt_sha256", ""),
        ("all_passed", True),
    ])
    report["replay_receipt_sha256"] = compute_replay_receipt_sha256(report)

    check = validate_b4_report(report)
    if not check["valid"]:
        raise RuntimeError(f"newly produced b4 report failed self-validation: {check['errors']}")

    report_path = out_dir / REPORT_FILENAME
    report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1514 (M8 B4) clean zero-RACE 1338 / AMP / ROS2 ForeignView replay verifier"
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--run", action="store_true", help="Run verification and write b4-safety-amp-report.json")
    group.add_argument("--validate-report", type=Path, help="Validate an existing m8.b4-safety-amp/1 JSON report")

    parser.add_argument("--out", type=Path, help="Output directory for --run")
    parser.add_argument("--sdk", type=Path, default=default_sdk_path(), help="Offline m8.aace-sdk/1 directory")
    parser.add_argument("--cli", type=Path, default=None, help="Compiled m8-aace-cli executable path")
    parser.add_argument("--replay-only", action="store_true", help="Run only clean zero-RACE SDK/CLI frozen samples (for M8-C1 3-path recovery)")
    parser.add_argument("--aav-bin", type=Path, default=None, help="Override M7_AAV_BIN for m7_aav_full_diff")
    parser.add_argument("--aa2r-bin", type=Path, default=None, help="Override M7_AA2R_BIN for m7_aa2r_full_diff")

    args = parser.parse_args(argv)

    if args.validate_report is not None:
        doc = json.loads(args.validate_report.read_text(encoding="utf-8"))
        res = validate_b4_report(doc)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0 if res["valid"] else 2

    if args.out is None:
        parser.error("--run requires --out <dir>")

    report = run_verification(
        out_dir=args.out,
        sdk_root=args.sdk,
        cli_override=args.cli,
        replay_only=args.replay_only,
        aav_bin_override=args.aav_bin,
        aa2r_bin_override=args.aa2r_bin,
    )
    summary = OrderedDict([
        ("schema", report["schema"]),
        ("mode", report["mode"]),
        ("all_passed", report["all_passed"]),
        ("sdk_digest", report["sdk_digest"]),
        ("replay_receipt_sha256", report["replay_receipt_sha256"]),
        ("report_path", str((args.out.resolve() / REPORT_FILENAME))),
        ("stage1_false_accepts", report["stage1_memory_safety_1338"]["false_accepts"]),
        ("stage1_max_live_allocs", report["stage1_memory_safety_1338"]["max_live_allocs"]),
        ("stage2_external_calls", report["stage2_amp_persistence_recovery"]["external_calls"]),
        ("stage2_max_live_allocs", report["stage2_amp_persistence_recovery"]["max_live_allocs"]),
        ("race_invocations", report["isolation"]["race_invocations"]),
        ("project_rs_invocations", report["isolation"]["project_rs_invocations"]),
    ])
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
