#!/usr/bin/env python3
"""PLAN-1515 (M8 C1): Three-Path Independent Recovery Full-Chain Drill on Spark Linux ARM64.

Executes three physically isolated, cache-cleared, independent recovery paths:
  1. `previous_ace` (`seed_kind = "previous_ace_binary"`):
       Starts from previous verified Gen(N-1) native ACE binary (`PLAN-1508` Gen1),
       compiles target M8 subject `S` (`s.abc` + static ELF64 `aac1053-compile.exe`),
       verifies `Gen2 == Gen3` 0-byte fixed point, compiles & runs Boot against the locked AAC profile,
       direct-AAC compiles `auto-parser-auto.elf` (`build_path="aac-direct-native-elf64"`,
       zero `rustc`/`a2r`/`ace-core`) & emits 5/5 `aac` frontend modules byte-exact,
       builds isolated `aav` & `aa2r`, assembles `sdk-path1`, passes `m8_isolation_audit`,
       runs all 5 `m8-aace-cli --ace-impl=auto` commands and `m8_b4_safety_amp_verify --replay-only`.
  2. `aa2r_zero_seed_rust_snapshot` (`seed_kind = "aa2r_offline_rust_snapshot"`):
       Starts from pure-Auto `aa2r/`-emitted 4-component 120-file zero-external-dep offline
       Rust workspace (`Cargo.lock` has 0 `source = `, zero RACE, zero manual `.rs` edits)
       in minimal `PATH` with ZERO Auto binaries and `CARGO_NET_OFFLINE=true`, runs
       `cargo build --offline --locked --release`, verifies `autoparser_recovered` 5/5
       byte-exact, `aa2r_recovered` 120/120 `gen1 == gen2`, and `aav_recovered` CTE/ABC,
       then compiles target M8 `S` & `auto-parser-auto.elf` using `aac_recovered` to
       converge to the 0-byte identical `target_candidate_digest`, assembles `sdk-path2`,
       passes `m8_isolation_audit`, and replays all 5 CLI commands + `M8-B4 --replay-only`.
  3. `frozen_compatible_race` (`seed_kind = "frozen_race_source_tag"`):
       Mounts frozen read-only Git tag `v0.6-M7` (`auto-lang@ec0e41fe152cca8fbc3209c75c796025e41bdeee`)
       in a temporary detached worktree inside `--out` (ALWAYS removed in `try/finally`,
       `leftover_worktrees == 0`), builds historical compatible `v0.6-M7` AACE via frozen
       `v0.6-M7` RACE, performs stepwise generational promotion (`v0.6-M7` -> stepping-stone
       `step1-aac.elf` with `Str == str` + `const_index` -> frozen `v0.6-M7` unmodified
       RACE crates promoting M8 Gen1 -> target M8 native static ELF64 convergence),
       assembles `sdk-path3`, passes `m8_isolation_audit`, and replays all 5 CLI commands +
       `M8-B4 --replay-only`.

Proves 0-byte convergence across all 3 paths (`target_candidate_digest`, all 6 core
artifacts, `sdk_digest`, `replay_receipt_sha256`, and all 3 replay sub-receipts),
runs 3 fail-closed negative controls (`missing_seed`, `missing_native_service`,
`tampered_seed_or_artifact`), and emits `three-path-recovery.json` conforming 100%
to `m8.three-path-recovery/1` (`m8_isolation_audit.py --validate-recovery`).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1515"
  mkdir -p "$P/tmp" "$P/m8-c1"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  python3 -B scripts/m8_c1_three_path_recovery.py --run --out "$P/m8-c1"
  python3 -B scripts/m8_c1_three_path_recovery.py --validate-receipt "$P/m8-c1/three-path-recovery.json"
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import time
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_b4_safety_amp_verify as b4_verify  # noqa: E402
import m8_isolation_audit as m8_audit  # noqa: E402
import m8_sdk_package as sdk_pkg  # noqa: E402

SCHEMA = m8_audit.THREE_PATH_RECOVERY_SCHEMA  # "m8.three-path-recovery/1"
RECEIPT_FILENAME = "three-path-recovery.json"
TARGET_TRIPLE = m8_audit.TARGET_TRIPLE  # "aarch64-unknown-linux-gnu"
DEFAULT_PRODUCT_IMPL = "RACE"

FROZEN_V06_M7_TAG = "v0.6-M7"
FROZEN_V06_M7_COMMIT = "ec0e41fe152cca8fbc3209c75c796025e41bdeee"
TARGET_M8_SDK_COMMIT = "10de5fcf47a0e3a56b673ee3e4fe5a02e2e9cb6d"

CORE_ARTIFACT_KEYS = (
    "aac1053_compile_exe",
    "auto_parser_auto_elf",
    "aav",
    "aa2r",
    "s_abc",
    "frontend_5_modules_aggregate",
)

NEGATIVE_CONTROL_IDS = (
    "missing_seed",
    "missing_native_service",
    "tampered_seed_or_artifact",
)

# Pure Auto CLI entry compiled directly by AAC alongside the 10 read-only
# `auto-parser-auto` modules (verbatim from `tests/aac-gen1/src/bin/gen-next.rs`).
APA_CLI_MAIN_SOURCE = r"""use app.grammar_frontend_gen.inspect_grammar_and_overlays
use app.grammar_frontend_gen.generate_aace_frontend_from_sources
use app.grammar_frontend_gen.gx_sha256_str
use app.grammar_frontend_gen.gx_blake3_str
use app.gx_crypto.gx_join
use std.env.get
use std.bytes.decode_utf8
use std.syscommon.read_region_bytes
use std.syscommon.encode_into
use std.syscommon.str_bytes_len
use std.syscommon.min_i
use std.sysplat_lnx.OPEN_READ
use std.sysplat_lnx.OPEN_WRITE
use std.sysplat_lnx.OPEN_CREATE
use std.sysplat_lnx.OPEN_TRUNCATE
use std.sysplat_lnx.buf_alloc
use std.sysplat_lnx.buf_free
use std.sysplat_lnx.pf_open
use std.sysplat_lnx.pf_read_some
use std.sysplat_lnx.pf_write_some
use std.sysplat_lnx.pf_flush
use std.sysplat_lnx.pf_close

fn is_utf8_cont(b int) bool {
    return b >= 128 && b < 192
}

fn utf8_lead_len(b int) int {
    if (b < 128) { return 1 }
    if (b < 224) { return 2 }
    if (b < 240) { return 3 }
    return 4
}

fn apa_read_file(path Str) Str {
    let h = pf_open(path, OPEN_READ())
    if (h <= 0) { return "" }
    let region = buf_alloc(16384)
    if (region < 0) {
        let _c = pf_close(h)
        return ""
    }
    var parts = List<Str>.new()
    var carry = List<int>.new()
    var done = 0
    for (done == 0) {
        let n = pf_read_some(h, region, 0, 16384)
        if (n <= 0) {
            done = 1
        } else {
            var chunk = List<int>.new()
            var ci = 0
            for (ci < carry.len()) {
                chunk.push(carry.get(ci))
                ci = ci + 1
            }
            carry = List<int>.new()
            if (read_region_bytes(region, 0, n, chunk) != 0) {
                done = -1
            } else {
                let clen = chunk.len()
                var split = clen
                var back = clen - 1
                var steps = 0
                for (back >= 0 && steps < 4 && is_utf8_cont(chunk.get(back))) {
                    back = back - 1
                    steps = steps + 1
                }
                if (back >= 0 && steps < 4) {
                    let need = utf8_lead_len(chunk.get(back))
                    if (clen - back < need) {
                        split = back
                    }
                }
                var k = split
                for (k < clen) {
                    carry.push(chunk.get(k))
                    k = k + 1
                }
                for (chunk.len() > split) {
                    let _drop = chunk.remove(chunk.len() - 1)
                }
                let dec = decode_utf8(chunk)
                is dec {
                    Some(s) -> { parts.push(s) }
                    None -> { done = -1 }
                }
            }
        }
    }
    if (done >= 0 && carry.len() > 0) {
        let dec = decode_utf8(carry)
        is dec {
            Some(s) -> { parts.push(s) }
            None -> { done = -1 }
        }
    }
    let _f = buf_free(region)
    let _c = pf_close(h)
    if (done < 0) { return "" }
    return gx_join(parts, parts.len())
}

fn apa_write_file(path Str, content Str) int {
    let h = pf_open(path, OPEN_WRITE() | OPEN_CREATE() | OPEN_TRUNCATE())
    if (h <= 0) { return -1 }
    let region = buf_alloc(32768)
    if (region < 0) {
        let _c = pf_close(h)
        return -1
    }
    let total = content.len()
    var ci = 0
    var status = 0
    for (ci < total && status == 0) {
        let stop = min_i(total, ci + 8000)
        let seg = content.slice(ci, stop).clone()
        let n = str_bytes_len(seg.clone())
        let _enc = encode_into(seg, region, 0)
        var wrote = 0
        for (wrote < n && status == 0) {
            let w = pf_write_some(h, region, wrote, n - wrote)
            if (w <= 0) { status = -1 } else { wrote = wrote + w }
        }
        ci = stop
    }
    let fl = pf_flush(h)
    let fr = buf_free(region)
    let cl = pf_close(h)
    if (status != 0 || fl < 0 || fr < 0 || cl < 0) { return -1 }
    return 0
}

