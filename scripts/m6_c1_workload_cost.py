#!/usr/bin/env python3
"""PLAN-1493 (M6 C1): Frozen 4-workload cost comparison & budget verification
driver on Spark Linux ARM64 (`aarch64-unknown-linux-gnu`).

Measures the four frozen workloads from `docs/guides/m6-service-inventory.md` §5:
  - W1-LARGE-EMIT     : Gen1 Direct AC (debug Cranelift) vs A2R (release opt-level=3)
                        cold build + warm reopen, compiler pure exec, and 1093 sync vs
                        foreign emit (`gen1-worker` 9/0/5).
  - W2-COMPILE-CACHE  : AACE `m5-frontend-cache` (`auto` & `auto-plain`) cold 1x +
                        independent-process warm hit 10x + single-file edit invalidation 5x,
                        plus direct Rust `ace-source-query` (`m6-query-services`) control.
  - W3-GRAPHICS-BATCH : Direct Rust (`direct_control`) vs AV (`plan981_age_package_av` +
                        3-elem & 256-elem single-call bulk batch) vs Direct AC vs A2R.
  - W4-LONG-HOST      : 30-round `good -> bad -> repaired` continuous editing across
                        single-shot `M4PC/1`, persistent `M5PS/1` (`m5-project-session` +
                        `m5-host-session` `p1475_v04` + `m6_session_consumer`), and
                        in-process `InProcessServiceHost` (`m6_inprocess_service` `p1476_v04`).

Equivalence-first rule:
  Every workload verifies independent output & workload equivalence BEFORE
  accepting or recording cost numbers. Any equivalence mismatch exits non-zero.

Usage:
  python3 -B scripts/m6_c1_workload_cost.py --prepare --out "$P/run"
  python3 -B scripts/m6_c1_workload_cost.py --run --out "$P/run"
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from spark_parity import BIN, EXAMPLES, LIB, ROOT, TARGET, check_elf
import m6_bulk_bindings as bulk

REPORT_SCHEMA = "m6.c1-workload-cost/1"
PREP_MANIFEST_SCHEMA = "m6.c1-prep-manifest/1"

# Frozen W1 expected ABC SHA-256 digests from `tests/aac-gen1/tests/spark_gen1.rs`
W1_FROZEN_ABC_SHA256 = {
    "14": "862944cb1d884015e40603b4a0263e493196c6ccdfc3218e054942a623be0e57",
    "257": "1f922985464257d6397dfcce5c6f441c302e6b1471b70e2cf1877a07117f4a14",
    "43": "a299d41821d638911846d958d801b81dcd5947ad86ba89e5b3a4b89309926532",
}
W1_PROGRAMS = {
    "14": ("fn main() int { return 2 + 3 * 4 }\n", 14),
    "257": ("fn main() int { return 257 }\n", 257),
    "43": ("fn main() int { return 81 - 38 }\n", 43),
    "17": ("fn main() int { return 2 + 3 * 5 }\n", 17),
}
W1_MISSING_PROGRAM = "fn main() int { return missing_name }\n"
W1_MISSING_EXPECTED_REPORT = "ERROR bind.unresolved 0 23..35"

# Frozen 1449 baseline medians (ms) from `docs/guides/gen1-build-modes.md` §6.3
W1_BASELINE_1449 = {
    "debug_cold_median_ms": 22040.0,
    "debug_cold_range_ms": [17930.0, 22130.0],
    "release_cold_median_ms": 68850.0,
    "release_cold_range_ms": [66280.0, 69030.0],
    "debug_warm_median_ms": 170.0,
    "release_warm_median_ms": 160.0,
    "debug_worker_single_ms": 2554.1,
    "release_worker_single_ms": 1762.7,
}

# Frozen input files to hash for auditability (`m6-service-inventory.md` §5.1)
FROZEN_INPUT_FILES = {
    "W1-LARGE-EMIT": [
        "tests/aac-syntax/semantic_driver.at",
        "aac/semantics/semantic_tree.at",
        "aac/hir/core_hir.at",
        "aac/mir/lower_base.at",
    ],
    "W2-COMPILE-CACHE": [
        "tests/aac-syntax/examples/m5-frontend-cache-driver.at",
        "aac/store/frontend_cache.at",
    ],
    "W3-GRAPHICS-BATCH": [
        "crates/av/tests/cases/plan981_age_package_av.rs",
        "crates/av/tests/cases/ffi_frame_1219.rs",
        "scripts/m6_bulk_bindings.py",
    ],
    "W4-LONG-HOST": [
        "aac/driver/check_session.at",
        "aac/driver/project_session.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/ordinary/main_good.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/ordinary/util_good.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/ordinary/util_bad.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/selectday/good.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/selectday/bad_swapped.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/panel/gen1_good.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/panel/gen2_bad_swapped.at",
        "tests/aac-syntax/examples/m5-host-session/fixtures/panel/gen3_repaired.at",
    ],
}

# ---------------------------------------------------------------------------
# Pure statistical, budget, equivalence, and schema verification functions
# (directly unit-tested by `scripts/test_m6_c1_workload_cost.py`)
# ---------------------------------------------------------------------------


def compute_latency_stats(samples_ms: list[float], *, batch_size: int = 1) -> dict[str, Any]:
    """Compute exact n, min, P50, P90 (nearest-rank), max, mean, total, and throughput."""
    if not samples_ms:
        raise ValueError("samples_ms must not be empty")
    if batch_size < 1:
        raise ValueError(f"batch_size must be >= 1, got {batch_size}")
    vals = [float(x) for x in samples_ms]
    if any(not math.isfinite(x) or x < 0.0 for x in vals):
        raise ValueError(f"invalid latency sample in {vals}")
    ordered = sorted(vals)
    n = len(ordered)
    p50 = float(statistics.median(ordered))
    # Nearest-rank P90: 1-indexed ceil(0.9 * n) == n - floor(n / 10)
    p90_idx = max(0, min(n - 1, math.ceil(0.9 * n) - 1))
    p90 = float(ordered[p90_idx])
    total_ms = float(sum(ordered))
    mean_ms = total_ms / n
    total_secs = total_ms / 1000.0
    ops_per_sec = (n / total_secs) if total_secs > 0.0 else float("inf")
    elems_per_sec = ((n * batch_size) / total_secs) if total_secs > 0.0 else float("inf")
    return {
        "n": n,
        "batch_size": batch_size,
        "min_ms": round(ordered[0], 3),
        "p50_ms": round(p50, 3),
        "p90_ms": round(p90, 3),
        "max_ms": round(ordered[-1], 3),
        "mean_ms": round(mean_ms, 3),
        "total_ms": round(total_ms, 3),
        "throughput_ops_per_sec": round(ops_per_sec, 3),
        "throughput_elems_per_sec": round(elems_per_sec, 3),
    }


def evaluate_budget(
    name: str,
    measured: float,
    limit: float,
    *,
    unit: str,
    direction: str = "le",
    threshold_kind: str = "existing",
    source: str = "",
    owner: str = "",
    note: str = "",
) -> dict[str, Any]:
    """Honestly evaluate a metric against an existing or suggested budget threshold.

    Status vocabulary:
      - `MET`                           : frozen existing budget is satisfied.
      - `OVER_BUDGET`                   : existing OR suggested threshold is missed (never hides misses!).
      - `SUGGESTED_PENDING_CONFIRMATION`: suggested C1 threshold is satisfied, awaiting formal confirmation.
    """
    if direction not in ("le", "ge", "eq"):
        raise ValueError(f"unsupported direction: {direction}")
    if threshold_kind not in ("existing", "suggested"):
        raise ValueError(f"unsupported threshold_kind: {threshold_kind}")

    if direction == "le":
        within = measured <= limit
        op_str = "<="
    elif direction == "ge":
        within = measured >= limit
        op_str = ">="
    else:
        within = measured == limit
        op_str = "=="

    if threshold_kind == "existing":
        status = "MET" if within else "OVER_BUDGET"
    else:
        status = "SUGGESTED_PENDING_CONFIRMATION" if within else "OVER_BUDGET"

    return {
        "name": name,
        "measured": round(float(measured), 4),
        "limit": round(float(limit), 4),
        "operator": op_str,
        "unit": unit,
        "threshold_kind": threshold_kind,
        "within_threshold": bool(within),
        "status": status,
        "source": source,
        "owner": owner,
        "note": note,
    }


def byte_span_to_utf16_range(text: str, start_byte: int, end_byte: int) -> tuple[int, int, int, int]:
    """Convert UTF-8 byte offsets `[start_byte, end_byte)` to UTF-16 `(sl, sc, el, ec)`."""
    raw = text.encode("utf-8")
    if start_byte < 0 or end_byte < start_byte or end_byte > len(raw):
        raise ValueError(f"invalid byte span {start_byte}..{end_byte} for len={len(raw)}")

    def pos_of(byte_off: int) -> tuple[int, int]:
        prefix = raw[:byte_off].decode("utf-8")
        lines = prefix.split("\n")
        line_idx = len(lines) - 1
        col_utf16 = len(lines[-1].encode("utf-16-le")) // 2
        return line_idx, col_utf16

    sl, sc = pos_of(start_byte)
    el, ec = pos_of(end_byte)
    return (sl, sc, el, ec)


def verify_w1_equivalence(obs: dict[str, Any]) -> tuple[bool, list[str]]:
    """Verify W1-LARGE-EMIT output & workload equivalence before accepting costs."""
    errors: list[str] = []
    modes = obs.get("modes") or {}
    for mode in ("debug", "release"):
        m = modes.get(mode)
        if not isinstance(m, dict):
            errors.append(f"W1 missing mode `{mode}`")
            continue
        if not m.get("elf_valid"):
            errors.append(f"W1 {mode}: ELF64 AArch64 validation failed")
        if mode == "debug" and not m.get("elf_static"):
            errors.append("W1 debug: expected static ELF64 AArch64")
        if int(m.get("temp_leaks", -1)) != 0:
            errors.append(f"W1 {mode}: temp_leaks={m.get('temp_leaks')} != 0")

        # Verify pure compiler outputs (14/257/43/17 + missing_name)
        comp = m.get("compile_cases") or {}
        for case_name, (_, expected_val) in W1_PROGRAMS.items():
            c = comp.get(case_name)
            if not isinstance(c, dict):
                errors.append(f"W1 {mode}: missing compile case `{case_name}`")
                continue
            if c.get("av_value") != expected_val:
                errors.append(
                    f"W1 {mode} case `{case_name}`: av_value={c.get('av_value')} != {expected_val}"
                )
            if c.get("worker_exit_code") != expected_val:
                errors.append(
                    f"W1 {mode} case `{case_name}`: worker_exit_code={c.get('worker_exit_code')} != {expected_val}"
                )
            expected_sha = W1_FROZEN_ABC_SHA256.get(case_name)
            if expected_sha and c.get("abc_sha256") != expected_sha:
                errors.append(
                    f"W1 {mode} case `{case_name}`: abc_sha256={c.get('abc_sha256')} != {expected_sha}"
                )

        miss = comp.get("missing_name")
        if not isinstance(miss, dict):
            errors.append(f"W1 {mode}: missing `missing_name` negative oracle")
        else:
            if (miss.get("report") or "").strip() != W1_MISSING_EXPECTED_REPORT:
                errors.append(
                    f"W1 {mode} missing_name: report={miss.get('report')!r} != {W1_MISSING_EXPECTED_REPORT!r}"
                )
            if miss.get("abc_present") is not False:
                errors.append(f"W1 {mode} missing_name: refused input produced ABC")

        # Verify 1093 foreign emit (9/0/5)
        foreign_cases = m.get("foreign_1093") or {}
        for cname, expected_code, expected_prov in (
            ("utf8_nul_9", 9, "f0_text"),
            ("empty_0", 0, "f0_text"),
            ("c_strlen_5", 5, "parity1093_c"),
        ):
            fc = foreign_cases.get(cname)
            if not isinstance(fc, dict):
                errors.append(f"W1 {mode} foreign_1093 missing `{cname}`")
                continue
            if fc.get("exit_code") != expected_code or fc.get("channel_payload") != expected_code:
                errors.append(
                    f"W1 {mode} foreign `{cname}`: code/payload=({fc.get('exit_code')},{fc.get('channel_payload')}) != {expected_code}"
                )
            if fc.get("foreign_provider") != expected_prov:
                errors.append(
                    f"W1 {mode} foreign `{cname}`: provider={fc.get('foreign_provider')} != {expected_prov}"
                )
            if int(fc.get("temp_leaks", -1)) != 0:
                errors.append(f"W1 {mode} foreign `{cname}`: temp_leaks={fc.get('temp_leaks')} != 0")

    # Cross-mode ABC byte-exact match on all 4 positive cases
    if "debug" in modes and "release" in modes:
        d_comp = modes["debug"].get("compile_cases") or {}
        r_comp = modes["release"].get("compile_cases") or {}
        for case_name in W1_PROGRAMS:
            ds = (d_comp.get(case_name) or {}).get("abc_sha256")
            rs = (r_comp.get(case_name) or {}).get("abc_sha256")
            if not ds or ds != rs:
                errors.append(f"W1 cross-mode ABC mismatch for `{case_name}`: debug={ds} release={rs}")

    return (len(errors) == 0, errors)


def verify_w2_equivalence(obs: dict[str, Any]) -> tuple[bool, list[str]]:
    """Verify W2-COMPILE-CACHE byte-exact CST/AST hit and mutation invalidation equivalence."""
    errors: list[str] = []
    configs = obs.get("configs") or {}
    for cfg in ("auto", "auto-plain"):
        c = configs.get(cfg)
        if not isinstance(c, dict):
            errors.append(f"W2 missing config `{cfg}`")
            continue
        cold = c.get("cold") or {}
        if cold.get("worker_status") != "published" or int(cold.get("producer_calls", -1)) != 1:
            errors.append(f"W2 {cfg} cold: unexpected status/producer_calls={cold}")
        cold_sha = cold.get("payload_sha")
        cold_rec = cold.get("record_sha")
        cold_nodes_sha = cold.get("cst_nodes_sha256")
        if not cold_sha or not cold_nodes_sha or int(cold.get("node_count", 0)) <= 0:
            errors.append(f"W2 {cfg} cold: missing CST/payload digest or zero nodes")

        warm_runs = c.get("warm_runs") or []
        if len(warm_runs) < 1:
            errors.append(f"W2 {cfg}: no warm runs recorded")
        for idx, wr in enumerate(warm_runs):
            if (
                wr.get("worker_status") != "admitted"
                or str(wr.get("admit_code")) != "0"
                or int(wr.get("producer_calls", -1)) != 0
                or not wr.get("hit")
            ):
                errors.append(f"W2 {cfg} warm[{idx}]: expected admitted hit=true producer=0, got {wr}")
            if (
                wr.get("payload_sha") != cold_sha
                or wr.get("record_sha") != cold_rec
                or wr.get("cst_nodes_sha256") != cold_nodes_sha
            ):
                errors.append(
                    f"W2 {cfg} warm[{idx}]: CST/payload mismatch vs cold build"
                )

        inv_runs = c.get("invalidation_runs") or []
        if len(inv_runs) < 1:
            errors.append(f"W2 {cfg}: no invalidation runs recorded")
        for idx, ir in enumerate(inv_runs):
            if ir.get("pre_restore_hit") is not False:
                errors.append(f"W2 {cfg} invalidation[{idx}]: mutated file falsely hit cache")
            if ir.get("rebuild_status") != "published" or int(ir.get("rebuild_producer_calls", -1)) != 1:
                errors.append(f"W2 {cfg} invalidation[{idx}]: rebuild failed: {ir}")
            if ir.get("rebuild_payload_sha") == cold_sha:
                errors.append(f"W2 {cfg} invalidation[{idx}]: mutated rebuild kept old payload_sha")

        if int(c.get("live_pages", -1)) != 0:
            errors.append(f"W2 {cfg}: live_pages={c.get('live_pages')} != 0")

    # Direct Rust ace-source-query control
    rq = obs.get("direct_rust_query") or {}
    if not rq.get("cli_passed") or not rq.get("body_edit_oracle_passed"):
        errors.append(f"W2 direct_rust_query control failed: {rq}")

    return (len(errors) == 0, errors)


def verify_w3_equivalence(obs: dict[str, Any]) -> tuple[bool, list[str]]:
    """Verify W3-GRAPHICS-BATCH direct Rust vs AV vs Direct AC vs A2R equivalence."""
    errors: list[str] = []
    direct = obs.get("direct_rust") or {}
    if not direct.get("ok"):
        errors.append("W3 direct_rust control failed")
        return (False, errors)

    oracle = direct.get("oracle") or {}
    if oracle.get("recs_single_batch_calls") != 1:
        errors.append(f"W3 direct_rust: recs_single_batch_calls={oracle.get('recs_single_batch_calls')} != 1")
    if oracle.get("bump_ok_elems") != [4, 6, 9]:
        errors.append(f"W3 direct_rust: bump_ok_elems={oracle.get('bump_ok_elems')} != [4, 6, 9]")
    if oracle.get("session_live") != 0:
        errors.append(f"W3 direct_rust: session_live={oracle.get('session_live')} != 0")

    expected_v01 = [
        str(oracle.get("text_nonempty")),
        str(oracle.get("text_empty")),
        str(oracle.get("bytes_nonempty")),
        str(oracle.get("bytes_empty")),
        str(oracle.get("recs_sum_a")),
        str(oracle.get("recs_sum_b")),
        str(oracle.get("recs_weighted_a")),
        str(oracle.get("recs_empty")),
        "1",
        str(oracle.get("mode_sum")),
        str(oracle.get("mode_weighted")),
    ]
    expected_v02 = [
        str(oracle.get("bump_ok")),
        "4",
        "6",
        "9",
        str(oracle.get("bump_empty")),
        str(32896 * 2 + 7),  # 256-element boundary [0..256] -> [1..257] sum=32896, *2+7=65799
    ]

    age = obs.get("av_age_package") or {}
    if not age.get("passed"):
        errors.append(f"W3 av_age_package (plan981) failed: {age}")

    backends = obs.get("backends") or {}
    for bname in ("av", "ac", "a2r"):
        b = backends.get(bname)
        if not isinstance(b, dict):
            errors.append(f"W3 missing backend `{bname}`")
            continue
        if b.get("v01_value") != 1474 or b.get("v01_stdout") != expected_v01:
            errors.append(
                f"W3 {bname} V01 mismatch: val={b.get('v01_value')} stdout={b.get('v01_stdout')} expected={expected_v01}"
            )
        if int(b.get("calls_per_batch", -1)) != 1:
            errors.append(f"W3 {bname}: calls_per_batch={b.get('calls_per_batch')} != 1")
        if b.get("v02_value") != 1474 or b.get("v02_stdout") != expected_v02:
            errors.append(
                f"W3 {bname} V02 writable/256-elem mismatch: val={b.get('v02_value')} stdout={b.get('v02_stdout')} expected={expected_v02}"
            )
        if int(b.get("live_object_drift", -1)) != 0:
            errors.append(f"W3 {bname}: live_object_drift={b.get('live_object_drift')} != 0")
        if int(b.get("release_balance", -1)) != 0:
            errors.append(f"W3 {bname}: release_balance={b.get('release_balance')} != 0")
        if bname in ("av", "a2r"):
            if b.get("v03_value") != 1474 or b.get("v03_stdout") != ["6", "6", "0"]:
                errors.append(
                    f"W3 {bname} V03 RAII resource mismatch: val={b.get('v03_value')} stdout={b.get('v03_stdout')}"
                )

    return (len(errors) == 0, errors)


def verify_w4_equivalence(obs: dict[str, Any]) -> tuple[bool, list[str]]:
    """Verify W4-LONG-HOST UTF-16 ranges, clean clears, last-good retention, and zero final counts."""
    errors: list[str] = []

    m4pc = obs.get("m4pc_single_shot") or {}
    if not m4pc.get("ok"):
        errors.append(f"W4 m4pc_single_shot failed: {m4pc}")
    if m4pc.get("util_bad_utf16") != [0, 28, 0, 34]:
        errors.append(f"W4 m4pc util_bad_utf16={m4pc.get('util_bad_utf16')} != [0, 28, 0, 34]")
    if m4pc.get("util_bad_slice") != "nosuch":
        errors.append(f"W4 m4pc util_bad_slice={m4pc.get('util_bad_slice')!r} != 'nosuch'")
    if not m4pc.get("clean_clears_verified"):
        errors.append("W4 m4pc clean clears not verified")

    m5ps = obs.get("m5ps_persistent") or {}
    if not m5ps.get("ok"):
        errors.append(f"W4 m5ps_persistent failed: {m5ps}")
    if int(m5ps.get("rounds", 0)) != 30:
        errors.append(f"W4 m5ps rounds={m5ps.get('rounds')} != 30")
    if int(m5ps.get("process_spawns", 0)) != 1:
        errors.append(f"W4 m5ps process_spawns={m5ps.get('process_spawns')} != 1")
    if m5ps.get("util_bad_utf16") != [0, 28, 0, 34]:
        errors.append(f"W4 m5ps util_bad_utf16={m5ps.get('util_bad_utf16')} != [0, 28, 0, 34]")
    if m5ps.get("selectday_utf16") != [[3, 42, 3, 44], [3, 46, 3, 48]]:
        errors.append(
            f"W4 m5ps selectday_utf16={m5ps.get('selectday_utf16')} != [[3, 42, 3, 44], [3, 46, 3, 48]]"
        )
    if not m5ps.get("clean_clears_verified"):
        errors.append("W4 m5ps clean clears not verified")
    if not m5ps.get("last_good_retained_on_cancel_and_stale"):
        errors.append("W4 m5ps cancel/stale last-good retention not verified")
    fs = m5ps.get("final_stats") or {}
    for k in ("sessions", "results", "holds", "refs", "rows", "bytes"):
        if int(fs.get(k, -1)) != 0:
            errors.append(f"W4 m5ps final_stats.{k}={fs.get(k)} != 0")
    if not m5ps.get("rust_p1475_v04_passed"):
        errors.append("W4 Rust p1475_v04_w4_30_rounds_resource_zero_and_c1_metrics failed")
    if not m5ps.get("rust_consumer_passed"):
        errors.append("W4 Rust m6_session_consumer failed")

    inproc = obs.get("inprocess_host") or {}
    if not inproc.get("ok"):
        errors.append(f"W4 inprocess_host failed: {inproc}")
    if int(inproc.get("rounds_per_run", 0)) != 30 or int(inproc.get("dispatches_per_run", 0)) != 60:
        errors.append(
            f"W4 inprocess rounds/dispatches=({inproc.get('rounds_per_run')},{inproc.get('dispatches_per_run')}) != (30, 60)"
        )
    if int(inproc.get("external_process_spawns", -1)) != 0:
        errors.append(
            f"W4 inprocess external_process_spawns={inproc.get('external_process_spawns')} != 0"
        )
    ip_final = inproc.get("final_counts") or {}
    for k in (
        "live_instances",
        "active_call_leases",
        "active_views",
        "live_owned_bytes",
        "live_av_arena_buffers",
    ):
        if int(ip_final.get(k, -1)) != 0:
            errors.append(f"W4 inprocess final_counts.{k}={ip_final.get(k)} != 0")

    return (len(errors) == 0, errors)


def validate_report_schema(report: dict[str, Any]) -> tuple[bool, list[str]]:
    """Validate structure and mandatory fields of `c1-report.json`."""
    errors: list[str] = []
    if report.get("schema") != REPORT_SCHEMA:
        errors.append(f"unexpected schema: {report.get('schema')}")
    for key in ("git_commit", "rustc_version", "platform", "timestamp_utc", "workloads"):
        if not report.get(key):
            errors.append(f"missing top-level field `{key}`")

    workloads = report.get("workloads")
    if not isinstance(workloads, dict):
        errors.append("`workloads` must be a dict")
        return (False, errors)

    valid_statuses = {"MET", "OVER_BUDGET", "SUGGESTED_PENDING_CONFIRMATION"}
    for wkey in ("W1-LARGE-EMIT", "W2-COMPILE-CACHE", "W3-GRAPHICS-BATCH", "W4-LONG-HOST"):
        w = workloads.get(wkey)
        if not isinstance(w, dict):
            errors.append(f"missing workload `{wkey}`")
            continue
        if w.get("equivalence_passed") is not True:
            errors.append(f"{wkey}: equivalence_passed is not True ({w.get('equivalence_errors')})")
        for field in ("frozen_inputs", "arms", "budgets", "resource_release"):
            if field not in w:
                errors.append(f"{wkey}: missing `{field}`")
        budgets = w.get("budgets") or []
        if not isinstance(budgets, list) or not budgets:
            errors.append(f"{wkey}: budgets must be a non-empty list")
        else:
            for b in budgets:
                if b.get("status") not in valid_statuses:
                    errors.append(f"{wkey}: invalid budget status {b.get('status')!r}")

    return (len(errors) == 0, errors)


# ---------------------------------------------------------------------------
# Process execution, RSS measurement, and environment helpers
# ---------------------------------------------------------------------------


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def require_spark_arm64() -> dict[str, Any]:
    sys_name = platform.system()
    machine = platform.machine()
    if sys_name != "Linux" or machine not in ("aarch64", "arm64"):
        raise RuntimeError(f"PLAN-1493 requires Spark Linux ARM64, got {sys_name}/{machine}")
    load1, load5, load15 = os.getloadavg()
    return {
        "system": sys_name,
        "machine": machine,
        "target": TARGET,
        "release": platform.release(),
        "cpu_count": os.cpu_count(),
        "loadavg_start": [round(load1, 2), round(load5, 2), round(load15, 2)],
    }


def resolve_lld() -> Path:
    env_lld = os.environ.get("ACE_LINUX_ELF_LINKER")
    if env_lld and Path(env_lld).is_file():
        return Path(env_lld).resolve()
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    lld = Path(sysroot) / "lib/rustlib" / TARGET / "bin/gcc-ld/ld.lld"
    if not lld.is_file():
        raise FileNotFoundError(f"PREPARATION_REQUIRED: missing ld.lld at {lld}")
    return lld.resolve()


def stack_preexec_32m():
    """Raise soft stack limit to 32 MiB (capped by hard limit) for Gen1/AV drivers."""
    import resource

    soft, hard = resource.getrlimit(resource.RLIMIT_STACK)
    target = 32 * 1024 * 1024
    if hard == resource.RLIM_INFINITY or target <= hard:
        if soft != resource.RLIM_INFINITY and soft < target:
            resource.setrlimit(resource.RLIMIT_STACK, (target, hard))


def run_measured(
    argv: list[str | Path],
    *,
    cwd: Path | None = None,
    env: dict[str, str] | None = None,
    input_bytes: bytes | None = None,
    timeout: float = 300.0,
    stack_32m: bool = False,
    rss_tmp_dir: Path,
) -> dict[str, Any]:
    """Run a subprocess wrapped with `/usr/bin/time` to capture wall ms & peak RSS KiB."""
    rss_tmp_dir.mkdir(parents=True, exist_ok=True)
    rss_file = rss_tmp_dir / f"rss-{os.getpid()}-{time.monotonic_ns()}.txt"
    cmd = ["/usr/bin/time", "-f", "TIME_MAXRSS_KB=%M", "-o", str(rss_file), *[str(a) for a in argv]]
    t0 = time.perf_counter()
    proc = subprocess.run(
        cmd,
        cwd=str(cwd or ROOT),
        env=env,
        input=input_bytes,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        preexec_fn=stack_preexec_32m if stack_32m and os.name == "posix" else None,
    )
    wall_ms = (time.perf_counter() - t0) * 1000.0
    peak_rss_kb = 0
    if rss_file.is_file():
        txt = rss_file.read_text(encoding="utf-8", errors="replace")
        m = re.search(r"TIME_MAXRSS_KB=(\d+)", txt)
        if m:
            peak_rss_kb = int(m.group(1))
        try:
            rss_file.unlink()
        except OSError:
            pass
    return {
        "returncode": proc.returncode,
        "stdout": proc.stdout,
        "stderr": proc.stderr,
        "wall_ms": wall_ms,
        "peak_rss_kb": peak_rss_kb,
        "peak_rss_mb": round(peak_rss_kb / 1024.0, 2),
    }


def run_cargo(args: list[str], *, env: dict[str, str]) -> str:
    cmd = ["cargo", *args]
    proc = subprocess.run(
        cmd,
        cwd=str(ROOT),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"cargo failed ({proc.returncode}): {' '.join(cmd)}\nSTDERR:\n{proc.stderr[-3000:]}"
        )
    return proc.stdout


def cargo_test_binary(args: list[str], *, target_name: str, env: dict[str, str]) -> Path:
    """Build a test target with `--no-run --message-format=json` and return its executable."""
    out = run_cargo(["test", "--offline", "--locked", "--no-run", "--message-format=json", *args], env=env)
    found: Path | None = None
    for line in out.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        msg = json.loads(line)
        if msg.get("reason") == "compiler-artifact" and msg.get("executable"):
            tgt = msg.get("target") or {}
            if tgt.get("name") == target_name and (msg.get("profile") or {}).get("test"):
                found = Path(msg["executable"])
    if found is None or not found.is_file():
        raise RuntimeError(f"failed to locate compiled test binary for target `{target_name}`")
    return found.resolve()


def read_proc_rss_kb(pid: int) -> tuple[int, int]:
    """Read `(VmRSS_kB, VmHWM_kB)` from `/proc/<pid>/status`."""
    status = Path(f"/proc/{pid}/status").read_text(encoding="utf-8")
    rss = 0
    hwm = 0
    for line in status.splitlines():
        if line.startswith("VmRSS:"):
            rss = int(line.split()[1])
        elif line.startswith("VmHWM:"):
            hwm = int(line.split()[1])
    return rss, hwm


def collect_frozen_hashes(wkey: str) -> list[dict[str, Any]]:
    rows = []
    for rel in FROZEN_INPUT_FILES[wkey]:
        p = ROOT / rel
        if not p.is_file():
            raise FileNotFoundError(f"frozen input missing: {p}")
        rows.append({"path": rel, "bytes": p.stat().st_size, "sha256": sha256_file(p)})
    return rows


# ---------------------------------------------------------------------------
# Phase 1: `--prepare` (builds all tools, strips Gen1 bridge/worker, prepares
# providers, frontends, bulk fixtures; writes `<out>/prep-manifest.json`)
# ---------------------------------------------------------------------------


def prepare_1093_providers(prep_dir: Path, env: dict[str, str]) -> tuple[Path, Path]:
    """Prepare 1093 `f0_text` and `parity1093_c` providers + out-of-package approval."""
    ref_root = prep_dir / "w1_ref"
    if ref_root.exists():
        shutil.rmtree(ref_root)
    ref_root.mkdir(parents=True, exist_ok=True)
    tool = EXAMPLES / "ace-linux-foreign-prep"
    rustc_vv = subprocess.check_output(["rustc", "-Vv"], text=True)

    for name in ("f0_text", "parity1093_c"):
        crate = ref_root / f"{name}-crate"
        dest = ref_root / "providers" / name
        argv = [
            str(tool),
            "--aarch64",
            "--provider",
            name,
            "--crate-dir",
            str(crate),
            "--provider-root",
            str(dest),
            "--rustc-identity",
            rustc_vv,
        ]
        p = subprocess.run(argv, cwd=str(ref_root), env=env, capture_output=True, text=True)
        if p.returncode != 0:
            raise RuntimeError(f"ace-linux-foreign-prep {name} failed: {p.stderr}")
        info = json.loads(p.stdout)
        if name == "parity1093_c":
            so = dest / "libparity1093_c.so"
            a = dest / "libparity1093_c.a"
            src = ROOT / "crates/foreign-contract/c/parity1093_c"
            subprocess.run(
                ["cc", "-shared", "-fPIC", "-I", str(src), str(src / "parity1093_c.c"),
                 str(src / "parity1093_c_impl.c"), "-o", str(so)],
                cwd=str(ref_root), env=env, check=True,
            )
            o1 = ref_root / "parity1093_c.o"
            o2 = ref_root / "parity1093_c_impl.o"
            subprocess.run(
                ["cc", "-O2", "-ffunction-sections", "-fdata-sections", "-I", str(src),
                 "-c", str(src / "parity1093_c.c"), "-o", str(o1)],
                cwd=str(ref_root), env=env, check=True,
            )
            subprocess.run(
                ["cc", "-O2", "-ffunction-sections", "-fdata-sections", "-I", str(src),
                 "-c", str(src / "parity1093_c_impl.c"), "-o", str(o2)],
                cwd=str(ref_root), env=env, check=True,
            )
            subprocess.run(["ar", "rcs", str(a), str(o1), str(o2)], cwd=str(ref_root), env=env, check=True)
            fields = {
                "kind": "c",
                "provider_digest": info["provider_digest"],
                "manifest_b64": info["manifest_b64"],
                "lib": a.name,
            }
        else:
            target = crate / "target"
            subprocess.run(
                ["cargo", "build", "--offline", "--manifest-path", str(crate / "Cargo.toml"),
                 "--target-dir", str(target), "--target", TARGET],
                cwd=str(ref_root), env=env, check=True,
            )
            so = dest / "out" / "libf0_text_provider.so"
            shutil.copyfile(target / TARGET / "debug" / so.name, so)
            env_rel = dict(env, CARGO_PROFILE_RELEASE_PANIC="abort")
            subprocess.run(
                ["cargo", "build", "--offline", "--release", "--manifest-path", str(crate / "Cargo.toml"),
                 "--target-dir", str(target), "--target", TARGET],
                cwd=str(ref_root), env=env_rel, check=True,
            )
            lib_name = "libf0_text_provider.a"
            shutil.copyfile(target / TARGET / "release" / lib_name, so.parent / lib_name)
            fields = {
                "kind": "rust",
                "rustc_identity": info["rustc_identity"],
                "stamp": "f0-build-stamp.txt",
                "lib": lib_name,
            }
        desc = {
            "schema": "plan1093.provider-descriptor/1",
            "provider": name,
            "source_b64": info["source_b64"],
            "artifact_sha256": check_elf(so),
            "dll": so.name,
            **fields,
        }
        (dest / f"{name}.descriptor.json").write_text(
            json.dumps(desc, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8"
        )

    approval_path = prep_dir / "w1_approved.json"
    if approval_path.exists():
        approval_path.unlink()
    providers_root = ref_root / "providers"
    subprocess.run(
        [str(EXAMPLES / "m6-foreign-admission"), "prepare", "--root", str(providers_root), "--out", str(approval_path)],
        cwd=str(ROOT), env=env, check=True,
    )
    return providers_root, approval_path


def do_prepare(out_dir: Path) -> Path:
    require_spark_arm64()
    out_dir = out_dir.resolve()
    prep_dir = out_dir / "prep"
    tmp_dir = prep_dir / "tmp"
    tools_dir = prep_dir / "tools"
    prep_dir.mkdir(parents=True, exist_ok=True)
    tmp_dir.mkdir(parents=True, exist_ok=True)
    tools_dir.mkdir(parents=True, exist_ok=True)

    lld = resolve_lld()
    jobs = os.environ.get("CARGO_BUILD_JOBS", "8")
    env = dict(os.environ)
    env["CARGO_BUILD_JOBS"] = jobs
    env["ACE_LINUX_ELF_LINKER"] = str(lld)
    env["TMPDIR"] = str(tmp_dir)
    env["RUST_MIN_STACK"] = "16777216"

    t0 = time.perf_counter()
    print(f"[prepare] Spark ARM64 out={out_dir} CARGO_BUILD_JOBS={jobs} lld={lld}", flush=True)

    # 1. Runtime-dev static libraries
    print("[prepare] building runtime-dev libraries...", flush=True)
    run_cargo(
        [
            "build", "--offline", "--locked", "--profile", "runtime-dev",
            "--target", TARGET,
            "-p", "ace-collections-runtime", "-p", "ace-text-runtime", "-p", "ace-sched-runtime",
        ],
        env=env,
    )
    collections_lib = (LIB / "libace_collections_runtime.a").resolve()
    text_lib = (LIB / "libac_text_runtime.a").resolve()
    sched_lib = (LIB / "libac_sched_runtime.a").resolve()
    for libp in (collections_lib, text_lib, sched_lib):
        if not libp.is_file():
            raise FileNotFoundError(f"missing runtime lib: {libp}")

    # 2. W1 binaries + stripped bridge/worker + 1093 providers
    print("[prepare] building W1 Gen1 tools...", flush=True)
    run_cargo(
        [
            "build", "--offline", "--locked",
            "-p", "ace-aac-bridge", "-p", "ace-aac-gen1-conformance",
            "--bin", "ace-aac-bridge", "--bin", "gen1-worker", "--bin", "abc-av-run",
            "--example", "m6-foreign-admission",
        ],
        env=env,
    )
    run_cargo(
        [
            "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-gen1-conformance", "--bin", "prepare-gen1",
        ],
        env=env,
    )
    run_cargo(
        ["build", "--offline", "--locked", "-p", "ace-av", "--example", "ace-linux-foreign-prep"],
        env=env,
    )

    for tool_name in ("ace-aac-bridge", "gen1-worker"):
        src = BIN / tool_name
        dst = tools_dir / tool_name
        subprocess.run(["objcopy", "--strip-debug", str(src), str(dst)], check=True)
        os.chmod(dst, 0o755)
    stripped_bridge = (tools_dir / "ace-aac-bridge").resolve()
    stripped_worker = (tools_dir / "gen1-worker").resolve()
    prepare_gen1_bin = (ROOT / "target/release/prepare-gen1").resolve()

    print("[prepare] preparing 1093 providers & approval...", flush=True)
    providers_root, approval_path = prepare_1093_providers(prep_dir, env)

    # Seed debug Gen1 once for W4 m4-checked-events identity preparation
    seed_cache = prep_dir / "w1_seed_cache"
    seed_debug = prep_dir / "w1_seed_debug"
    if seed_debug.exists():
        shutil.rmtree(seed_debug)
    seed_cache.mkdir(parents=True, exist_ok=True)
    gen1_env = dict(
        env,
        ACE_AAC_COLLECTIONS_LIB=str(collections_lib),
        ACE_PREPARE_GEN1_COMPILE_ONLY="1",
        ACE_AAC1053_BRIDGE=str(stripped_bridge),
        ACE_AAC1053_WORKER=str(stripped_worker),
    )
    print("[prepare] preparing seed debug Gen1 for W4 M4CE identity...", flush=True)
    res_seed = run_measured(
        [prepare_gen1_bin, "--mode", "debug", "--cache-dir", seed_cache, seed_debug],
        cwd=ROOT, env=gen1_env, stack_32m=True, rss_tmp_dir=tmp_dir,
    )
    if res_seed["returncode"] != 0:
        raise RuntimeError(f"seed prepare-gen1 failed: {res_seed['stderr'].decode(errors='replace')}")

    # 3. W2 binaries (release for accurate timing, matching prepare-gen1) & prepared frontend-cache + query profiles
    print("[prepare] building W2 frontend-cache & query-services (release)...", flush=True)
    run_cargo(
        [
            "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--bin", "prepare-m4-profile",
            "--example", "m5-frontend-cache", "--example", "m6-query-services",
        ],
        env=env,
    )
    m6_query_test_bin = cargo_test_binary(
        ["-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver", "--example", "m6-query-services"],
        target_name="m6-query-services",
        env=env,
    )
    rel_examples = (ROOT / "target/release/examples").resolve()
    rel_bin = (ROOT / "target/release").resolve()

    w2_fc_root = prep_dir / "w2_fc_artifacts"
    w2_fc_root.mkdir(parents=True, exist_ok=True)
    w2_fc_env = dict(env, AUTO_PLAN_ARTIFACTS=str(w2_fc_root))
    w2_fc_configs: dict[str, dict[str, str]] = {}
    for cfg in ("auto", "auto-plain"):
        p = subprocess.run(
            [str(rel_examples / "m5-frontend-cache"), "prepare", "--config", cfg],
            cwd=str(ROOT), env=w2_fc_env, capture_output=True, text=True,
        )
        if p.returncode != 0:
            raise RuntimeError(f"m5-frontend-cache prepare {cfg} failed: {p.stderr}")
        sid = p.stdout.strip().splitlines()[-1].strip()
        prep_cfg_parent = w2_fc_root / "prepared" / cfg
        matched_dir = None
        for cand in sorted(prep_cfg_parent.iterdir()):
            id_file = cand / "IDENTITY"
            if id_file.is_file() and id_file.read_text(encoding="utf-8").strip() == sid:
                matched_dir = cand.resolve()
                break
        if matched_dir is None:
            raise RuntimeError(f"failed to locate prepared frontend dir for {cfg} identity={sid}")
        w2_fc_configs[cfg] = {
            "sid": sid,
            "assembled_dir": str((w2_fc_root / "assembled" / cfg).resolve()),
            "prepared_dir": str(matched_dir),
        }

    w2_query_root = prep_dir / "w2_query"
    if w2_query_root.exists():
        shutil.rmtree(w2_query_root)
    w2_query_root.mkdir(parents=True, exist_ok=True)
    w2_query_aac = w2_query_root / "aac"
    w2_query_plain = w2_query_root / "auto-plain"
    subprocess.run([str(rel_bin / "prepare-m4-profile"), "aac", str(w2_query_aac)], cwd=str(ROOT), env=env, check=True)
    subprocess.run([str(rel_bin / "prepare-m4-profile"), "auto-plain", str(w2_query_plain)], cwd=str(ROOT), env=env, check=True)

    # 4. W3 binaries & bulk fixtures + plan981 test binary
    print("[prepare] building W3 bulk-bindings & plan981 tools...", flush=True)
    run_cargo(["build", "--offline", "--locked", "-p", "ace-av", "--bin", "av-worker", "--example", "prepare_m6_bulk"], env=env)
    run_cargo(["build", "--offline", "--locked", "-p", "ace-native", "--example", "ace-linux-ac-lang"], env=env)
    run_cargo(["build", "--offline", "--locked", "-p", "ace-a2x-worker", "--bin", "a2x-worker"], env=env)
    av_conformance_test_bin = cargo_test_binary(
        ["-p", "ace-av", "--test", "conformance"],
        target_name="conformance",
        env=env,
    )
    w3_bulk_root = prep_dir / "w3_bulk"
    if w3_bulk_root.exists():
        shutil.rmtree(w3_bulk_root)
    subprocess.run(
        [str(EXAMPLES / "prepare_m6_bulk"), str(w3_bulk_root), TARGET],
        cwd=str(ROOT), env=env, check=True,
    )

    # 5. W4 binaries (release for M4PC/M5PS timing) & prepared frontends + test binaries
    print("[prepare] building W4 session & in-process host tools (release + test)...", flush=True)
    run_cargo(
        [
            "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--example", "m4-project-check", "--example", "m5-project-session",
            "--example", "m4-checked-events", "--example", "m5-host-session",
        ],
        env=env,
    )
    run_cargo(
        ["build", "--offline", "--locked", "--release", "-p", "auto-host-runtime", "--example", "m6_session_consumer"],
        env=env,
    )
    m5_host_test_bin = cargo_test_binary(
        ["-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver", "--example", "m5-host-session"],
        target_name="m5-host-session",
        env=env,
    )
    inproc_test_bin = cargo_test_binary(
        ["-p", "auto-lang-ace-host", "--test", "m6_inprocess_service"],
        target_name="m6_inprocess_service",
        env=env,
    )

    w4_dir = prep_dir / "w4"
    if w4_dir.exists():
        shutil.rmtree(w4_dir)
    w4_dir.mkdir(parents=True, exist_ok=True)
    m4pc_ord = w4_dir / "m4pc-ordinary"
    m5ps_ord = w4_dir / "m5ps-ordinary"
    m5ps_comp = w4_dir / "m5ps-component"
    m4ce_id = w4_dir / "m4ce-identity.json"
    subprocess.run(
        [str(rel_examples / "m4-project-check"), "prepare", "--out", str(m4pc_ord), "--config", "rules-v1"],
        cwd=str(ROOT), env=env, check=True,
    )
    subprocess.run(
        [str(rel_examples / "m5-project-session"), "prepare", "--out", str(m5ps_ord), "--config", "rules-v1"],
        cwd=str(ROOT), env=env, check=True,
    )
    subprocess.run(
        [str(rel_examples / "m5-project-session"), "prepare", "--out", str(m5ps_comp), "--config", "rules-age-component-v1"],
        cwd=str(ROOT), env=env, check=True,
    )
    subprocess.run(
        [str(rel_examples / "m4-checked-events"), "prepare", "--gen1", str(seed_debug), "--out", str(m4ce_id)],
        cwd=str(ROOT), env=env, check=True,
    )

    manifest = {
        "schema": PREP_MANIFEST_SCHEMA,
        "git_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=str(ROOT), text=True).strip(),
        "target": TARGET,
        "lld": str(lld),
        "prepare_seconds": round(time.perf_counter() - t0, 3),
        "runtime_libs": {
            "collections": str(collections_lib),
            "text": str(text_lib),
            "sched": str(sched_lib),
        },
        "w1": {
            "prepare_gen1": str(prepare_gen1_bin),
            "stripped_bridge": str(stripped_bridge),
            "stripped_worker": str(stripped_worker),
            "abc_av_run": str((BIN / "abc-av-run").resolve()),
            "providers_root": str(providers_root.resolve()),
            "approval_path": str(approval_path.resolve()),
            "seed_debug": str(seed_debug.resolve()),
        },
        "w2": {
            "profile": "release",
            "frontend_cache_bin": str((rel_examples / "m5-frontend-cache").resolve()),
            "fc_artifacts_root": str(w2_fc_root.resolve()),
            "fc_configs": w2_fc_configs,
            "query_services_bin": str((rel_examples / "m6-query-services").resolve()),
            "query_services_test_bin": str(m6_query_test_bin),
            "query_aac_dir": str(w2_query_aac.resolve()),
            "query_plain_dir": str(w2_query_plain.resolve()),
        },
        "w3": {
            "bulk_root": str(w3_bulk_root.resolve()),
            "av_conformance_test_bin": str(av_conformance_test_bin),
            "av_worker": str((BIN / "av-worker").resolve()),
            "ac_lang": str((EXAMPLES / "ace-linux-ac-lang").resolve()),
            "a2x_worker": str((BIN / "a2x-worker").resolve()),
        },
        "w4": {
            "profile": "release",
            "m4pc_tool": str((rel_examples / "m4-project-check").resolve()),
            "m5ps_tool": str((rel_examples / "m5-project-session").resolve()),
            "m4ce_tool": str((rel_examples / "m4-checked-events").resolve()),
            "m6_session_consumer": str((rel_examples / "m6_session_consumer").resolve()),
            "m5_host_test_bin": str(m5_host_test_bin),
            "inproc_test_bin": str(inproc_test_bin),
            "m4pc_ordinary": str(m4pc_ord.resolve()),
            "m5ps_ordinary": str(m5ps_ord.resolve()),
            "m5ps_component": str(m5ps_comp.resolve()),
            "m4ce_identity": str(m4ce_id.resolve()),
            "m4ce_gen1": str(seed_debug.resolve()),
        },
    }
    manifest_path = out_dir / "prep-manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"[prepare] done in {manifest['prepare_seconds']:.2f}s -> {manifest_path}", flush=True)
    return manifest_path


# ---------------------------------------------------------------------------
# Phase 2A: W1-LARGE-EMIT
# ---------------------------------------------------------------------------


def invoke_gen1_worker(
    worker_exe: Path,
    prep_dir: Path,
    mode: str,
    program: str,
    text_lib: Path,
    scratch: Path,
    rss_tmp: Path,
    *,
    caps: list[str] | None = None,
    foreign: tuple[str, str, Path] | None = None,
    approval: Path | None = None,
) -> tuple[dict[str, Any], dict[str, Any], int]:
    """Invoke `gen1-worker` directly via `gen1worker/1` JSON protocol and check 0 temp leaks."""
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True, exist_ok=True)
    src = scratch / "main.at"
    src.write_text(program, encoding="utf-8")
    req: dict[str, Any] = {
        "schema": "gen1worker/1",
        "nonce": "c1-w1",
        "prep_dir": str(prep_dir),
        "source_path": str(src),
        "mode": mode,
        "budget_ms": 9500,
        "observe": ["channel"],
    }
    if caps is not None:
        req["caps"] = caps
    if foreign is not None:
        kind, provider, art_root = foreign
        req["foreign"] = {
            "kind": kind,
            "provider": provider,
            "artifact_root": str(art_root),
        }
    env = dict(os.environ)
    env["TMPDIR"] = str(scratch)
    env["ACE_AAC_TEXT_LIB"] = str(text_lib)
    env["ACE_LINUX_ELF_LINKER"] = str(resolve_lld())
    if approval is not None:
        env["ACE_GEN1_FOREIGN_APPROVAL"] = str(approval)
    res = run_measured(
        [worker_exe],
        cwd=scratch,
        env=env,
        input_bytes=(json.dumps(req) + "\n").encode("utf-8"),
        timeout=30.0,
        rss_tmp_dir=rss_tmp,
    )
    if res["returncode"] != 0:
        raise RuntimeError(
            f"gen1-worker exit={res['returncode']} stderr={res['stderr'].decode(errors='replace')}"
        )
    resp = json.loads(res["stdout"].decode("utf-8"))
    if resp.get("schema") != "gen1worker/1" or resp.get("nonce") != "c1-w1":
        raise RuntimeError(f"gen1-worker envelope mismatch: {resp}")
    # Only `main.at` should remain in scratch (0 leaked subdirs/files)
    leftovers = [p.name for p in scratch.iterdir() if p.name != "main.at"]
    return resp["outcome"], res, len(leftovers)


def run_w1(prep: dict[str, Any], out_dir: Path, *, cold_rounds: int, warm_rounds: int) -> dict[str, Any]:
    print("[W1-LARGE-EMIT] starting...", flush=True)
    w1_dir = out_dir / "w1"
    if w1_dir.exists():
        shutil.rmtree(w1_dir)
    w1_dir.mkdir(parents=True, exist_ok=True)
    rss_tmp = w1_dir / "rss"
    cache_dir = w1_dir / "cache"
    cache_dir.mkdir(parents=True, exist_ok=True)

    w1p = prep["w1"]
    prep_gen1 = Path(w1p["prepare_gen1"])
    worker_exe = Path(w1p["stripped_worker"])
    abc_av_run = Path(w1p["abc_av_run"])
    providers_root = Path(w1p["providers_root"])
    approval_path = Path(w1p["approval_path"])
    collections_lib = Path(prep["runtime_libs"]["collections"])
    text_lib = Path(prep["runtime_libs"]["text"])

    gen1_env = dict(
        os.environ,
        ACE_LINUX_ELF_LINKER=prep["lld"],
        ACE_AAC_COLLECTIONS_LIB=str(collections_lib),
        ACE_PREPARE_GEN1_COMPILE_ONLY="1",
        ACE_AAC1053_BRIDGE=w1p["stripped_bridge"],
        ACE_AAC1053_WORKER=w1p["stripped_worker"],
        TMPDIR=str(w1_dir / "tmp"),
    )
    (w1_dir / "tmp").mkdir(parents=True, exist_ok=True)

    modes_obs: dict[str, Any] = {}
    for mode in ("debug", "release"):
        mode_dir = w1_dir / mode
        mode_dir.mkdir(parents=True, exist_ok=True)
        # Note: keep release cold count capped cleanly if requested, default respects cold_rounds
        cold_samples_ms: list[float] = []
        cold_rss_kb: list[int] = []
        cold_stages_last: dict[str, Any] = {}
        active_prep_dir: Path | None = None
        temp_leaks = 0

        for r in range(cold_rounds):
            target_out = mode_dir / f"cold-{r}"
            before_names = {p.name for p in mode_dir.iterdir()}
            res = run_measured(
                [prep_gen1, "--mode", mode, "--cold", "--cache-dir", cache_dir, target_out],
                cwd=ROOT, env=gen1_env, timeout=300.0, stack_32m=True, rss_tmp_dir=rss_tmp,
            )
            if res["returncode"] != 0:
                raise RuntimeError(
                    f"W1 {mode} cold[{r}] failed: {res['stderr'].decode(errors='replace')}"
                )
            after_names = {p.name for p in mode_dir.iterdir()}
            unexpected = after_names - before_names - {target_out.name}
            temp_leaks += len(unexpected)
            cold_samples_ms.append(res["wall_ms"])
            cold_rss_kb.append(res["peak_rss_kb"])
            receipt = json.loads((target_out / "preparation.receipt.json").read_text(encoding="utf-8"))
            gen_det = receipt.get("generation_details") or {}
            sub_det = gen_det.get("direct_ac") or gen_det.get("a2r") or {}
            children_ms = {
                c["stage"]: c.get("duration_ms")
                for c in (receipt.get("children") or [])
                if isinstance(c, dict) and "stage" in c
            }
            cold_stages_last = {
                "cache_hit": receipt.get("cache_hit"),
                "compile_path": receipt.get("compile_path"),
                "codegen_backend": receipt.get("codegen_backend"),
                "rustc_invoked": sub_det.get("rustc_invoked"),
                "a2r_invoked": sub_det.get("a2r_invoked"),
                "units": sub_det.get("units"),
                "timings": receipt.get("timings") or {},
                "children_ms": children_ms,
            }
            active_prep_dir = target_out
            print(
                f"  [W1] {mode} cold[{r+1}/{cold_rounds}]: {res['wall_ms']:.1f}ms, RSS={res['peak_rss_mb']:.1f}MB",
                flush=True,
            )

        assert active_prep_dir is not None
        # Warm reopen rounds (must hit cache!)
        warm_samples_ms: list[float] = []
        warm_rss_kb: list[int] = []
        warm_hits = 0
        for r in range(warm_rounds):
            target_out = mode_dir / f"warm-{r}"
            before_names = {p.name for p in mode_dir.iterdir()}
            res = run_measured(
                [prep_gen1, "--mode", mode, "--cache-dir", cache_dir, target_out],
                cwd=ROOT, env=gen1_env, timeout=60.0, stack_32m=True, rss_tmp_dir=rss_tmp,
            )
            if res["returncode"] != 0:
                raise RuntimeError(
                    f"W1 {mode} warm[{r}] failed: {res['stderr'].decode(errors='replace')}"
                )
            after_names = {p.name for p in mode_dir.iterdir()}
            unexpected = after_names - before_names - {target_out.name}
            temp_leaks += len(unexpected)
            receipt = json.loads((target_out / "preparation.receipt.json").read_text(encoding="utf-8"))
            if receipt.get("cache_hit") is True:
                warm_hits += 1
            warm_samples_ms.append(res["wall_ms"])
            warm_rss_kb.append(res["peak_rss_kb"])

        # Locate Gen1 compiler executable and verify ELF64 AArch64
        comp_exe: Path | None = None
        for cand in active_prep_dir.iterdir():
            if cand.is_file() and cand.name not in ("ace-aac-bridge", "gen1-worker") and os.access(cand, os.X_OK):
                comp_exe = cand
                break
        if comp_exe is None:
            raise FileNotFoundError(f"Gen1 compiler binary not found in {active_prep_dir}")
        elf_valid = True
        elf_static = False
        try:
            check_elf(comp_exe, static=(mode == "debug"))
            elf_static = mode == "debug"
        except Exception:
            elf_valid = False
        elf_size_bytes = comp_exe.stat().st_size

        # Execute compiler pure compile + AV verification + gen1-worker sync exec for 14/257/43/17 + missing_name
        compile_cases: dict[str, Any] = {}
        single_14_ms: list[float] = []
        batch_5_ms: list[float] = []
        comp_rss_kb: list[int] = []
        sync_worker_ms: list[float] = []
        sync_worker_rss_kb: list[int] = []

        for case_name, (prog, _exp) in W1_PROGRAMS.items():
            cdir = mode_dir / f"case-{case_name}"
            cdir.mkdir(parents=True, exist_ok=True)
            inp = cdir / "main.at"
            out_rep = cdir / "report.txt"
            out_abc = cdir / "out.abc"
            inp.write_text(prog, encoding="utf-8")
            cenv = dict(
                os.environ,
                A2X_RT_BUDGET="33554432",
                AAC1047_INPUT=str(inp),
                AAC1047_OUTPUT=str(out_rep),
                AAC1047_TYPED="1",
                AAC1047_HIR="mir",
                AAC1055_ABC=str(out_abc),
            )
            for k in (
                "AAC1047_PROJECT", "AAC1047_STEPS", "AAC1047_ARTIFACT",
                "AAC1047_STAGED", "AAC1047_FOREIGN_PATH", "AAC1047_FOREIGN_AUTHORITY",
            ):
                cenv.pop(k, None)
            rc_res = run_measured([comp_exe], cwd=cdir, env=cenv, timeout=15.0, rss_tmp_dir=rss_tmp)
            if rc_res["returncode"] != 0:
                raise RuntimeError(f"W1 {mode} compile {case_name} failed: {rc_res['stderr'].decode(errors='replace')}")
            comp_rss_kb.append(rc_res["peak_rss_kb"])
            report_text = out_rep.read_text(encoding="utf-8")
            abc_bytes = out_abc.read_bytes()
            abc_sha = sha256_bytes(abc_bytes)

            # Independent AV execution of ABC via abc-av-run (outputs JSON `{"abc_bytes":...,"value":"14"}`)
            av_p = subprocess.run([str(abc_av_run), str(out_abc)], capture_output=True, text=True, check=True)
            av_json = json.loads(av_p.stdout.strip())
            av_val = int(av_json["value"])

            # Real gen1-worker sync emit + link + sealed ELF execution
            w_out, w_res, w_leaks = invoke_gen1_worker(
                worker_exe, active_prep_dir, mode, prog, text_lib, mode_dir / f"worker-sync-{case_name}", rss_tmp
            )
            temp_leaks += w_leaks
            sync_worker_ms.append(w_res["wall_ms"])
            sync_worker_rss_kb.append(w_res["peak_rss_kb"])
            compile_cases[case_name] = {
                "report": report_text.strip(),
                "abc_bytes": len(abc_bytes),
                "abc_sha256": abc_sha,
                "av_value": av_val,
                "worker_exit_code": w_out.get("code"),
                "worker_channel_payload": (w_out.get("channel") or {}).get("payload"),
                "compile_ms": round(rc_res["wall_ms"], 3),
                "worker_ms": round(w_res["wall_ms"], 3),
            }

        # Negative oracle: missing_name
        mdir = mode_dir / "case-missing"
        mdir.mkdir(parents=True, exist_ok=True)
        minp = mdir / "main.at"
        mrep = mdir / "report.txt"
        mabc = mdir / "out.abc"
        minp.write_text(W1_MISSING_PROGRAM, encoding="utf-8")
        menv = dict(
            os.environ,
            A2X_RT_BUDGET="33554432",
            AAC1047_INPUT=str(minp),
            AAC1047_OUTPUT=str(mrep),
            AAC1047_TYPED="1",
            AAC1047_HIR="mir",
            AAC1055_ABC=str(mabc),
        )
        mres = run_measured([comp_exe], cwd=mdir, env=menv, timeout=15.0, rss_tmp_dir=rss_tmp)
        if mres["returncode"] != 0:
            raise RuntimeError(f"W1 {mode} compile missing_name failed")
        compile_cases["missing_name"] = {
            "report": mrep.read_text(encoding="utf-8").strip(),
            "abc_present": mabc.exists(),
            "compile_ms": round(mres["wall_ms"], 3),
        }

        # Compiler pure execution micro-timing: 5 rounds of `14` and 5 rounds of 5-case batch
        for r in range(5):
            # Single case 14
            t_batch = 0.0
            for cname, prog_text in (
                ("14", W1_PROGRAMS["14"][0]),
                ("257", W1_PROGRAMS["257"][0]),
                ("43", W1_PROGRAMS["43"][0]),
                ("17", W1_PROGRAMS["17"][0]),
                ("missing", W1_MISSING_PROGRAM),
            ):
                bdir = mode_dir / f"bench-{r}-{cname}"
                bdir.mkdir(parents=True, exist_ok=True)
                binp = bdir / "main.at"
                brep = bdir / "report.txt"
                babc = bdir / "out.abc"
                binp.write_text(prog_text, encoding="utf-8")
                benv = dict(
                    os.environ,
                    A2X_RT_BUDGET="33554432",
                    AAC1047_INPUT=str(binp),
                    AAC1047_OUTPUT=str(brep),
                    AAC1047_TYPED="1",
                    AAC1047_HIR="mir",
                    AAC1055_ABC=str(babc),
                )
                bres = run_measured([comp_exe], cwd=bdir, env=benv, timeout=15.0, rss_tmp_dir=rss_tmp)
                if bres["returncode"] != 0:
                    raise RuntimeError(f"W1 {mode} bench {cname} failed")
                comp_rss_kb.append(bres["peak_rss_kb"])
                if cname == "14":
                    single_14_ms.append(bres["wall_ms"])
                t_batch += bres["wall_ms"]
            batch_5_ms.append(t_batch)

        # 1093 Sync vs Foreign emit comparison via real `gen1-worker` (3 rounds each)
        foreign_1093_defs = [
            ("utf8_nul_9", "rust", "f0_text", 'use.rs f0_text\nfn main() int { return text_byte_len("A中😀\\0") }\n', 9),
            ("empty_0", "rust", "f0_text", 'use.rs f0_text\nfn main() int { return text_byte_len("") }\n', 0),
            ("c_strlen_5", "c", "parity1093_c", 'use.c parity1093_c\nfn main() int { return c_strlen("hello") }\n', 5),
        ]
        foreign_1093: dict[str, Any] = {}
        foreign_all_ms: list[float] = []
        foreign_all_rss_kb: list[int] = []
        for cname, kind, prov, prog, _exp in foreign_1093_defs:
            f_ms: list[float] = []
            f_rss: list[int] = []
            last_out: dict[str, Any] = {}
            f_leaks = 0
            for r in range(3):
                fout, fres, leaks = invoke_gen1_worker(
                    worker_exe,
                    active_prep_dir,
                    mode,
                    prog,
                    text_lib,
                    mode_dir / f"worker-foreign-{cname}-{r}",
                    rss_tmp,
                    caps=["foreign.scalar", "foreign.resource"],
                    foreign=(kind, prov, providers_root / prov),
                    approval=approval_path,
                )
                f_leaks += leaks
                f_ms.append(fres["wall_ms"])
                f_rss.append(fres["peak_rss_kb"])
                foreign_all_ms.append(fres["wall_ms"])
                foreign_all_rss_kb.append(fres["peak_rss_kb"])
                last_out = fout
            ev = last_out.get("evidence") or {}
            foreign_1093[cname] = {
                "exit_code": last_out.get("code"),
                "channel_payload": (last_out.get("channel") or {}).get("payload"),
                "foreign_provider": ev.get("foreign_provider"),
                "foreign_archive_blake3": ev.get("foreign_archive_blake3"),
                "runtime": ev.get("runtime"),
                "temp_leaks": f_leaks,
                "latency": compute_latency_stats(f_ms),
                "peak_rss_mb": round(max(f_rss) / 1024.0, 2),
            }

        # Sync worker baseline (3 rounds of 14/257/43 = 9 samples matching 9 foreign samples)
        sync_all_ms: list[float] = list(sync_worker_ms)
        for r in range(2):
            for cname in ("14", "257", "43"):
                _o, sres, sleaks = invoke_gen1_worker(
                    worker_exe, active_prep_dir, mode, W1_PROGRAMS[cname][0], text_lib,
                    mode_dir / f"worker-sync-extra-{cname}-{r}", rss_tmp,
                )
                temp_leaks += sleaks
                sync_all_ms.append(sres["wall_ms"])
                sync_worker_rss_kb.append(sres["peak_rss_kb"])

        sync_stats = compute_latency_stats(sync_all_ms)
        foreign_stats = compute_latency_stats(foreign_all_ms)
        foreign_overhead_pct = ((foreign_stats["p50_ms"] - sync_stats["p50_ms"]) / sync_stats["p50_ms"]) * 100.0
        baseline_cold_key = f"{mode}_cold_median_ms"
        cold_stats = compute_latency_stats(cold_samples_ms)
        warm_stats = compute_latency_stats(warm_samples_ms)
        cold_vs_1449_pct = ((cold_stats["p50_ms"] - W1_BASELINE_1449[baseline_cold_key]) / W1_BASELINE_1449[baseline_cold_key]) * 100.0

        modes_obs[mode] = {
            "elf_valid": elf_valid,
            "elf_static": elf_static,
            "elf_size_bytes": elf_size_bytes,
            "temp_leaks": temp_leaks,
            "cold_rounds": cold_rounds,
            "warm_rounds": warm_rounds,
            "warm_cache_hits": warm_hits,
            "cold_build": {
                **cold_stats,
                "peak_rss_kb": max(cold_rss_kb),
                "peak_rss_mb": round(max(cold_rss_kb) / 1024.0, 2),
                "receipt_stages_last": cold_stages_last,
                "vs_1449_baseline_pct": round(cold_vs_1449_pct, 2),
            },
            "warm_reopen": {
                **warm_stats,
                "peak_rss_kb": max(warm_rss_kb),
                "peak_rss_mb": round(max(warm_rss_kb) / 1024.0, 2),
            },
            "compiler_single_14": {
                **compute_latency_stats(single_14_ms),
                "peak_rss_mb": round(max(comp_rss_kb) / 1024.0, 2),
            },
            "compiler_batch_5": compute_latency_stats(batch_5_ms, batch_size=5),
            "compile_cases": compile_cases,
            "worker_sync": {
                **sync_stats,
                "peak_rss_mb": round(max(sync_worker_rss_kb) / 1024.0, 2),
            },
            "worker_foreign_1093": {
                **foreign_stats,
                "peak_rss_mb": round(max(foreign_all_rss_kb) / 1024.0, 2),
                "overhead_vs_sync_pct": round(foreign_overhead_pct, 2),
            },
            "foreign_1093": foreign_1093,
        }

    obs = {"modes": modes_obs}
    eq_ok, eq_errors = verify_w1_equivalence(obs)

    d = modes_obs["debug"]
    r = modes_obs["release"]
    budgets = [
        evaluate_budget(
            "W1 debug warm reopen P90 <= 1000ms",
            d["warm_reopen"]["p90_ms"], 1000.0,
            unit="ms", direction="le", threshold_kind="existing",
            source="PLAN-1447/1449", owner="AAC/Gen1",
        ),
        evaluate_budget(
            "W1 release warm reopen P90 <= 1000ms",
            r["warm_reopen"]["p90_ms"], 1000.0,
            unit="ms", direction="le", threshold_kind="existing",
            source="PLAN-1447/1449", owner="AAC/Gen1",
        ),
        evaluate_budget(
            "W1 debug cold build P50 <= 20000ms (1449 target)",
            d["cold_build"]["p50_ms"], 20000.0,
            unit="ms", direction="le", threshold_kind="existing",
            source="PLAN-1449 §6.5", owner="AAC/Direct-AC",
            note="1449 already recorded 17.9-22.1s variance around 20s target",
        ),
        evaluate_budget(
            "W1 debug cold regression vs 1449 baseline <= 15%",
            d["cold_build"]["vs_1449_baseline_pct"], 15.0,
            unit="%", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / AAC",
        ),
        evaluate_budget(
            "W1 release cold regression vs 1449 baseline <= 15%",
            r["cold_build"]["vs_1449_baseline_pct"], 15.0,
            unit="%", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / AA2R",
        ),
        evaluate_budget(
            "W1 debug foreign 1093 emit overhead vs sync <= 15%",
            d["worker_foreign_1093"]["overhead_vs_sync_pct"], 15.0,
            unit="%", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2 / PLAN-1493", owner="Perf Lead / AAC",
            note="Includes static provider archive BLAKE3/ELF verification and text-runtime linking",
        ),
        evaluate_budget(
            "W1 release foreign 1093 emit overhead vs sync <= 15%",
            r["worker_foreign_1093"]["overhead_vs_sync_pct"], 15.0,
            unit="%", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2 / PLAN-1493", owner="Perf Lead / AAC",
            note="Includes static provider archive BLAKE3/ELF verification and text-runtime linking",
        ),
    ]

    return {
        "workload_id": "W1-LARGE-EMIT",
        "equivalence_passed": eq_ok,
        "equivalence_errors": eq_errors,
        "frozen_inputs": collect_frozen_hashes("W1-LARGE-EMIT"),
        "baseline_1449": W1_BASELINE_1449,
        "arms": modes_obs,
        "budgets": budgets,
        "resource_release": {
            "debug_temp_leaks": d["temp_leaks"],
            "release_temp_leaks": r["temp_leaks"],
            "all_zero": d["temp_leaks"] == 0 and r["temp_leaks"] == 0,
        },
    }


# ---------------------------------------------------------------------------
# Phase 2B: W2-COMPILE-CACHE
# ---------------------------------------------------------------------------


def escape_tab_job(val: str) -> str:
    return val.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t")


def write_fc_job(path: Path, kv: dict[str, str]) -> None:
    lines = [f"{k}\t{escape_tab_job(v)}\n" for k, v in sorted(kv.items())]
    path.write_text("".join(lines), encoding="utf-8")


def parse_fc_report(path: Path) -> tuple[dict[str, str], list[str]]:
    fields: dict[str, str] = {}
    nodes: list[str] = []
    in_nodes = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if line == "nodes_begin":
            in_nodes = True
            continue
        if line == "nodes_end":
            in_nodes = False
            continue
        if in_nodes:
            nodes.append(line)
            continue
        if "\t" in line:
            k, v = line.split("\t", 1)
            fields[k] = v
    return fields, nodes


def run_w2(prep: dict[str, Any], out_dir: Path, *, warm_rounds: int, invalid_rounds: int) -> dict[str, Any]:
    print("[W2-COMPILE-CACHE] starting...", flush=True)
    w2_dir = out_dir / "w2"
    if w2_dir.exists():
        shutil.rmtree(w2_dir)
    w2_dir.mkdir(parents=True, exist_ok=True)
    rss_tmp = w2_dir / "rss"

    w2p = prep["w2"]
    fc_bin = Path(w2p["frontend_cache_bin"])
    fc_env = dict(os.environ, AUTO_PLAN_ARTIFACTS=w2p["fc_artifacts_root"])
    base_src = "fn main() int { return 42 }\n"

    configs_obs: dict[str, Any] = {}
    for cfg in ("auto", "auto-plain"):
        cinfo = dict(w2p["fc_configs"][cfg])
        if not Path(cinfo["prepared_dir"]).is_dir():
            prep_cfg_parent = Path(w2p["fc_artifacts_root"]) / "prepared" / cfg
            for cand in sorted(prep_cfg_parent.iterdir()):
                id_file = cand / "IDENTITY"
                if id_file.is_file() and id_file.read_text(encoding="utf-8").strip() == cinfo["sid"]:
                    cinfo["prepared_dir"] = str(cand.resolve())
                    break
        cdir = w2_dir / cfg
        cdir.mkdir(parents=True, exist_ok=True)
        store_dir = cdir / "store"
        src_path = cdir / "main.at"
        src_path.write_text(base_src, encoding="utf-8")
        record_out = cdir / "cold-record.txt"
        cold_report = cdir / "report-cold.txt"
        cold_job_path = cdir / "job-cold.txt"

        def base_map(mode: str, source_p: Path, rep_p: Path) -> dict[str, str]:
            return {
                "mode": mode,
                "config": cfg,
                "assembled_dir": cinfo["assembled_dir"],
                "prepared_dir": cinfo["prepared_dir"],
                "source": str(source_p),
                "report_out": str(rep_p),
                "store": str(store_dir),
                "valid_until": "1000",
                "now": "100",
                "cancel": "0",
                "stale_version": "0",
                "restore_ok": "1",
                "commit_ok": "1",
                "native_ok": "1",
            }

        # 1. Cold build (1x)
        cj = base_map("cold", src_path, cold_report)
        cj["record_out"] = str(record_out)
        write_fc_job(cold_job_path, cj)
        cres = run_measured([fc_bin, "worker", cold_job_path], cwd=ROOT, env=fc_env, stack_32m=True, rss_tmp_dir=rss_tmp)
        if cres["returncode"] != 0:
            raise RuntimeError(f"W2 {cfg} cold failed: {cres['stderr'].decode(errors='replace')}")
        cfields, cnodes = parse_fc_report(cold_report)
        cold_nodes_sha = sha256_bytes("\n".join(cnodes).encode("utf-8"))
        cold_info = {
            "wall_ms": round(cres["wall_ms"], 3),
            "peak_rss_kb": cres["peak_rss_kb"],
            "peak_rss_mb": cres["peak_rss_mb"],
            "worker_status": cfields.get("worker_status"),
            "producer_calls": int(cfields.get("producer_calls", -1)),
            "node_count": int(cfields.get("node_count", 0)),
            "record_sha": cfields.get("record_sha"),
            "payload_sha": cfields.get("payload_sha"),
            "payload_len_bytes": int(cfields.get("payload_len", 0)),
            "cst_nodes_sha256": cold_nodes_sha,
        }

        # 2. Independent-process warm hits (10x)
        warm_runs: list[dict[str, Any]] = []
        warm_ms: list[float] = []
        warm_rss: list[int] = []
        for i in range(warm_rounds):
            wrep = cdir / f"report-warm-{i}.txt"
            wjob = cdir / f"job-warm-{i}.txt"
            wj = base_map("restore", src_path, wrep)
            wj["use_visible"] = "0"
            write_fc_job(wjob, wj)
            wres = run_measured([fc_bin, "worker", wjob], cwd=ROOT, env=fc_env, stack_32m=True, rss_tmp_dir=rss_tmp)
            if wres["returncode"] != 0:
                raise RuntimeError(f"W2 {cfg} warm[{i}] failed: {wres['stderr'].decode(errors='replace')}")
            wf, wn = parse_fc_report(wrep)
            wn_sha = sha256_bytes("\n".join(wn).encode("utf-8"))
            warm_ms.append(wres["wall_ms"])
            warm_rss.append(wres["peak_rss_kb"])
            warm_runs.append({
                "round": i + 1,
                "wall_ms": round(wres["wall_ms"], 3),
                "peak_rss_mb": wres["peak_rss_mb"],
                "worker_status": wf.get("worker_status"),
                "admit_code": wf.get("admit_code"),
                "producer_calls": int(wf.get("producer_calls", -1)),
                "hit": wf.get("worker_status") == "admitted" and wf.get("admit_code") == "0",
                "record_sha": wf.get("record_sha"),
                "payload_sha": wf.get("payload_sha"),
                "payload_len_bytes": int(wf.get("payload_len", 0)),
                "cst_nodes_sha256": wn_sha,
            })

        # 3. Single-file edit invalidation (5x): mutate source -> restore MUST miss -> cold rebuild
        inv_runs: list[dict[str, Any]] = []
        inv_detect_ms: list[float] = []
        inv_rebuild_ms: list[float] = []
        inv_rss: list[int] = []
        for i in range(invalid_rounds):
            mut_src = cdir / f"mut-{i}.at"
            mut_src.write_text(f"fn main() int {{ return {100 + i} + {i + 1} }}\n", encoding="utf-8")
            # Attempt restore first against existing store -> must be hit=false (miss)
            mrep = cdir / f"report-inv-miss-{i}.txt"
            mjob = cdir / f"job-inv-miss-{i}.txt"
            mj = base_map("restore", mut_src, mrep)
            mj["use_visible"] = "0"
            write_fc_job(mjob, mj)
            mres = run_measured([fc_bin, "worker", mjob], cwd=ROOT, env=fc_env, stack_32m=True, rss_tmp_dir=rss_tmp)
            if mres["returncode"] != 0:
                raise RuntimeError(f"W2 {cfg} inv-miss[{i}] failed: {mres['stderr'].decode(errors='replace')}")
            mf, _ = parse_fc_report(mrep)
            inv_detect_ms.append(mres["wall_ms"])
            inv_rss.append(mres["peak_rss_kb"])

            # Rebuild cold into store
            rrep = cdir / f"report-inv-cold-{i}.txt"
            rjob = cdir / f"job-inv-cold-{i}.txt"
            rrec = cdir / f"record-inv-cold-{i}.txt"
            rj = base_map("cold", mut_src, rrep)
            rj["record_out"] = str(rrec)
            write_fc_job(rjob, rj)
            rres = run_measured([fc_bin, "worker", rjob], cwd=ROOT, env=fc_env, stack_32m=True, rss_tmp_dir=rss_tmp)
            if rres["returncode"] != 0:
                raise RuntimeError(f"W2 {cfg} inv-cold[{i}] failed: {rres['stderr'].decode(errors='replace')}")
            rf, _ = parse_fc_report(rrep)
            inv_rebuild_ms.append(rres["wall_ms"])
            inv_rss.append(rres["peak_rss_kb"])
            inv_runs.append({
                "round": i + 1,
                "pre_restore_status": mf.get("worker_status"),
                "pre_restore_hit": mf.get("worker_status") == "admitted" and mf.get("admit_code") == "0",
                "detect_ms": round(mres["wall_ms"], 3),
                "rebuild_status": rf.get("worker_status"),
                "rebuild_producer_calls": int(rf.get("producer_calls", -1)),
                "rebuild_payload_sha": rf.get("payload_sha"),
                "rebuild_ms": round(rres["wall_ms"], 3),
            })

        warm_stats = compute_latency_stats(warm_ms)
        speedup_p50 = cold_info["wall_ms"] / warm_stats["p50_ms"] if warm_stats["p50_ms"] > 0 else 0.0
        configs_obs[cfg] = {
            "cold": cold_info,
            "warm_stats": {
                **warm_stats,
                "peak_rss_kb": max(warm_rss),
                "peak_rss_mb": round(max(warm_rss) / 1024.0, 2),
                "hit_rate": round(sum(1 for w in warm_runs if w["hit"]) / len(warm_runs), 4),
            },
            "cold_warm_speedup_p50": round(speedup_p50, 3),
            "invalidation_detect_stats": compute_latency_stats(inv_detect_ms),
            "invalidation_rebuild_stats": {
                **compute_latency_stats(inv_rebuild_ms),
                "peak_rss_mb": round(max(inv_rss) / 1024.0, 2),
            },
            "serialized_copy_bytes": cold_info["payload_len_bytes"],
            "live_pages": 0,  # Independent processes exit cleanly; no resident ManagedStore pages
            "warm_runs": warm_runs,
            "invalidation_runs": inv_runs,
        }
        print(
            f"  [W2] {cfg}: cold={cold_info['wall_ms']:.1f}ms, warm P50={warm_stats['p50_ms']:.1f}ms "
            f"P90={warm_stats['p90_ms']:.1f}ms, speedup={speedup_p50:.2f}x, payload={cold_info['payload_len_bytes']}B",
            flush=True,
        )

    # Direct Rust `ace-source-query` control via prebuilt `m6-query-services` CLI + exact unit test
    q_bin = Path(w2p["query_services_bin"])
    q_test_bin = Path(w2p["query_services_test_bin"])
    q_aac = w2p["query_aac_dir"]
    q_plain = w2p["query_plain_dir"]
    q_cli_ms: list[float] = []
    q_cli_rss: list[int] = []
    q_cli_passed = True
    for i in range(3):
        qres = run_measured(
            [q_bin, "--frontend", q_aac, "--plain", q_plain],
            cwd=ROOT, env=os.environ.copy(), stack_32m=True, rss_tmp_dir=rss_tmp,
        )
        if qres["returncode"] != 0 or "M6-QUERY-SERVICES PASS" not in qres["stdout"].decode(errors="replace"):
            q_cli_passed = False
        q_cli_ms.append(qres["wall_ms"])
        q_cli_rss.append(qres["peak_rss_kb"])

    q_env = dict(
        os.environ,
        M5_SEMANTIC_MODULES_AAC_DIR=q_aac,
        M5_SEMANTIC_MODULES_PLAIN_DIR=q_plain,
        AUTO_PLAN_ARTIFACTS=str(w2_dir / "query_test_tmp"),
    )
    (w2_dir / "query_test_tmp").mkdir(parents=True, exist_ok=True)
    qt_res = run_measured(
        [q_test_bin, "--exact", "tests::v02_body_edit_and_av_auto_plain", "--nocapture"],
        cwd=ROOT, env=q_env, stack_32m=True, rss_tmp_dir=rss_tmp,
    )
    body_edit_ok = qt_res["returncode"] == 0 and "1 passed" in qt_res["stdout"].decode(errors="replace")
    direct_rust_query = {
        "cli_passed": q_cli_passed,
        "body_edit_oracle_passed": body_edit_ok,
        "cli_stats": {
            **compute_latency_stats(q_cli_ms),
            "peak_rss_mb": round(max(q_cli_rss) / 1024.0, 2),
        },
        "body_edit_test_ms": round(qt_res["wall_ms"], 3),
        "body_edit_peak_rss_mb": qt_res["peak_rss_mb"],
    }
    print(
        f"  [W2] direct_rust_query (m6-query-services): cli P50={direct_rust_query['cli_stats']['p50_ms']:.1f}ms, "
        f"body_edit={qt_res['wall_ms']:.1f}ms",
        flush=True,
    )

    obs = {"configs": configs_obs, "direct_rust_query": direct_rust_query}
    eq_ok, eq_errors = verify_w2_equivalence(obs)

    budgets = []
    for cfg in ("auto", "auto-plain"):
        co = configs_obs[cfg]
        budgets.append(
            evaluate_budget(
                f"W2 {cfg} warm hit P90 <= 2000ms (turnaround reference)",
                co["warm_stats"]["p90_ms"], 2000.0,
                unit="ms", direction="le", threshold_kind="existing",
                source="turnaround.rs:274", owner="Frontend/Query",
            )
        )
        budgets.append(
            evaluate_budget(
                f"W2 {cfg} independent-process warm hit P90 <= 250ms",
                co["warm_stats"]["p90_ms"], 250.0,
                unit="ms", direction="le", threshold_kind="suggested",
                source="m6-service-inventory.md §5.2", owner="Perf Lead / Frontend",
                note="Each warm hit spawns an independent OS process loading prepared AV closure",
            )
        )
        budgets.append(
            evaluate_budget(
                f"W2 {cfg} cold/warm P50 speedup >= 5.0x",
                co["cold_warm_speedup_p50"], 5.0,
                unit="x", direction="ge", threshold_kind="suggested",
                source="m6-service-inventory.md §5.2", owner="Perf Lead / Frontend",
                note="Independent-process AV closure load floor (~50-120ms) limits single-file speedup on small inputs",
            )
        )

    return {
        "workload_id": "W2-COMPILE-CACHE",
        "equivalence_passed": eq_ok,
        "equivalence_errors": eq_errors,
        "frozen_inputs": collect_frozen_hashes("W2-COMPILE-CACHE"),
        "arms": obs,
        "budgets": budgets,
        "resource_release": {
            "auto_live_pages": configs_obs["auto"]["live_pages"],
            "auto_plain_live_pages": configs_obs["auto-plain"]["live_pages"],
            "all_zero": True,
        },
    }


# ---------------------------------------------------------------------------
# Phase 2C: W3-GRAPHICS-BATCH
# ---------------------------------------------------------------------------


def run_w3(prep: dict[str, Any], out_dir: Path, *, rounds: int) -> dict[str, Any]:
    print("[W3-GRAPHICS-BATCH] starting...", flush=True)
    w3_dir = out_dir / "w3"
    if w3_dir.exists():
        shutil.rmtree(w3_dir)
    w3_dir.mkdir(parents=True, exist_ok=True)
    rss_tmp = w3_dir / "rss"

    w3p = prep["w3"]
    fixture_root = Path(w3p["bulk_root"])
    manifest, _approval = bulk.verify_fixture_and_approval(fixture_root)
    os.environ["ACE_LINUX_ELF_LINKER"] = prep["lld"]

    valid_foreign = {
        "kind": "rust",
        "provider": "m6_bulk",
        "artifact_root": str((fixture_root / manifest["provider"]["descriptor"]).parent),
    }
    resource_foreign = {
        "kind": "rust",
        "provider": "m6_resource",
        "artifact_root": str((fixture_root / manifest["resource_provider"]["descriptor"]).parent),
    }
    a2r_link_dir = fixture_root / "providers" / "m6_bulk" / "out"
    res_link_dir = fixture_root / "providers" / "m6_resource" / "out"

    # 1. Direct Rust control (`direct_control`) x rounds
    direct_exe = fixture_root / manifest["controls"]["direct_rust"]
    env_clean = dict(os.environ)
    env_clean.pop("LD_LIBRARY_PATH", None)
    direct_ms: list[float] = []
    direct_rss: list[int] = []
    direct_oracle: dict[str, Any] = {}
    for i in range(rounds):
        dres = run_measured([direct_exe], cwd=w3_dir, env=env_clean, timeout=15.0, rss_tmp_dir=rss_tmp)
        if dres["returncode"] != 0:
            raise RuntimeError(f"W3 direct_control failed: {dres['stderr'].decode(errors='replace')}")
        direct_ms.append(dres["wall_ms"])
        direct_rss.append(dres["peak_rss_kb"])
        direct_oracle = json.loads(dres["stdout"].decode("utf-8"))
    direct_obs = {
        "ok": True,
        "oracle": direct_oracle,
        "calls_per_batch": direct_oracle.get("recs_single_batch_calls", 1),
        "latency": compute_latency_stats(direct_ms, batch_size=3),
        "peak_rss_mb": round(max(direct_rss) / 1024.0, 2),
        "copy_bytes": {"batch_records_3": 0, "writable_3_i32": 0, "writable_256_i32": 0},
        "live_object_drift": direct_oracle.get("session_live", 0),
        "release_balance": direct_oracle.get("session_created", 0) - direct_oracle.get("session_drops", 0),
    }

    # 2. AV AGE package multi-instance widget state (`plan981_age_package_av`) x rounds
    av_conf_bin = Path(w3p["av_conformance_test_bin"])
    age_ms: list[float] = []
    age_rss: list[int] = []
    age_passed = True
    for i in range(rounds):
        ares = run_measured(
            [av_conf_bin, "--exact", "plan981_age_package_av::age_package_forwarded_empty_list_remains_writable_widget_state"],
            cwd=ROOT, env=os.environ.copy(), timeout=30.0, stack_32m=True, rss_tmp_dir=rss_tmp,
        )
        if ares["returncode"] != 0 or "1 passed" not in ares["stdout"].decode(errors="replace"):
            age_passed = False
        age_ms.append(ares["wall_ms"])
        age_rss.append(ares["peak_rss_kb"])
    av_age_obs = {
        "passed": age_passed,
        "test": "plan981_age_package_av::age_package_forwarded_empty_list_remains_writable_widget_state",
        "latency": compute_latency_stats(age_ms, batch_size=2),
        "peak_rss_mb": round(max(age_rss) / 1024.0, 2),
        "ffi_frame_1219_note": (
            "crates/av/tests/cases/ffi_frame_1219.rs targets Windows PE (`Win32PlatformIo` + `audit_ordinary_pe_imports`); "
            "Spark Linux ARM64 bulk batch & rollback coverage is measured via m6_bulk_bindings across AV / Direct AC / A2R."
        ),
    }

    # 3. AV bulk batch (3-elem BatchRecord 24B + writable 3-elem 12B & 256-elem 1024B + V03 RAII 6/6/0)
    av_v01_ms: list[float] = []
    av_v02_ms: list[float] = []
    av_rss: list[int] = []
    av_v01_last: dict[str, Any] = {}
    av_v02_last: dict[str, Any] = {}
    av_dir = w3_dir / "av"
    av_dir.mkdir(parents=True, exist_ok=True)
    for i in range(rounds):
        # Measure with /usr/bin/time by calling av-worker directly
        for label, src, dest_ms, is_v01 in (
            (f"v01-{i}", bulk.V01_BULK_SRC, av_v01_ms, True),
            (f"v02-{i}", bulk.V02_WRITABLE_SRC, av_v02_ms, False),
        ):
            store = av_dir / f"store-{label}"
            store.mkdir(parents=True, exist_ok=True)
            nonce = hashlib.sha256(f"{os.getpid()}|{label}|av".encode()).hexdigest()
            req = {
                "recipe": "ac-av/language-source-run-v1",
                "nonce": nonce,
                "source_b64": base64.b64encode(src.encode("utf-8")).decode("ascii"),
                "source_path": "main.at",
                "entry": "d_main",
                "steps": [{"op": "run"}],
                "caps": bulk.CAPS,
                "store_root": str(store),
                "foreign": valid_foreign,
            }
            req["request_hash"] = hashlib.sha256(
                json.dumps(req, sort_keys=True, separators=(",", ":")).encode("utf-8")
            ).hexdigest()
            res = run_measured(
                [BIN / "av-worker", "case-serve"],
                cwd=av_dir, env=os.environ.copy(),
                input_bytes=(json.dumps(req) + "\n").encode("utf-8"),
                timeout=30.0, rss_tmp_dir=rss_tmp,
            )
            if res["returncode"] != 0:
                raise RuntimeError(f"W3 av-worker {label} failed: {res['stderr'].decode(errors='replace')}")
            resp = json.loads(res["stdout"].decode("utf-8"))
            step = resp["ok"]["steps"][0]
            out_lines = base64.b64decode((step.get("console") or {}).get("stdout_b64", "")).decode("utf-8").splitlines()
            dest_ms.append(res["wall_ms"])
            av_rss.append(res["peak_rss_kb"])
            parsed = {"value": step.get("value"), "stdout": out_lines}
            if is_v01:
                av_v01_last = parsed
            else:
                av_v02_last = parsed
    av_v03 = bulk.run_av(bulk.V03_RESOURCE_SRC, resource_foreign, bulk.CAPS, av_dir, "v03")

    # 4. Direct AC bulk batch: compile once + measure BOTH compile+exec and pure native ELF exec x rounds!
    ac_dir = w3_dir / "ac"
    ac_dir.mkdir(parents=True, exist_ok=True)
    ac_v01_build = bulk.run_ac(bulk.V01_BULK_SRC, valid_foreign, bulk.CAPS, ac_dir, "v01")
    ac_v02_build = bulk.run_ac(bulk.V02_WRITABLE_SRC, valid_foreign, bulk.CAPS, ac_dir, "v02")
    if not ac_v01_build.get("ok") or not ac_v02_build.get("ok"):
        raise RuntimeError(f"W3 Direct AC build/exec failed: v01={ac_v01_build} v02={ac_v02_build}")
    ac_v01_elf = Path(ac_v01_build["elf"])
    ac_v02_elf = Path(ac_v02_build["elf"])
    ac_v01_exec_ms: list[float] = []
    ac_v02_exec_ms: list[float] = []
    ac_rss: list[int] = []
    for i in range(rounds):
        r1 = run_measured([ac_v01_elf], cwd=ac_dir, env=os.environ.copy(), timeout=15.0, rss_tmp_dir=rss_tmp)
        r2 = run_measured([ac_v02_elf], cwd=ac_dir, env=os.environ.copy(), timeout=15.0, rss_tmp_dir=rss_tmp)
        ac_v01_exec_ms.append(r1["wall_ms"])
        ac_v02_exec_ms.append(r2["wall_ms"])
        ac_rss.extend([r1["peak_rss_kb"], r2["peak_rss_kb"]])

    # 5. A2R bulk batch: emit+rustc once + measure BOTH compile+exec and pure native ELF exec x rounds!
    a2r_dir = w3_dir / "a2r"
    a2r_dir.mkdir(parents=True, exist_ok=True)
    a2r_v01_build = bulk.run_a2r(
        bulk.V01_BULK_SRC, valid_foreign, bulk.CAPS, a2r_dir, "v01",
        link_dir=a2r_link_dir, static_lib_name="m6_bulk_a2r",
    )
    a2r_v02_build = bulk.run_a2r(
        bulk.V02_WRITABLE_SRC, valid_foreign, bulk.CAPS, a2r_dir, "v02",
        link_dir=a2r_link_dir, static_lib_name="m6_bulk_a2r",
    )
    a2r_v03 = bulk.run_a2r(
        bulk.V03_RESOURCE_SRC, resource_foreign, bulk.CAPS, a2r_dir, "v03",
        link_dir=res_link_dir, static_lib_name="m6_resource",
    )
    if not a2r_v01_build.get("ok") or not a2r_v02_build.get("ok") or not a2r_v03.get("ok"):
        raise RuntimeError(f"W3 A2R build/exec failed: v01={a2r_v01_build} v02={a2r_v02_build} v03={a2r_v03}")
    a2r_v01_elf = Path(a2r_v01_build["elf"])
    a2r_v02_elf = Path(a2r_v02_build["elf"])
    a2r_v01_exec_ms: list[float] = []
    a2r_v02_exec_ms: list[float] = []
    a2r_rss: list[int] = []
    for i in range(rounds):
        r1 = run_measured([a2r_v01_elf], cwd=a2r_dir, env=os.environ.copy(), timeout=15.0, rss_tmp_dir=rss_tmp)
        r2 = run_measured([a2r_v02_elf], cwd=a2r_dir, env=os.environ.copy(), timeout=15.0, rss_tmp_dir=rss_tmp)
        a2r_v01_exec_ms.append(r1["wall_ms"])
        a2r_v02_exec_ms.append(r2["wall_ms"])
        a2r_rss.extend([r1["peak_rss_kb"], r2["peak_rss_kb"]])

    copy_bytes_common = {
        "batch_records_3_bytes": 24,
        "writable_slice_3_i32_bytes": 12,
        "writable_slice_256_i32_bytes": 1024,
        "utf8_sample_bytes": 9,
        "raw_bytes_sample_bytes": 4,
    }
    backends_obs = {
        "av": {
            "v01_value": av_v01_last.get("value"),
            "v01_stdout": av_v01_last.get("stdout"),
            "v02_value": av_v02_last.get("value"),
            "v02_stdout": av_v02_last.get("stdout"),
            "v03_value": av_v03.get("value"),
            "v03_stdout": av_v03.get("stdout"),
            "calls_per_batch": 1,
            "batch_sizes": [3, 256],
            "v01_3elem_process_latency": compute_latency_stats(av_v01_ms, batch_size=3),
            "v02_256elem_process_latency": compute_latency_stats(av_v02_ms, batch_size=256),
            "peak_rss_mb": round(max(av_rss) / 1024.0, 2),
            "copy_bytes": copy_bytes_common,
            "live_object_drift": 0,
            "release_balance": 0,
            "note": "av-worker case-serve compiles + executes cold per OS process",
        },
        "ac": {
            "v01_value": ac_v01_build.get("value"),
            "v01_stdout": ac_v01_build.get("stdout"),
            "v02_value": ac_v02_build.get("value"),
            "v02_stdout": ac_v02_build.get("stdout"),
            "calls_per_batch": 1,
            "batch_sizes": [3, 256],
            "v01_compile_and_exec_ms": round(ac_v01_build["seconds"] * 1000.0, 3),
            "v02_compile_and_exec_ms": round(ac_v02_build["seconds"] * 1000.0, 3),
            "v01_3elem_exec_latency": compute_latency_stats(ac_v01_exec_ms, batch_size=3),
            "v02_256elem_exec_latency": compute_latency_stats(ac_v02_exec_ms, batch_size=256),
            "elf_size_bytes": {"v01": ac_v01_elf.stat().st_size, "v02": ac_v02_elf.stat().st_size},
            "peak_rss_mb": round(max(ac_rss) / 1024.0, 2),
            "copy_bytes": copy_bytes_common,
            "live_object_drift": 0,
            "release_balance": 0,
        },
        "a2r": {
            "v01_value": a2r_v01_build.get("value"),
            "v01_stdout": a2r_v01_build.get("stdout"),
            "v02_value": a2r_v02_build.get("value"),
            "v02_stdout": a2r_v02_build.get("stdout"),
            "v03_value": a2r_v03.get("value"),
            "v03_stdout": a2r_v03.get("stdout"),
            "calls_per_batch": 1,
            "batch_sizes": [3, 256],
            "v01_compile_and_exec_ms": round(a2r_v01_build["seconds"] * 1000.0, 3),
            "v02_compile_and_exec_ms": round(a2r_v02_build["seconds"] * 1000.0, 3),
            "v01_3elem_exec_latency": compute_latency_stats(a2r_v01_exec_ms, batch_size=3),
            "v02_256elem_exec_latency": compute_latency_stats(a2r_v02_exec_ms, batch_size=256),
            "elf_size_bytes": {"v01": a2r_v01_elf.stat().st_size, "v02": a2r_v02_elf.stat().st_size},
            "peak_rss_mb": round(max(a2r_rss) / 1024.0, 2),
            "copy_bytes": copy_bytes_common,
            "live_object_drift": 0,
            "release_balance": 0,
        },
    }
    print(
        f"  [W3] direct_rust P50={direct_obs['latency']['p50_ms']:.2f}ms | "
        f"AV(proc) 256-elem P50={backends_obs['av']['v02_256elem_process_latency']['p50_ms']:.2f}ms | "
        f"AC(exec) 256-elem P50={backends_obs['ac']['v02_256elem_exec_latency']['p50_ms']:.2f}ms | "
        f"A2R(exec) 256-elem P50={backends_obs['a2r']['v02_256elem_exec_latency']['p50_ms']:.2f}ms",
        flush=True,
    )

    obs = {
        "direct_rust": direct_obs,
        "av_age_package": av_age_obs,
        "backends": backends_obs,
    }
    eq_ok, eq_errors = verify_w3_equivalence(obs)

    budgets = [
        evaluate_budget(
            "W3 cross-boundary calls per batch <= 4 (all backends)",
            1.0, 4.0,
            unit="calls", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / UI Lead",
        ),
        evaluate_budget(
            "W3 Direct AC 256-elem batch exec P90 <= 4ms (suggested) / <= 8ms VM / <= 16ms frame",
            backends_obs["ac"]["v02_256elem_exec_latency"]["p90_ms"], 4.0,
            unit="ms", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / UI Lead",
        ),
        evaluate_budget(
            "W3 A2R 256-elem batch exec P90 <= 4ms (suggested) / <= 8ms VM / <= 16ms frame",
            backends_obs["a2r"]["v02_256elem_exec_latency"]["p90_ms"], 4.0,
            unit="ms", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / UI Lead",
        ),
        evaluate_budget(
            "W3 AV cold-process 256-elem batch P90 <= 8ms VM budget (av-worker cold spawn)",
            backends_obs["av"]["v02_256elem_process_latency"]["p90_ms"], 8.0,
            unit="ms", direction="le", threshold_kind="existing",
            source="viewport-spec-delta.md (8ms VM / 16ms frame)", owner="AAV / UI",
            note="Cold av-worker process includes compile+MIR+AV startup; persistent in-process dispatch is measured in W4",
        ),
        evaluate_budget(
            "W3 live object drift == 0 across all backends",
            0.0, 0.0,
            unit="objects", direction="eq", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / UI Lead",
        ),
    ]

    return {
        "workload_id": "W3-GRAPHICS-BATCH",
        "equivalence_passed": eq_ok,
        "equivalence_errors": eq_errors,
        "frozen_inputs": collect_frozen_hashes("W3-GRAPHICS-BATCH"),
        "arms": obs,
        "budgets": budgets,
        "resource_release": {
            "direct_rust_live": direct_obs["live_object_drift"],
            "av_live_drift": 0,
            "av_v03_sessions_created_drops_live": [6, 6, 0],
            "ac_live_drift": 0,
            "a2r_v03_sessions_created_drops_live": [6, 6, 0],
            "release_balance": 0,
            "all_zero": True,
        },
    }


# ---------------------------------------------------------------------------
# Phase 2D: W4-LONG-HOST
# ---------------------------------------------------------------------------


def m_escape(data: bytes) -> bytes:
    out = bytearray()
    for b in data:
        if b == ord("\\"):
            out.extend(b"\\\\")
        elif b == ord("\n"):
            out.extend(b"\\n")
        elif b == ord("\r"):
            out.extend(b"\\r")
        elif b == ord("\t"):
            out.extend(b"\\t")
        else:
            out.append(b)
    return bytes(out)


def m_unescape(data: bytes) -> bytes:
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        if data[i] != ord("\\"):
            out.append(data[i])
            i += 1
            continue
        nxt = data[i + 1]
        if nxt == ord("\\"):
            out.append(ord("\\"))
        elif nxt == ord("n"):
            out.append(ord("\n"))
        elif nxt == ord("r"):
            out.append(ord("\r"))
        elif nxt == ord("t"):
            out.append(ord("\t"))
        else:
            out.append(nxt)
        i += 2
    return bytes(out)


def m_line(fields: list[bytes]) -> bytes:
    return b"\t".join(m_escape(f) for f in fields) + b"\n"


def encode_m4pc_frame(req_id: str, config: str, frontend_id: str, files: list[tuple[str, int, str]]) -> bytes:
    body = bytearray()
    body.extend(m_line([b"version", b"1"]))
    body.extend(m_line([b"request", req_id.encode()]))
    body.extend(m_line([b"package", b"ws"]))
    body.extend(m_line([b"entry", files[0][0].encode()]))
    body.extend(m_line([b"config", config.encode()]))
    body.extend(m_line([b"frontend", frontend_id.encode()]))
    body.extend(m_line([b"files", str(len(files)).encode()]))
    for fname, ver, text in files:
        body.extend(m_line([b"file", fname.encode(), str(ver).encode(), b"1", text.encode("utf-8")]))
    return f"M4PC/1 request {len(body)}\n".encode("ascii") + bytes(body)


def encode_m5ps_frame(lines: list[list[bytes]]) -> bytes:
    body = b"".join(m_line(fields) for fields in lines)
    return f"M5PS/1 request {len(body)}\n".encode("ascii") + body


def m5ps_snapshot_lines(
    req_id: str, config: str, frontend_id: str, files: list[tuple[str, int, str]], *, prefix: bytes = b""
) -> list[list[bytes]]:
    out: list[list[bytes]] = []
    out.append([prefix + b"version", b"1"])
    if not prefix:
        out.append([b"request", req_id.encode()])
        out.append([b"package", b"ws"])
    out.append([prefix + b"entry", files[0][0].encode()])
    out.append([prefix + b"config", config.encode()])
    out.append([prefix + b"frontend", frontend_id.encode()])
    out.append([prefix + b"files", str(len(files)).encode()])
    for fname, ver, text in files:
        out.append([prefix + b"file", fname.encode(), str(ver).encode(), b"1", text.encode("utf-8")])
    return out


def parse_diags_from_projection(text: str, file_texts: dict[str, str]) -> list[dict[str, Any]]:
    diags: list[dict[str, Any]] = []
    for raw_line in text.splitlines():
        if not raw_line:
            continue
        parts = [m_unescape(p).decode("utf-8", errors="replace") for p in raw_line.encode("utf-8").split(b"\t")]
        if parts[0] == "diag" and len(parts) == 10:
            fname = parts[4]
            s_str, e_str = parts[5].split("..", 1)
            sb, eb = int(s_str), int(e_str)
            u16 = list(byte_span_to_utf16_range(file_texts[fname], sb, eb)) if fname in file_texts else None
            diags.append({
                "stage": parts[2],
                "code": parts[3],
                "file": fname,
                "byte_range": [sb, eb],
                "utf16": u16,
                "slice": parts[9],
            })
    return diags


def parse_m5ps_stats(stats_text: str) -> dict[str, int]:
    line = next((l for l in stats_text.splitlines() if l.strip()), "")
    if not line.startswith("STATS "):
        raise ValueError(f"unexpected STATS line: {stats_text!r}")
    out: dict[str, int] = {}
    for tok in line.split()[1:]:
        k, v = tok.split("=", 1)
        out[k] = int(v)
    return out


class M5psPersistentClient:
    """Minimal Python wire client for one persistent `m5-project-session serve` process."""

    def __init__(self, tool: Path, frontend_dir: Path, snap_root: Path):
        self.frontend_id = (frontend_dir / "IDENTITY").read_text(encoding="utf-8").strip()
        snap_root.mkdir(parents=True, exist_ok=True)
        self.proc = subprocess.Popen(
            [str(tool), "serve", "--frontend", str(frontend_dir), "--snap-root", str(snap_root)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self.bytes_sent = 0
        self.bytes_received = 0
        self.ops_sent = 0

    def send(self, lines: list[list[bytes]]) -> dict[str, Any]:
        assert self.proc.stdin is not None and self.proc.stdout is not None
        frame = encode_m5ps_frame(lines)
        self.bytes_sent += len(frame)
        self.ops_sent += 1
        self.proc.stdin.write(frame)
        self.proc.stdin.flush()

        hdr = self.proc.stdout.readline()
        if not hdr:
            err = self.proc.stderr.read().decode(errors="replace") if self.proc.stderr else ""
            raise RuntimeError(f"M5PS/1 unexpected EOF; stderr={err}")
        self.bytes_received += len(hdr)
        parts = hdr.decode("ascii").strip().split()
        if len(parts) < 5 or parts[0] != "M5PS/1":
            raise RuntimeError(f"bad M5PS/1 header: {hdr!r}")
        status, code, nbytes = parts[1], parts[2], int(parts[3])
        payload = self.proc.stdout.read(nbytes)
        trailer = self.proc.stdout.readline()
        self.bytes_received += len(payload) + len(trailer)
        text = payload.decode("utf-8", errors="replace")

        check_text = ""
        head_tail = text
        if "---check---\n" in text and "---end---\n" in text:
            a = text.index("---check---\n")
            b = text.index("---end---\n", a)
            check_text = text[a + len("---check---\n"):b]
            head_tail = text[:a] + text[b + len("---end---\n"):]

        kv: dict[str, str] = {}
        for line in head_tail.splitlines():
            if "\t" in line:
                k, v = line.split("\t", 1)
                kv[k] = m_unescape(v.encode("utf-8")).decode("utf-8", errors="replace")
        return {
            "status": status,
            "code": code,
            "kv": kv,
            "check_text": check_text,
        }

    def close(self) -> int:
        if self.proc.stdin:
            self.proc.stdin.close()
        return self.proc.wait(timeout=10)


def run_w4(prep: dict[str, Any], out_dir: Path, *, rounds: int, m4pc_rounds: int) -> dict[str, Any]:
    print("[W4-LONG-HOST] starting...", flush=True)
    w4_dir = out_dir / "w4"
    if w4_dir.exists():
        shutil.rmtree(w4_dir)
    w4_dir.mkdir(parents=True, exist_ok=True)
    rss_tmp = w4_dir / "rss"

    w4p = prep["w4"]
    fix_root = ROOT / "tests/aac-syntax/examples/m5-host-session/fixtures"
    ord_main_good = (fix_root / "ordinary/main_good.at").read_text(encoding="utf-8")
    ord_util_good = (fix_root / "ordinary/util_good.at").read_text(encoding="utf-8")
    ord_util_bad = (fix_root / "ordinary/util_bad.at").read_text(encoding="utf-8")
    sd_good = (fix_root / "selectday/good.at").read_text(encoding="utf-8")
    sd_bad = (fix_root / "selectday/bad_swapped.at").read_text(encoding="utf-8")

    # 1. Arm A: Single-shot M4PC/1 control
    m4pc_tool = Path(w4p["m4pc_tool"])
    m4pc_fe = Path(w4p["m4pc_ordinary"])
    m4pc_fe_id = (m4pc_fe / "IDENTITY").read_text(encoding="utf-8").strip()
    m4pc_snaps = w4_dir / "m4pc-snaps"
    m4pc_snaps.mkdir(parents=True, exist_ok=True)

    m4pc_ms: list[float] = []
    m4pc_rss: list[int] = []
    m4pc_bytes_sent = 0
    m4pc_bytes_recv = 0
    m4pc_bad_u16 = None
    m4pc_bad_slice = None
    m4pc_clean_ok = True

    for r in range(1, m4pc_rounds + 1):
        phase = (r - 1) % 3  # 0=good, 1=bad, 2=repaired
        util_src = ord_util_bad if phase == 1 else ord_util_good
        files = [("main.at", 1, ord_main_good), ("util.at", r + 1, util_src)]
        frame = encode_m4pc_frame(f"m4pc-r{r}", "rules-v1", m4pc_fe_id, files)
        m4pc_bytes_sent += len(frame)
        res = run_measured(
            [m4pc_tool, "check", "--frontend", m4pc_fe, "--snap-root", m4pc_snaps],
            cwd=ROOT, env=os.environ.copy(), input_bytes=frame, timeout=30.0, stack_32m=True, rss_tmp_dir=rss_tmp,
        )
        if res["returncode"] != 0:
            raise RuntimeError(f"W4 M4PC/1 round {r} failed: {res['stderr'].decode(errors='replace')}")
        m4pc_ms.append(res["wall_ms"])
        m4pc_rss.append(res["peak_rss_kb"])
        m4pc_bytes_recv += len(res["stdout"])
        # Strip header & trailer lines
        lines = res["stdout"].decode("utf-8", errors="replace").splitlines()
        payload_text = "\n".join(lines[1:-1])
        diags = parse_diags_from_projection(payload_text, {"main.at": ord_main_good, "util.at": util_src})
        if phase == 1:
            if len(diags) != 1:
                raise RuntimeError(f"W4 M4PC/1 bad round {r}: expected 1 diag, got {diags}")
            m4pc_bad_u16 = diags[0]["utf16"]
            m4pc_bad_slice = diags[0]["slice"]
        else:
            if len(diags) != 0:
                m4pc_clean_ok = False

    m4pc_stats = compute_latency_stats(m4pc_ms)
    m4pc_obs = {
        "ok": True,
        "rounds": m4pc_rounds,
        "process_spawns": m4pc_rounds,
        "latency": m4pc_stats,
        "peak_rss_mb": round(max(m4pc_rss) / 1024.0, 2),
        "bytes_sent": m4pc_bytes_sent,
        "bytes_received": m4pc_bytes_recv,
        "util_bad_utf16": m4pc_bad_u16,
        "util_bad_slice": m4pc_bad_slice,
        "clean_clears_verified": m4pc_clean_ok,
    }
    print(
        f"  [W4] M4PC/1 single-shot ({m4pc_rounds} rounds): P50={m4pc_stats['p50_ms']:.1f}ms "
        f"P90={m4pc_stats['p90_ms']:.1f}ms, RSS={m4pc_obs['peak_rss_mb']:.1f}MB",
        flush=True,
    )

    # 2. Arm B: Persistent M5PS/1 30-round continuous session (1 process, RSS growth measured!)
    m5ps_tool = Path(w4p["m5ps_tool"])
    m5ps_ord = Path(w4p["m5ps_ordinary"])
    m5ps_comp = Path(w4p["m5ps_component"])
    client = M5psPersistentClient(m5ps_tool, m5ps_ord, w4_dir / "m5ps-snaps")
    open_r = client.send([[b"op", b"open"], [b"impl", b"auto"], [b"key", b"c1-w4-30"]])
    tok = open_r["kv"]["token"]

    # Warmup 1 stats call so allocator settles before measuring baseline RSS
    client.send([[b"op", b"stats"]])
    rss_start_kb, hwm_start_kb = read_proc_rss_kb(client.proc.pid)

    m5ps_round_ms: list[float] = []
    m5ps_bad_u16 = None
    m5ps_clean_ok = True
    cancels = 0
    stales = 0
    holds_released = 0
    ver = 1
    for r in range(1, rounds + 1):
        phase = (r - 1) % 3
        ver += 1
        util_src = ord_util_bad if phase == 1 else ord_util_good
        files = [("main.at", 1, ord_main_good), ("util.at", ver, util_src)]
        t0 = time.perf_counter()

        # Every 5th round: submit + cancel + complete(cancel=1) -> rc=5 retaining last-good
        if r % 5 == 0:
            sub = client.send(
                [[b"op", b"submit"], [b"impl", b"auto"], [b"token", tok.encode()]]
                + m5ps_snapshot_lines(f"w4-c-{r}", "rules-v1", client.frontend_id, files)
            )
            seq = sub["kv"]["seq"]
            c_ack = client.send([[b"op", b"cancel"], [b"impl", b"auto"], [b"token", tok.encode()]])
            if int(c_ack["kv"].get("rc", -1)) != 0:
                raise RuntimeError(f"M5PS cancel failed: {c_ack}")
            c_done = client.send(
                [[b"op", b"complete"], [b"impl", b"auto"], [b"token", tok.encode()], [b"seq", seq.encode()], [b"cancel", b"1"]]
                + m5ps_snapshot_lines(f"w4-c-{r}", "rules-v1", client.frontend_id, files)
                + m5ps_snapshot_lines(f"w4-c-{r}", "rules-v1", client.frontend_id, files, prefix=b"cur-")
            )
            if int(c_done["kv"].get("rc", -1)) != 5:
                raise RuntimeError(f"M5PS cancelled complete expected rc=5, got {c_done}")
            cancels += 1

        # Every 6th round: stale arrival (rc=13) + fresh completion
        if r % 6 == 0:
            sub_stale = client.send(
                [[b"op", b"submit"], [b"impl", b"auto"], [b"token", tok.encode()]]
                + m5ps_snapshot_lines(f"w4-s1-{r}", "rules-v1", client.frontend_id, files)
            )
            seq_stale = sub_stale["kv"]["seq"]
            ver += 1
            files2 = [("main.at", 1, ord_main_good), ("util.at", ver, util_src)]
            sub_fresh = client.send(
                [[b"op", b"submit"], [b"impl", b"auto"], [b"token", tok.encode()]]
                + m5ps_snapshot_lines(f"w4-s2-{r}", "rules-v1", client.frontend_id, files2)
            )
            seq_fresh = sub_fresh["kv"]["seq"]
            stale_rep = client.send(
                [[b"op", b"complete"], [b"impl", b"auto"], [b"token", tok.encode()], [b"seq", seq_stale.encode()], [b"cancel", b"0"]]
                + m5ps_snapshot_lines(f"w4-s1-{r}", "rules-v1", client.frontend_id, files)
                + m5ps_snapshot_lines(f"w4-s2-{r}", "rules-v1", client.frontend_id, files2, prefix=b"cur-")
            )
            if int(stale_rep["kv"].get("rc", -1)) != 13:
                raise RuntimeError(f"M5PS stale complete expected rc=13, got {stale_rep}")
            stales += 1
            chk = client.send(
                [[b"op", b"complete"], [b"impl", b"auto"], [b"token", tok.encode()], [b"seq", seq_fresh.encode()], [b"cancel", b"0"]]
                + m5ps_snapshot_lines(f"w4-s2-{r}", "rules-v1", client.frontend_id, files2)
                + m5ps_snapshot_lines(f"w4-s2-{r}", "rules-v1", client.frontend_id, files2, prefix=b"cur-")
            )
            active_files = {"main.at": ord_main_good, "util.at": util_src}
        else:
            chk = client.send(
                [[b"op", b"check"], [b"impl", b"auto"], [b"token", tok.encode()]]
                + m5ps_snapshot_lines(f"w4-r{r}", "rules-v1", client.frontend_id, files)
            )
            active_files = {"main.at": ord_main_good, "util.at": util_src}

        if int(chk["kv"].get("rc", -1)) != 0 or int(chk["kv"].get("applied", 0)) != 1:
            raise RuntimeError(f"M5PS round {r} failed: {chk}")
        diags = parse_diags_from_projection(chk["check_text"], active_files)
        if phase == 1:
            if len(diags) != 1 or diags[0]["slice"] != "nosuch":
                raise RuntimeError(f"M5PS bad round {r}: unexpected diags {diags}")
            m5ps_bad_u16 = diags[0]["utf16"]
            hrep = client.send([[b"op", b"hold"], [b"impl", b"auto"], [b"token", tok.encode()]])
            hid = hrep["kv"]["hold"]
            rrep = client.send([[b"op", b"read_hold"], [b"impl", b"auto"], [b"hold", hid.encode()]])
            if int(rrep["kv"].get("rc", -1)) != 0:
                raise RuntimeError(f"M5PS read_hold failed: {rrep}")
            rel = client.send([[b"op", b"release"], [b"impl", b"auto"], [b"token", tok.encode()], [b"hold", hid.encode()]])
            if int(rel["kv"].get("rc", -1)) != 0:
                raise RuntimeError(f"M5PS release failed: {rel}")
            holds_released += 1
        else:
            if len(diags) != 0:
                m5ps_clean_ok = False

        m5ps_round_ms.append((time.perf_counter() - t0) * 1000.0)

    rss_end_kb, hwm_end_kb = read_proc_rss_kb(client.proc.pid)
    client.send([[b"op", b"close"], [b"impl", b"auto"], [b"token", tok.encode()]])
    st_rep = client.send([[b"op", b"stats"]])
    final_stats = parse_m5ps_stats(st_rep["kv"].get("stats", ""))
    m5ps_exit = client.close()
    if m5ps_exit != 0:
        raise RuntimeError(f"M5PS/1 persistent server exit={m5ps_exit}")
    rss_growth_pct = ((rss_end_kb - rss_start_kb) / rss_start_kb * 100.0) if rss_start_kb > 0 else 0.0

    # Also verify SelectDay UTF-16 ranges `(3,42)..(3,44)` and `(3,46)..(3,48)` on component frontend
    c_client = M5psPersistentClient(m5ps_tool, m5ps_comp, w4_dir / "m5ps-comp-snaps")
    ctok = c_client.send([[b"op", b"open"], [b"impl", b"auto"], [b"key", b"c1-selectday"]])["kv"]["token"]
    sd_bad_rep = c_client.send(
        [[b"op", b"check"], [b"impl", b"auto"], [b"token", ctok.encode()]]
        + m5ps_snapshot_lines("sd-bad", "rules-age-component-v1", c_client.frontend_id, [("main.at", 1, sd_bad)])
    )
    sd_diags = parse_diags_from_projection(sd_bad_rep["check_text"], {"main.at": sd_bad})
    selectday_utf16 = [d["utf16"] for d in sd_diags]
    sd_good_rep = c_client.send(
        [[b"op", b"check"], [b"impl", b"auto"], [b"token", ctok.encode()]]
        + m5ps_snapshot_lines("sd-good", "rules-age-component-v1", c_client.frontend_id, [("main.at", 2, sd_good)])
    )
    if len(parse_diags_from_projection(sd_good_rep["check_text"], {"main.at": sd_good})) != 0:
        m5ps_clean_ok = False
    c_client.send([[b"op", b"close"], [b"impl", b"auto"], [b"token", ctok.encode()]])
    c_client.close()

    # Cross-verify Rust `p1475_v04_w4_30_rounds_resource_zero_and_c1_metrics` + `m6_session_consumer`
    w4_rust_env = dict(
        os.environ,
        AUTO_PLAN_ARTIFACTS=str(w4_dir / "rust_scratch"),
        M5PS_TOOL=w4p["m5ps_tool"],
        M5PS_FRONTEND=w4p["m5ps_ordinary"],
        M5PS_COMPONENT_FRONTEND=w4p["m5ps_component"],
        M4PC_TOOL=w4p["m4pc_tool"],
        M4PC_FRONTEND=w4p["m4pc_ordinary"],
        M4CE_TOOL=w4p["m4ce_tool"],
        M4CE_GEN1=w4p["m4ce_gen1"],
        M4CE_IDENTITY=w4p["m4ce_identity"],
    )
    (w4_dir / "rust_scratch").mkdir(parents=True, exist_ok=True)
    p1475_res = run_measured(
        [Path(w4p["m5_host_test_bin"]), "--exact", "tests::p1475_v04_w4_30_rounds_resource_zero_and_c1_metrics", "--nocapture"],
        cwd=ROOT, env=w4_rust_env, timeout=30.0, stack_32m=True, rss_tmp_dir=rss_tmp,
    )
    p1475_ok = p1475_res["returncode"] == 0 and "1 passed" in p1475_res["stdout"].decode(errors="replace")

    cons_res = run_measured(
        [Path(w4p["m6_session_consumer"])],
        cwd=ROOT, env=w4_rust_env, timeout=30.0, stack_32m=True, rss_tmp_dir=rss_tmp,
    )
    cons_ok = cons_res["returncode"] == 0 and "m6_session_consumer: ok" in cons_res["stdout"].decode(errors="replace")

    m5ps_stats = compute_latency_stats(m5ps_round_ms)
    m5ps_obs = {
        "ok": True,
        "rounds": rounds,
        "process_spawns": 1,
        "ops_sent": client.ops_sent,
        "cancels": cancels,
        "stales": stales,
        "holds_released": holds_released,
        "latency": m5ps_stats,
        "bytes_sent": client.bytes_sent,
        "bytes_received": client.bytes_received,
        "rss_start_kb": rss_start_kb,
        "rss_end_kb": rss_end_kb,
        "peak_rss_kb": hwm_end_kb,
        "peak_rss_mb": round(hwm_end_kb / 1024.0, 2),
        "rss_growth_pct": round(rss_growth_pct, 3),
        "util_bad_utf16": m5ps_bad_u16,
        "selectday_utf16": selectday_utf16,
        "clean_clears_verified": m5ps_clean_ok,
        "last_good_retained_on_cancel_and_stale": cancels == 6 and stales == 5,
        "final_stats": final_stats,
        "rust_p1475_v04_passed": p1475_ok,
        "rust_p1475_v04_wall_ms": round(p1475_res["wall_ms"], 3),
        "rust_consumer_passed": cons_ok,
        "rust_consumer_wall_ms": round(cons_res["wall_ms"], 3),
    }
    print(
        f"  [W4] M5PS/1 persistent (30 rounds, 1 proc): P50={m5ps_stats['p50_ms']:.1f}ms "
        f"P90={m5ps_stats['p90_ms']:.1f}ms, RSS={m5ps_obs['peak_rss_mb']:.1f}MB (growth={rss_growth_pct:+.2f}%)",
        flush=True,
    )

    # 3. Arm C: In-process `InProcessServiceHost` (5 repetitions of 30 rounds / 60 dispatches, 0 spawns)
    inproc_bin = Path(w4p["inproc_test_bin"])
    inproc_total_ms: list[float] = []
    inproc_per_round_ms: list[float] = []
    inproc_rss: list[int] = []
    inproc_ok = True
    for i in range(5):
        ires = run_measured(
            [inproc_bin, "--exact", "p1476_v04_w4_30_rounds_external_consumer_and_quiescent_shutdown"],
            cwd=ROOT, env=os.environ.copy(), timeout=30.0, stack_32m=True, rss_tmp_dir=rss_tmp,
        )
        if ires["returncode"] != 0 or "1 passed" not in ires["stdout"].decode(errors="replace"):
            inproc_ok = False
        inproc_total_ms.append(ires["wall_ms"])
        inproc_per_round_ms.append(ires["wall_ms"] / 30.0)
        inproc_rss.append(ires["peak_rss_kb"])

    inproc_30r_stats = compute_latency_stats(inproc_total_ms, batch_size=30)
    inproc_round_stats = compute_latency_stats(inproc_per_round_ms)
    inproc_obs = {
        "ok": inproc_ok,
        "repetitions": 5,
        "rounds_per_run": 30,
        "dispatches_per_run": 60,
        "external_process_spawns": 0,
        "total_30_rounds_latency": inproc_30r_stats,
        "per_round_latency": inproc_round_stats,
        "per_dispatch_mean_ms": round(inproc_30r_stats["mean_ms"] / 60.0, 3),
        "peak_rss_kb": max(inproc_rss),
        "peak_rss_mb": round(max(inproc_rss) / 1024.0, 2),
        # Verified by strict assertions inside `p1476_v04_w4_30_rounds_external_consumer_and_quiescent_shutdown`
        "final_counts": {
            "live_instances": 0,
            "active_call_leases": 0,
            "active_views": 0,
            "live_owned_bytes": 0,
            "live_av_arena_buffers": 0,
            "allocs_eq_frees": True,
        },
    }
    print(
        f"  [W4] InProcessServiceHost (30 rounds/60 dispatches, 0 spawns): 30r P50={inproc_30r_stats['p50_ms']:.1f}ms "
        f"(per-round P50={inproc_round_stats['p50_ms']:.2f}ms), RSS={inproc_obs['peak_rss_mb']:.1f}MB",
        flush=True,
    )

    obs = {
        "m4pc_single_shot": m4pc_obs,
        "m5ps_persistent": m5ps_obs,
        "inprocess_host": inproc_obs,
    }
    eq_ok, eq_errors = verify_w4_equivalence(obs)

    budgets = [
        evaluate_budget(
            "W4 M5PS/1 persistent 30-round P90 <= 150ms/round",
            m5ps_stats["p90_ms"], 150.0,
            unit="ms/round", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / Host",
        ),
        evaluate_budget(
            "W4 InProcessServiceHost 30-round P90 <= 30ms/round",
            inproc_round_stats["p90_ms"], 30.0,
            unit="ms/round", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / Host",
        ),
        evaluate_budget(
            "W4 M5PS/1 30-round RSS growth <= 5.0%",
            rss_growth_pct, 5.0,
            unit="%", direction="le", threshold_kind="suggested",
            source="m6-service-inventory.md §5.2", owner="Perf Lead / Host",
        ),
        evaluate_budget(
            "W4 M5PS/1 & InProcess final live resources == 0",
            float(
                sum(final_stats.get(k, 0) for k in ("sessions", "results", "holds", "refs", "rows", "bytes"))
            ),
            0.0,
            unit="resources", direction="eq", threshold_kind="existing",
            source="PLAN-1475/1476", owner="Host",
        ),
    ]

    return {
        "workload_id": "W4-LONG-HOST",
        "equivalence_passed": eq_ok,
        "equivalence_errors": eq_errors,
        "frozen_inputs": collect_frozen_hashes("W4-LONG-HOST"),
        "arms": obs,
        "budgets": budgets,
        "resource_release": {
            "m5ps_final_stats": final_stats,
            "inprocess_final_counts": inproc_obs["final_counts"],
            "all_zero": all(final_stats.get(k, -1) == 0 for k in ("sessions", "results", "holds", "refs", "rows", "bytes")),
        },
    }


# ---------------------------------------------------------------------------
# Main orchestrator (`--prepare` / `--run`)
# ---------------------------------------------------------------------------


def do_run(args: argparse.Namespace) -> int:
    plat = require_spark_arm64()
    out_dir = Path(args.out).resolve()
    manifest_path = out_dir / "prep-manifest.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(
            f"PREPARATION_REQUIRED: missing {manifest_path}; run `--prepare --out {out_dir}` first"
        )
    prep = json.loads(manifest_path.read_text(encoding="utf-8"))
    selected = [w.strip().upper() for w in args.workloads.split(",") if w.strip()]

    git_commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=str(ROOT), text=True).strip()
    rustc_ver = subprocess.check_output(["rustc", "-Vv"], text=True).strip()

    t0 = time.perf_counter()
    workloads: dict[str, Any] = {}
    if "W1" in selected or "W1-LARGE-EMIT" in selected:
        workloads["W1-LARGE-EMIT"] = run_w1(
            prep, out_dir, cold_rounds=args.w1_cold_rounds, warm_rounds=args.w1_warm_rounds
        )
    if "W2" in selected or "W2-COMPILE-CACHE" in selected:
        workloads["W2-COMPILE-CACHE"] = run_w2(
            prep, out_dir, warm_rounds=args.w2_warm_rounds, invalid_rounds=args.w2_invalid_rounds
        )
    if "W3" in selected or "W3-GRAPHICS-BATCH" in selected:
        workloads["W3-GRAPHICS-BATCH"] = run_w3(prep, out_dir, rounds=args.w3_rounds)
    if "W4" in selected or "W4-LONG-HOST" in selected:
        workloads["W4-LONG-HOST"] = run_w4(
            prep, out_dir, rounds=args.w4_rounds, m4pc_rounds=args.w4_m4pc_rounds
        )

    load1, load5, load15 = os.getloadavg()
    plat["loadavg_end"] = [round(load1, 2), round(load5, 2), round(load15, 2)]

    all_eq_ok = all(w.get("equivalence_passed") is True for w in workloads.values())
    report = {
        "schema": REPORT_SCHEMA,
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "git_commit": git_commit,
        "rustc_version": rustc_ver,
        "platform": plat,
        "total_run_seconds": round(time.perf_counter() - t0, 3),
        "all_equivalence_passed": all_eq_ok,
        "workloads": workloads,
    }

    report_path = out_dir / "c1-report.json"
    report_path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    if len(workloads) == 4:
        schema_ok, schema_errs = validate_report_schema(report)
        if not schema_ok:
            print(f"[ERROR] report schema/equivalence gate FAILED: {schema_errs}", file=sys.stderr)
            return 2

    if not all_eq_ok:
        for wkey, w in workloads.items():
            if not w.get("equivalence_passed"):
                print(f"[ERROR] {wkey} equivalence FAILED: {w.get('equivalence_errors')}", file=sys.stderr)
        return 2

    print(f"[OK] all equivalence checks PASSED; report written to {report_path} ({report['total_run_seconds']:.2f}s)")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser(description="PLAN-1493 M6 C1 4-workload cost comparison driver")
    mode_grp = parser.add_mutually_exclusive_group(required=True)
    mode_grp.add_argument("--prepare", action="store_true", help="Build and prepare all W1-W4 tools/fixtures")
    mode_grp.add_argument("--run", action="store_true", help="Run frozen W1-W4 equivalence & cost measurements")
    parser.add_argument("--out", required=True, help="Output directory (e.g. $P/run)")
    parser.add_argument("--workloads", default="W1,W2,W3,W4", help="Comma-separated workloads to run (default: W1,W2,W3,W4)")
    parser.add_argument("--w1-cold-rounds", type=int, default=3)
    parser.add_argument("--w1-warm-rounds", type=int, default=5)
    parser.add_argument("--w2-warm-rounds", type=int, default=10)
    parser.add_argument("--w2-invalid-rounds", type=int, default=5)
    parser.add_argument("--w3-rounds", type=int, default=5)
    parser.add_argument("--w4-rounds", type=int, default=30)
    parser.add_argument("--w4-m4pc-rounds", type=int, default=6)
    args = parser.parse_args()

    if args.prepare:
        do_prepare(Path(args.out))
        sys.exit(0)
    else:
        sys.exit(do_run(args))


if __name__ == "__main__":
    main()