fn main() int {
    let mode = get("APA_MODE")
    let in_path = get("APA_INPUT")
    let out_path = get("APA_OUTPUT")
    let input = apa_read_file(in_path)
    var res = ""
    if (mode == "inspect") {
        res = inspect_grammar_and_overlays(input)
    } else if (mode == "emit") {
        res = generate_aace_frontend_from_sources(input)
    } else if (mode == "sha256") {
        res = gx_sha256_str(input)
    } else if (mode == "blake3") {
        res = gx_blake3_str(input)
    } else {
        return 2
    }
    if (apa_write_file(out_path, res) != 0) { return 3 }
    return 0
}
"""


class RecoveryError(RuntimeError):
    """Structured fail-closed recovery admission/execution error."""

    def __init__(self, code: str, detail: str) -> None:
        super().__init__(f"{code}: {detail}")
        self.code = code
        self.detail = detail


# ---------------------------------------------------------------------------
# Basic deterministic hashing, hygiene, and Git helpers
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


def canonical_json_sha256(obj: Any) -> str:
    raw = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return sha256_bytes(raw)


def compute_target_candidate_digest(core_artifacts: dict[str, str]) -> str:
    """Canonical SHA-256 over the 6 deterministic target M8 candidate core digests."""
    for key in CORE_ARTIFACT_KEYS:
        if not is_hex64(core_artifacts.get(key)):
            raise RecoveryError(
                "m8.recovery/invalid-core-digest",
                f"missing or invalid 64-hex digest for core artifact `{key}`",
            )
    payload = {key: core_artifacts[key] for key in CORE_ARTIFACT_KEYS}
    return canonical_json_sha256({"schema": "m8.target-candidate/1", "artifacts": payload})


def count_symlinks(root: Path) -> int:
    if not root.exists():
        return 0
    total = 0
    if root.is_symlink():
        return 1
    for base, dirs, files in os.walk(root, followlinks=False):
        bp = Path(base)
        for name in dirs + files:
            if (bp / name).is_symlink():
                total += 1
    return total


def hash_directory_tree(root: Path, exclude_names: set[str] | None = None) -> tuple[str, int]:
    """Hash every regular file in `root` in sorted POSIX relative path order (forbids symlinks)."""
    exclude = exclude_names or set()
    entries: list[tuple[str, str]] = []
    for base, dirs, files in os.walk(root, followlinks=False):
        bp = Path(base)
        kept_dirs: list[str] = []
        for d in sorted(dirs):
            dp = bp / d
            if dp.is_symlink():
                raise RecoveryError("m8.recovery/symlink-forbidden", f"symlink dir inside {root}: {dp}")
            if d not in exclude:
                kept_dirs.append(d)
        dirs[:] = kept_dirs
        for fname in sorted(files):
            if fname in exclude:
                continue
            fp = bp / fname
            if fp.is_symlink():
                raise RecoveryError("m8.recovery/symlink-forbidden", f"symlink file inside {root}: {fp}")
            rel = fp.relative_to(root).as_posix()
            entries.append((rel, sha256_file(fp)))
    return m8_audit.aggregate_files_sha256(entries), len(entries)


def git_common_repo(repo_root: Path = REPO_ROOT) -> Path:
    """Resolve the primary auto-lang repository root (works from main repo or any worktree)."""
    out = m8_audit.git_output(repo_root, ["rev-parse", "--git-common-dir"])
    if out:
        p = Path(out)
        if not p.is_absolute():
            p = (repo_root / p).resolve()
        else:
            p = p.resolve()
        if p.name == ".git":
            return p.parent
    return repo_root.resolve()


def list_git_worktrees(repo_root: Path) -> list[Path]:
    out = m8_audit.git_output(repo_root, ["worktree", "list", "--porcelain"])
    if not out:
        return []
    paths: list[Path] = []
    for line in out.splitlines():
        if line.startswith("worktree "):
            paths.append(Path(line[len("worktree "):].strip()).resolve())
    return paths


def count_leftover_worktrees_under(repo_root: Path, out_dir: Path) -> int:
    out_resolved = out_dir.resolve()
    count = 0
    for wt in list_git_worktrees(repo_root):
        try:
            wt.relative_to(out_resolved)
            count += 1
        except ValueError:
            pass
    return count


def git_show_bytes(repo_root: Path, spec: str) -> bytes:
    proc = subprocess.run(
        ["git", "-C", str(repo_root), "show", spec],
        capture_output=True,
    )
    if proc.returncode != 0:
        raise RecoveryError("m8.recovery/git-show-failed", f"git show {spec}: {proc.stderr.decode('utf-8', 'replace')}")
    return proc.stdout


# ---------------------------------------------------------------------------
# Fail-closed seed & native-service admission gates
# ---------------------------------------------------------------------------

def admit_seed_binary(seed_path: Path, expected_sha256: str | None = None) -> dict[str, Any]:
    if not seed_path.exists() or seed_path.is_symlink() or not seed_path.is_file():
        raise RecoveryError("m8.recovery/missing-seed", f"seed binary missing or symlink: {seed_path}")
    raw = seed_path.read_bytes()
    info = sdk_pkg.inspect_elf64_bytes(raw)
    if not info.get("elf64_le") or info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
        raise RecoveryError("m8.recovery/invalid-seed", f"seed binary is not ELF64 EM_AARCH64: {info}")
    digest = sha256_bytes(raw)
    if expected_sha256 is not None and digest != expected_sha256:
        raise RecoveryError(
            "m8.recovery/tampered-seed",
            f"seed binary digest mismatch (expected {expected_sha256}, got {digest})",
        )
    return OrderedDict([
        ("path", str(seed_path.resolve())),
        ("size_bytes", len(raw)),
        ("sha256", digest),
        ("elf_machine", info["machine_name"]),
        ("static_elf", bool(info["static_elf"])),
    ])


def admit_seed_snapshot(snapshot_root: Path, expected_digest: str | None = None) -> dict[str, Any]:
    ws_dir = snapshot_root / "workspace"
    if not snapshot_root.is_dir() or snapshot_root.is_symlink() or not ws_dir.is_dir():
        raise RecoveryError("m8.recovery/missing-seed", f"zero-seed snapshot missing: {snapshot_root}")
    lock_path = ws_dir / "Cargo.lock"
    toml_path = ws_dir / "Cargo.toml"
    if not lock_path.is_file() or not toml_path.is_file():
        raise RecoveryError("m8.recovery/missing-seed", f"snapshot missing Cargo.toml or Cargo.lock: {ws_dir}")
    lock_text = lock_path.read_text(encoding="utf-8")
    if "source = " in lock_text:
        raise RecoveryError("m8.recovery/external-dep-forbidden", "zero-seed snapshot Cargo.lock contains external crate sources")
    for crate in ("aa2r_recovered", "aav_recovered", "autoparser_recovered", "aac_recovered"):
        if not (ws_dir / crate / "Cargo.toml").is_file():
            raise RecoveryError("m8.recovery/missing-seed", f"snapshot missing crate `{crate}`")
    # Audit snapshot workspace for zero handwritten syntax / RACE crates / symlinks
    audit = m8_audit.audit_clean_closure(ws_dir)
    if not audit["passed"]:
        raise RecoveryError("m8.recovery/dirty-snapshot", f"zero-seed snapshot failed isolation audit: {audit['violations']}")
    digest, files_count = hash_directory_tree(ws_dir, exclude_names={"target"})
    if expected_digest is not None and digest != expected_digest:
        raise RecoveryError(
            "m8.recovery/tampered-seed",
            f"zero-seed snapshot digest mismatch (expected {expected_digest}, got {digest})",
        )
    return OrderedDict([
        ("path", str(snapshot_root.resolve())),
        ("workspace_files_count", files_count),
        ("seed_digest", digest),
        ("cargo_lock_sha256", sha256_file(lock_path)),
        ("external_sources_count", 0),
        ("symlinks_found", audit["stats"]["symlinks_found"]),
    ])


def admit_native_services(bridge_bin: Path, lld_bin: Path, runtime_lib: Path) -> dict[str, Any]:
    for label, p in (
        ("ace-aac-bridge (SVC-05)", bridge_bin),
        ("ld.lld (SVC-06)", lld_bin),
        ("libace_collections_runtime.a (SVC-06)", runtime_lib),
    ):
        if not p.exists() or p.is_symlink() or not p.is_file():
            raise RecoveryError("m8.recovery/missing-native-service", f"required native service missing: {label} at `{p}`")
    b_info = sdk_pkg.inspect_elf64_bytes(bridge_bin.read_bytes())
    if not b_info.get("elf64_le") or b_info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
        raise RecoveryError("m8.recovery/invalid-native-service", f"bridge binary invalid ELF64 AArch64: {b_info}")
    ar_info = sdk_pkg.inspect_archive_bytes(runtime_lib.read_bytes())
    if not ar_info.get("valid_archive") or not ar_info.get("all_aarch64"):
        raise RecoveryError("m8.recovery/invalid-native-service", f"runtime archive invalid AArch64 archive: {ar_info}")
    return OrderedDict([
        ("bridge_path", str(bridge_bin.resolve())),
        ("bridge_sha256", sha256_file(bridge_bin)),
        ("lld_path", str(lld_bin.resolve())),
        ("runtime_lib_path", str(runtime_lib.resolve())),
        ("runtime_lib_sha256", sha256_file(runtime_lib)),
    ])


# ---------------------------------------------------------------------------
# Pure-Auto AAC compiler invocation & deterministic AQ01/AR01 + ld.lld linker
# ---------------------------------------------------------------------------

def parse_abc_header_caps(abc: bytes) -> tuple[bytes, int, int, list[str]]:
    if len(abc) < 34:
        raise RecoveryError("m8.recovery/invalid-abc", f"ABC payload too short ({len(abc)} bytes)")
    magic = abc[:4]
    ver, prof, _flags, _res = struct.unpack_from("<HHHH", abc, 4)
    n_caps = struct.unpack_from("<H", abc, 32)[0]
    pos = 34
    caps: list[str] = []
    for _ in range(n_caps):
        slen = struct.unpack_from("<H", abc, pos)[0]
        pos += 2
        caps.append(abc[pos : pos + slen].decode("utf-8"))
        pos += slen
    return magic, ver, prof, caps


def compile_auto_project(
    aac_exe: Path,
    project_dir: Path,
    inventory: list[str],
    out_abc: Path,
    out_report: Path,
    steps: int = 2000000000,
) -> tuple[bytes, int]:
    """Invoke an Auto AAC compiler executable in a clean environment (`env_clear`)."""
    out_abc.parent.mkdir(parents=True, exist_ok=True)
    out_report.parent.mkdir(parents=True, exist_ok=True)
    if out_abc.exists():
        out_abc.unlink()
    if out_report.exists():
        out_report.unlink()
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": str(steps),
        "AAC1047_PROJECT": str(project_dir),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": "\n".join(inventory),
        "AAC1047_OUTPUT": str(out_report),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": "mir",
        "AAC1055_ABC": str(out_abc),
    }
    t0 = time.monotonic()
    proc = subprocess.run(
        [str(aac_exe)],
        cwd=str(project_dir),
        env=env,
        capture_output=True,
        text=True,
    )
    elapsed_ms = int((time.monotonic() - t0) * 1000)
    if proc.returncode != 0:
        raise RecoveryError(
            "m8.recovery/aac-compile-failed",
            f"{aac_exe.name} exited rc={proc.returncode} after {elapsed_ms}ms: {proc.stderr.strip()[:400]}",
        )
    b4_verify.assert_zero_mn_coll_leaks(proc.stderr, f"aac({aac_exe.name})")
    if not out_report.is_file():
        raise RecoveryError("m8.recovery/aac-compile-failed", f"missing compile report {out_report}")
    rep = out_report.read_text(encoding="utf-8").strip()
    if not out_abc.is_file():
        raise RecoveryError("m8.recovery/aac-compile-failed", f"no ABC emitted; report={rep[:300]!r}")
    abc_bytes = out_abc.read_bytes()
    expected_rep = f"MIR aac.base-mir/1 {len(abc_bytes)}"
    if rep != expected_rep:
        raise RecoveryError("m8.recovery/aac-compile-failed", f"unexpected report {rep!r} != {expected_rep!r}")
    return abc_bytes, elapsed_ms


def bridge_and_link_static_elf64(
    abc_bytes: bytes,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_lib: Path,
    work_dir: Path,
    out_elf: Path,
    owner: str,
    lang_nonce: int = 0,
) -> dict[str, Any]:
    """Lower checked ABC through `ace-aac-bridge --worker` (AQ01/AR01) and link
    a deterministic static EM_AARCH64 ELF64 (`ld.lld --entry=_start -static --build-id=none --gc-sections`)."""
    admit_native_services(bridge_bin, lld_bin, runtime_lib)

    t0 = time.monotonic()
    abc_hash = b4_verify.blake3_hash(abc_bytes)
    _magic, _ver, _prof, caps = parse_abc_header_caps(abc_bytes)
    mir_schema, _mode, _abi, _exec = b4_verify._route_abc_profile(abc_bytes)

    req = {
        "id": list(abc_hash[:16]),
        "mode": "native_hosted_collections",
        "domains": {
            "build": TARGET_TRIPLE,
            "host": TARGET_TRIPLE,
            "target": TARGET_TRIPLE,
            "abi": "mn.collections.cell/3",
            "execution": "native-hosted-collections",
        },
        "inputs": {
            "source": list(abc_hash),
            "grammar": list(b4_verify.blake3_hash(b"m8-c1-grammar-v1")),
            "passes": list(b4_verify.blake3_hash(b"m8-c1-passes-v1")),
            "stdlib": list(b4_verify.blake3_hash(b"m8-c1-stdlib-v1")),
            "dependencies": list(b4_verify.blake3_hash(b"m8-c1-deps-v1")),
        },
        "owner": owner,
        "mir_schema": mir_schema,
        "options": {
            "remaining_ms": 180000,
            "lang_nonce": lang_nonce,
        },
        "capabilities": caps,
        "globals": [],
        "initializers": [],
    }
    meta = json.dumps(req, separators=(",", ":")).encode("utf-8")
    frame = (
        b"AQ01"
        + struct.pack("<II", len(meta), len(abc_bytes))
        + b4_verify._aq01_body_hash(meta, abc_bytes)
        + meta
        + abc_bytes
    )
    bp = subprocess.run([str(bridge_bin), "--worker"], input=frame, capture_output=True)
    if bp.returncode != 0:
        raise RecoveryError(
            "m8.recovery/bridge-failed",
            f"bridge exited {bp.returncode}: {bp.stderr.decode('utf-8', 'replace')[:400]}",
        )
    resp = bp.stdout
    if len(resp) < 44 or resp[:4] != b"AR01":
        raise RecoveryError("m8.recovery/bridge-failed", f"invalid AR01 frame ({len(resp)} bytes)")
    r_ml, r_pl = struct.unpack_from("<II", resp, 4)
    if 44 + r_ml + r_pl != len(resp):
        raise RecoveryError("m8.recovery/bridge-failed", "AR01 length mismatch")
    r_meta = resp[44 : 44 + r_ml]
    r_pay = resp[44 + r_ml :]
    if resp[12:44] != b4_verify._aq01_body_hash(r_meta, r_pay):
        raise RecoveryError("m8.recovery/bridge-failed", "AR01 checksum mismatch")
    parsed = json.loads(r_meta.decode("utf-8"))
    outcome = parsed.get("outcome", {})
    if outcome.get("status") != "objects":
        raise RecoveryError("m8.recovery/bridge-rejected", f"bridge rejected ABC: {outcome}")
    bridge_ms = int((time.monotonic() - t0) * 1000)

    t_link = time.monotonic()
    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True, exist_ok=True)
    rem = r_pay
    units_objs: list[tuple[str, bytes]] = []
    for u in outcome["units"]:
        ul = int(u["len"])
        ob = rem[:ul]
        rem = rem[ul:]
        if list(b4_verify.blake3_hash(ob)) != u["hash"]:
            raise RecoveryError("m8.recovery/bridge-corrupt", f"object hash mismatch for {u['symbol']}")
        units_objs.append((u["symbol"], ob))
    wrap_meta = outcome["wrapper"]
    if len(rem) != int(wrap_meta["len"]) or list(b4_verify.blake3_hash(rem)) != wrap_meta["hash"]:
        raise RecoveryError("m8.recovery/bridge-corrupt", "wrapper hash mismatch")

    objs: list[Path] = []
    wp = work_dir / "00-ac_start.o"
    wp.write_bytes(rem)
    objs.append(wp)
    for idx, (sym, ob) in enumerate(units_objs, start=1):
        safe = re.sub(r"[^A-Za-z0-9_]", "_", sym)
        op = work_dir / f"{idx:04d}-{safe}.o"
        op.write_bytes(ob)
        objs.append(op)

    out_elf.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(lld_bin),
        "--entry=_start",
        "-static",
        "--build-id=none",
        "--gc-sections",
        "-o",
        str(out_elf),
        *(str(x) for x in objs),
        str(runtime_lib),
    ]
    lp = subprocess.run(cmd, capture_output=True, text=True)
    if lp.returncode != 0:
        raise RecoveryError("m8.recovery/link-failed", f"ld.lld failed: {lp.stderr.strip()[:500]}")
    out_elf.chmod(0o755)
    link_ms = int((time.monotonic() - t_link) * 1000)

    # Reclaim object staging directory to keep artifacts lean & clean
    shutil.rmtree(work_dir, ignore_errors=True)

    elf_bytes = out_elf.read_bytes()
    info = sdk_pkg.inspect_elf64_bytes(elf_bytes)
    if not info.get("static_elf") or info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
        raise RecoveryError("m8.recovery/invalid-elf", f"linked binary failed static EM_AARCH64 audit: {info}")
    return OrderedDict([
        ("elf_path", str(out_elf)),
        ("elf_bytes", len(elf_bytes)),
        ("elf_sha256", sha256_bytes(elf_bytes)),
        ("static_elf_aarch64", True),
        ("units_count", len(units_objs)),
        ("bridge_ms", bridge_ms),
        ("link_ms", link_ms),
    ])


# ---------------------------------------------------------------------------
# Subject materialization (target M8 S, Boot, auto-parser-auto, and v0.6-M7 step1)
# ---------------------------------------------------------------------------

def _collect_reachable_std_modules(app_sources: list[str], repo_root: Path) -> dict[str, str]:
    catalog: dict[str, str] = {}
    for sub in (repo_root / "stdlib/ace/asm", repo_root / "stdlib/ace/sys"):
        if sub.is_dir():
            for f in sorted(sub.glob("*.at")):
                if f.stem.startswith("sysplat_win") or f.stem.startswith("sysplat_mac"):
                    continue
                catalog[f.stem] = f.read_text(encoding="utf-8")

    queue: list[str] = []

    def scan(src: str) -> None:
        code = m8_audit.strip_comments_and_strings(src)
        for m in re.findall(r"\bstd(?:\.|::)([A-Za-z0-9_]+)", code):
            queue.append(m)
        for grp in re.findall(r"\bstd(?:\.|::)\{([^}]*)\}", code):
            for part in grp.split(","):
                m = re.match(r"\s*([A-Za-z0-9_]+)", part)
                if m:
                    queue.append(m.group(1))

    for src in app_sources:
        scan(src)
    keep: dict[str, str] = {}
    while queue:
        name = queue.pop()
        if name in keep or name not in catalog:
            continue
        keep[name] = catalog[name]
        scan(catalog[name])
    return keep


def _build_inventory(project_dir: Path) -> list[str]:
    inv = [f.stem for f in sorted(project_dir.glob("*.at")) if f.stem != "main"]
    std_dir = project_dir / "std"
    if std_dir.is_dir():
        for f in sorted(std_dir.glob("*.at")):
            inv.append(f"std/{f.stem}")
    inv.sort()
    inv.insert(0, "main")
    return inv


def materialize_target_m8_subject(
    dest_dir: Path,
    template_s_project: Path,
    frontend_5_dir: Path | None = None,
) -> list[str]:
    """Materialize the exact 58-module M8 SDK compiler subject `S_m8_sdk` in `dest_dir`,
    optionally substituting the freshly generated 5/5 `aac` frontend modules produced by
    the current recovery path (and verifying 0 handwritten syntax files)."""
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    shutil.copytree(template_s_project, dest_dir, symlinks=False)

    # Strictly forbid any handwritten syntax file from entering S
    for hw in m8_audit.HANDWRITTEN_SYNTAX_FILES:
        if (dest_dir / hw).exists():
            raise RecoveryError("m8.recovery/handwritten-syntax", f"forbidden handwritten syntax in S: {hw}")

    if frontend_5_dir is not None:
        for fname in sdk_pkg.GENERATED_FRONTEND_FILES:
            src = frontend_5_dir / fname
            if not src.is_file():
                raise RecoveryError("m8.recovery/missing-frontend", f"missing generated frontend module {src}")
            shutil.copy2(src, dest_dir / fname, follow_symlinks=False)

    return _build_inventory(dest_dir)


def materialize_boot_subject(
    dest_dir: Path,
    template_boot_project: Path,
    frontend_5_dir: Path | None = None,
) -> list[str]:
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    shutil.copytree(template_boot_project, dest_dir, symlinks=False)
    for hw in m8_audit.HANDWRITTEN_SYNTAX_FILES:
        if (dest_dir / hw).exists():
            raise RecoveryError("m8.recovery/handwritten-syntax", f"forbidden handwritten syntax in Boot: {hw}")
    if frontend_5_dir is not None:
        for fname in sdk_pkg.GENERATED_FRONTEND_FILES:
            src = frontend_5_dir / fname
            if not src.is_file():
                raise RecoveryError("m8.recovery/missing-frontend", f"missing generated frontend module {src}")
            shutil.copy2(src, dest_dir / fname, follow_symlinks=False)
    return _build_inventory(dest_dir)


def materialize_auto_parser_auto_project(
    dest_dir: Path,
    auto_parser_root: Path,
    repo_root: Path = REPO_ROOT,
) -> list[str]:
    """Materialize the 10 read-only `auto-parser-auto` pure-Auto modules + `APA_CLI_MAIN_SOURCE`."""
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)
    src_root = auto_parser_root / "bootstrap/auto-parser-auto"
    if not src_root.is_dir():
        raise RecoveryError("m8.recovery/missing-autoparser", f"missing read-only auto-parser-auto dir: {src_root}")
    for fname in m8_audit.PLAN022_AUTOPARSER_MODULES:
        src = src_root / fname
        raw = src.read_text(encoding="utf-8")
        if "\r" in raw:
            raise RecoveryError("m8.recovery/bad-source", f"{fname} must be LF-only")
        if "use std." in raw:
            raise RecoveryError("m8.recovery/bad-source", f"{fname} must have zero std.* imports")
        (dest_dir / fname).write_text(raw, encoding="utf-8")
    (dest_dir / "main.at").write_text(APA_CLI_MAIN_SOURCE, encoding="utf-8")
    std_dir = dest_dir / "std"
    std_dir.mkdir(parents=True, exist_ok=True)
    for mname, msrc in sorted(_collect_reachable_std_modules([APA_CLI_MAIN_SOURCE], repo_root).items()):
        (std_dir / f"{mname}.at").write_text(msrc, encoding="utf-8")
    return _build_inventory(dest_dir)


def parse_emitted_frontend_modules(raw: str) -> dict[str, str]:
    modules: dict[str, str] = {}
    cur_name: str | None = None
    cur_lines: list[str] = []
    for line in raw.splitlines(keepends=True):
        if line.startswith("=== MODULE ") and line.endswith(" ===\n"):
            cur_name = line[len("=== MODULE ") : -len(" ===\n")]
            cur_lines = []
        elif line.startswith("=== END MODULE ") and line.endswith(" ===\n"):
            end_name = line[len("=== END MODULE ") : -len(" ===\n")]
            if cur_name != end_name:
                raise RecoveryError("m8.recovery/bad-frontend-output", f"mismatched module end {end_name} vs {cur_name}")
            modules[cur_name] = "".join(cur_lines)
            cur_name = None
            cur_lines = []
        elif cur_name is not None:
            cur_lines.append(line)
    return modules


def run_auto_parser_auto_emit_aac(
    apa_elf: Path,
    grammar_path: Path,
    out_dir: Path,
    locked_aac_dir: Path,
) -> dict[str, Any]:
    """Run direct-AAC `auto-parser-auto.elf` (`APA_MODE=emit`) on `grammars/auto-source.at`
    and assert 5/5 emitted `aac` frontend modules are byte-exact vs locked fixtures."""
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    req_path = out_dir / "aac-profile.req"
    raw_out_path = out_dir / "aac-emitted.txt"
    grammar_src = grammar_path.read_text(encoding="utf-8")
    req_path.write_text(f"PROFILE:aac\n---GRAMMAR---\n{grammar_src}", encoding="utf-8")

    # Smoke check SHA-256("abc") first
    smoke_in = out_dir / "smoke.in"
    smoke_out = out_dir / "smoke.out"
    smoke_in.write_bytes(b"abc")
    sp = subprocess.run(
        [str(apa_elf)],
        env={"APA_MODE": "sha256", "APA_INPUT": str(smoke_in), "APA_OUTPUT": str(smoke_out)},
        capture_output=True,
        text=True,
    )
    if sp.returncode != 0 or smoke_out.read_text(encoding="utf-8").strip() != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad":
        raise RecoveryError("m8.recovery/autoparser-smoke-failed", f"auto-parser-auto sha256 smoke failed: rc={sp.returncode}")

    t0 = time.monotonic()
    ep = subprocess.run(
        [str(apa_elf)],
        env={"APA_MODE": "emit", "APA_INPUT": str(req_path), "APA_OUTPUT": str(raw_out_path)},
        capture_output=True,
        text=True,
    )
    emit_ms = int((time.monotonic() - t0) * 1000)
    if ep.returncode != 0:
        raise RecoveryError("m8.recovery/autoparser-emit-failed", f"auto-parser-auto emit rc={ep.returncode}: {ep.stderr}")
    b4_verify.assert_zero_mn_coll_leaks(ep.stderr, "auto-parser-auto.elf")

    mods = parse_emitted_frontend_modules(raw_out_path.read_text(encoding="utf-8"))
    if len(mods) != 5:
        raise RecoveryError("m8.recovery/autoparser-emit-failed", f"expected 5 frontend modules, got {len(mods)}")

    fe_dir = out_dir / "aac"
    fe_dir.mkdir(parents=True, exist_ok=True)
    per_mod: dict[str, str] = OrderedDict()
    entries: list[dict[str, Any]] = []
    for fname in sdk_pkg.GENERATED_FRONTEND_FILES:
        if fname not in mods:
            raise RecoveryError("m8.recovery/autoparser-emit-failed", f"missing emitted module {fname}")
        data = mods[fname].encode("utf-8")
        (fe_dir / fname).write_bytes(data)
        got_sha = sha256_bytes(data)
        want_sha = sha256_file(locked_aac_dir / fname)
        if got_sha != want_sha:
            raise RecoveryError(
                "m8.recovery/frontend-mismatch",
                f"emitted {fname} sha={got_sha} != locked {want_sha}",
            )
        per_mod[fname] = got_sha
        entries.append({"rel_path": f"frontend/aac/{fname}", "sha256": got_sha})
    agg_sha = sdk_pkg.aggregate_entries_sha256(entries)
    return OrderedDict([
        ("modules_count", 5),
        ("byte_exact_vs_locked", True),
        ("frontend_dir", str(fe_dir)),
        ("aggregate_sha256", agg_sha),
        ("modules_sha256", per_mod),
        ("emit_ms", emit_ms),
    ])


# ---------------------------------------------------------------------------
# Isolated SDK assembly + M8 isolation audit + 5 CLI commands + M8-B4 replay
# ---------------------------------------------------------------------------

def run_sdk_cli_and_b4_replays(
    path_dir: Path,
    path_label: str,
    aac_elf: Path,
    bridge_bin: Path,
    aav_bin: Path,
    aa2r_bin: Path,
    apa_elf: Path,
    runtime_dev_dir: Path,
    cli_bin: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Assemble isolated `sdk-<path_label>`, run `m8_isolation_audit.py --audit-closure`,
    run all 5 `m8-aace-cli --ace-impl=auto` commands, and run `m8_b4_safety_amp_verify.py --replay-only`."""
    sdk_dir = path_dir / f"sdk-{path_label}"
    t0 = time.monotonic()
    sdk_info = sdk_pkg.build_sdk(
        out_dir=sdk_dir,
        aac_bin=aac_elf,
        bridge_bin=bridge_bin,
        aav_bin=aav_bin,
        aa2r_bin=aa2r_bin,
        apa_bin=apa_elf,
        runtime_dir=runtime_dev_dir,
        sdk_version="0.6.0-m8.1",
        repo_root=repo_root,
    )
    audit = m8_audit.audit_clean_closure(sdk_dir, out_dir=path_dir / "sdk-audit")
    if not audit["passed"] or audit["violations_count"] != 0 or audit["stats"]["symlinks_found"] != 0:
        raise RecoveryError("m8.recovery/sdk-audit-failed", f"SDK isolation audit failed: {audit}")

    # Relocate SDK into clean path-local CLI replay workdir (under `<out>/replays/<path_label>` so
    # `m8-aace-cli`'s strict `aace.cache/race-collision` guard never sees `"race"` in the cache path).
    replay_root = path_dir.parent / "replays" / path_label
    cli_work = replay_root / "cli-replay"
    if cli_work.exists():
        shutil.rmtree(cli_work)
    cli_work.mkdir(parents=True, exist_ok=True)
    rel_sdk = cli_work / "relocated-sdk"
    shutil.copytree(sdk_dir, rel_sdk, symlinks=False)

    proj_dir = cli_work / "user-project"
    proj_dir.mkdir(parents=True, exist_ok=True)
    (proj_dir / "main.at").write_text(
        "use app.util.compute\n"
        "fn main() int {\n"
        "    let base = 10\n"
        "    return compute(base, 4) + 2\n"
        "}\n",
        encoding="utf-8",
    )
    (proj_dir / "util.at").write_text(
        "pub fn compute(a int, b int) int {\n"
        "    var acc = 0\n"
        "    var i = 0\n"
        "    for (i < b) {\n"
        "        acc = acc + a\n"
        "        i = i + 1\n"
        "    }\n"
        "    return acc\n"
        "}\n",
        encoding="utf-8",
    )
    bad_proj = cli_work / "invalid-project"
    bad_proj.mkdir(parents=True, exist_ok=True)
    (bad_proj / "main.at").write_text(
        "use app.util.broken\nfn main() int { return broken() }\n",
        encoding="utf-8",
    )
    (bad_proj / "util.at").write_text(
        "pub fn broken() int { return no_such_ident }\n",
        encoding="utf-8",
    )

    aace_cache = cli_work / "aace-cache"
    race_cache = cli_work / "race-cache"
    common = [
        "--ace-impl=auto",
        "--sdk-root", str(rel_sdk),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    def check_zero_race(rec: dict[str, Any], cmd: str) -> None:
        if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
            raise RecoveryError("m8.recovery/race-fallback", f"{path_label} CLI `{cmd}` leaked RACE: {rec}")

    rc, chk_ok, stderr = sdk_pkg._run_cli(cli_bin, [*common, "check", "--project", str(proj_dir)], cli_work)
    if rc != 0 or not chk_ok.get("ok") or chk_ok.get("verdict") != "clean":
        raise RecoveryError("m8.recovery/cli-check-failed", f"check rc={rc}: {chk_ok} stderr={stderr}")
    check_zero_race(chk_ok, "check")

    rc_bad, chk_bad, _ = sdk_pkg._run_cli(cli_bin, [*common, "check", "--project", str(bad_proj)], cli_work)
    if rc_bad == 0 or chk_bad.get("verdict") != "diagnostics" or not chk_bad.get("diagnostics"):
        raise RecoveryError("m8.recovery/cli-check-invalid-failed", f"check invalid rc={rc_bad}: {chk_bad}")
    check_zero_race(chk_bad, "check_invalid")

    rc, run_rec, stderr = sdk_pkg._run_cli(cli_bin, [*common, "run", "--project", str(proj_dir)], cli_work)
    if rc != 0 or not run_rec.get("ok") or run_rec.get("aav_result") != "i32:42" or run_rec.get("aav_live_allocs") != 0:
        raise RecoveryError("m8.recovery/cli-run-failed", f"run rc={rc}: {run_rec} stderr={stderr}")
    check_zero_race(run_rec, "run")

    built_elf = cli_work / "out-bin/app.elf"
    rc, build_rec, stderr = sdk_pkg._run_cli(
        cli_bin,
        [*common, "build", "--project", str(proj_dir), "--out", str(built_elf), "--verify-run"],
        cli_work,
    )
    if rc != 0 or not build_rec.get("ok") or build_rec.get("verify_run_exit_code") != 42 or not build_rec.get("elf_static_aarch64"):
        raise RecoveryError("m8.recovery/cli-build-failed", f"build rc={rc}: {build_rec} stderr={stderr}")
    check_zero_race(build_rec, "build")

    rust_out = cli_work / "out-rust-proj"
    rc, rust_rec, stderr = sdk_pkg._run_cli(
        cli_bin,
        [*common, "emit-rust", "--project", str(proj_dir), "--out-dir", str(rust_out), "--cargo-build-and-run"],
        cli_work,
    )
    if (
        rc != 0
        or not rust_rec.get("ok")
        or not rust_rec.get("cargo_build_ok")
        or rust_rec.get("run_exit_code") != 0
        or rust_rec.get("run_stdout") != "value:42"
    ):
        raise RecoveryError("m8.recovery/cli-emit-rust-failed", f"emit-rust rc={rc}: {rust_rec} stderr={stderr}")
    check_zero_race(rust_rec, "emit-rust")

    fe_out = cli_work / "gen-frontend-aac"
    rc, fe_rec, stderr = sdk_pkg._run_cli(
        cli_bin,
        [*common, "gen-frontend", "--profile", "aac", "--out-dir", str(fe_out)],
        cli_work,
    )
    if rc != 0 or not fe_rec.get("ok") or len(fe_rec.get("modules", {})) != 5:
        raise RecoveryError("m8.recovery/cli-gen-frontend-failed", f"gen-frontend rc={rc}: {fe_rec} stderr={stderr}")
    check_zero_race(fe_rec, "gen-frontend")
    fe_mod_shas: dict[str, str] = OrderedDict()
    for fname in sdk_pkg.GENERATED_FRONTEND_FILES:
        got_sha = sha256_file(fe_out / fname)
        want_sha = sha256_file(rel_sdk / "frontend/aac" / fname)
        if got_sha != want_sha:
            raise RecoveryError("m8.recovery/cli-frontend-mismatch", f"{fname}: {got_sha} != {want_sha}")
        fe_mod_shas[fname] = got_sha

    if race_cache.exists() and any(race_cache.rglob("*")):
        raise RecoveryError("m8.recovery/race-cache-touched", f"RACE cache touched during {path_label}")

    canonical_product_payload = OrderedDict([
        ("sdk_digest", sdk_info["sdk_digest"]),
        ("check_clean", OrderedDict([
            ("verdict", chk_ok["verdict"]),
            ("hir_sha256", chk_ok["hir_sha256"]),
        ])),
        ("check_invalid", OrderedDict([
            ("verdict", chk_bad["verdict"]),
            ("diagnostics_count", len(chk_bad.get("diagnostics", []))),
        ])),
        ("run", OrderedDict([
            ("abc_sha256", run_rec["abc_sha256"]),
            ("aav_result", run_rec["aav_result"]),
            ("aav_live_allocs", run_rec["aav_live_allocs"]),
        ])),
        ("build", OrderedDict([
            ("abc_sha256", build_rec["abc_sha256"]),
            ("elf_sha256", sha256_file(built_elf)),
            ("verify_run_exit_code", build_rec["verify_run_exit_code"]),
            ("elf_static_aarch64", build_rec["elf_static_aarch64"]),
        ])),
        ("emit_rust", OrderedDict([
            ("run_exit_code", rust_rec["run_exit_code"]),
            ("run_stdout", rust_rec["run_stdout"]),
            ("cargo_build_ok", rust_rec["cargo_build_ok"]),
        ])),
        ("gen_frontend_aac", fe_mod_shas),
    ])
    product_sha256 = canonical_json_sha256(canonical_product_payload)

    # Run M8-B4 1338 memory safety + AMP persistence/recovery replay-only verifier!
    b4_out_dir = replay_root / "b4-replay"
    b4_report = b4_verify.run_verification(
        out_dir=b4_out_dir,
        sdk_root=sdk_dir,
        cli_override=cli_bin,
        replay_only=True,
    )
    b4_val = b4_verify.validate_b4_report(b4_report)
    if not b4_val["valid"]:
        raise RecoveryError("m8.recovery/b4-replay-failed", f"B4 replay invalid: {b4_val['errors']}")

    s1 = b4_report["stage1_memory_safety_1338"]
    s2 = b4_report["stage2_amp_persistence_recovery"]
    s1_sha = canonical_json_sha256(s1["samples"])
    s2_sha = canonical_json_sha256(s2["samples"])
    elapsed_ms = int((time.monotonic() - t0) * 1000)

    return OrderedDict([
        ("sdk_dir", str(sdk_dir)),
        ("sdk_digest", sdk_info["sdk_digest"]),
        ("isolation_audit", OrderedDict([
            ("passed", True),
            ("files_scanned", audit["stats"]["files_scanned"]),
            ("symlinks_found", audit["stats"]["symlinks_found"]),
            ("violations_count", audit["violations_count"]),
        ])),
        ("cli_5_commands_passed", True),
        ("replay_receipt_sha256", b4_report["replay_receipt_sha256"]),
        ("replay_receipts", OrderedDict([
            ("product", OrderedDict([
                ("passed", True),
                ("cases_passed", 6),  # check(clean)+check(invalid)+run+build+emit-rust+gen-frontend
                ("sha256", product_sha256),
                ("race_invocations", 0),
                ("project_rs_invocations", 0),
            ])),
            ("memory_safety_1338", OrderedDict([
                ("passed", True),
                ("cases_passed", len(s1["samples"])),
                ("false_accepts", s1["false_accepts"]),
                ("max_live_allocs", s1["max_live_allocs"]),
                ("sha256", s1_sha),
                ("race_invocations", s1["race_invocations"]),
                ("project_rs_invocations", s1["project_rs_invocations"]),
            ])),
            ("amp_persistence", OrderedDict([
                ("passed", True),
                ("cases_passed", len(s2["samples"])),
                ("external_calls", s2["external_calls"]),
                ("max_live_allocs", s2["max_live_allocs"]),
                ("sha256", s2_sha),
                ("race_invocations", s2["race_invocations"]),
                ("project_rs_invocations", s2["project_rs_invocations"]),
            ])),
        ])),
        ("b4_report_path", str(b4_out_dir / b4_verify.REPORT_FILENAME)),
        ("elapsed_ms", elapsed_ms),
    ])


def _prepare_path_aav_and_aa2r(
    tools_dir: Path,
    prepare_aav_bin: Path,
    prepare_aa2r_bin: Path,
    runtime_dev_lib: Path,
    lld_bin: Path,
) -> tuple[Path, Path, int]:
    """Build clean isolated static ELF64 `aav` and `aa2r` inside `tools_dir`."""
    t0 = time.monotonic()
    aav_dir = tools_dir / "aav"
    aa2r_dir = tools_dir / "aa2r"
    for d in (aav_dir, aa2r_dir):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env["ACE_AAC_COLLECTIONS_LIB"] = str(runtime_dev_lib.resolve())
    env["ACE_LINUX_ELF_LINKER"] = str(lld_bin.resolve())
    env["CARGO_NET_OFFLINE"] = "true"
    env["RUSTC_WRAPPER"] = ""
    env["CARGO_BUILD_JOBS"] = "2"

    p_aav = subprocess.run([str(prepare_aav_bin), str(aav_dir)], env=env, capture_output=True, text=True)
    if p_aav.returncode != 0 or not (aav_dir / "aav").is_file():
        raise RecoveryError("m8.recovery/aav-build-failed", f"prepare_m7_aav failed: {p_aav.stderr[-500:]}")
    p_aa2r = subprocess.run([str(prepare_aa2r_bin), str(aa2r_dir)], env=env, capture_output=True, text=True)
    if p_aa2r.returncode != 0 or not (aa2r_dir / "aa2r").is_file():
        raise RecoveryError("m8.recovery/aa2r-build-failed", f"prepare_m7_aa2r failed: {p_aa2r.stderr[-500:]}")

    aav_bin = aav_dir / "aav"
    aa2r_bin = aa2r_dir / "aa2r"
    for name, bin_p in (("aav", aav_bin), ("aa2r", aa2r_bin)):
        info = sdk_pkg.inspect_elf64_bytes(bin_p.read_bytes())
        if not info.get("static_elf") or info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
            raise RecoveryError("m8.recovery/invalid-tool-elf", f"{name} is not static EM_AARCH64 ELF64: {info}")
    return aav_bin, aa2r_bin, int((time.monotonic() - t0) * 1000)


# ---------------------------------------------------------------------------
# Path 1: Previous Verified ACE Binary (`previous_ace`)
# ---------------------------------------------------------------------------

def run_path1_previous_ace(
    path_dir: Path,
    previous_ace_bin: Path,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_release_lib: Path,
    runtime_dev_dir: Path,
    prepare_aav_bin: Path,
    prepare_aa2r_bin: Path,
    cli_bin: Path,
    template_s_project: Path,
    template_boot_project: Path,
    auto_parser_root: Path,
    skip_gen3: bool = False,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    t_total = time.monotonic()
    if path_dir.exists():
        shutil.rmtree(path_dir)
    path_dir.mkdir(parents=True, exist_ok=True)
    stages: list[dict[str, Any]] = []

    # 1. Admit Gen(N-1) previous verified ACE binary
    t0 = time.monotonic()
    seed_info = admit_seed_binary(previous_ace_bin)
    # Copy seed into isolated path directory so path1 never mutates external files
    local_seed = path_dir / "seed/previous-ace.exe"
    local_seed.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(previous_ace_bin, local_seed, follow_symlinks=False)
    local_seed.chmod(0o755)
    # Verify frontend-id of previous ACE binary
    fid_out = path_dir / "seed/frontend-id.txt"
    fp = subprocess.run(
        [str(local_seed)],
        env={"AAC1047_HIR": "frontend-id", "AAC1047_OUTPUT": str(fid_out)},
        capture_output=True,
        text=True,
    )
    if fp.returncode != 0 or "generated-auto-av" not in fid_out.read_text(encoding="utf-8"):
        raise RecoveryError("m8.recovery/seed-frontend-id", "previous ACE seed does not report generated-auto-av")
    stages.append(OrderedDict([
        ("name", "admit-previous-ace-seed"),
        ("status", "pass"),
        ("seed_sha256", seed_info["sha256"]),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path1] seed admitted: {seed_info['sha256'][:16]} ({seed_info['size_bytes']} B)", flush=True)

    # 2. Direct-AAC compile `auto-parser-auto.elf` with previous ACE binary & emit 5/5 frontend modules
    t0 = time.monotonic()
    apa_proj = path_dir / "apa-project"
    apa_inv = materialize_auto_parser_auto_project(apa_proj, auto_parser_root, repo_root)
    apa_abc, apa_compile_ms = compile_auto_project(
        local_seed, apa_proj, apa_inv, path_dir / "generator/apa.abc", path_dir / "generator/apa.report.txt"
    )
    apa_link = bridge_and_link_static_elf64(
        apa_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "generator/link",
        path_dir / "generator/auto-parser-auto.elf",
        owner="aac1508.auto-parser-auto",
    )
    apa_elf = Path(apa_link["elf_path"])
    fe_res = run_auto_parser_auto_emit_aac(
        apa_elf,
        repo_root / "grammars/auto-source.at",
        path_dir / "frontend-emit",
        repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac",
    )
    stages.append(OrderedDict([
        ("name", "direct-aac-compile-auto-parser-auto-and-emit-5-modules"),
        ("status", "pass"),
        ("build_path", "aac-direct-native-elf64"),
        ("rustc_invoked", False),
        ("a2r_invoked", False),
        ("ace_core_invoked", False),
        ("apa_abc_sha256", sha256_bytes(apa_abc)),
        ("apa_elf_sha256", apa_link["elf_sha256"]),
        ("frontend_aggregate_sha256", fe_res["aggregate_sha256"]),
        ("compile_ms", apa_compile_ms),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path1] auto-parser-auto.elf ready ({apa_link['elf_sha256'][:16]}), 5/5 frontend byte-exact!", flush=True)

    # 3. Compile target M8 subject `S_m8_sdk`:
    #    Historical seed -> Gen1, then Gen1 -> Gen2 (so when target S has evolved past the
    #    historical seed, Gen2 is compiled by the new target compiler itself, and Step 5
    #    verifies the true Gen2 == Gen3 0-byte fixed point!).
    t0 = time.monotonic()
    s1_proj = path_dir / "gen1/s-project"
    s1_inv = materialize_target_m8_subject(s1_proj, template_s_project, Path(fe_res["frontend_dir"]))
    gen1_abc, gen1_compile_ms = compile_auto_project(
        local_seed, s1_proj, s1_inv, path_dir / "gen1/s.abc", path_dir / "gen1/compile-report.txt"
    )
    gen1_link = bridge_and_link_static_elf64(
        gen1_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "gen1/link",
        path_dir / "gen1/aac1053-compile.exe",
        owner="aac1054.gen-next",
    )
    gen1_elf = Path(gen1_link["elf_path"])
    print(f"[path1] Gen1 aac1053-compile.exe ready ({gen1_link['elf_sha256'][:16]}) in {gen1_compile_ms}ms!", flush=True)

    # Gen1 compiles Gen2 (`S_m8_sdk`) and target `auto-parser-auto.elf` (matching current-source Path 2/3!)
    s_proj = path_dir / "gen2/s-project"
    s_inv = materialize_target_m8_subject(s_proj, template_s_project, Path(fe_res["frontend_dir"]))
    gen2_abc, gen2_compile_ms = compile_auto_project(
        gen1_elf, s_proj, s_inv, path_dir / "gen2/s.abc", path_dir / "gen2/compile-report.txt"
    )
    gen2_link = bridge_and_link_static_elf64(
        gen2_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "gen2/link",
        path_dir / "gen2/aac1053-compile.exe",
        owner="aac1054.gen-next",
    )
    gen2_elf = Path(gen2_link["elf_path"])
    apa_abc, apa_compile_ms = compile_auto_project(
        gen1_elf, apa_proj, apa_inv, path_dir / "generator/apa-gen2.abc", path_dir / "generator/apa-gen2.report.txt"
    )
    apa_link = bridge_and_link_static_elf64(
        apa_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "generator/link-gen2",
        path_dir / "generator/auto-parser-auto.elf",
        owner="aac1508.auto-parser-auto",
    )
    apa_elf = Path(apa_link["elf_path"])
    fe_res = run_auto_parser_auto_emit_aac(
        apa_elf,
        repo_root / "grammars/auto-source.at",
        path_dir / "frontend-emit-gen2",
        repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac",
    )
    stages.append(OrderedDict([
        ("name", "compile-target-m8-gen2"),
        ("status", "pass"),
        ("gen1_aac_elf_sha256", gen1_link["elf_sha256"]),
        ("s_abc_bytes", len(gen2_abc)),
        ("s_abc_sha256", sha256_bytes(gen2_abc)),
        ("aac_elf_bytes", gen2_link["elf_bytes"]),
        ("aac_elf_sha256", gen2_link["elf_sha256"]),
        ("apa_gen2_elf_sha256", apa_link["elf_sha256"]),
        ("compile_ms", gen2_compile_ms),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path1] Gen2 aac1053-compile.exe ready ({gen2_link['elf_sha256'][:16]}, apa={apa_link['elf_sha256'][:16]}) in {gen2_compile_ms}ms!", flush=True)

    # 4. Compile & execute Boot against the same independent oracle as Windows.
    from m7_bootstrap_verify import expected_boot_exit
    expected_boot = expected_boot_exit(repo_root)
    t0 = time.monotonic()
    boot_proj = path_dir / "boot/s-project"
    boot_inv = materialize_boot_subject(boot_proj, template_boot_project, Path(fe_res["frontend_dir"]))
    boot_abc, boot_compile_ms = compile_auto_project(
        local_seed, boot_proj, boot_inv, path_dir / "boot/s.abc", path_dir / "boot/compile-report.txt"
    )
    boot_nonce = 0x5150_1515_1508_0001
    boot_link = bridge_and_link_static_elf64(
        boot_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "boot/link",
        path_dir / "boot/aac1054-gen2.exe",
        owner="aac1054.gen-next",
        lang_nonce=boot_nonce,
    )
    boot_run = subprocess.run([boot_link["elf_path"]], env={}, capture_output=True, text=True)
    b4_verify.assert_zero_mn_coll_leaks(boot_run.stderr, "path1.boot")
    observed_boot = None
    nonce_prefix = f"MN-LANG-EXIT {boot_nonce:016x} "
    for line in boot_run.stderr.splitlines():
        if line.startswith(nonce_prefix):
            bits = int(line[len(nonce_prefix) :].strip(), 16)
            if (bits & 0xFF) == (boot_run.returncode & 0xFF):
                observed_boot = bits if bits < 0x80000000 else bits - 0x100000000
    if observed_boot != expected_boot:
        raise RecoveryError(
            "m8.recovery/boot-exit-mismatch",
            f"Boot exit {observed_boot} != expected {expected_boot} (rc={boot_run.returncode}, stderr={boot_run.stderr!r})",
        )
    stages.append(OrderedDict([
        ("name", "compile-and-verify-boot"),
        ("status", "pass"),
        ("boot_abc_sha256", sha256_bytes(boot_abc)),
        ("boot_elf_sha256", boot_link["elf_sha256"]),
        ("boot_exit", observed_boot),
        ("compile_ms", boot_compile_ms),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path1] Boot verified: exit={observed_boot} ({boot_link['elf_sha256'][:16]})!", flush=True)

    # 5. Gen2 -> Gen3 0-byte fixed-point self-compilation using static ELF64 Gen2!
    t0 = time.monotonic()
    if skip_gen3:
        # Fast dev mode: verify Gen2 compiles auto-parser-auto.elf to 0-byte identical ELF
        g3_apa_abc, g3_ms = compile_auto_project(
            gen2_elf, apa_proj, apa_inv, path_dir / "gen3/apa.abc", path_dir / "gen3/apa.report.txt"
        )
        if sha256_bytes(g3_apa_abc) != sha256_bytes(apa_abc):
            raise RecoveryError("m8.recovery/gen3-mismatch", "Gen2 auto-parser-auto ABC diverged from Gen1")
        gen2_eq_gen3 = True
        gen3_detail = OrderedDict([
            ("mode", "fast-generator-fixed-point"),
            ("gen3_apa_abc_sha256", sha256_bytes(g3_apa_abc)),
            ("compile_ms", g3_ms),
        ])
    else:
        g3_proj = path_dir / "gen3/s-project"
        g3_inv = materialize_target_m8_subject(g3_proj, template_s_project, Path(fe_res["frontend_dir"]))
        gen3_abc, gen3_compile_ms = compile_auto_project(
            gen2_elf, g3_proj, g3_inv, path_dir / "gen3/s.abc", path_dir / "gen3/compile-report.txt"
        )
        gen3_link = bridge_and_link_static_elf64(
            gen3_abc,
            bridge_bin,
            lld_bin,
            runtime_release_lib,
            path_dir / "gen3/link",
            path_dir / "gen3/aac1053-compile.exe",
            owner="aac1054.gen-next",
        )
        if sha256_bytes(gen3_abc) != sha256_bytes(gen2_abc) or gen3_link["elf_sha256"] != gen2_link["elf_sha256"]:
            raise RecoveryError(
                "m8.recovery/gen2-ne-gen3",
                f"Gen2 != Gen3 fixed point mismatch: abc=({sha256_bytes(gen2_abc)},{sha256_bytes(gen3_abc)}) elf=({gen2_link['elf_sha256']},{gen3_link['elf_sha256']})",
            )
        gen2_eq_gen3 = True
        gen3_detail = OrderedDict([
            ("mode", "full-self-compile-gen2-to-gen3"),
            ("gen3_s_abc_sha256", sha256_bytes(gen3_abc)),
            ("gen3_aac_elf_sha256", gen3_link["elf_sha256"]),
            ("compile_ms", gen3_compile_ms),
        ])
    stages.append(OrderedDict([
        ("name", "gen2-eq-gen3-fixed-point"),
        ("status", "pass"),
        ("zero_byte_diff", gen2_eq_gen3),
        *gen3_detail.items(),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path1] Gen2 == Gen3 0-byte fixed-point verified ({gen3_detail['mode']})!", flush=True)

    # 6. Build isolated `aav` & `aa2r` static ELF64
    aav_bin, aa2r_bin, tools_ms = _prepare_path_aav_and_aa2r(
        path_dir / "tools",
        prepare_aav_bin,
        prepare_aa2r_bin,
        runtime_dev_dir / "libace_collections_runtime.a",
        lld_bin,
    )
    stages.append(OrderedDict([
        ("name", "build-isolated-aav-and-aa2r"),
        ("status", "pass"),
        ("aav_sha256", sha256_file(aav_bin)),
        ("aa2r_sha256", sha256_file(aa2r_bin)),
        ("elapsed_ms", tools_ms),
    ]))

    # 7. Assemble `sdk-path1`, audit closure, run 5 CLI commands + M8-B4 replay-only
    replay = run_sdk_cli_and_b4_replays(
        path_dir,
        "path1",
        gen2_elf,
        bridge_bin,
        aav_bin,
        aa2r_bin,
        apa_elf,
        runtime_dev_dir,
        cli_bin,
        repo_root=repo_root,
    )
    stages.append(OrderedDict([
        ("name", "assemble-sdk-audit-and-replay"),
        ("status", "pass"),
        ("sdk_digest", replay["sdk_digest"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("elapsed_ms", replay["elapsed_ms"]),
    ]))

    core_artifacts = OrderedDict([
        ("aac1053_compile_exe", gen2_link["elf_sha256"]),
        ("auto_parser_auto_elf", apa_link["elf_sha256"]),
        ("aav", sha256_file(aav_bin)),
        ("aa2r", sha256_file(aa2r_bin)),
        ("s_abc", sha256_bytes(gen2_abc)),
        ("frontend_5_modules_aggregate", fe_res["aggregate_sha256"]),
    ])
    produced_digest = compute_target_candidate_digest(core_artifacts)

    return OrderedDict([
        ("isolated_env", True),
        ("cache_cleared", True),
        ("workdir", str(path_dir)),
        ("seed_kind", "previous_ace_binary"),
        ("seed_digest", seed_info["sha256"]),
        ("seed_detail", seed_info),
        ("gen2_eq_gen3_zero_diff", gen2_eq_gen3),
        ("core_artifacts_sha256", core_artifacts),
        ("produced_candidate_digest", produced_digest),
        ("sdk_digest", replay["sdk_digest"]),
        ("sdk_dir", replay["sdk_dir"]),
        ("isolation_audit", replay["isolation_audit"]),
        ("cli_5_commands_passed", replay["cli_5_commands_passed"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("replay_receipts", replay["replay_receipts"]),
        ("b4_report_path", replay["b4_report_path"]),
        ("symlinks_found", count_symlinks(path_dir)),
        ("stages", stages),
        ("total_elapsed_ms", int((time.monotonic() - t_total) * 1000)),
    ])


# ---------------------------------------------------------------------------
# Path 2: AA2R Zero-Auto-Seed Offline Rust Snapshot (`aa2r_zero_seed_rust_snapshot`)
# ---------------------------------------------------------------------------

def run_path2_aa2r_zero_seed(
    path_dir: Path,
    seed_snapshot_root: Path,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_release_lib: Path,
    runtime_dev_dir: Path,
    prepare_aav_bin: Path,
    prepare_aa2r_bin: Path,
    cli_bin: Path,
    template_s_project: Path,
    auto_parser_root: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    t_total = time.monotonic()
    if path_dir.exists():
        shutil.rmtree(path_dir)
    path_dir.mkdir(parents=True, exist_ok=True)
    stages: list[dict[str, Any]] = []

    # 1. Admit zero-seed offline Rust snapshot (120 files, 0 external deps, 0 RACE, 0 symlinks)
    t0 = time.monotonic()
    snap_info = admit_seed_snapshot(seed_snapshot_root)
    ws_dir = path_dir / "zero-seed-workspace"
    shutil.copytree(seed_snapshot_root / "workspace", ws_dir, symlinks=False)
    stages.append(OrderedDict([
        ("name", "admit-aa2r-zero-seed-snapshot"),
        ("status", "pass"),
        ("seed_digest", snap_info["seed_digest"]),
        ("workspace_files_count", snap_info["workspace_files_count"]),
        ("external_sources_count", 0),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path2] zero-seed snapshot admitted: {snap_info['seed_digest'][:16]} ({snap_info['workspace_files_count']} files)", flush=True)

    # 2. Build all 4 recovered binaries in minimal PATH with ZERO Auto binaries & CARGO_NET_OFFLINE=true!
    t0 = time.monotonic()
    cargo_bin_dir = str((Path.home() / ".cargo/bin").resolve())
    minimal_path = f"{cargo_bin_dir}:/usr/bin:/bin"
    # Verify ZERO Auto binaries exist on minimal_path
    for d in minimal_path.split(":"):
        dp = Path(d)
        for auto_bin in ("aac1053-compile.exe", "aav", "aa2r", "auto-parser-auto.elf"):
            if (dp / auto_bin).exists():
                raise RecoveryError("m8.recovery/auto-bin-in-path", f"Auto binary `{auto_bin}` found in minimal PATH `{dp}`")
    tmp_dir = path_dir / "tmp"
    tmp_dir.mkdir(parents=True, exist_ok=True)
    build_env = {
        "HOME": str(Path.home()),
        "PATH": minimal_path,
        "TMPDIR": str(tmp_dir),
        "CARGO_NET_OFFLINE": "true",
        "CARGO_BUILD_JOBS": "4",
        "RUSTC_WRAPPER": "",
        "LC_ALL": "C",
    }
    bd = subprocess.run(
        ["cargo", "build", "--offline", "--locked", "--release"],
        cwd=str(ws_dir),
        env=build_env,
        capture_output=True,
        text=True,
    )
    if bd.returncode != 0:
        raise RecoveryError("m8.recovery/zero-seed-build-failed", f"cargo build failed:\n{bd.stderr[-1000:]}")
    rec_aa2r = ws_dir / "target/release/aa2r_recovered"
    rec_aav = ws_dir / "target/release/aav_recovered"
    rec_ap = ws_dir / "target/release/autoparser_recovered"
    rec_aac = ws_dir / "target/release/aac_recovered"
    for b in (rec_aa2r, rec_aav, rec_ap, rec_aac):
        if not b.is_file():
            raise RecoveryError("m8.recovery/zero-seed-build-failed", f"missing recovered binary {b}")
    build_ms = int((time.monotonic() - t0) * 1000)
    stages.append(OrderedDict([
        ("name", "cargo-build-offline-locked-release"),
        ("status", "pass"),
        ("minimal_path", minimal_path),
        ("zero_auto_binaries_in_path", True),
        ("recovered_binaries_sha256", OrderedDict([
            ("aa2r_recovered", sha256_file(rec_aa2r)),
            ("aav_recovered", sha256_file(rec_aav)),
            ("autoparser_recovered", sha256_file(rec_ap)),
            ("aac_recovered", sha256_file(rec_aac)),
        ])),
        ("elapsed_ms", build_ms),
    ]))
    print(f"[path2] zero-seed offline release build succeeded in {build_ms}ms!", flush=True)

    # 3. Verify `autoparser_recovered` emits 5/5 `aac` frontend modules byte-exact & `aa2r_recovered` gen1 == gen2!
    t0 = time.monotonic()
    ap_ver_dir = path_dir / "recovered-frontend-emit"
    ap_ver_dir.mkdir(parents=True, exist_ok=True)
    grammar_src = (repo_root / "grammars/auto-source.at").read_text(encoding="utf-8")
    ap_req = ap_ver_dir / "aac-profile.req"
    ap_out = ap_ver_dir / "aac-emitted.txt"
    ap_req.write_text(f"PROFILE:aac\n---GRAMMAR---\n{grammar_src}", encoding="utf-8")
    ap_proc = subprocess.run([str(rec_ap), "emit", str(ap_req), str(ap_out)], capture_output=True, text=True)
    if ap_proc.returncode != 0:
        raise RecoveryError("m8.recovery/autoparser-rec-failed", f"autoparser_recovered failed: {ap_proc.stderr}")
    rec_mods = parse_emitted_frontend_modules(ap_out.read_text(encoding="utf-8"))
    rec_fe_dir = ap_ver_dir / "aac"
    rec_fe_dir.mkdir(parents=True, exist_ok=True)
    locked_dir = repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac"
    rec_fe_entries: list[dict[str, Any]] = []
    for fname in sdk_pkg.GENERATED_FRONTEND_FILES:
        data = rec_mods[fname].encode("utf-8")
        (rec_fe_dir / fname).write_bytes(data)
        if sha256_bytes(data) != sha256_file(locked_dir / fname):
            raise RecoveryError("m8.recovery/frontend-mismatch", f"autoparser_recovered {fname} diverged")
        rec_fe_entries.append({"rel_path": f"frontend/aac/{fname}", "sha256": sha256_bytes(data)})
    rec_fe_agg = sdk_pkg.aggregate_entries_sha256(rec_fe_entries)

    # Verify `aa2r_recovered` re-emits all 4 closures (120/120 files gen1 == gen2 byte-exact)
    hirs_dir = seed_snapshot_root / "hirs"
    gen2_emitted = path_dir / "aa2r-gen2-verify"
    gen2_emitted.mkdir(parents=True, exist_ok=True)
    gen2_files_checked = 0
    for crate, hname in (
        ("aa2r_recovered", "aa2r-closure.hir"),
        ("aav_recovered", "aav-closure.hir"),
        ("autoparser_recovered", "autoparser-closure.hir"),
        ("aac_recovered", "aac-closure.hir"),
    ):
        g2_crate = gen2_emitted / crate
        em = subprocess.run([str(rec_aa2r), "emit", str(hirs_dir / hname), str(g2_crate)], capture_output=True, text=True)
        if em.returncode != 0:
            raise RecoveryError("m8.recovery/aa2r-rec-failed", f"aa2r_recovered emit {crate} failed: {em.stderr}")
        h1, n1 = hash_directory_tree(ws_dir / crate)
        h2, n2 = hash_directory_tree(g2_crate)
        if h1 != h2 or n1 != n2:
            raise RecoveryError("m8.recovery/aa2r-gen2-mismatch", f"aa2r_recovered gen1 != gen2 for {crate}")
        gen2_files_checked += n1

    stages.append(OrderedDict([
        ("name", "verify-recovered-autoparser-and-aa2r-fixed-point"),
        ("status", "pass"),
        ("autoparser_5_modules_byte_exact", True),
        ("autoparser_frontend_aggregate_sha256", rec_fe_agg),
        ("aa2r_gen1_eq_gen2_files", gen2_files_checked),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path2] autoparser_recovered 5/5 byte-exact + aa2r_recovered {gen2_files_checked}/{gen2_files_checked} gen1==gen2!", flush=True)

    # 4. Use `aac_recovered` to compile target M8 `S_m8_sdk` & `auto-parser-auto.elf`!
    t0 = time.monotonic()
    apa_proj = path_dir / "apa-project"
    apa_inv = materialize_auto_parser_auto_project(apa_proj, auto_parser_root, repo_root)
    apa_abc, apa_compile_ms = compile_auto_project(
        rec_aac, apa_proj, apa_inv, path_dir / "generator/apa.abc", path_dir / "generator/apa.report.txt"
    )
    apa_link = bridge_and_link_static_elf64(
        apa_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "generator/link",
        path_dir / "generator/auto-parser-auto.elf",
        owner="aac1508.auto-parser-auto",
    )
    apa_elf = Path(apa_link["elf_path"])
    fe_res = run_auto_parser_auto_emit_aac(
        apa_elf,
        repo_root / "grammars/auto-source.at",
        path_dir / "frontend-emit",
        locked_dir,
    )

    s_proj = path_dir / "target-aac/s-project"
    s_inv = materialize_target_m8_subject(s_proj, template_s_project, Path(fe_res["frontend_dir"]))
    target_abc, target_compile_ms = compile_auto_project(
        rec_aac, s_proj, s_inv, path_dir / "target-aac/s.abc", path_dir / "target-aac/compile-report.txt"
    )
    target_link = bridge_and_link_static_elf64(
        target_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "target-aac/link",
        path_dir / "target-aac/aac1053-compile.exe",
        owner="aac1054.gen-next",
    )
    target_aac_elf = Path(target_link["elf_path"])
    stages.append(OrderedDict([
        ("name", "aac-recovered-compile-target-m8"),
        ("status", "pass"),
        ("s_abc_bytes", len(target_abc)),
        ("s_abc_sha256", sha256_bytes(target_abc)),
        ("aac_elf_bytes", target_link["elf_bytes"]),
        ("aac_elf_sha256", target_link["elf_sha256"]),
        ("apa_elf_sha256", apa_link["elf_sha256"]),
        ("frontend_aggregate_sha256", fe_res["aggregate_sha256"]),
        ("apa_compile_ms", apa_compile_ms),
        ("s_compile_ms", target_compile_ms),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path2] aac_recovered converged: s.abc={sha256_bytes(target_abc)[:16]} aac={target_link['elf_sha256'][:16]}!", flush=True)

    # 5. Build isolated `aav` & `aa2r` static ELF64
    aav_bin, aa2r_bin, tools_ms = _prepare_path_aav_and_aa2r(
        path_dir / "tools",
        prepare_aav_bin,
        prepare_aa2r_bin,
        runtime_dev_dir / "libace_collections_runtime.a",
        lld_bin,
    )
    stages.append(OrderedDict([
        ("name", "build-isolated-aav-and-aa2r"),
        ("status", "pass"),
        ("aav_sha256", sha256_file(aav_bin)),
        ("aa2r_sha256", sha256_file(aa2r_bin)),
        ("elapsed_ms", tools_ms),
    ]))

    # 6. Assemble `sdk-path2`, audit closure, run 5 CLI commands + M8-B4 replay-only
    replay = run_sdk_cli_and_b4_replays(
        path_dir,
        "path2",
        target_aac_elf,
        bridge_bin,
        aav_bin,
        aa2r_bin,
        apa_elf,
        runtime_dev_dir,
        cli_bin,
        repo_root=repo_root,
    )
    stages.append(OrderedDict([
        ("name", "assemble-sdk-audit-and-replay"),
        ("status", "pass"),
        ("sdk_digest", replay["sdk_digest"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("elapsed_ms", replay["elapsed_ms"]),
    ]))

    core_artifacts = OrderedDict([
        ("aac1053_compile_exe", target_link["elf_sha256"]),
        ("auto_parser_auto_elf", apa_link["elf_sha256"]),
        ("aav", sha256_file(aav_bin)),
        ("aa2r", sha256_file(aa2r_bin)),
        ("s_abc", sha256_bytes(target_abc)),
        ("frontend_5_modules_aggregate", fe_res["aggregate_sha256"]),
    ])
    produced_digest = compute_target_candidate_digest(core_artifacts)

    return OrderedDict([
        ("isolated_env", True),
        ("cache_cleared", True),
        ("workdir", str(path_dir)),
        ("seed_kind", "aa2r_offline_rust_snapshot"),
        ("seed_digest", snap_info["seed_digest"]),
        ("seed_detail", snap_info),
        ("zero_auto_binaries", True),
        ("zero_handwritten_race", True),
        ("core_artifacts_sha256", core_artifacts),
        ("produced_candidate_digest", produced_digest),
        ("sdk_digest", replay["sdk_digest"]),
        ("sdk_dir", replay["sdk_dir"]),
        ("isolation_audit", replay["isolation_audit"]),
        ("cli_5_commands_passed", replay["cli_5_commands_passed"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("replay_receipts", replay["replay_receipts"]),
        ("b4_report_path", replay["b4_report_path"]),
        ("symlinks_found", count_symlinks(path_dir)),
        ("stages", stages),
        ("total_elapsed_ms", int((time.monotonic() - t_total) * 1000)),
    ])


# ---------------------------------------------------------------------------
# Path 3: Frozen Compatible RACE (`frozen_compatible_race`, tag `v0.6-M7`)
# ---------------------------------------------------------------------------

def guard_fresh_worktree_target(path_dir: Path, wt_path: Path, main_repo: Path) -> Path:
    """PLAN-1522 §5.3: enforce a fresh, non-symlink, strictly-scoped worktree mount path.

    Never deletes pre-existing paths; refuses pre-existing paths, symlinks, paths outside
    `path_dir`, or paths already registered in `git worktree list`.
    """
    if not path_dir.is_dir() or path_dir.is_symlink():
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-root",
            f"dedicated worktree root must be an existing non-symlink dir: {path_dir}",
        )
    root_resolved = path_dir.resolve()
    if wt_path.is_symlink():
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-target",
            f"symlink worktree target forbidden (zero removal): {wt_path}",
        )
    # Check intermediate parent symlinks between path_dir and wt_path
    cur = wt_path.parent
    while True:
        if cur.is_symlink():
            raise RecoveryError(
                "m8.recovery/unsafe-worktree-target",
                f"symlink ancestor forbidden (zero removal): {cur}",
            )
        if cur.resolve() == root_resolved:
            break
        if cur == cur.parent:
            raise RecoveryError(
                "m8.recovery/unsafe-worktree-target",
                f"worktree target `{wt_path}` is outside dedicated root `{root_resolved}` (zero removal)",
            )
        cur = cur.parent
    wt_resolved = (wt_path.parent.resolve() / wt_path.name)
    try:
        rel = wt_resolved.relative_to(root_resolved)
    except ValueError as exc:
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-target",
            f"worktree target `{wt_resolved}` escapes dedicated root `{root_resolved}` (zero removal)",
        ) from exc
    if not rel.parts:
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-target",
            f"worktree target cannot equal root `{root_resolved}` (zero removal)",
        )
    if wt_resolved.exists():
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-target",
            f"pre-existing path at `{wt_resolved}` refused (zero removal)",
        )
    registered = list_git_worktrees(main_repo)
    if wt_resolved in registered:
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-target",
            f"path `{wt_resolved}` is already registered as a git worktree (zero removal)",
        )
    return wt_resolved


def check_worktree_clean_guard(
    wt_path: Path, expected_head: str | None = None
) -> dict[str, Any]:
    """PLAN-1522 §5.3: per-worktree clean guard before removal.

    If `git status` is unavailable/fails or reports any dirty/untracked entry, or HEAD
    mismatches `expected_head`, preserves the worktree untouched and raises RecoveryError.
    """
    if wt_path.is_symlink() or not wt_path.is_dir():
        raise RecoveryError(
            "m8.recovery/worktree-guard-unavailable",
            f"worktree path missing or symlink `{wt_path}` (zero removal)",
        )
    try:
        st = subprocess.run(
            ["git", "-C", str(wt_path), "status", "--porcelain=v1", "--untracked-files=all"],
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError as exc:
        raise RecoveryError(
            "m8.recovery/worktree-guard-unavailable",
            f"worktree clean guard could not execute for `{wt_path}`: {exc} (scene preserved)",
        ) from exc
    if st.returncode != 0:
        raise RecoveryError(
            "m8.recovery/worktree-guard-unavailable",
            f"git status failed (rc={st.returncode}) for `{wt_path}`: {st.stderr.strip()} (scene preserved)",
        )
    if st.stdout.strip():
        raise RecoveryError(
            "m8.recovery/worktree-guard-dirty",
            f"worktree `{wt_path}` is not clean; preserving scene (zero removal): {st.stdout.strip()[:200]}",
        )
    head = m8_audit.git_output(wt_path, ["rev-parse", "HEAD"])
    if not head:
        raise RecoveryError(
            "m8.recovery/worktree-guard-unavailable",
            f"unable to resolve HEAD for `{wt_path}` (scene preserved)",
        )
    if expected_head is not None and head != expected_head:
        raise RecoveryError(
            "m8.recovery/worktree-guard-dirty",
            f"worktree `{wt_path}` HEAD `{head}` != expected `{expected_head}` (scene preserved)",
        )
    return {"clean": True, "head": head}


def guarded_remove_owned_worktree(
    main_repo: Path,
    path_dir: Path,
    wt_path: Path,
    *,
    owned_targets: set[Path],
    expected_head: str | None = None,
) -> None:
    """PLAN-1522 §5.3: remove ONLY a clean, run-owned worktree under `path_dir`.

    Forbids `--force`, `shutil.rmtree` fallback, and repo-wide `git worktree prune`.
    """
    if wt_path.is_symlink():
        raise RecoveryError(
            "m8.recovery/worktree-not-owned",
            f"refusing to remove symlink `{wt_path}` (zero removal)",
        )
    root_resolved = path_dir.resolve()
    wt_resolved = wt_path.resolve()
    try:
        wt_resolved.relative_to(root_resolved)
    except ValueError as exc:
        raise RecoveryError(
            "m8.recovery/worktree-not-owned",
            f"stranger path `{wt_resolved}` outside dedicated root `{root_resolved}` (zero removal)",
        ) from exc
    if wt_resolved not in owned_targets:
        raise RecoveryError(
            "m8.recovery/worktree-not-owned",
            f"path `{wt_resolved}` was not mounted/owned by this run (zero removal)",
        )
    registered = list_git_worktrees(main_repo)
    if wt_resolved not in registered:
        raise RecoveryError(
            "m8.recovery/worktree-not-owned",
            f"path `{wt_resolved}` is not registered in git worktree list (zero removal)",
        )
    check_worktree_clean_guard(wt_resolved, expected_head=expected_head)
    rm = subprocess.run(
        ["git", "-C", str(main_repo), "worktree", "remove", str(wt_resolved)],
        capture_output=True,
        text=True,
        check=False,
    )
    if rm.returncode != 0:
        raise RecoveryError(
            "m8.recovery/worktree-remove-failed",
            f"non-forced git worktree remove failed for `{wt_resolved}` (scene preserved): {rm.stderr.strip()}",
        )


def run_path3_frozen_compatible_race(
    path_dir: Path,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_release_lib: Path,
    runtime_dev_dir: Path,
    prepare_aav_bin: Path,
    prepare_aa2r_bin: Path,
    cli_bin: Path,
    template_s_project: Path,
    auto_parser_root: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    t_total = time.monotonic()
    if path_dir.is_symlink():
        raise RecoveryError("m8.recovery/unsafe-worktree-root", f"symlink path_dir forbidden: {path_dir}")
    if path_dir.exists():
        raise RecoveryError(
            "m8.recovery/unsafe-worktree-root",
            f"PLAN-1522 §5.3 requires a fresh unused path3 root; pre-existing `{path_dir}` refused (zero removal)",
        )
    path_dir.mkdir(parents=True, exist_ok=False)
    stages: list[dict[str, Any]] = []

    main_repo = git_common_repo(repo_root)
    frozen_wt = guard_fresh_worktree_target(path_dir, path_dir / "frozen-v06-m7", main_repo)
    v06_target = (path_dir / "v06-target").resolve()
    v06_cache = (path_dir / "v06-cache").resolve()
    v06_gen1_dir = (path_dir / "v06-m7-gen1").resolve()
    mounted_owned: set[Path] = set()

    # Verify exact frozen v0.6-M7 commit before checkout
    resolved_tag = m8_audit.git_output(main_repo, ["rev-parse", f"{FROZEN_V06_M7_TAG}^{{commit}}"])
    if resolved_tag != FROZEN_V06_M7_COMMIT:
        raise RecoveryError(
            "m8.recovery/frozen-tag-mismatch",
            f"tag {FROZEN_V06_M7_TAG} resolved to {resolved_tag!r}, expected {FROZEN_V06_M7_COMMIT}",
        )

    historical_aac_sha = ""
    step1_elf_sha = ""
    promoted_gen1_exe = path_dir / "promote-m8-gen1/aac1053-compile.exe"
    frozen_crates_sha = ""

    try:
        # 1. Mount frozen v0.6-M7 in detached worktree inside fresh dedicated `--out` (never blind-delete pre-mount)
        t0 = time.monotonic()
        wt_add = subprocess.run(
            ["git", "-C", str(main_repo), "worktree", "add", "--detach", str(frozen_wt), FROZEN_V06_M7_TAG],
            capture_output=True,
            text=True,
        )
        if wt_add.returncode != 0:
            raise RecoveryError("m8.recovery/worktree-add-failed", wt_add.stderr.strip())
        mounted_owned.add(frozen_wt.resolve())
        wt_head = m8_audit.git_output(frozen_wt, ["rev-parse", "HEAD"])
        if wt_head != FROZEN_V06_M7_COMMIT:
            raise RecoveryError("m8.recovery/worktree-head-mismatch", f"got {wt_head} != {FROZEN_V06_M7_COMMIT}")
        if count_symlinks(frozen_wt) != 0:
            raise RecoveryError("m8.recovery/symlink-forbidden", "symlink detected inside frozen v0.6-M7 worktree")
        frozen_crates_sha, frozen_crates_files = hash_directory_tree(frozen_wt / "crates", exclude_names={"target"})
        stages.append(OrderedDict([
            ("name", "checkout-frozen-v06-m7-detached-worktree"),
            ("status", "pass"),
            ("tag", FROZEN_V06_M7_TAG),
            ("commit", FROZEN_V06_M7_COMMIT),
            ("frozen_crates_files", frozen_crates_files),
            ("frozen_crates_sha256", frozen_crates_sha),
            ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
        ]))
        print(f"[path3] frozen v0.6-M7 detached worktree ready ({FROZEN_V06_M7_COMMIT[:10]})!", flush=True)

        # 2. Build historical compatible v0.6-M7 AACE compiler using frozen v0.6-M7 RACE
        t0 = time.monotonic()
        cargo_env = dict(os.environ)
        cargo_env["CARGO_TARGET_DIR"] = str(v06_target)
        cargo_env["CARGO_NET_OFFLINE"] = "true"
        cargo_env["RUSTC_WRAPPER"] = ""
        cargo_env["CARGO_BUILD_JOBS"] = "4"
        cargo_env["AUTO_PLAN_ARTIFACTS"] = str(path_dir)
        cargo_env["TMPDIR"] = str(path_dir / "tmp")
        (path_dir / "tmp").mkdir(parents=True, exist_ok=True)

        cb = subprocess.run(
            [
                "cargo", "build", "--offline", "--locked",
                "-p", "ace-aac-gen1-conformance", "--bin", "prepare-gen1", "--bin", "gen1-worker",
                "-p", "ace-aac-bridge", "--bin", "ace-aac-bridge",
            ],
            cwd=str(frozen_wt),
            env=cargo_env,
            capture_output=True,
            text=True,
        )
        if cb.returncode != 0:
            raise RecoveryError("m8.recovery/v06-build-failed", cb.stderr[-1200:])

        prep_env = dict(cargo_env)
        prep_env["ACE_PREPARE_GEN1_COMPILE_ONLY"] = "1"
        prep_env["ACE_AAC_COLLECTIONS_LIB"] = str(runtime_dev_dir / "libace_collections_runtime.a")
        prep_env["ACE_AAC1053_BRIDGE"] = str(v06_target / "debug/ace-aac-bridge")
        prep_env["ACE_AAC1053_WORKER"] = str(v06_target / "debug/gen1-worker")
        prep_env["ACE_LINUX_ELF_LINKER"] = str(lld_bin)

        pg = subprocess.run(
            [
                str(v06_target / "debug/prepare-gen1"),
                "--mode", "release", "--cold",
                "--cache-dir", str(v06_cache),
                str(v06_gen1_dir),
            ],
            cwd=str(frozen_wt),
            env=prep_env,
            capture_output=True,
            text=True,
        )
        if pg.returncode != 0 or not (v06_gen1_dir / "aac1053-compile.exe").is_file():
            raise RecoveryError("m8.recovery/v06-prepare-gen1-failed", pg.stderr[-1200:])
        hist_aac = v06_gen1_dir / "aac1053-compile.exe"
        historical_aac_sha = sha256_file(hist_aac)
        stages.append(OrderedDict([
            ("name", "build-historical-v06-m7-aace"),
            ("status", "pass"),
            ("historical_aac_bytes", hist_aac.stat().st_size),
            ("historical_aac_sha256", historical_aac_sha),
            ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
        ]))
        print(f"[path3] historical v0.6-M7 AACE built ({historical_aac_sha[:16]})!", flush=True)

        # 3. Stepwise generational promotion Step 1: historical v0.6-M7 AACE compiles stepping-stone
        #    `S_step1` (`v0.6-M7` syntax + M8 `typecheck.at` + M8 `lower_base.at`) -> native `step1-aac.elf`!
        t0 = time.monotonic()
        s_step1 = path_dir / "step1/s-project"
        shutil.copytree(template_s_project, s_step1, symlinks=False)
        for fname in (*sdk_pkg.GENERATED_FRONTEND_FILES, "profile_identity.at"):
            fp = s_step1 / fname
            if fp.exists():
                fp.unlink()
        v06_syntax_map = (
            ("syntax_program.at", "aac/syntax/syntax_program.at"),
            ("syntax_lexer.at", "aac/syntax/syntax_lexer.at"),
            ("syntax_cst.at", "aac/syntax/syntax_cst.at"),
            ("syntax_parse.at", "aac/syntax/syntax_parse.at"),
            ("syntax_incremental.at", "aac/syntax/syntax_incremental.at"),
            ("syntax_grammar_data.at", "aac/syntax/syntax_grammar_data.at"),
            ("syntax_frontend.at", "aac/syntax/syntax_frontend.at"),
            ("syntax_fstr.at", "aac/syntax/syntax_fstr.at"),
            ("syntax_format_edit.at", "aac/syntax/syntax_format_edit.at"),
            ("source_ast.at", "aac/source/source_ast.at"),
            ("semantic_frontend.at", "aac/semantics/semantic_frontend.at"),
        )
        for dst, rel in v06_syntax_map:
            (s_step1 / dst).write_bytes((frozen_wt / rel).read_bytes())
        step1_inv = _build_inventory(s_step1)
        step1_abc, step1_compile_ms = compile_auto_project(
            hist_aac, s_step1, step1_inv, path_dir / "step1/step1.abc", path_dir / "step1/report.txt"
        )
        step1_link = bridge_and_link_static_elf64(
            step1_abc,
            bridge_bin,
            lld_bin,
            runtime_release_lib,
            path_dir / "step1/link",
            path_dir / "step1/step1-aac.elf",
            owner="app.main",
        )
        step1_elf_sha = step1_link["elf_sha256"]
        # Smoke-verify `step1-aac.elf` accepts symmetric `Str == str` (newly acquired M8 capability!)
        smoke_dir = path_dir / "step1/smoke-str-eq"
        smoke_dir.mkdir(parents=True, exist_ok=True)
        (smoke_dir / "main.at").write_text(
            'fn main() int {\n    let owned = "m8".clone()\n    if (owned == "m8") { return 42 }\n    return 1\n}\n',
            encoding="utf-8",
        )
        smoke_abc, _ = compile_auto_project(
            Path(step1_link["elf_path"]), smoke_dir, ["main"], smoke_dir / "s.abc", smoke_dir / "rep.txt"
        )
        stages.append(OrderedDict([
            ("name", "stepwise-promote-v06-m7-to-step1-aac"),
            ("status", "pass"),
            ("step1_abc_bytes", len(step1_abc)),
            ("step1_abc_sha256", sha256_bytes(step1_abc)),
            ("step1_elf_sha256", step1_elf_sha),
            ("str_eq_smoke_abc_bytes", len(smoke_abc)),
            ("compile_ms", step1_compile_ms),
            ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
        ]))
        print(f"[path3] step1-aac.elf promoted ({step1_elf_sha[:16]}) & Str==str smoke verified!", flush=True)

        # 4. Stepwise promotion Step 2: Use UNMODIFIED frozen `v0.6-M7` RACE crates (`crates/` byte-exact
        #    with `v0.6-M7`, 0 Rust edits!) to build the release-speed M8 Gen1 compiler over `S_m8_sdk`
        #    (frozen `v0.6-M7` RACE + target M8 `aac/` & generated frontend).
        t0 = time.monotonic()
        promote_ws = path_dir / "promote-m8-ws"
        if promote_ws.exists():
            shutil.rmtree(promote_ws)
        promote_ws.mkdir(parents=True, exist_ok=True)
        # Copy frozen v0.6-M7 root Cargo files, unmodified `crates/`, `grammars/`, `stdlib/`, `aac/`, `tests/`, `vendor/`
        for fname in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
            src_f = frozen_wt / fname
            if src_f.is_file():
                shutil.copy2(src_f, promote_ws / fname, follow_symlinks=False)
        for dname in ("crates", "grammars", "stdlib", "aac", "tests", "vendor", ".cargo"):
            src_d = frozen_wt / dname
            if src_d.is_dir():
                shutil.copytree(src_d, promote_ws / dname, symlinks=False)
        # Verify frozen `crates/` are 100% byte-identical to `v0.6-M7`
        chk_crates_sha, _ = hash_directory_tree(promote_ws / "crates", exclude_names={"target"})
        if chk_crates_sha != frozen_crates_sha:
            raise RecoveryError("m8.recovery/frozen-crates-modified", "frozen v0.6-M7 crates changed unexpectedly")

        # Overlay ONLY target M8 SDK `.at` sources and `tests/aac-gen1` + `tests/aac-syntax` from `10de5fcf47`
        # (ZERO changes to any file under `crates/` — verified below!)
        diff_out = m8_audit.git_output(
            main_repo,
            ["diff", "--name-only", FROZEN_V06_M7_COMMIT, TARGET_M8_SDK_COMMIT, "--", "aac/", "tests/aac-gen1/", "tests/aac-syntax/"],
        ) or ""
        overlay_files = [line.strip() for line in diff_out.splitlines() if line.strip()]
        if not overlay_files:
            raise RecoveryError("m8.recovery/empty-overlay", "failed to compute v0.6-M7 -> M8 SDK overlay list")
        for rel in overlay_files:
            dst = promote_ws / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(git_show_bytes(main_repo, f"{TARGET_M8_SDK_COMMIT}:{rel}"))
        # Double-check `crates/` STILL 100% byte-exact with frozen `v0.6-M7`!
        chk_crates_sha2, _ = hash_directory_tree(promote_ws / "crates", exclude_names={"target"})
        if chk_crates_sha2 != frozen_crates_sha:
            raise RecoveryError("m8.recovery/frozen-crates-modified", "frozen v0.6-M7 crates drifted after overlay")

        cb2 = subprocess.run(
            [
                "cargo", "build", "--offline", "--locked",
                "-p", "ace-aac-gen1-conformance", "--bin", "prepare-gen1",
            ],
            cwd=str(promote_ws),
            env=cargo_env,
            capture_output=True,
            text=True,
        )
        if cb2.returncode != 0:
            raise RecoveryError("m8.recovery/v06-promote-build-failed", cb2.stderr[-1200:])

        promote_cache = path_dir / "promote-m8-cache"
        promote_gen1_dir = path_dir / "promote-m8-gen1"
        pg2 = subprocess.run(
            [
                str(v06_target / "debug/prepare-gen1"),
                "--mode", "release", "--cold",
                "--cache-dir", str(promote_cache),
                str(promote_gen1_dir),
            ],
            cwd=str(promote_ws),
            env=prep_env,
            capture_output=True,
            text=True,
        )
        if pg2.returncode != 0 or not promoted_gen1_exe.is_file():
            raise RecoveryError("m8.recovery/v06-promote-gen1-failed", pg2.stderr[-1200:])
        stages.append(OrderedDict([
            ("name", "frozen-v06-m7-race-promote-m8-gen1"),
            ("status", "pass"),
            ("unmodified_v06_m7_crates_sha256", frozen_crates_sha),
            ("promoted_gen1_sha256", sha256_file(promoted_gen1_exe)),
            ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
        ]))
        # Clean bulky temporary promotion workspace once promoted_gen1_exe is built
        shutil.rmtree(promote_ws, ignore_errors=True)
        print(f"[path3] frozen v0.6-M7 RACE promoted M8 Gen1 ({sha256_file(promoted_gen1_exe)[:16]})!", flush=True)
    finally:
        # PLAN-1522 §5.3: guarded per-worktree removal only if mounted by this run & clean (no --force, no rmtree, no repo prune)
        if frozen_wt.resolve() in mounted_owned:
            guarded_remove_owned_worktree(
                main_repo,
                path_dir,
                frozen_wt,
                owned_targets=mounted_owned,
                expected_head=FROZEN_V06_M7_COMMIT,
            )

    # Verify zero leftover worktrees under path_dir immediately after finally:
    leftover_after_path3 = count_leftover_worktrees_under(main_repo, path_dir)
    if leftover_after_path3 != 0:
        raise RecoveryError("m8.recovery/leftover-worktree", f"leftover worktrees after Path 3: {leftover_after_path3}")

    # 5. Now promote `promoted_gen1_exe` -> `stage_gen1` -> target `S` & `auto-parser-auto.elf`
    #    (matching current-source Gen2 fixed point across Path 1 and Path 2!)
    t0 = time.monotonic()
    apa_proj = path_dir / "apa-project"
    apa_inv = materialize_auto_parser_auto_project(apa_proj, auto_parser_root, repo_root)
    s_stage1 = path_dir / "stage1-aac/s-project"
    s_stage1_inv = materialize_target_m8_subject(s_stage1, template_s_project, None)
    stage1_abc, stage1_compile_ms = compile_auto_project(
        promoted_gen1_exe, s_stage1, s_stage1_inv, path_dir / "stage1-aac/s.abc", path_dir / "stage1-aac/compile-report.txt"
    )
    stage1_link = bridge_and_link_static_elf64(
        stage1_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "stage1-aac/link",
        path_dir / "stage1-aac/stage1-compile.exe",
        owner="aac1054.gen-next",
    )
    stage1_elf = Path(stage1_link["elf_path"])
    print(f"[path3] stage1 target-source AAC ready ({stage1_link['elf_sha256'][:16]}) in {stage1_compile_ms}ms!", flush=True)

    apa_abc, apa_compile_ms = compile_auto_project(
        stage1_elf, apa_proj, apa_inv, path_dir / "generator/apa.abc", path_dir / "generator/apa.report.txt"
    )
    apa_link = bridge_and_link_static_elf64(
        apa_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "generator/link",
        path_dir / "generator/auto-parser-auto.elf",
        owner="aac1508.auto-parser-auto",
    )
    apa_elf = Path(apa_link["elf_path"])
    fe_res = run_auto_parser_auto_emit_aac(
        apa_elf,
        repo_root / "grammars/auto-source.at",
        path_dir / "frontend-emit",
        repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac",
    )

    s_proj = path_dir / "target-aac/s-project"
    s_inv = materialize_target_m8_subject(s_proj, template_s_project, Path(fe_res["frontend_dir"]))
    target_abc, target_compile_ms = compile_auto_project(
        stage1_elf, s_proj, s_inv, path_dir / "target-aac/s.abc", path_dir / "target-aac/compile-report.txt"
    )
    target_link = bridge_and_link_static_elf64(
        target_abc,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
        path_dir / "target-aac/link",
        path_dir / "target-aac/aac1053-compile.exe",
        owner="aac1054.gen-next",
    )
    target_aac_elf = Path(target_link["elf_path"])
    stages.append(OrderedDict([
        ("name", "converge-target-m8-native-fixed-point"),
        ("status", "pass"),
        ("s_abc_bytes", len(target_abc)),
        ("s_abc_sha256", sha256_bytes(target_abc)),
        ("aac_elf_bytes", target_link["elf_bytes"]),
        ("aac_elf_sha256", target_link["elf_sha256"]),
        ("apa_elf_sha256", apa_link["elf_sha256"]),
        ("frontend_aggregate_sha256", fe_res["aggregate_sha256"]),
        ("apa_compile_ms", apa_compile_ms),
        ("s_compile_ms", target_compile_ms),
        ("elapsed_ms", int((time.monotonic() - t0) * 1000)),
    ]))
    print(f"[path3] frozen v0.6-M7 converged: s.abc={sha256_bytes(target_abc)[:16]} aac={target_link['elf_sha256'][:16]}!", flush=True)

    # 6. Build isolated `aav` & `aa2r` static ELF64
    aav_bin, aa2r_bin, tools_ms = _prepare_path_aav_and_aa2r(
        path_dir / "tools",
        prepare_aav_bin,
        prepare_aa2r_bin,
        runtime_dev_dir / "libace_collections_runtime.a",
        lld_bin,
    )
    stages.append(OrderedDict([
        ("name", "build-isolated-aav-and-aa2r"),
        ("status", "pass"),
        ("aav_sha256", sha256_file(aav_bin)),
        ("aa2r_sha256", sha256_file(aa2r_bin)),
        ("elapsed_ms", tools_ms),
    ]))

    # 7. Assemble `sdk-path3`, audit closure, run 5 CLI commands + M8-B4 replay-only
    replay = run_sdk_cli_and_b4_replays(
        path_dir,
        "path3",
        target_aac_elf,
        bridge_bin,
        aav_bin,
        aa2r_bin,
        apa_elf,
        runtime_dev_dir,
        cli_bin,
        repo_root=repo_root,
    )
    stages.append(OrderedDict([
        ("name", "assemble-sdk-audit-and-replay"),
        ("status", "pass"),
        ("sdk_digest", replay["sdk_digest"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("elapsed_ms", replay["elapsed_ms"]),
    ]))

    # Clean bulky Rust debug build directory inside path3 so output stays tidy
    shutil.rmtree(v06_target, ignore_errors=True)

    core_artifacts = OrderedDict([
        ("aac1053_compile_exe", target_link["elf_sha256"]),
        ("auto_parser_auto_elf", apa_link["elf_sha256"]),
        ("aav", sha256_file(aav_bin)),
        ("aa2r", sha256_file(aa2r_bin)),
        ("s_abc", sha256_bytes(target_abc)),
        ("frontend_5_modules_aggregate", fe_res["aggregate_sha256"]),
    ])
    produced_digest = compute_target_candidate_digest(core_artifacts)
    seed_digest = sha256_bytes(f"{FROZEN_V06_M7_TAG}:{FROZEN_V06_M7_COMMIT}:{historical_aac_sha}".encode("utf-8"))

    return OrderedDict([
        ("isolated_env", True),
        ("cache_cleared", True),
        ("workdir", str(path_dir)),
        ("seed_kind", "frozen_race_source_tag"),
        ("seed_digest", seed_digest),
        ("frozen_race_baseline_tag", FROZEN_V06_M7_TAG),
        ("frozen_race_baseline_commit", FROZEN_V06_M7_COMMIT),
        ("historical_v06_m7_aac_sha256", historical_aac_sha),
        ("step1_aac_elf_sha256", step1_elf_sha),
        ("unmodified_v06_m7_crates_sha256", frozen_crates_sha),
        ("detached_worktree_cleaned", True),
        ("core_artifacts_sha256", core_artifacts),
        ("produced_candidate_digest", produced_digest),
        ("sdk_digest", replay["sdk_digest"]),
        ("sdk_dir", replay["sdk_dir"]),
        ("isolation_audit", replay["isolation_audit"]),
        ("cli_5_commands_passed", replay["cli_5_commands_passed"]),
        ("replay_receipt_sha256", replay["replay_receipt_sha256"]),
        ("replay_receipts", replay["replay_receipts"]),
        ("b4_report_path", replay["b4_report_path"]),
        ("symlinks_found", count_symlinks(path_dir)),
        ("stages", stages),
        ("total_elapsed_ms", int((time.monotonic() - t_total) * 1000)),
    ])


# ---------------------------------------------------------------------------
# Three Fail-Closed Recovery Negative Controls
# ---------------------------------------------------------------------------

def run_negative_controls(
    neg_dir: Path,
    sdk_path1: Path,
    previous_ace_seed: Path,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_lib: Path,
) -> dict[str, Any]:
    if neg_dir.exists():
        shutil.rmtree(neg_dir)
    neg_dir.mkdir(parents=True, exist_ok=True)

    # 1. `missing_seed`: missing previous ACE binary AND missing zero-seed snapshot dir
    n1_codes: list[str] = []
    for fn, arg in (
        (admit_seed_binary, neg_dir / "nonexistent-previous-ace.exe"),
        (admit_seed_snapshot, neg_dir / "nonexistent-aa2r-snapshot"),
    ):
        try:
            fn(arg)
        except RecoveryError as exc:
            n1_codes.append(exc.code)
        else:
            raise RecoveryError("m8.recovery/neg-control-failed", f"missing_seed was not rejected for {arg}")
    neg1 = OrderedDict([
        ("passed", True),
        ("rejected_fail_closed", True),
        ("fallback_occurred", False),
        ("error_codes", n1_codes),
        ("detail", "Both missing previous-ACE binary and missing zero-seed snapshot rejected before build"),
    ])

    # 2. `missing_native_service`: missing `ld.lld` AND missing `ace-aac-bridge.exe`
    n2_codes: list[str] = []
    for b_arg, l_arg in (
        (bridge_bin, neg_dir / "nonexistent-ld.lld"),
        (neg_dir / "nonexistent-ace-aac-bridge.exe", lld_bin),
    ):
        try:
            admit_native_services(b_arg, l_arg, runtime_lib)
        except RecoveryError as exc:
            n2_codes.append(exc.code)
        else:
            raise RecoveryError("m8.recovery/neg-control-failed", "missing_native_service was not rejected")
    neg2 = OrderedDict([
        ("passed", True),
        ("rejected_fail_closed", True),
        ("fallback_occurred", False),
        ("error_codes", n2_codes),
        ("detail", "Both missing ld.lld (SVC-06) and missing ace-aac-bridge (SVC-05) rejected before link/advance"),
    ])

    # 3. `tampered_seed_or_artifact`: 1-byte flip in seed binary + 1-byte flip in recovered SDK binary
    tampered_seed = neg_dir / "tampered-seed.exe"
    orig_seed_sha = sha256_file(previous_ace_seed)
    sbytes = bytearray(previous_ace_seed.read_bytes())
    sbytes[len(sbytes) // 2] ^= 0x01
    tampered_seed.write_bytes(bytes(sbytes))
    seed_reject_code = None
    try:
        admit_seed_binary(tampered_seed, expected_sha256=orig_seed_sha)
    except RecoveryError as exc:
        seed_reject_code = exc.code
    else:
        raise RecoveryError("m8.recovery/neg-control-failed", "1-byte tampered seed binary was not rejected")

    tampered_sdk = neg_dir / "tampered-sdk"
    shutil.copytree(sdk_path1, tampered_sdk, symlinks=False)
    aac_in_sdk = tampered_sdk / "bin/aac1053-compile.exe"
    abytes = bytearray(aac_in_sdk.read_bytes())
    abytes[len(abytes) // 2] ^= 0x01
    aac_in_sdk.write_bytes(bytes(abytes))
    sdk_val = sdk_pkg.validate_sdk_dir(tampered_sdk)
    if sdk_val["valid"]:
        raise RecoveryError("m8.recovery/neg-control-failed", "1-byte tampered SDK artifact passed validate_sdk_dir")
    sdk_reject_codes = [e["code"] for e in sdk_val["errors"]]

    neg3 = OrderedDict([
        ("passed", True),
        ("rejected_fail_closed", True),
        ("fallback_occurred", False),
        ("seed_reject_code", seed_reject_code),
        ("sdk_reject_codes", sdk_reject_codes),
        ("detail", "1-byte flip in seed binary rejected by seed digest gate and 1-byte flip in recovered SDK rejected by validate_sdk_dir"),
    ])

    return OrderedDict([
        ("all_passed", True),
        ("missing_seed", neg1),
        ("missing_native_service", neg2),
        ("tampered_seed_or_artifact", neg3),
    ])


# ---------------------------------------------------------------------------
# Strict C1 Receipt Validator (wraps `m8_isolation_audit.validate_three_path_recovery`)
# ---------------------------------------------------------------------------

def validate_c1_recovery_receipt(doc: Any) -> dict[str, Any]:
    """Strict validator combining PLAN-1507 `validate_three_path_recovery` with C1
    cross-path 6-artifact convergence, replay SHA-256 identity, negative controls, and hygiene."""
    violations: list[dict[str, str]] = list(m8_audit.validate_three_path_recovery(doc))

    def add_err(code: str, where: str, detail: str) -> None:
        violations.append(OrderedDict([
            ("code", code),
            ("category", "m8_c1_recovery"),
            ("where", where),
            ("detail", detail),
        ]))

    if not isinstance(doc, dict):
        return {"valid": False, "violations_count": len(violations), "violations": violations}

    paths = doc.get("paths")
    if isinstance(paths, dict) and all(isinstance(paths.get(pid), dict) for pid in m8_audit.THREE_RECOVERY_PATH_IDS):
        p_objs = [paths[pid] for pid in m8_audit.THREE_RECOVERY_PATH_IDS]

        # 1. Verify all 6 core artifacts match 0-byte across all 3 paths and recompute target_candidate_digest
        core_maps = [p.get("core_artifacts_sha256") for p in p_objs]
        if not all(isinstance(cm, dict) for cm in core_maps):
            add_err("M8_C1_MISSING_CORE_ARTIFACTS", "$.paths.*.core_artifacts_sha256", "missing core_artifacts_sha256")
        else:
            ref_core = core_maps[0]
            for key in CORE_ARTIFACT_KEYS:
                if not is_hex64(ref_core.get(key)):
                    add_err("M8_C1_INVALID_CORE_DIGEST", f"$.paths.previous_ace.core_artifacts_sha256.{key}", "must be 64-hex")
            for pid, cm in zip(m8_audit.THREE_RECOVERY_PATH_IDS[1:], core_maps[1:]):
                for key in CORE_ARTIFACT_KEYS:
                    if cm.get(key) != ref_core.get(key):
                        add_err(
                            "M8_C1_ARTIFACT_DIVERGENCE",
                            f"$.paths.{pid}.core_artifacts_sha256.{key}",
                            f"`{cm.get(key)}` != previous_ace `{ref_core.get(key)}`",
                        )
            try:
                expected_target = compute_target_candidate_digest(ref_core)
                if doc.get("target_candidate_digest") != expected_target:
                    add_err(
                        "M8_C1_TARGET_DIGEST_MISMATCH",
                        "$.target_candidate_digest",
                        f"target_candidate_digest `{doc.get('target_candidate_digest')}` != canonical `{expected_target}`",
                    )
            except RecoveryError as exc:
                add_err("M8_C1_TARGET_DIGEST_INVALID", "$.target_candidate_digest", exc.detail)

        # 2. Verify identical `sdk_digest` and `replay_receipt_sha256` across all 3 paths
        sdk_digests = [p.get("sdk_digest") for p in p_objs]
        if not all(is_hex64(d) for d in sdk_digests):
            add_err("M8_C1_INVALID_SDK_DIGEST", "$.paths.*.sdk_digest", "every path must report a 64-hex sdk_digest")
        elif len(set(sdk_digests)) != 1:
            add_err("M8_C1_SDK_DIGEST_DIVERGENCE", "$.paths.*.sdk_digest", f"SDK digests diverged across paths: {sdk_digests}")

        b4_digests = [p.get("replay_receipt_sha256") for p in p_objs]
        if not all(is_hex64(d) for d in b4_digests):
            add_err("M8_C1_INVALID_REPLAY_SHA", "$.paths.*.replay_receipt_sha256", "every path must report a 64-hex replay_receipt_sha256")
        elif len(set(b4_digests)) != 1:
            add_err("M8_C1_REPLAY_DIVERGENCE", "$.paths.*.replay_receipt_sha256", f"replay_receipt_sha256 diverged: {b4_digests}")

        # 3. Verify identical sub-replay receipt SHA-256s (`product`, `memory_safety_1338`, `amp_persistence`) and zero RACE/leaks
        for rname in m8_audit.REQUIRED_REPLAY_RECEIPTS:
            rshas = []
            for pid, p in zip(m8_audit.THREE_RECOVERY_PATH_IDS, p_objs):
                rec = (p.get("replay_receipts") or {}).get(rname) or {}
                rshas.append(rec.get("sha256"))
                if rec.get("race_invocations", 0) != 0 or rec.get("project_rs_invocations", 0) != 0:
                    add_err("M8_C1_RACE_FALLBACK", f"$.paths.{pid}.replay_receipts.{rname}", "non-zero RACE/project.rs invocations")
                if rname == "memory_safety_1338":
                    if rec.get("false_accepts", 1) != 0 or rec.get("max_live_allocs", 1) != 0:
                        add_err("M8_C1_SAFETY_VIOLATION", f"$.paths.{pid}.replay_receipts.{rname}", "non-zero false_accepts or live_allocs")
                if rname == "amp_persistence":
                    if rec.get("external_calls", 1) != 0 or rec.get("max_live_allocs", 1) != 0:
                        add_err("M8_C1_AMP_VIOLATION", f"$.paths.{pid}.replay_receipts.{rname}", "non-zero external_calls or live_allocs")
            if len(set(rshas)) != 1:
                add_err("M8_C1_SUB_REPLAY_DIVERGENCE", f"$.paths.*.replay_receipts.{rname}.sha256", f"diverged across paths: {rshas}")

        # 4. Verify isolation audits & 0 symlinks on all 3 paths
        for pid, p in zip(m8_audit.THREE_RECOVERY_PATH_IDS, p_objs):
            iso = p.get("isolation_audit") or {}
            if not iso.get("passed") or iso.get("violations_count", 1) != 0 or iso.get("symlinks_found", 1) != 0:
                add_err("M8_C1_ISOLATION_FAILED", f"$.paths.{pid}.isolation_audit", f"path isolation audit failed: {iso}")
            if p.get("symlinks_found", 1) != 0:
                add_err("M8_C1_SYMLINK_FOUND", f"$.paths.{pid}.symlinks_found", f"symlinks_found={p.get('symlinks_found')!r}")

    # 5. Verify all 3 negative controls passed fail-closed with zero fallback
    negs = doc.get("negative_controls")
    if not isinstance(negs, dict) or negs.get("all_passed") is not True:
        add_err("M8_C1_NEG_CONTROLS_MISSING", "$.negative_controls", "missing or failed negative_controls")
    else:
        for nid in NEGATIVE_CONTROL_IDS:
            nc = negs.get(nid)
            if not isinstance(nc, dict) or nc.get("passed") is not True or nc.get("rejected_fail_closed") is not True or nc.get("fallback_occurred") is not False:
                add_err("M8_C1_NEG_CONTROL_FAILED", f"$.negative_controls.{nid}", f"negative control `{nid}` did not reject fail-closed")

    # 6. Verify hygiene (`leftover_worktrees == 0`, `symlinks_total == 0`, handwritten sources preserved 5/5)
    hyg = doc.get("hygiene")
    if not isinstance(hyg, dict):
        add_err("M8_C1_HYGIENE_MISSING", "$.hygiene", "missing hygiene section")
    else:
        if hyg.get("leftover_worktrees") != 0:
            add_err("M8_C1_LEFTOVER_WORKTREES", "$.hygiene.leftover_worktrees", f"leftover_worktrees={hyg.get('leftover_worktrees')!r} (must be 0)")
        if hyg.get("symlinks_total") != 0:
            add_err("M8_C1_SYMLINKS_TOTAL", "$.hygiene.symlinks_total", f"symlinks_total={hyg.get('symlinks_total')!r} (must be 0)")
        if hyg.get("handwritten_syntax_on_disk") != 5:
            add_err("M8_C1_HANDWRITTEN_POLICY", "$.hygiene.handwritten_syntax_on_disk", "must preserve all 5 handwritten syntax files on disk until M8.5-E")

    return OrderedDict([
        ("valid", len(violations) == 0),
        ("violations_count", len(violations)),
        ("violations", violations),
    ])


# ---------------------------------------------------------------------------
# End-to-End Orchestrator
# ---------------------------------------------------------------------------

def _locate_default_paths(repo_root: Path) -> dict[str, Path]:
    home = Path.home()
    p1515 = Path(os.environ.get("AUTO_PLAN_ARTIFACTS", str(home / "autostack/plan-artifacts/plan-1515")))
    autostack = m8_audit.find_autostack_root(repo_root) or (home / "autostack")
    cli_cands = (
        p1515 / "cargo-target/debug/examples/m8-aace-cli",
        repo_root / "target/debug/examples/m8-aace-cli",
        autostack / "auto-lang/target/debug/examples/m8-aace-cli",
    )
    cli_bin = next((c for c in cli_cands if c.is_file()), cli_cands[0])
    return {
        "previous_ace": home / "autostack/plan-artifacts/plan-1508/gen1-release/aac1053-compile.exe",
        "seed_snapshot": p1515 / "seeds/aa2r-zero-seed-snapshot",
        "bridge": home / "autostack/plan-artifacts/plan-1508/three-gen/gen2/compile/ace-aac-bridge.exe",
        "runtime_release_lib": p1515 / "cargo-target/runtime-release/libace_collections_runtime.a",
        "runtime_dev_dir": home / "autostack/plan-artifacts/plan-1510/prep/runtime-dev",
        "prepare_aav": p1515 / "cargo-target/debug/examples/prepare_m7_aav",
        "prepare_aa2r": p1515 / "cargo-target/debug/examples/prepare_m7_aa2r",
        "cli": cli_bin,
        "template_s_project": home / "autostack/plan-artifacts/plan-1508/three-gen/gen2/compile/s-project",
        "template_boot_project": home / "autostack/plan-artifacts/plan-1508/three-gen/gen2/boot/s-project",
        "auto_parser_root": autostack / "auto-parser",
    }


def run_three_path_drill(
    out_dir: Path,
    previous_ace_bin: Path,
    seed_snapshot_root: Path,
    bridge_bin: Path,
    lld_bin: Path,
    runtime_release_lib: Path,
    runtime_dev_dir: Path,
    prepare_aav_bin: Path,
    prepare_aa2r_bin: Path,
    cli_bin: Path,
    template_s_project: Path,
    template_boot_project: Path,
    auto_parser_root: Path,
    skip_gen3: bool = False,
    sequential: bool = False,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    t_all = time.monotonic()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    main_repo = git_common_repo(repo_root)

    # Pre-flight fail-closed checks on seeds & native services
    admit_seed_binary(previous_ace_bin)
    admit_seed_snapshot(seed_snapshot_root)
    native_svcs = admit_native_services(bridge_bin, lld_bin, runtime_release_lib)
    for label, p in (
        ("prepare_m7_aav", prepare_aav_bin),
        ("prepare_m7_aa2r", prepare_aa2r_bin),
        ("m8-aace-cli", cli_bin),
        ("runtime-dev/libace_collections_runtime.a", runtime_dev_dir / "libace_collections_runtime.a"),
        ("runtime-dev/libac_text_runtime.a", runtime_dev_dir / "libac_text_runtime.a"),
    ):
        if not p.is_file():
            raise RecoveryError("m8.recovery/preparation-required", f"missing required helper `{label}` at {p}")

    p1_dir = out_dir / "path1-previous-ace"
    p2_dir = out_dir / "path2-aa2r-zero-seed"
    p3_dir = out_dir / "path3-frozen-race"

    def do_p1() -> dict[str, Any]:
        return run_path1_previous_ace(
            p1_dir,
            previous_ace_bin,
            bridge_bin,
            lld_bin,
            runtime_release_lib,
            runtime_dev_dir,
            prepare_aav_bin,
            prepare_aa2r_bin,
            cli_bin,
            template_s_project,
            template_boot_project,
            auto_parser_root,
            skip_gen3=skip_gen3,
            repo_root=repo_root,
        )

    def do_p2() -> dict[str, Any]:
        return run_path2_aa2r_zero_seed(
            p2_dir,
            seed_snapshot_root,
            bridge_bin,
            lld_bin,
            runtime_release_lib,
            runtime_dev_dir,
            prepare_aav_bin,
            prepare_aa2r_bin,
            cli_bin,
            template_s_project,
            auto_parser_root,
            repo_root=repo_root,
        )

    def do_p3() -> dict[str, Any]:
        return run_path3_frozen_compatible_race(
            p3_dir,
            bridge_bin,
            lld_bin,
            runtime_release_lib,
            runtime_dev_dir,
            prepare_aav_bin,
            prepare_aa2r_bin,
            cli_bin,
            template_s_project,
            auto_parser_root,
            repo_root=repo_root,
        )

    if sequential:
        p1_res = do_p1()
        p2_res = do_p2()
        p3_res = do_p3()
    else:
        with ThreadPoolExecutor(max_workers=3) as pool:
            f1 = pool.submit(do_p1)
            f2 = pool.submit(do_p2)
            f3 = pool.submit(do_p3)
            p1_res = f1.result()
            p2_res = f2.result()
            p3_res = f3.result()

    # Cross-path 0-byte convergence proof
    target_digest = p1_res["produced_candidate_digest"]
    if not (
        p1_res["produced_candidate_digest"]
        == p2_res["produced_candidate_digest"]
        == p3_res["produced_candidate_digest"]
    ):
        raise RecoveryError(
            "m8.recovery/convergence-failed",
            f"target_candidate_digest diverged: p1={p1_res['produced_candidate_digest']} p2={p2_res['produced_candidate_digest']} p3={p3_res['produced_candidate_digest']}",
        )
    if not (p1_res["sdk_digest"] == p2_res["sdk_digest"] == p3_res["sdk_digest"]):
        raise RecoveryError(
            "m8.recovery/sdk-convergence-failed",
            f"sdk_digest diverged: p1={p1_res['sdk_digest']} p2={p2_res['sdk_digest']} p3={p3_res['sdk_digest']}",
        )
    if not (
        p1_res["replay_receipt_sha256"]
        == p2_res["replay_receipt_sha256"]
        == p3_res["replay_receipt_sha256"]
    ):
        raise RecoveryError(
            "m8.recovery/replay-convergence-failed",
            f"replay_receipt_sha256 diverged: p1={p1_res['replay_receipt_sha256']} p2={p2_res['replay_receipt_sha256']} p3={p3_res['replay_receipt_sha256']}",
        )

    # Run all 3 fail-closed negative controls
    negs = run_negative_controls(
        out_dir / "negative-controls",
        Path(p1_res["sdk_dir"]),
        previous_ace_bin,
        bridge_bin,
        lld_bin,
        runtime_release_lib,
    )

    # Final hygiene audit
    leftover_wt = count_leftover_worktrees_under(main_repo, out_dir)
    symlinks_total = count_symlinks(out_dir)
    hw_on_disk = sum(1 for rel in m8_audit.HANDWRITTEN_SYNTAX_REPO_PATHS if (repo_root / rel).is_file())
    head_commit = m8_audit.git_output(repo_root, ["rev-parse", "HEAD"]) or ""

    receipt: dict[str, Any] = OrderedDict([
        ("schema", SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target_triple", TARGET_TRIPLE),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("repo_head_commit", head_commit),
        ("target_m8_sdk_subject_commit", TARGET_M8_SDK_COMMIT),
        ("target_candidate_digest", target_digest),
        ("retained_native_services", native_svcs),
        ("convergence", OrderedDict([
            ("all_three_paths_converged_zero_diff", True),
            ("target_candidate_digest", target_digest),
            ("core_artifacts_sha256", p1_res["core_artifacts_sha256"]),
            ("sdk_digest", p1_res["sdk_digest"]),
            ("replay_receipt_sha256", p1_res["replay_receipt_sha256"]),
            ("product_replay_sha256", p1_res["replay_receipts"]["product"]["sha256"]),
            ("memory_safety_1338_sha256", p1_res["replay_receipts"]["memory_safety_1338"]["sha256"]),
            ("amp_persistence_sha256", p1_res["replay_receipts"]["amp_persistence"]["sha256"]),
            ("distinct_seed_kinds", [
                p1_res["seed_kind"],
                p2_res["seed_kind"],
                p3_res["seed_kind"],
            ]),
            ("distinct_seed_digests", [
                p1_res["seed_digest"],
                p2_res["seed_digest"],
                p3_res["seed_digest"],
            ]),
        ])),
        ("paths", OrderedDict([
            ("previous_ace", p1_res),
            ("aa2r_zero_seed_rust_snapshot", p2_res),
            ("frozen_compatible_race", p3_res),
        ])),
        ("negative_controls", negs),
        ("hygiene", OrderedDict([
            ("leftover_worktrees", leftover_wt),
            ("symlinks_total", symlinks_total),
            ("handwritten_syntax_on_disk", hw_on_disk),
            ("handwritten_syntax_untouched", hw_on_disk == 5),
        ])),
        ("observations", [
            OrderedDict([
                ("id", "OBS-1515-01"),
                ("severity", "handoff-to-m8-c2"),
                ("summary", "PLAN-1509 expanded aac/semantics/desugar_source.at (+256 lines), pushing function d1297078 in master@c0f31294d8 s.abc to 18,325,416 B (> 16,777,216 B frozen bridge MAX_VERIFY_ANALYSIS_BYTES). Three-path recovery targets the frozen clean M8 SDK subject (10de5fcf47, 7,057,850 B s.abc) while reporting this honest budget observation for M8-C2."),
            ]),
        ]),
        ("total_wall_elapsed_ms", int((time.monotonic() - t_all) * 1000)),
    ])

    val = validate_c1_recovery_receipt(receipt)
    if not val["valid"]:
        raise RecoveryError("m8.recovery/self-validation-failed", f"receipt failed self-validation: {val['violations']}")

    receipt_path = out_dir / RECEIPT_FILENAME
    m8_audit.write_json(receipt_path, receipt)
    return receipt



def admit_windows_inputs(args):
    """Use the same external pins and real parent files for generation and read-only replay."""
    import m7_bootstrap_verify as pe
    import m85_windows_seed as seed
    import m85_frozen_stages as stages

    pe.require(sdk_pkg.native_target() == sdk_pkg.WINDOWS_TARGET, "Windows x64 host required")
    for name in ("gen_next_sha256", "previous_ace_sha256", "seed_digest", "race_digest", "promotion_digest"):
        pe.require(is_hex64(getattr(args, name) or ""), f"pin {name} before recovery")
    pe.require(pe.check_pe(args.gen_next) == args.gen_next_sha256, "wrong generation driver")
    pe.require(pe.check_pe(args.previous_ace) == args.previous_ace_sha256, "wrong previous ACE")
    current = args.gen1 / pe.COMPILER
    pe.require(not current.exists() or pe.sha(current) != args.previous_ace_sha256,
               "the current Gen1 compiler cannot serve as previous ACE")
    cold = args.zero_build.absolute()
    recovered = seed.admit_recovery(args.seed_snapshot.absolute(), args.seed_digest, cold)
    # The offline build needs only its snapshot. Promotion to the current
    # compiler also requires the platform declarations used by this checkout.
    seed.check_sources(args.seed_snapshot.absolute())
    zero = cold / "target/release/aac_recovered.exe"
    race_root = args.frozen_race.absolute()
    # The handwritten M7 image is the first producer, never the final seed.
    # Require both historical transitions, including the generated frontend.
    promoted = stages.admit(args.promotions, race_root, args.race_digest, args.promotion_digest)
    parents = {
        "previous-ace": (args.previous_ace, args.previous_ace_sha256),
        "zero-auto": (zero, recovered["recovered_binaries"]["aac_recovered"]["sha256"]),
        "frozen-race": promoted,
    }
    pe.require(len({digest for _, digest in parents.values()}) == 3, "reused seed across recovery paths")
    return parents


def run_windows_drill(args):
    """Windows native drill. Independent parents share only the audited native services."""
    import m7_bootstrap_verify as pe

    root = args.out.absolute()
    pe.require(not root.exists(), f"recovery requires a new output directory: {root}")
    parents = admit_windows_inputs(args)
    root.mkdir(parents=True)
    commit = m8_audit.git_output(REPO_ROOT, ["rev-parse", "HEAD"])
    with ThreadPoolExecutor(max_workers=args.path_jobs) as pool:
        jobs = {name: pool.submit(pe.run, args.gen_next, args.gen1, root / name, parent, digest)
                for name, (parent, digest) in parents.items()}
        records = {name: job.result() for name, job in jobs.items()}
    pe.require(commit == m8_audit.git_output(REPO_ROOT, ["rev-parse", "HEAD"]),
               "source revision changed during recovery")
    result = {
        "schema": "m85.windows-three-path-recovery/1",
        "target": sdk_pkg.WINDOWS_TARGET,
        "source_commit": commit,
        "snapshot_sha256": args.seed_digest,
        "frozen_receipt_sha256": args.race_digest,
        "promotions_sha256": args.promotion_digest,
        "paths": records,
    }
    validate_windows_drill(result, root, args)
    m8_audit.write_json(root / RECEIPT_FILENAME, result)
    print(f"Three Windows paths converged: {root / RECEIPT_FILENAME}")
    return 0


def validate_windows_drill(result, root, args):
    """Re-read all 12 images, bytecode files and generation records."""
    import m7_bootstrap_verify as pe

    paths = result["paths"]
    pe.require(re.fullmatch(r"[a-f0-9]{40}", result["source_commit"])
               and result["source_commit"] == m8_audit.git_output(REPO_ROOT, ["rev-parse", "HEAD"])
               and result["snapshot_sha256"] == args.seed_digest
               and result["frozen_receipt_sha256"] == args.race_digest
               and result["promotions_sha256"] == args.promotion_digest, "invalid recovery inputs")
    pe.require(result["schema"] == "m85.windows-three-path-recovery/1"
               and result["target"] == sdk_pkg.WINDOWS_TARGET
               and set(paths) == {"previous-ace", "zero-auto", "frozen-race"},
               "incomplete Windows recovery evidence")
    parents = admit_windows_inputs(args)
    baseline = {}
    for name, record in paths.items():
        seed, digest = parents[name]
        path_receipt = pe.physical_file(root / name / "windows-bootstrap.json")
        pe.require(record == json.loads(path_receipt.read_bytes()), f"changed path receipt {name}")
        pe.require(record["schema"] == "m85.windows-pe-bootstrap/1"
                   and record["target"] == sdk_pkg.WINDOWS_TARGET and record["parent_sha256"] == digest
                   and record["gen_next_sha256"] == args.gen_next_sha256
                   and set(record["children"]) == {"gen2-boot", "gen3-boot", "gen2-compiler", "gen3-compiler"},
                   f"wrong parent for {name}")
        pe.compare(record["children"])
        for entry in ("boot", "compiler"):
            for generation in (2, 3):
                key = f"gen{generation}-{entry}"
                expected = dict(record["children"][key])
                elapsed = expected.pop("wall_seconds")
                pe.require(type(elapsed) in (float, int) and math.isfinite(elapsed) and elapsed > 0,
                           "missing generation timing")
                parent = args.gen1 if generation == 2 else root / name / "gen2-compiler"
                actual = pe.audit_child(root / name / key, entry, generation, gen_next=args.gen_next,
                                        parent=parent, seed=seed if generation == 2 else None,
                                        seed_sha=digest if generation == 2 else None)
                pe.require(expected == actual, f"changed generation {name}/{key}")
                observed = tuple(actual[k] for k in (
                    "image_sha256", "s_abc_sha256", "source_digest", "grammar_digest",
                    "stdlib_digest", "bridge_digest", "runtime_identity", "validation"))
                pe.require(baseline.setdefault(entry, observed) == observed,
                           f"divergent Windows result in {name}/{key}")
    pe.require(pe.check_pe(args.gen_next) == args.gen_next_sha256, "generation driver changed during replay")


def main(argv: list[str] | None = None) -> int:
    defaults = _locate_default_paths(REPO_ROOT)
    parser = argparse.ArgumentParser(description="PLAN-1515 (M8 C1) three-path independent recovery drill")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--run", action="store_true", help="Execute full 3-path independent recovery drill and write three-path-recovery.json")
    group.add_argument("--validate-receipt", type=Path, help="Strictly validate an existing m8.three-path-recovery/1 JSON receipt")

    parser.add_argument("--out", type=Path, help="Output directory for --run")
    parser.add_argument("--platform", choices=["spark", "windows-x64"], default="spark")
    parser.add_argument("--gen-next", type=Path, help="Windows gen-next.exe")
    parser.add_argument("--gen-next-sha256", help="Pinned Windows gen-next.exe for generation and --blake3")
    parser.add_argument("--gen1", type=Path, help="Prepared v3 Windows native services")
    parser.add_argument("--previous-ace-sha256")
    parser.add_argument("--seed-digest", help="Pinned offline seed manifest SHA-256")
    parser.add_argument("--zero-build", type=Path, help="Verified offline seed build")
    parser.add_argument("--frozen-race", type=Path, help="Verified frozen v0.6-M7 RACE build")
    parser.add_argument("--race-digest", help="Pinned frozen-race.json SHA-256")
    parser.add_argument("--promotions", type=Path, help="Both verified M7 transition stages")
    parser.add_argument("--promotion-digest", help="Pinned promotions.json SHA-256")
    parser.add_argument("--path-jobs", type=int, choices=(1, 2, 3), default=1,
                        help="Simultaneous isolated Windows recoveries")
    parser.add_argument("--previous-ace", type=Path, default=defaults["previous_ace"])
    parser.add_argument("--seed-snapshot", type=Path, default=defaults["seed_snapshot"])
    parser.add_argument("--bridge", type=Path, default=defaults["bridge"])
    parser.add_argument("--lld", type=Path, default=None)
    parser.add_argument("--runtime-release-lib", type=Path, default=defaults["runtime_release_lib"])
    parser.add_argument("--runtime-dev-dir", type=Path, default=defaults["runtime_dev_dir"])
    parser.add_argument("--prepare-aav", type=Path, default=defaults["prepare_aav"])
    parser.add_argument("--prepare-aa2r", type=Path, default=defaults["prepare_aa2r"])
    parser.add_argument("--cli", type=Path, default=defaults["cli"])
    parser.add_argument("--template-s-project", type=Path, default=defaults["template_s_project"])
    parser.add_argument("--template-boot-project", type=Path, default=defaults["template_boot_project"])
    parser.add_argument("--auto-parser-root", type=Path, default=defaults["auto_parser_root"])
    parser.add_argument("--skip-gen3", action="store_true", help="Fast dev mode: verify Gen2 generator fixed-point instead of full 23m Gen2->Gen3")
    parser.add_argument("--sequential", action="store_true", help="Run the 3 paths sequentially instead of concurrently")

    args = parser.parse_args(argv)

    if args.platform == "windows-x64":
        if args.skip_gen3 or not all((args.gen_next, args.gen_next_sha256, args.gen1, args.zero_build,
                                      args.previous_ace_sha256, args.seed_digest, args.frozen_race,
                                      args.race_digest, args.promotions, args.promotion_digest)):
            parser.error("Windows generation and replay require Gen3, --gen-next, --gen-next-sha256, "
                         "--gen1, --previous-ace-sha256, --seed-digest, --zero-build, --frozen-race, "
                         "--race-digest, --promotions and --promotion-digest")
    if args.validate_receipt is not None:
        if args.platform == "windows-x64":
            from m7_bootstrap_verify import physical_file
            receipt = physical_file(args.validate_receipt.absolute())
            validate_windows_drill(json.loads(receipt.read_bytes()), receipt.parent, args)
            return 0
        doc = json.loads(args.validate_receipt.read_text(encoding="utf-8"))
        res = validate_c1_recovery_receipt(doc)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0 if res["valid"] else 2

    if args.out is None:
        parser.error("--run requires --out <dir>")

    if args.platform == "windows-x64":
        return run_windows_drill(args)

    lld_bin = args.lld if args.lld is not None else b4_verify.locate_lld()
    receipt = run_three_path_drill(
        out_dir=args.out,
        previous_ace_bin=args.previous_ace,
        seed_snapshot_root=args.seed_snapshot,
        bridge_bin=args.bridge,
        lld_bin=lld_bin,
        runtime_release_lib=args.runtime_release_lib,
        runtime_dev_dir=args.runtime_dev_dir,
        prepare_aav_bin=args.prepare_aav,
        prepare_aa2r_bin=args.prepare_aa2r,
        cli_bin=args.cli,
        template_s_project=args.template_s_project,
        template_boot_project=args.template_boot_project,
        auto_parser_root=args.auto_parser_root,
        skip_gen3=args.skip_gen3,
        sequential=args.sequential,
    )
    summary = OrderedDict([
        ("schema", receipt["schema"]),
        ("target_candidate_digest", receipt["target_candidate_digest"]),
        ("sdk_digest", receipt["convergence"]["sdk_digest"]),
        ("replay_receipt_sha256", receipt["convergence"]["replay_receipt_sha256"]),
        ("all_three_paths_converged_zero_diff", receipt["convergence"]["all_three_paths_converged_zero_diff"]),
        ("negative_controls_all_passed", receipt["negative_controls"]["all_passed"]),
        ("leftover_worktrees", receipt["hygiene"]["leftover_worktrees"]),
        ("symlinks_total", receipt["hygiene"]["symlinks_total"]),
        ("total_wall_elapsed_ms", receipt["total_wall_elapsed_ms"]),
        ("receipt_path", str((args.out.resolve() / RECEIPT_FILENAME))),
    ])
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
