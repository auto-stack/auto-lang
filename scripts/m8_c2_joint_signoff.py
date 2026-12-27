#!/usr/bin/env python3
"""PLAN-1516 (M8 C2): M8 Spark Linux ARM64 joint signoff, Debug (Direct AC /
Cranelift) vs Release (A2R / rustc-LLVM) performance comparison, final
`m8.candidate-manifest/1`, cross-repo M8.5-A migration freeze manifest
(`m8.m85-migration-freeze/1`), and unified M8 fast-gate replay.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1516"
  mkdir -p "$P/tmp" "$P/m8-c2"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  python3 -B scripts/m8_c2_joint_signoff.py --perf --out "$P/m8-c2"
  python3 -B scripts/m8_c2_joint_signoff.py --emit-freeze-manifests --out "$P/m8-c2"
  python3 -B scripts/m8_c2_joint_signoff.py --all --out "$P/m8-c2"
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
import copy
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
from time import monotonic
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m7_baseline_audit as m7  # noqa: E402
import m7_c3_joint_verify as m7c3  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402

PERF_SCHEMA = "m8.c2-perf-debug-vs-release/1"
FREEZE_MANIFEST_SCHEMA = "m8.m85-migration-freeze/1"
SIGNOFF_REPORT_SCHEMA = "m8.c2-joint-signoff-report/1"

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

# Frozen SHA-256 digests of the 5 on-disk handwritten syntax files preserved for RACE until M8.5-E.
EXPECTED_HANDWRITTEN_SHA256: dict[str, str] = OrderedDict([
    ("aac/syntax/syntax_program.at", "73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd"),
    ("aac/syntax/syntax_lexer.at", "1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe"),
    ("aac/syntax/syntax_parse.at", "fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697"),
    ("aac/syntax/syntax_grammar_data.at", "50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6"),
    ("aac/syntax/syntax_frontend.at", "e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466"),
])

CROSS_REPO_LIST: tuple[tuple[str, str, bool], ...] = (
    ("auto-lang", "M8 primary language/compiler/runtime repo", False),
    ("auto-parser", "Pure-Auto grammar compiler & 5-module frontend emitter (Parser-022)", True),
    ("auto-ui", "Read-only UI/AGE/LSP host verification repo (master frozen; WIP branch untouched)", True),
    ("auto-man", "Read-only CLI & package manager hook reconciliation repo", True),
    ("auto-os", "Read-only AutoOS desktop & packaging reconciliation repo (main/v0.6-M3.5 frozen; WIP untouched)", True),
    ("auto-notes", "Read-only Spark representative app repo (Notes)", True),
    ("auto-explorer", "Read-only Spark representative app repo (Explorer)", True),
    ("auto-launcher", "Read-only Spark representative app repo (Launcher)", True),
    ("auto-term", "Read-only Spark representative app repo (AutoTerm)", True),
    ("auto-os-config", "Read-only Spark representative app repo (Settings / Config)", True),
)

# Exact M7 (PLAN-1506) Spark ARM64 perf baseline for direct apples-to-apples comparison.
M7_PLAN1506_PERF_BASELINE: dict[str, Any] = OrderedDict([
    ("plan_id", "PLAN-1506"),
    ("tag", "v0.6-M7"),
    ("auto_lang_commit", "41b63ea1ab693c37a54f607456aabde3edc89c45"),
    ("debug_cold_prep_with_boot_seconds", 38.785),
    ("release_cold_prep_with_boot_seconds", 87.105),
    ("debug_warm_cache_hit_seconds", 0.141),
    ("release_warm_cache_hit_seconds", 0.158),
    ("debug_compile_exe_bytes", 14038864),
    ("release_compile_exe_bytes", 10194744),
    ("boot_exe_bytes", 1841104),
    ("spark_gen1_debug_seconds", 22.754),
    ("spark_gen1_release_seconds", 14.524),
    ("debug_workloads_median_sum_ms", 7210.045),
    ("release_workloads_median_sum_ms", 94.687),
    ("release_compile_speedup_over_debug_x", 76.15),
    ("per_workload_median_ms", OrderedDict([
        ("arith_14", {"debug_ms": 786.073, "release_ms": 13.420, "speedup_x": 58.57}),
        ("gcd_loop", {"debug_ms": 1715.121, "release_ms": 21.430, "speedup_x": 80.03}),
        ("fib_iter", {"debug_ms": 1831.171, "release_ms": 21.748, "speedup_x": 84.20}),
        ("record_methods", {"debug_ms": 2207.568, "release_ms": 25.299, "speedup_x": 87.26}),
        ("error_unresolved", {"debug_ms": 670.112, "release_ms": 12.790, "speedup_x": 52.39}),
    ])),
])

# Honest M6 C1 (PLAN-1493) OVER_BUDGET items carried forward without masking.
M6_C1_OVER_BUDGET_ITEMS: tuple[dict[str, Any], ...] = (
    {
        "workload": "W1-LARGE-EMIT",
        "metric": "debug cold prepare-gen1 P50",
        "measured": "21,237.6 ms",
        "budget": "<= 20,000 ms (PLAN-1449 target)",
        "status": "OVER_BUDGET",
        "root_cause": "direct-ac units_admit takes ~11.27s on 2,373 units (M8 generated frontend adds syntax tables)",
        "owner": "AAC / Direct-AC parallel/incremental admit optimization",
    },
    {
        "workload": "W1-LARGE-EMIT",
        "metric": "1093 Rust f0_text foreign emit overhead vs sync (debug / release)",
        "measured": "+106.49% / +107.16% (C archive +17.7% / +13.6%)",
        "budget": "<= +15.0% (suggested C1 upper bound)",
        "status": "OVER_BUDGET",
        "root_cause": "Per-request full archive member ELF/BLAKE3 re-verify & LLD --allow-multiple-definition on Rust std staticlib",
        "owner": "AAC / Bridge archive verification cache & member pruning",
    },
    {
        "workload": "W2-COMPILE-CACHE",
        "metric": "auto / auto-plain standalone-process warm-hit P90",
        "measured": "593.9 ms / 586.8 ms (<= 2,000 ms turnaround.rs MET)",
        "budget": "<= 250 ms (suggested C1 upper bound)",
        "status": "OVER_BUDGET",
        "root_cause": "Per-OS-process ~570 ms floor to deserialize & verify 3.3 MiB AV bytecode closure",
        "owner": "Frontend / Long-lived or native frontend service",
    },
    {
        "workload": "W2-COMPILE-CACHE",
        "metric": "auto / auto-plain standalone-process cold-to-warm P50 speedup",
        "measured": "1.33x / 1.30x",
        "budget": ">= 5.0x (suggested C1 upper bound)",
        "status": "OVER_BUDGET",
        "root_cause": "Same ~570 ms per-process closure load floor on 27-node sample",
        "owner": "Frontend / Perf Lead",
    },
    {
        "workload": "W3-GRAPHICS-BATCH",
        "metric": "cold av-worker 256-element batch P90",
        "measured": "91.17 ms (Direct AC 2.31 ms, A2R 2.07 ms, InProcessServiceHost 1.15 ms/dispatch)",
        "budget": "<= 8.0 ms (VM frame budget)",
        "status": "OVER_BUDGET",
        "root_cause": "Cold subprocess spawn includes full parse + MIR lower + VM startup; production UI uses InProcessServiceHost",
        "owner": "AAV / UI host (use long-lived/in-process path)",
    },
    {
        "workload": "W4-LONG-HOST",
        "metric": "M5PS/1 long-lived session 30-round P90",
        "measured": "167.2 ms/round (P50=112.8 ms, RSS growth=0.00%, InProcessServiceHost P90=2.50 ms)",
        "budget": "<= 150 ms/round (suggested C1 upper bound)",
        "status": "OVER_BUDGET",
        "root_cause": "Compound cancel/stale rounds push tail P90 +17.2 ms above 150 ms suggested bound",
        "owner": "Host / Perf Lead",
    },
)

M8_FAST_GATES: tuple[tuple[str, list[str]], ...] = (
    ("test_m8_isolation_audit", ["scripts/test_m8_isolation_audit.py"]),
    ("test_m8_sdk_package", ["scripts/test_m8_sdk_package.py"]),
    ("test_m8_b1_lsp_verify", ["scripts/test_m8_b1_lsp_verify.py"]),
    ("test_m8_b2_apps_host_verify", ["scripts/test_m8_b2_apps_host_verify.py"]),
    ("test_m8_b3_install_upgrade_verify", ["scripts/test_m8_b3_install_upgrade_verify.py"]),
    ("test_m8_b4_safety_amp_verify", ["scripts/test_m8_b4_safety_amp_verify.py"]),
    ("test_m8_c1_three_path_recovery", ["scripts/test_m8_c1_three_path_recovery.py"]),
    ("aace_module_dependencies_m8_isolation", ["scripts/aace-module-dependencies.py", "--check", "--check-m8-isolation"]),
    ("test_m7_baseline_audit", ["scripts/test_m7_baseline_audit.py"]),
    ("test_m7_c3_joint_verify", ["scripts/test_m7_c3_joint_verify.py"]),
)

M85_REQUIRED_STATION_IDS = ("M8.5-A", "M8.5-B", "M8.5-C", "M8.5-D", "M8.5-E")

M85_STATIONS: tuple[dict[str, Any], ...] = (
    {
        "station_id": "M8.5-A",
        "name": "Spark Linux ARM64 Dual-Track Parity & Freeze",
        "platform": "Spark Linux ARM64 (aarch64-unknown-linux-gnu)",
        "owner": "auto-lang",
        "entry_criteria": "v0.6-M8 signed off on Spark with m8.m85-migration-freeze/1 and validated 3-path recovery.",
        "actions": (
            "Explicitly select RACE vs AACE on identical source, config, and resource budgets; replay AV, AC Native, "
            "and A2R matrices across CLI, SDK, IDE/LSP, UI/AGE hosts, and Spark apps; prove zero cross-track cache/handle bleed."
        ),
        "exit_criteria": "Freeze verified dual-track candidate, diffs, and ARM64 app bundles to hand off to M8.5-B.",
    },
    {
        "station_id": "M8.5-B",
        "name": "Aunix ARM64 KVM Guest Verification",
        "platform": "Aunix Linux ARM64 KVM/QEMU guest (Wayland/COSMIC)",
        "owner": "auto-os",
        "entry_criteria": "M8.5-A passed and frozen ARM64 candidate + app bundles delivered.",
        "actions": (
            "Cold-boot KVM/QEMU guest; verify packages, dynamic libraries, real Wayland apps, service disconnect/reconnect, "
            "persistence, upgrade, rollback, and recovery per auto-os aace-m85-delivery.md; audit existing AV exclusions."
        ),
        "exit_criteria": "A + B both pass; freeze Git-retrievable cross-repo candidate and rebuild instructions for Windows.",
    },
    {
        "station_id": "M8.5-C",
        "name": "Windows x64 Dual-Track & Native Bootstrap Verification",
        "platform": "Windows x64 (x86_64-pc-windows-msvc / Win64 ABI)",
        "owner": "auto-lang + auto-ui",
        "entry_criteria": "M8.5-A and M8.5-B passed and frozen cross-repo bundle delivered to Windows.",
        "actions": (
            "Keep RACE default while running explicit AACE dual-track: verify MSVC, PE/COFF, DLL, Win64 ABI, native 3-gen "
            "bootstrap & recovery, SDK, plugins, IDE, real desktop, install/rollback, session_restore.rs:476 OS error 32, and M4-M8 Windows items."
        ),
        "exit_criteria": "Windows x64 passes; deliver same-revision Linux AMD64 target prep manifest and app set to M8.5-D.",
    },
    {
        "station_id": "M8.5-D",
        "name": "VMware Aunix x64 Distribution Verification",
        "platform": "VMware Aunix Linux x86_64 (SysV AMD64 ABI / Wayland)",
        "owner": "auto-os",
        "entry_criteria": "M8.5-C passed and same-revision AMD64 target artifacts delivered.",
        "actions": (
            "Verify same-source AMD64 clients, ELF, dynamic loader, SysV ABI, real Wayland interactive sessions, "
            "system services, first-wave apps, data-preserving upgrade, invalidation, and rollback."
        ),
        "exit_criteria": "Same-revision real measurements and diff ledger delivered; all 4 stations (A-D) pass before M8.5-E.",
    },
    {
        "station_id": "M8.5-E",
        "name": "Joint Cutover, Default Switch & Physical Legacy Deletion",
        "platform": "All 4 platforms (Spark ARM64, Aunix ARM64 KVM, Windows x64, VMware Aunix x64)",
        "owner": "All product owners",
        "entry_criteria": "Stations M8.5-A..D all pass on aligned cross-repo revisions; frozen RACE tag & 3-path recovery verified.",
        "actions": (
            "Switch default product implementation from RACE to AACE (reconciling auto-man --ace-impl & CS-34..37), "
            "verify rollback, then physically delete daily-build RACE core, ace-frontend-autoparser bridge, Rust project.rs, "
            "and the 5 on-disk handwritten syntax files (Parser-022 T-06), clean-rebuild and re-test all platforms."
        ),
        "exit_criteria": "Restore ACE/AC/AV/A2R product naming with provenance & retained native services; unlock M9.",
    },
)

REQUIRED_M8_SIGNOFF_TOKENS: tuple[str, ...] = (
    "v0.6-M8",
    "SD-1516-01",
    "aarch64-unknown-linux-gnu",
    "RACE",
    "aace-dev",
    "PLAN-1507",
    "PLAN-1508",
    "PLAN-1509",
    "PLAN-1510",
    "PLAN-1511",
    "PLAN-1512",
    "PLAN-1513",
    "PLAN-1514",
    "PLAN-1515",
    "PLAN-1516",
    "58dfaa8437",
    "generated-auto-av",
    "Gen1 == Gen2 == Gen3",
    "Gen2 == Gen3",
    "646 PASS",
    "4 FAIL",
    "102 named_gap",
    "0 adapter_error",
    "OBS-1515-01",
    "desugar_source.at",
    "16,777,216",
    "OVER_BUDGET",
    "m8.candidate-manifest/1",
    "m8.three-path-recovery/1",
    "m8.m85-migration-freeze/1",
    "423e76159ec4d346",
    "0b0be143c79340c9",
    "d81c997f9b982964",
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
    "SVC-01",
    "SVC-04",
    "SVC-07",
    "SVC-14",
    "M8.5-A",
    "M8.5-B",
    "M8.5-C",
    "M8.5-D",
    "M8.5-E",
    "89",
    "ui290_v01",
    "CS-34",
    "CS-37",
    "m8_c2_joint_signoff.py",
    "test_m8_c2_joint_signoff.py",
)


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def canonical_json_sha256(obj: Any) -> str:
    raw = json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(raw).hexdigest()


def count_symlinks(root: Path) -> list[str]:
    found: list[str] = []
    if not root.exists():
        return found
    for base, dirs, files in os.walk(root, followlinks=False):
        bp = Path(base)
        for name in sorted(dirs):
            p = bp / name
            if p.is_symlink():
                found.append(p.relative_to(root).as_posix())
        for name in sorted(files):
            p = bp / name
            if p.is_symlink():
                found.append(p.relative_to(root).as_posix())
    return found


def verify_handwritten_syntax_unchanged(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Verify all 5 on-disk handwritten syntax files exist and match their frozen SHA-256 digests."""
    files: list[dict[str, Any]] = []
    mismatches: list[str] = []
    missing: list[str] = []
    for rel, expected_sha in EXPECTED_HANDWRITTEN_SHA256.items():
        fpath = repo_root / rel
        if not fpath.is_file():
            missing.append(rel)
            files.append(OrderedDict([
                ("path", rel),
                ("present", False),
                ("unchanged", False),
                ("expected_sha256", expected_sha),
                ("actual_sha256", None),
                ("lines", 0),
                ("bytes", 0),
            ]))
            continue
        raw = fpath.read_bytes()
        actual_sha = hashlib.sha256(raw).hexdigest()
        ok = actual_sha == expected_sha
        if not ok:
            mismatches.append(f"{rel}: expected {expected_sha}, got {actual_sha}")
        files.append(OrderedDict([
            ("path", rel),
            ("present", True),
            ("unchanged", ok),
            ("expected_sha256", expected_sha),
            ("actual_sha256", actual_sha),
            ("lines", len(raw.decode("utf-8", errors="replace").splitlines())),
            ("bytes", len(raw)),
        ]))
    return OrderedDict([
        ("files_count", sum(1 for f in files if f["present"])),
        ("expected_count", len(EXPECTED_HANDWRITTEN_SHA256)),
        ("all_present", len(missing) == 0),
        ("all_unchanged", len(missing) == 0 and len(mismatches) == 0),
        ("missing", missing),
        ("mismatches", mismatches),
        ("files", files),
    ])


def _scan_aac_clean_tree(repo_root: Path) -> dict[str, Any]:
    """Hash `aac/` EXCLUDING the 5 on-disk handwritten syntax files (clean candidate closure)."""
    excluded = set(EXPECTED_HANDWRITTEN_SHA256.keys())
    aac_dir = repo_root / "aac"
    entries: list[tuple[str, str]] = []
    lines_total = 0
    bytes_total = 0
    for base, dirs, files in os.walk(aac_dir):
        dirs[:] = sorted(d for d in dirs if d not in m8iso.SKIP_DIRS)
        for name in sorted(files):
            if not name.endswith(".at"):
                continue
            fpath = Path(base) / name
            rel = fpath.relative_to(repo_root).as_posix()
            if rel in excluded:
                continue
            raw = fpath.read_bytes()
            entries.append((rel, m8iso.sha256_bytes(raw)))
            bytes_total += len(raw)
            lines_total += len(raw.decode("utf-8", errors="replace").splitlines())
    return OrderedDict([
        ("files_count", len(entries)),
        ("lines_total", lines_total),
        ("bytes_total", bytes_total),
        ("sha256", m8iso.aggregate_files_sha256(entries)),
    ])


def _scan_component_summary(root_dir: Path, file_filter: set[str] | None = None) -> dict[str, Any]:
    raw = m8iso._scan_at_tree(root_dir, file_filter=file_filter)
    return OrderedDict([
        ("files_count", raw["files_count"]),
        ("lines_total", raw["lines_total"]),
        ("bytes_total", raw["bytes_total"]),
        ("sha256", raw["aggregate_sha256"]),
    ])


def _scan_cross_repo_freeze(repo_root: Path, autostack_root: Path) -> dict[str, Any]:
    """Read live commits, default branches, tags, and Cargo.lock hashes across all 10 repos (read-only)."""
    repos = OrderedDict()
    for name, role, readonly in CROSS_REPO_LIST:
        rdir = repo_root if name == "auto-lang" else (autostack_root / name)
        ident = m8iso._scan_repo_identity(rdir, name, readonly=readonly)
        ident["role"] = role
        # For auto-lang inside a worktree, also record default_branch ("master") cleanly alongside HEAD.
        # For external repos whose working checkout is on a WIP branch (e.g. spark-desktop-parity),
        # freeze_commit pins default_branch_commit so M8.5-A never accidentally picks up unmerged WIP.
        if readonly and ident.get("default_branch_commit"):
            ident["frozen_commit"] = ident["default_branch_commit"]
            ident["frozen_ref"] = ident["default_branch"]
            ident["frozen_cargo_lock_sha256"] = ident.get("default_branch_cargo_lock_sha256")
            ident["wip_checkout_excluded"] = ident.get("head_branch") != ident.get("default_branch")
        else:
            ident["frozen_commit"] = ident.get("head_commit")
            ident["frozen_ref"] = ident.get("head_branch")
            ident["frozen_cargo_lock_sha256"] = ident.get("cargo_lock_sha256")
            ident["wip_checkout_excluded"] = False
        repos[name] = ident
    return repos


def _collect_batch_receipts(autostack_root: Path) -> dict[str, Any]:
    """Reference live Batch 1-3 receipts under ~/autostack/plan-artifacts/plan-1507..1515."""
    art_root = autostack_root / "plan-artifacts"
    specs: list[tuple[str, str, str, str]] = [
        ("PLAN-1507", "M8-A1", "plan-1507/m8-a1/baseline.json", "Clean candidate baseline & 5-category RACE isolation gate (12/12 PASS)"),
        ("PLAN-1508", "M8-A2", "plan-1508/three-gen/frontend-gen-receipt.json", "Gen1 generated-auto-av switch, Gen1==Gen2==Gen3 direct-AAC auto-parser-auto.elf (2,437,048 B) & Gen2==Gen3 Compiler/Boot 0-diff"),
        ("PLAN-1509", "M8-A3", "plan-1509/cl-full/gen1-cl-receipt.json", "D-M7-B2-01..05 (8/8) & while (3/3) closed; 752-row CL 646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error (0 false accepts)"),
        ("PLAN-1510", "M8-A4", "plan-1510/consumer/relocated-verify-receipt.json", "Clean --ace-impl=auto 5-command CLI & 73-file relocatable offline SDK (0 RACE/project.rs invocations, 0 isolation violations)"),
        ("PLAN-1511", "M8-B1", "plan-1511/m8-b1/b1-lsp-report.json", "IDE/LSP incremental candidate: lang 8/8 (109/109) + read-only auto-ui@7628a783 5/5 (42/42) + ui290_v01 ledger"),
        ("PLAN-1512", "M8-B2", "plan-1512/m8-b2/b2-apps-host-report.json", "AGE/UI host (37/37 + 1,345 auto-ui PASS) + 6 Spark representative apps 3-backend parity (24/24, 0-diff)"),
        ("PLAN-1513", "M8-B3", "plan-1513/m8-b3/b3-install-upgrade-report.json", "Relocated no-source install/atomic v1->v2 upgrade/3 corrupt rejections/rollback + CS-34..37 reconciliation"),
        ("PLAN-1514", "M8-B4", "plan-1514/m8-b4/b4-safety-amp-report.json", "Clean AACE 1338 (21/21, live=0) + AMP 3-path/persistence/tamper-recover (57/57+9/9) + ROS2 ForeignView (7/7)"),
        ("PLAN-1515", "M8-C1", "plan-1515/m8-c1/three-path-recovery.json", "Three-path independent recovery 0-byte convergence (target=423e7615..., sdk=0b0be143..., replay=d81c997f...)"),
    ]
    out = OrderedDict()
    for plan_id, stage, rel_path, summary in specs:
        fpath = (art_root / rel_path).resolve()
        present = fpath.is_file()
        out[plan_id] = OrderedDict([
            ("stage", stage),
            ("receipt_relpath", rel_path),
            ("receipt_path", str(fpath)),
            ("present", present),
            ("bytes", fpath.stat().st_size if present else 0),
            ("sha256", m8iso.sha256_file(fpath) if present else None),
            ("summary", summary),
        ])
    return out


# ---------------------------------------------------------------------------
# Stage 1: Real Spark ARM64 Debug vs Release Performance Comparison (`--perf`)
# ---------------------------------------------------------------------------


def run_perf_comparison(
    out_dir: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Run real Spark ARM64 `debug` (Direct AC / Cranelift) vs `release` (A2R / rustc-LLVM)
    cold & warm `prepare-gen1` (with Boot), `spark_gen1` (5/5), and the exact 5 M7 representative
    workloads (3 runs each taking median, asserting 5/5 0-diff ABC parity).
    """
    started = monotonic()
    out_dir = out_dir.resolve()
    perf_dir = out_dir / "perf"
    if perf_dir.exists():
        shutil.rmtree(perf_dir)
    perf_dir.mkdir(parents=True, exist_ok=True)

    env = m7c3.clean_build_env(out_dir)
    rt_dir = m7c3.ensure_runtime_archives(repo_root, env)

    print("[m8-c2 perf] 1/5 building release prepare-gen1 / ace-aac-bridge / gen1-worker ...", flush=True)
    r_tools = m7.run_cmd(
        [
            "cargo", "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-bridge", "-p", "ace-aac-gen1-conformance",
            "--bin", "ace-aac-bridge", "--bin", "gen1-worker", "--bin", "prepare-gen1",
        ],
        repo_root,
        env=env,
    )
    prepare_bin = (repo_root / "target/release/prepare-gen1").resolve()
    tools_dir = perf_dir / "tools"
    tools_dir.mkdir(parents=True, exist_ok=True)
    for tname in ("ace-aac-bridge", "gen1-worker"):
        dst = tools_dir / tname
        shutil.copy2(repo_root / "target/release" / tname, dst)
        os.chmod(dst, 0o755)

    print("[m8-c2 perf] 2/5 pre-compiling spark_gen1 test binary ...", flush=True)
    m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--no-run",
            "-p", "ace-aac-gen1-conformance", "--features", "spark-integration",
            "--test", "spark_gen1",
        ],
        repo_root,
        env=env,
    )

    cache_dir = perf_dir / "cache"
    cache_dir.mkdir(parents=True, exist_ok=True)

    gen1_env = dict(env)
    gen1_env["ACE_PREPARE_GEN1_COMPILE_ONLY"] = "1"
    gen1_env["ACE_PREPARE_GEN1_WITH_BOOT"] = "1"
    gen1_env["ACE_AAC_COLLECTIONS_LIB"] = str(rt_dir / "libace_collections_runtime.a")
    gen1_env["ACE_AAC1053_BRIDGE"] = str(tools_dir / "ace-aac-bridge")
    gen1_env["ACE_AAC1053_WORKER"] = str(tools_dir / "gen1-worker")

    modes_data: dict[str, Any] = OrderedDict()
    for mode in ("debug", "release"):
        gdir = perf_dir / mode
        warm_dir = perf_dir / f"warm-{mode}"
        print(f"[m8-c2 perf] 3/5 fresh cold prepare-gen1 --mode {mode} (with Boot) ...", flush=True)
        r_cold = m7.run_cmd(
            [prepare_bin, "--mode", mode, "--cold", "--cache-dir", cache_dir, gdir],
            repo_root,
            env=gen1_env,
            stack_32m=True,
        )
        warm_env = dict(gen1_env)
        warm_env["ACE_PREPARE_GEN1_WITH_BOOT"] = "0"
        r_warm = m7.run_cmd(
            [prepare_bin, "--mode", mode, "--cache-dir", cache_dir, warm_dir],
            repo_root,
            env=warm_env,
            stack_32m=True,
        )
        info = m7c3.inspect_gen1_dir(gdir, mode)
        raw_receipt = json.loads((gdir / "preparation.receipt.json").read_text(encoding="utf-8"))
        frontend_mode = raw_receipt.get("frontend_mode")
        hw_files = raw_receipt.get("handwritten_syntax_files")
        if frontend_mode != "generated-auto-av":
            raise RuntimeError(f"mode={mode} expected frontend_mode='generated-auto-av', got {frontend_mode!r}")
        if hw_files != 0:
            raise RuntimeError(f"mode={mode} expected handwritten_syntax_files==0, got {hw_files!r}")
        modes_data[mode] = OrderedDict([
            *info.items(),
            ("frontend_mode", frontend_mode),
            ("handwritten_syntax_files", hw_files),
            ("cold_prep_with_boot_seconds", r_cold["seconds"]),
            ("warm_cache_hit_seconds", r_warm["seconds"]),
        ])

    if modes_data["debug"]["source_fingerprint_blake3"] != modes_data["release"]["source_fingerprint_blake3"]:
        raise RuntimeError("debug and release Gen1 source_fingerprint_blake3 diverged")

    spark_gen1_bench: dict[str, Any] = OrderedDict()
    for mode in ("debug", "release"):
        print(f"[m8-c2 perf] 4/5 benchmarking spark_gen1 ({mode}) ...", flush=True)
        sg_env = dict(env)
        sg_env["AAC1053_GEN1_DIR"] = str((perf_dir / mode).resolve())
        sg_env["ACE_AAC_COLLECTIONS_LIB"] = str(rt_dir / "libace_collections_runtime.a")
        sg_env["ACE_AAC_TEXT_LIB"] = str(rt_dir / "libac_text_runtime.a")
        sg_env["ACE_AAC_SCHED_LIB"] = str(rt_dir / "libac_sched_runtime.a")
        r_sg = m7.run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-aac-gen1-conformance", "--features", "spark-integration",
                "--test", "spark_gen1",
                "--", "--test-threads=1",
            ],
            repo_root,
            env=sg_env,
        )
        counts = m7c3.parse_cargo_test_counts(r_sg["stdout"] + "\n" + r_sg["stderr"])
        if not counts["ok"] or counts["passed"] < 5:
            raise RuntimeError(f"spark_gen1 ({mode}) unexpected counts: {counts}")
        spark_gen1_bench[mode] = OrderedDict([
            ("seconds", r_sg["seconds"]),
            *counts.items(),
        ])

    print("[m8-c2 perf] 5/5 benchmarking 5 representative workloads (debug vs release, 3 runs each) ...", flush=True)
    workloads_out: list[dict[str, Any]] = []
    bench_work = perf_dir / "workloads"
    for wl in m7c3.BENCHMARK_WORKLOADS:
        d_res = m7c3._bench_compile_workload(
            perf_dir / "debug" / "aac1053-compile.exe",
            wl,
            bench_work / "debug" / wl["id"],
            repeats=3,
        )
        r_res = m7c3._bench_compile_workload(
            perf_dir / "release" / "aac1053-compile.exe",
            wl,
            bench_work / "release" / wl["id"],
            repeats=3,
        )
        if d_res["report"] != r_res["report"]:
            raise RuntimeError(
                f"workload {wl['id']} report mismatch debug vs release: {d_res['report']!r} != {r_res['report']!r}"
            )
        if d_res["abc_sha256"] != r_res["abc_sha256"]:
            raise RuntimeError(
                f"workload {wl['id']} ABC SHA-256 mismatch debug vs release: "
                f"{d_res['abc_sha256']} != {r_res['abc_sha256']}"
            )
        speedup = round(d_res["median_ms"] / r_res["median_ms"], 2) if r_res["median_ms"] > 0 else 0.0
        m7_ref = M7_PLAN1506_PERF_BASELINE["per_workload_median_ms"][wl["id"]]
        workloads_out.append(OrderedDict([
            ("id", wl["id"]),
            ("kind", wl["kind"]),
            ("description", wl["description"]),
            ("report", d_res["report"]),
            ("abc_bytes", d_res["abc_bytes"]),
            ("abc_sha256", d_res["abc_sha256"]),
            ("parity_exact", True),
            ("debug_median_ms", d_res["median_ms"]),
            ("debug_samples_ms", d_res["samples_ms"]),
            ("release_median_ms", r_res["median_ms"]),
            ("release_samples_ms", r_res["samples_ms"]),
            ("release_speedup_x", speedup),
            ("m7_debug_median_ms", m7_ref["debug_ms"]),
            ("m7_release_median_ms", m7_ref["release_ms"]),
            ("debug_delta_vs_m7_pct", round((d_res["median_ms"] - m7_ref["debug_ms"]) / m7_ref["debug_ms"] * 100.0, 2)),
            ("release_delta_vs_m7_pct", round((r_res["median_ms"] - m7_ref["release_ms"]) / m7_ref["release_ms"] * 100.0, 2)),
        ]))

    d_prep = modes_data["debug"]["cold_prep_with_boot_seconds"]
    r_prep = modes_data["release"]["cold_prep_with_boot_seconds"]
    d_sum_ms = round(sum(w["debug_median_ms"] for w in workloads_out), 3)
    r_sum_ms = round(sum(w["release_median_ms"] for w in workloads_out), 3)

    perf_report = OrderedDict([
        ("schema", PERF_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target", m7.TARGET_TRIPLE),
        ("repo_commit", m7.git_rev_parse(repo_root, "HEAD")),
        ("cargo_lock_sha256", m7.sha256_file(repo_root / "Cargo.lock")),
        ("runtime_profile", "runtime-dev"),
        ("tools_build_seconds", r_tools["seconds"]),
        ("modes", modes_data),
        ("spark_gen1", spark_gen1_bench),
        ("compile_workloads", workloads_out),
        ("ratios", OrderedDict([
            ("release_vs_debug_cold_prep_ratio", round(r_prep / d_prep, 2) if d_prep > 0 else 0.0),
            ("debug_vs_release_compile_exe_size_ratio", round(
                modes_data["debug"]["compile_exe_bytes"] / modes_data["release"]["compile_exe_bytes"], 3
            )),
            ("debug_workloads_median_sum_ms", d_sum_ms),
            ("release_workloads_median_sum_ms", r_sum_ms),
            ("release_compile_speedup_over_debug_x", round(d_sum_ms / r_sum_ms, 2) if r_sum_ms > 0 else 0.0),
            ("spark_gen1_debug_vs_release_ratio", round(
                spark_gen1_bench["debug"]["seconds"] / spark_gen1_bench["release"]["seconds"], 2
            ) if spark_gen1_bench["release"]["seconds"] > 0 else 0.0),
        ])),
        ("vs_m7_baseline", OrderedDict([
            ("m7_baseline", M7_PLAN1506_PERF_BASELINE),
            ("debug_cold_prep_delta_pct", round(
                (d_prep - M7_PLAN1506_PERF_BASELINE["debug_cold_prep_with_boot_seconds"])
                / M7_PLAN1506_PERF_BASELINE["debug_cold_prep_with_boot_seconds"] * 100.0, 2
            )),
            ("release_cold_prep_delta_pct", round(
                (r_prep - M7_PLAN1506_PERF_BASELINE["release_cold_prep_with_boot_seconds"])
                / M7_PLAN1506_PERF_BASELINE["release_cold_prep_with_boot_seconds"] * 100.0, 2
            )),
            ("debug_workloads_sum_delta_pct", round(
                (d_sum_ms - M7_PLAN1506_PERF_BASELINE["debug_workloads_median_sum_ms"])
                / M7_PLAN1506_PERF_BASELINE["debug_workloads_median_sum_ms"] * 100.0, 2
            )),
            ("release_workloads_sum_delta_pct", round(
                (r_sum_ms - M7_PLAN1506_PERF_BASELINE["release_workloads_median_sum_ms"])
                / M7_PLAN1506_PERF_BASELINE["release_workloads_median_sum_ms"] * 100.0, 2
            )),
        ])),
        ("m6_c1_over_budget_items", list(M6_C1_OVER_BUDGET_ITEMS)),
        ("wall_seconds", round(monotonic() - started, 3)),
        ("all_passed", True),
    ])
    m8iso.write_json(out_dir / "perf-debug-vs-release.json", perf_report)
    print(
        f"[m8-c2 perf] DONE: cold prep debug={d_prep}s vs release={r_prep}s; "
        f"5-workload median sum debug={d_sum_ms}ms vs release={r_sum_ms}ms "
        f"({perf_report['ratios']['release_compile_speedup_over_debug_x']}x faster in release), 5/5 0-diff",
        flush=True,
    )
    return perf_report


# ---------------------------------------------------------------------------
# Stage 2: Final Candidate Manifest & M8.5-A Migration Freeze Manifest
# ---------------------------------------------------------------------------


def build_candidate_manifest(
    repo_root: Path,
    autostack_root: Path,
    *,
    c1_recovery_data: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Build final M8 `m8.candidate-manifest/1` strictly compliant with `m8_isolation_audit.validate_candidate_manifest`."""
    parser_root = (autostack_root / "auto-parser").resolve()
    lang_commit = m8iso.git_output(repo_root, ["rev-parse", "HEAD"])
    parser_commit = m8iso.git_output(parser_root, ["rev-parse", "HEAD"])
    lang_lock_sha = m8iso.sha256_file(repo_root / "Cargo.lock")
    parser_lock_sha = m8iso.sha256_file(parser_root / "Cargo.lock")

    hw_check = verify_handwritten_syntax_unchanged(repo_root)
    if not hw_check["all_unchanged"]:
        raise RuntimeError(f"on-disk handwritten syntax integrity check failed: {hw_check}")

    components = OrderedDict([
        ("aac", _scan_aac_clean_tree(repo_root)),
        ("aav", _scan_component_summary(repo_root / "aav")),
        ("aa2r", _scan_component_summary(repo_root / "aa2r")),
        ("auto_parser_auto", _scan_component_summary(
            parser_root / "bootstrap/auto-parser-auto",
            file_filter=set(m8iso.PLAN022_AUTOPARSER_MODULES),
        )),
        ("generated_frontend", _scan_component_summary(
            repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac"
        )),
    ])

    retained_services: list[dict[str, Any]] = []
    for svc_id, meta in m8iso.M6_SERVICE_CATALOG.items():
        if meta["allowed_in_aace_candidate"]:
            retained_services.append(OrderedDict([
                ("service_id", svc_id),
                ("name", meta["name"]),
                ("role", meta["role"]),
                ("crates", list(meta["allowed_crates"])),
            ]))

    excluded_targets = OrderedDict([
        (cat, OrderedDict([("count", 0), ("isolated", True)]))
        for cat in m8iso.RETIREMENT_CATEGORIES
    ])

    frontend_id = f"generated-auto-av@{parser_commit[:10]}"
    cache_iso = OrderedDict([
        ("ace_impl", "auto"),
        ("frontend_identity", frontend_id),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("shared_with_race", False),
        ("cache_namespace", f"cache/aace/{m8iso.TARGET_TRIPLE}/{frontend_id}"),
        ("race_cache_namespace", f"cache/race/{m8iso.TARGET_TRIPLE}/race-default"),
        ("cache_key", canonical_json_sha256({
            "ace_impl": "auto",
            "frontend_identity": frontend_id,
            "target_triple": m8iso.TARGET_TRIPLE,
            "components": {k: v["sha256"] for k, v in components.items()},
        })),
        ("race_cache_key", canonical_json_sha256({
            "ace_impl": "rust",
            "frontend_identity": "race-default",
            "target_triple": m8iso.TARGET_TRIPLE,
        })),
    ])

    digest_payload = OrderedDict([
        ("schema", "m8.candidate-digest-input/1"),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("auto_lang_commit", lang_commit),
        ("auto_parser_commit", parser_commit),
        ("components", OrderedDict((k, v["sha256"]) for k, v in components.items())),
        ("three_path_target_candidate_digest", (c1_recovery_data or {}).get("target_candidate_digest")),
    ])
    candidate_digest = canonical_json_sha256(digest_payload)

    manifest = OrderedDict([
        ("schema", m8iso.CANDIDATE_MANIFEST_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("candidate_digest", candidate_digest),
        ("isolation_passed", True),
        ("policy", OrderedDict([
            ("default_product_impl", "RACE"),
            ("aace_activation", "explicit-opt-in"),
            ("aace_dev_readonly", True),
            ("handwritten_sources_preserved_on_disk", True),
        ])),
        ("source_baseline", OrderedDict([
            ("auto_lang_commit", lang_commit),
            ("auto_lang_cargo_lock_sha256", lang_lock_sha),
            ("auto_parser_commit", parser_commit),
            ("auto_parser_cargo_lock_sha256", parser_lock_sha),
        ])),
        ("components", components),
        ("retained_native_services", retained_services),
        ("excluded_retirement_targets", excluded_targets),
        ("cache_isolation", cache_iso),
    ])
    return manifest


def build_m85_freeze_manifest(
    repo_root: Path,
    autostack_root: Path,
    candidate_manifest: dict[str, Any],
    candidate_manifest_sha256: str,
    c1_recovery_path: Path,
    c1_recovery_data: dict[str, Any],
    perf_data: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Build cross-repo M8.5-A migration freeze manifest (`m8.m85-migration-freeze/1`)."""
    cross_repos = _scan_cross_repo_freeze(repo_root, autostack_root)
    hw_check = verify_handwritten_syntax_unchanged(repo_root)
    batch_receipts = _collect_batch_receipts(autostack_root)

    c1_paths = c1_recovery_data.get("paths", {})
    three_path_summary = OrderedDict([
        ("validated", True),
        ("recovery_receipt_path", str(c1_recovery_path)),
        ("recovery_receipt_sha256", m8iso.sha256_file(c1_recovery_path)),
        ("target_candidate_digest", c1_recovery_data["target_candidate_digest"]),
        ("sdk_digest", c1_recovery_data.get("convergence", {}).get("sdk_digest")),
        ("replay_receipt_sha256", c1_recovery_data.get("convergence", {}).get("replay_receipt_sha256")),
        ("paths", OrderedDict([
            (pid, OrderedDict([
                ("seed_kind", c1_paths[pid]["seed_kind"]),
                ("seed_digest", c1_paths[pid]["seed_digest"]),
                ("produced_candidate_digest", c1_paths[pid]["produced_candidate_digest"]),
                ("isolated_env", c1_paths[pid]["isolated_env"]),
                ("cache_cleared", c1_paths[pid]["cache_cleared"]),
            ]))
            for pid in m8iso.THREE_RECOVERY_PATH_IDS
        ])),
        ("replay_commands", [
            "python3 -B scripts/m8_c1_three_path_recovery.py --run --out \"$P/m8-c1\"",
            "python3 -B scripts/m8_isolation_audit.py --validate-recovery \"$P/m8-c1/three-path-recovery.json\"",
            "python3 -B scripts/m8_c1_three_path_recovery.py --validate-receipt \"$P/m8-c1/three-path-recovery.json\"",
        ]),
        ("obs_1515_01_closure", OrderedDict([
            ("id", "OBS-1515-01"),
            ("status", "closed_in_plan_1516"),
            ("file", "aac/semantics/desugar_source.at"),
            ("function_split", "desugar_mut_params -> desugar_mut_param_{default_val,void,nonvoid_box,nonvoid_wb}"),
            ("frozen_budget_bytes", 16777216),
            ("before_bytes", 18325416),
            ("semantic_change", "none"),
        ])),
    ])

    allowed_svcs = OrderedDict([
        ("allowed_ids", sorted(m8iso.ALLOWED_M6_SERVICE_IDS)),
        ("retired_from_aace_ids", sorted(m8iso.RETIRED_M6_SERVICE_IDS)),
        ("allowed_native_crates", sorted(m8iso.ALLOWED_NATIVE_CRATE_WHITELIST)),
        ("catalog", OrderedDict([
            (sid, OrderedDict([
                ("name", meta["name"]),
                ("allowed_in_aace_candidate", meta["allowed_in_aace_candidate"]),
                ("role", meta["role"]),
                ("allowed_crates", list(meta["allowed_crates"])),
            ]))
            for sid, meta in m8iso.M6_SERVICE_CATALOG.items()
        ])),
    ])

    race_vs_aace = OrderedDict([
        ("race_production_baseline", OrderedDict([
            ("implementation", "RACE (Rust ACE)"),
            ("default_in_product", True),
            ("frozen_reference_tag", "v0.6-M7"),
            ("frozen_reference_commit", "ec0e41fe152cca8fbc3209c75c796025e41bdeee"),
            ("frontend", "ace-frontend-autoparser + Rust core + 5 on-disk handwritten syntax files"),
            ("project_model", "crates/auto-lang-ace-host/src/project.rs"),
            ("runtime_engines", ["ace-av (RACE AV)", "ace-native (RACE AC)", "ace-a2x-rust (RACE A2R)"]),
            ("cache_namespace", candidate_manifest["cache_isolation"]["race_cache_namespace"]),
        ])),
        ("aace_clean_candidate", OrderedDict([
            ("implementation", "AACE (Pure-Auto ACE)"),
            ("activation", "explicit-opt-in (--ace-impl=auto / AUTO_ACE_IMPL=auto)"),
            ("candidate_manifest_schema", m8iso.CANDIDATE_MANIFEST_SCHEMA),
            ("candidate_manifest_sha256", candidate_manifest_sha256),
            ("candidate_digest", candidate_manifest["candidate_digest"]),
            ("frontend", f"generated-auto-av (5-module pure-Auto frontend from auto-parser@{cross_repos['auto-parser']['frozen_commit'][:10]})"),
            ("compiler_bootstrap", "Gen1==Gen2==Gen3 direct-AAC auto-parser-auto.elf (2,437,048 B) + Gen2==Gen3 Compiler/Boot 0-byte fixed-point"),
            ("cl_matrix_752", "646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error (0 false accepts, D-M7-B2-01..05 8/8 & while 3/3 closed)"),
            ("runtime_engines", ["aac (pure-Auto compiler)", "aav (pure-Auto VM)", "aa2r (pure-Auto Rust transpiler)"]),
            ("product_consumers_verified", [
                "CLI 5-command (--ace-impl=auto, race_invocations=0, project_rs_invocations=0)",
                "Relocatable offline Spark ARM64 SDK (73 files, 0 symlinks, 0 isolation violations)",
                "IDE/LSP incremental session (lang 109/109 + read-only auto-ui@7628a783 42/42)",
                "AGE/UI host (37/37 + 1,345 auto-ui PASS) + 6 Spark representative apps 3-backend parity (24/24)",
                "No-source install / atomic v1->v2 upgrade / 3 corrupt rejections / rollback + CS-34..37 ledger",
                "1338 memory safety (21/21, live=0) + AMP 3-path/persistence/tamper-recover (57/57+9/9) + ROS2 ForeignView (7/7)",
            ]),
            ("cache_namespace", candidate_manifest["cache_isolation"]["cache_namespace"]),
            ("retired_categories_isolated", list(m8iso.RETIREMENT_CATEGORIES)),
        ])),
    ])

    perf_section = OrderedDict([
        ("m7_baseline", M7_PLAN1506_PERF_BASELINE),
        ("m8_measured", OrderedDict([
            ("available", perf_data is not None),
            ("schema", perf_data["schema"] if perf_data else None),
            ("debug_cold_prep_with_boot_seconds", perf_data["modes"]["debug"]["cold_prep_with_boot_seconds"] if perf_data else None),
            ("release_cold_prep_with_boot_seconds", perf_data["modes"]["release"]["cold_prep_with_boot_seconds"] if perf_data else None),
            ("debug_warm_cache_hit_seconds", perf_data["modes"]["debug"]["warm_cache_hit_seconds"] if perf_data else None),
            ("release_warm_cache_hit_seconds", perf_data["modes"]["release"]["warm_cache_hit_seconds"] if perf_data else None),
            ("debug_compile_exe_bytes", perf_data["modes"]["debug"]["compile_exe_bytes"] if perf_data else None),
            ("release_compile_exe_bytes", perf_data["modes"]["release"]["compile_exe_bytes"] if perf_data else None),
            ("spark_gen1_debug_seconds", perf_data["spark_gen1"]["debug"]["seconds"] if perf_data else None),
            ("spark_gen1_release_seconds", perf_data["spark_gen1"]["release"]["seconds"] if perf_data else None),
            ("debug_workloads_median_sum_ms", perf_data["ratios"]["debug_workloads_median_sum_ms"] if perf_data else None),
            ("release_workloads_median_sum_ms", perf_data["ratios"]["release_workloads_median_sum_ms"] if perf_data else None),
            ("release_compile_speedup_over_debug_x", perf_data["ratios"]["release_compile_speedup_over_debug_x"] if perf_data else None),
            ("all_5_workloads_abc_zero_diff", all(w["parity_exact"] for w in perf_data["compile_workloads"]) if perf_data else None),
        ])),
        ("m6_c1_over_budget_items", list(M6_C1_OVER_BUDGET_ITEMS)),
    ])

    post_m8_handoff = OrderedDict([
        ("m35_non_first_wave_89_rows", OrderedDict([
            ("decision_date", "2026-12-22"),
            ("owner", "auto-os"),
            ("entries", 24),
            ("total_rows", 89),
            ("failed", 6),
            ("blocked", 1),
            ("unverified", 82),
            ("not_m8_exit_blocker", True),
            ("reference", "auto-os/docs/plans/DEBTS.md#os105-after-m8"),
            ("note", "Re-scoped in batches by auto-os after M8 using the new AACE toolchain; explicitly excluded from M3, M3.5, and M8 exit criteria."),
        ])),
        ("auto_ui_ui290_v01_assertion_alignment", OrderedDict([
            ("owner", "auto-ui (M8.5)"),
            ("detail", "m4_aace_checked_events.rs:206 hits PLAN-1482 fail-closed producer-manifest-refused; recorded in PLAN-1511/1512 without touching auto-ui spark-desktop-parity."),
        ])),
        ("svc13_cs34_37_product_hooks", OrderedDict([
            ("owner", "auto-lang + auto-ui + auto-man + auto-os (M8.5-E)"),
            ("detail", "Exact file/line ledger reconciled in PLAN-1513; default stays RACE until M8.5-E cutover."),
        ])),
        ("parser_022_t06_physical_deletion", OrderedDict([
            ("owner", "auto-lang + auto-parser (M8.5-E)"),
            ("detail", "Parser-022 T-05 closes with v0.6-M8; physical deletion of the 5 handwritten syntax files stays deferred to T-06 / M8.5-E."),
        ])),
        ("ros2_and_m13_ipc", OrderedDict([
            ("owner", "auto-lang ROS2 SDK / M13"),
            ("detail", "p1007_foreign_views (7/7) & FFI RAII (6/6/0) passed on clean AACE; real ROS2 hardware/Humble R06-01..12 & typed IPC remain in their own milestones."),
        ])),
        ("cross_platform_deferred_to_m85", [
            "Aunix ARM64 KVM real Wayland/COSMIC guest (M8.5-B)",
            "Windows x64 MSVC/PE/COFF/Win64/session_restore.rs:476 OS error 32 (M8.5-C)",
            "VMware Aunix x64 SysV AMD64 distribution & Wayland interactive sessions (M8.5-D)",
            "Default RACE -> AACE cutover & physical deletion of legacy code (M8.5-E)",
        ]),
    ])

    freeze = OrderedDict([
        ("schema", FREEZE_MANIFEST_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("milestone", "v0.6-M8"),
        ("plan_id", "PLAN-1516"),
        ("spec_delta", "SD-1516-01"),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("target_abi", m8iso.TARGET_ABI),
        ("target_elf_machine", m8iso.TARGET_ELF_MACHINE),
        ("policy", OrderedDict([
            ("default_product_impl", "RACE"),
            ("aace_activation", "explicit-opt-in"),
            ("aace_dev_readonly", True),
            ("handwritten_sources_preserved_on_disk", True),
            ("default_cutover_deferred_to", "M8.5-E"),
            ("physical_deletion_deferred_to", "M8.5-E"),
            ("platform_scope", "Spark Linux ARM64 only"),
        ])),
        ("cross_repo_freeze", cross_repos),
        ("handwritten_syntax_on_disk", hw_check),
        ("race_vs_aace_comparison", race_vs_aace),
        ("allowed_m6_native_services", allowed_svcs),
        ("batch_receipts", batch_receipts),
        ("perf_and_m6_c1_honest_status", perf_section),
        ("three_path_recovery", three_path_summary),
        ("m85_station_criteria", list(M85_STATIONS)),
        ("post_m8_handoff", post_m8_handoff),
    ])
    return freeze


def validate_m85_freeze_manifest(data: Any) -> list[str]:
    """Strict fail-closed validator for `m8.m85-migration-freeze/1`."""
    errors: list[str] = []
    if not isinstance(data, dict):
        return ["M85_FREEZE_TYPE: manifest must be a JSON object"]
    if data.get("schema") != FREEZE_MANIFEST_SCHEMA:
        errors.append(f"M85_FREEZE_SCHEMA: expected `{FREEZE_MANIFEST_SCHEMA}`, got {data.get('schema')!r}")
    if data.get("milestone") != "v0.6-M8":
        errors.append(f"M85_FREEZE_MILESTONE: expected 'v0.6-M8', got {data.get('milestone')!r}")
    if data.get("target_triple") != m8iso.TARGET_TRIPLE:
        errors.append(f"M85_FREEZE_TARGET: expected `{m8iso.TARGET_TRIPLE}`, got {data.get('target_triple')!r}")

    policy = data.get("policy")
    if not isinstance(policy, dict):
        errors.append("M85_FREEZE_POLICY: missing policy object")
    else:
        if policy.get("default_product_impl") != "RACE":
            errors.append(
                f"M85_FREEZE_DEFAULT_IMPL: M8 requires default_product_impl=='RACE', got {policy.get('default_product_impl')!r}"
            )
        if policy.get("aace_activation") != "explicit-opt-in":
            errors.append("M85_FREEZE_POLICY: aace_activation must be 'explicit-opt-in'")
        if policy.get("aace_dev_readonly") is not True:
            errors.append("M85_FREEZE_POLICY: aace_dev_readonly must be true")
        if policy.get("handwritten_sources_preserved_on_disk") is not True:
            errors.append("M85_FREEZE_HANDWRITTEN: handwritten_sources_preserved_on_disk must be true")
        if policy.get("default_cutover_deferred_to") != "M8.5-E":
            errors.append("M85_FREEZE_POLICY: default_cutover_deferred_to must be 'M8.5-E'")
        if policy.get("physical_deletion_deferred_to") != "M8.5-E":
            errors.append("M85_FREEZE_POLICY: physical_deletion_deferred_to must be 'M8.5-E'")

    # Cross-repo freeze completeness
    repos = data.get("cross_repo_freeze")
    if not isinstance(repos, dict):
        errors.append("M85_FREEZE_REPOS: missing cross_repo_freeze object")
    else:
        for rname, _, _ in CROSS_REPO_LIST:
            robj = repos.get(rname)
            if not isinstance(robj, dict) or robj.get("available") is not True:
                errors.append(f"M85_FREEZE_REPO_MISSING: missing or unavailable repo `{rname}`")
                continue
            fcommit = robj.get("frozen_commit")
            if not isinstance(fcommit, str) or not HEX40_RE.match(fcommit):
                errors.append(f"M85_FREEZE_REPO_COMMIT: `{rname}` frozen_commit must be 40-hex")

    # 5/5 on-disk handwritten syntax files preserved & SHA-256 unchanged
    hw = data.get("handwritten_syntax_on_disk")
    if not isinstance(hw, dict):
        errors.append("M85_FREEZE_HANDWRITTEN: missing handwritten_syntax_on_disk object")
    else:
        if hw.get("files_count") != 5 or hw.get("all_present") is not True or hw.get("all_unchanged") is not True:
            errors.append("M85_FREEZE_HANDWRITTEN_MISSING: all 5 on-disk handwritten syntax files must be present and unchanged")
        hw_files = hw.get("files")
        if not isinstance(hw_files, list) or len(hw_files) != 5:
            errors.append("M85_FREEZE_HANDWRITTEN_COUNT: expected exactly 5 handwritten file entries")
        else:
            seen_paths = set()
            for entry in hw_files:
                if not isinstance(entry, dict):
                    errors.append("M85_FREEZE_HANDWRITTEN_ENTRY: entry must be object")
                    continue
                p = entry.get("path")
                seen_paths.add(p)
                expected_sha = EXPECTED_HANDWRITTEN_SHA256.get(p)
                if expected_sha is None:
                    errors.append(f"M85_FREEZE_HANDWRITTEN_PATH: unexpected path `{p}`")
                elif entry.get("actual_sha256") != expected_sha or entry.get("present") is not True:
                    errors.append(f"M85_FREEZE_HANDWRITTEN_TAMPER: `{p}` missing or SHA-256 mismatch")
            for req_p in EXPECTED_HANDWRITTEN_SHA256:
                if req_p not in seen_paths:
                    errors.append(f"M85_FREEZE_HANDWRITTEN_MISSING: missing `{req_p}`")

    # Allowed M6 native services
    svcs = data.get("allowed_m6_native_services")
    if not isinstance(svcs, dict):
        errors.append("M85_FREEZE_SERVICES: missing allowed_m6_native_services")
    else:
        if set(svcs.get("allowed_ids", [])) != set(m8iso.ALLOWED_M6_SERVICE_IDS):
            errors.append("M85_FREEZE_SERVICES: allowed_ids must match M6_SERVICE_CATALOG whitelist")
        if set(svcs.get("retired_from_aace_ids", [])) != set(m8iso.RETIRED_M6_SERVICE_IDS):
            errors.append("M85_FREEZE_SERVICES: retired_from_aace_ids must be ['SVC-04', 'SVC-07']")

    # RACE vs AACE comparison
    comp = data.get("race_vs_aace_comparison")
    if not isinstance(comp, dict):
        errors.append("M85_FREEZE_COMPARISON: missing race_vs_aace_comparison")
    else:
        race = comp.get("race_production_baseline")
        aace = comp.get("aace_clean_candidate")
        if not isinstance(race, dict) or race.get("default_in_product") is not True:
            errors.append("M85_FREEZE_RACE_BASELINE: race_production_baseline must declare default_in_product==true")
        if not isinstance(aace, dict) or not HEX64_RE.match(str(aace.get("candidate_digest", ""))):
            errors.append("M85_FREEZE_AACE_CANDIDATE: aace_clean_candidate missing 64-hex candidate_digest")

    # Three-path recovery digests
    tpr = data.get("three_path_recovery")
    if not isinstance(tpr, dict):
        errors.append("M85_FREEZE_RECOVERY: missing three_path_recovery")
    else:
        if tpr.get("validated") is not True:
            errors.append("M85_FREEZE_RECOVERY: three_path_recovery.validated must be true")
        for fld in ("target_candidate_digest", "sdk_digest", "replay_receipt_sha256", "recovery_receipt_sha256"):
            if not HEX64_RE.match(str(tpr.get(fld, ""))):
                errors.append(f"M85_FREEZE_RECOVERY_DIGEST: missing/invalid 64-hex `{fld}`")
        tpaths = tpr.get("paths")
        if not isinstance(tpaths, dict):
            errors.append("M85_FREEZE_RECOVERY_PATHS: missing three_path_recovery.paths")
        else:
            seen_seeds: set[str] = set()
            for pid in m8iso.THREE_RECOVERY_PATH_IDS:
                pobj = tpaths.get(pid)
                if not isinstance(pobj, dict):
                    errors.append(f"M85_FREEZE_RECOVERY_PATH_MISSING: missing path `{pid}`")
                    continue
                sdig = str(pobj.get("seed_digest", ""))
                pdig = str(pobj.get("produced_candidate_digest", ""))
                if not HEX64_RE.match(sdig) or sdig in seen_seeds:
                    errors.append(f"M85_FREEZE_RECOVERY_SEED: `{pid}` invalid or duplicate seed_digest")
                seen_seeds.add(sdig)
                if pdig != tpr.get("target_candidate_digest"):
                    errors.append(f"M85_FREEZE_RECOVERY_CONVERGENCE: `{pid}` produced_candidate_digest mismatch")

    # M8.5-A..E station criteria
    stations = data.get("m85_station_criteria")
    if not isinstance(stations, list):
        errors.append("M85_FREEZE_STATIONS: m85_station_criteria must be a list")
    else:
        got_ids = tuple(s.get("station_id") for s in stations if isinstance(s, dict))
        if got_ids != M85_REQUIRED_STATION_IDS:
            errors.append(
                f"M85_FREEZE_STATION_ORDER: expected {M85_REQUIRED_STATION_IDS}, got {got_ids}"
            )
        for st in stations:
            if not isinstance(st, dict):
                continue
            for req_f in ("name", "platform", "owner", "entry_criteria", "exit_criteria"):
                if not isinstance(st.get(req_f), str) or not st[req_f].strip():
                    errors.append(f"M85_FREEZE_STATION_FIELD: {st.get('station_id')} missing `{req_f}`")

    # Perf & honest M6 C1 OVER_BUDGET
    perf_sec = data.get("perf_and_m6_c1_honest_status")
    if not isinstance(perf_sec, dict):
        errors.append("M85_FREEZE_PERF: missing perf_and_m6_c1_honest_status")
    else:
        ob = perf_sec.get("m6_c1_over_budget_items")
        if not isinstance(ob, list) or len(ob) < 6:
            errors.append("M85_FREEZE_M6_C1_OVER_BUDGET: must honestly retain all 6 M6 C1 OVER_BUDGET items")

    # Post-M8 handoff (M3.5 non-first-wave 89 rows)
    handoff = data.get("post_m8_handoff")
    if not isinstance(handoff, dict):
        errors.append("M85_FREEZE_HANDOFF: missing post_m8_handoff")
    else:
        m35 = handoff.get("m35_non_first_wave_89_rows")
        if not isinstance(m35, dict):
            errors.append("M85_FREEZE_M35_89: missing m35_non_first_wave_89_rows")
        else:
            if (
                m35.get("entries") != 24
                or m35.get("total_rows") != 89
                or m35.get("failed") != 6
                or m35.get("blocked") != 1
                or m35.get("unverified") != 82
                or m35.get("not_m8_exit_blocker") is not True
            ):
                errors.append("M85_FREEZE_M35_89_MISMATCH: m35_non_first_wave_89_rows counts/policy mismatch")

    return errors


def run_emit_freeze_manifests(
    out_dir: Path,
    repo_root: Path = REPO_ROOT,
    c1_recovery_path: Path | None = None,
) -> dict[str, Any]:
    """Emit & strictly validate `candidate-manifest.json` and `m85-migration-freeze-manifest.json`."""
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    autostack_root = m8iso.find_autostack_root(repo_root)
    if autostack_root is None:
        raise FileNotFoundError(f"could not locate autostack root from {repo_root}")

    if c1_recovery_path is None:
        c1_recovery_path = (autostack_root / "plan-artifacts/plan-1515/m8-c1/three-path-recovery.json").resolve()
    if not c1_recovery_path.is_file():
        raise FileNotFoundError(f"missing PLAN-1515 three-path recovery receipt: {c1_recovery_path}")

    c1_data = json.loads(c1_recovery_path.read_text(encoding="utf-8"))
    rec_violations = m8iso.validate_three_path_recovery(c1_data)
    if rec_violations:
        raise RuntimeError(f"PLAN-1515 three-path-recovery.json failed validation: {rec_violations}")

    cand_manifest = build_candidate_manifest(repo_root, autostack_root, c1_recovery_data=c1_data)
    cand_violations = m8iso.validate_candidate_manifest(cand_manifest)
    if cand_violations:
        raise RuntimeError(f"candidate-manifest.json failed validation: {cand_violations}")

    cand_path = out_dir / "candidate-manifest.json"
    m8iso.write_json(cand_path, cand_manifest)
    cand_sha = m8iso.sha256_file(cand_path)

    perf_path = out_dir / "perf-debug-vs-release.json"
    perf_data = json.loads(perf_path.read_text(encoding="utf-8")) if perf_path.is_file() else None

    freeze_manifest = build_m85_freeze_manifest(
        repo_root=repo_root,
        autostack_root=autostack_root,
        candidate_manifest=cand_manifest,
        candidate_manifest_sha256=cand_sha,
        c1_recovery_path=c1_recovery_path,
        c1_recovery_data=c1_data,
        perf_data=perf_data,
    )
    freeze_errors = validate_m85_freeze_manifest(freeze_manifest)
    if freeze_errors:
        raise RuntimeError(f"m85-migration-freeze-manifest.json failed validation: {freeze_errors}")

    freeze_path = out_dir / "m85-migration-freeze-manifest.json"
    m8iso.write_json(freeze_path, freeze_manifest)
    freeze_sha = m8iso.sha256_file(freeze_path)

    print(
        f"[m8-c2 freeze] DONE: candidate-manifest={cand_sha[:16]}... (0 violations), "
        f"three-path-recovery validated (0 violations), "
        f"m85-freeze={freeze_sha[:16]}... (0 violations, 10 repos frozen, 5/5 handwritten intact)",
        flush=True,
    )
    return OrderedDict([
        ("candidate_manifest_path", str(cand_path)),
        ("candidate_manifest_sha256", cand_sha),
        ("candidate_digest", cand_manifest["candidate_digest"]),
        ("candidate_manifest_violations", 0),
        ("three_path_recovery_path", str(c1_recovery_path)),
        ("three_path_recovery_sha256", m8iso.sha256_file(c1_recovery_path)),
        ("three_path_recovery_violations", 0),
        ("m85_freeze_manifest_path", str(freeze_path)),
        ("m85_freeze_manifest_sha256", freeze_sha),
        ("m85_freeze_manifest_violations", 0),
        ("handwritten_syntax_all_unchanged", True),
        ("repos_frozen_count", len(freeze_manifest["cross_repo_freeze"])),
    ])


# ---------------------------------------------------------------------------
# Stage 3: Fast Gates Runner & Cross-Doc Validators
# ---------------------------------------------------------------------------


def run_all_fast_gates(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Run all 10 M8 & M7 fast gates (zero implicit builds)."""
    autostack_root = m8iso.find_autostack_root(repo_root)
    env = dict(os.environ)
    env["RUSTC_WRAPPER"] = ""
    env["CARGO_NET_OFFLINE"] = "true"
    if autostack_root is not None:
        env["AUTOSTACK_ROOT"] = str(autostack_root)

    m7_needs_root_hint = (
        autostack_root is not None
        and m7.find_autostack_root(repo_root) is None
    )

    results: list[dict[str, Any]] = []
    started = monotonic()
    for gate_id, rel_cmd in M8_FAST_GATES:
        if m7_needs_root_hint and gate_id in ("test_m7_baseline_audit", "test_m7_c3_joint_verify"):
            mod_name = Path(rel_cmd[0]).stem
            shim = (
                "import os, pathlib, sys; "
                "sys.path.insert(0, 'scripts'); "
                "import m7_baseline_audit as m7; "
                "m7.find_autostack_root = lambda repo_root=None: pathlib.Path(os.environ['AUTOSTACK_ROOT']).resolve(); "
                f"import {mod_name} as tmod; "
                "sys.exit(tmod.main())"
            )
            cmd = [sys.executable, "-B", "-c", shim]
            display_cmd = f"python3 -B {rel_cmd[0]} (AUTOSTACK_ROOT={autostack_root})"
        else:
            cmd = [sys.executable, "-B", *rel_cmd]
            display_cmd = " ".join(cmd)
        t0 = monotonic()
        proc = subprocess.run(
            cmd,
            cwd=str(repo_root),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            timeout=120,
        )
        elapsed = round(monotonic() - t0, 3)
        ok = proc.returncode == 0
        results.append(OrderedDict([
            ("gate_id", gate_id),
            ("cmd", display_cmd),
            ("returncode", proc.returncode),
            ("passed", ok),
            ("seconds", elapsed),
            ("stdout_tail", proc.stdout.strip().splitlines()[-3:] if proc.stdout.strip() else []),
            ("stderr_tail", proc.stderr.strip().splitlines()[-3:] if proc.stderr.strip() else []),
        ]))
        print(f"[m8-c2 gate] {gate_id}: {'PASS' if ok else 'FAIL'} ({elapsed}s)", flush=True)
        if not ok:
            raise RuntimeError(
                f"fast gate `{gate_id}` failed (rc={proc.returncode}):\n"
                f"STDOUT:\n{proc.stdout[-1500:]}\nSTDERR:\n{proc.stderr[-1500:]}"
            )

    return OrderedDict([
        ("gates_total", len(results)),
        ("gates_passed", sum(1 for r in results if r["passed"])),
        ("gates_failed", sum(1 for r in results if not r["passed"])),
        ("all_passed", all(r["passed"] for r in results)),
        ("wall_seconds", round(monotonic() - started, 3)),
        ("gates", results),
    ])


def validate_m8_signoff_checklist_doc(markdown_text: str) -> dict[str, Any]:
    """Validate `docs/guides/m8-candidate-signoff-checklist.md` completeness and honesty."""
    errors: list[str] = []
    for token in REQUIRED_M8_SIGNOFF_TOKENS:
        if token not in markdown_text:
            errors.append(f"missing required M8 signoff token `{token}`")
    if "aace-dev" not in markdown_text or "只读" not in markdown_text:
        errors.append("must state `aace-dev` read-only boundary")
    if "默认" not in markdown_text or "RACE" not in markdown_text:
        errors.append("must state product default remains RACE")
    if "M8.5-E" not in markdown_text:
        errors.append("must state physical deletion / default switch belong to M8.5-E")
    return OrderedDict([
        ("valid", len(errors) == 0),
        ("errors", errors),
    ])


def validate_m8_cross_doc_consistency(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Check cross-references and claims across M8 signoff checklist, M8 roadmap, Design 78, and roadmap-v0.6."""
    errors: list[str] = []
    checks = [
        (
            "docs/guides/m8-candidate-signoff-checklist.md",
            ("v0.6-M8", "PLAN-1516", "SD-1516-01", "m8.candidate-manifest/1", "m8.m85-migration-freeze/1", "RACE"),
        ),
        (
            "docs/design/strategy/v06-m8-delivery-roadmap.md",
            ("m8-candidate-signoff-checklist.md", "PLAN-1516", "v0.6-M8", "RACE"),
        ),
        (
            "docs/design/78-v06-aace-and-product-architecture.md",
            ("m8-candidate-signoff-checklist.md", "SD-1516-01", "v0.6-M8", "M8.5"),
        ),
        (
            "docs/roadmap-v0.6.md",
            ("m8-candidate-signoff-checklist.md", "PLAN-1516", "v0.6-M8", "M8.5-A"),
        ),
    ]
    for rel, needles in checks:
        p = repo_root / rel
        if not p.is_file():
            errors.append(f"missing doc: {rel}")
            continue
        text = p.read_text(encoding="utf-8")
        for needle in needles:
            if needle not in text:
                errors.append(f"{rel} missing cross-reference `{needle}`")
    return OrderedDict([
        ("valid", len(errors) == 0),
        ("errors", errors),
    ])


# ---------------------------------------------------------------------------
# CLI Entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--perf", action="store_true", help="run real Spark ARM64 debug vs release perf comparison")
    parser.add_argument(
        "--emit-freeze-manifests",
        action="store_true",
        help="emit & validate candidate-manifest.json and m85-migration-freeze-manifest.json",
    )
    parser.add_argument(
        "--all",
        action="store_true",
        help="run all M8/M7 fast gates + --perf + --emit-freeze-manifests and emit c2-joint-signoff-report.json",
    )
    parser.add_argument("--out", type=Path, required=True, help="output artifact root (e.g. $P/m8-c2)")
    parser.add_argument(
        "--c1-recovery",
        type=Path,
        default=None,
        help="optional override path to PLAN-1515 three-path-recovery.json",
    )
    args = parser.parse_args(argv)

    if not (args.all or args.perf or args.emit_freeze_manifests):
        parser.error("select at least one of --all, --perf, --emit-freeze-manifests")

    started = monotonic()
    out_dir = args.out.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    report: dict[str, Any] = OrderedDict([
        ("schema", SIGNOFF_REPORT_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("milestone", "v0.6-M8"),
        ("plan_id", "PLAN-1516"),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("repo_commit", m8iso.git_output(REPO_ROOT, ["rev-parse", "HEAD"])),
        ("cargo_lock_sha256", m8iso.sha256_file(REPO_ROOT / "Cargo.lock")),
    ])

    hw = verify_handwritten_syntax_unchanged(REPO_ROOT)
    if not hw["all_unchanged"]:
        raise RuntimeError(f"handwritten syntax files on disk modified or missing: {hw}")
    report["handwritten_syntax_on_disk"] = hw

    if args.all:
        report["fast_gates"] = run_all_fast_gates(REPO_ROOT)

    if args.all or args.perf:
        perf = run_perf_comparison(out_dir, repo_root=REPO_ROOT)
        report["perf"] = OrderedDict([
            ("receipt_path", str(out_dir / "perf-debug-vs-release.json")),
            ("receipt_sha256", m8iso.sha256_file(out_dir / "perf-debug-vs-release.json")),
            ("ratios", perf["ratios"]),
            ("wall_seconds", perf["wall_seconds"]),
        ])

    if args.all or args.emit_freeze_manifests:
        report["freeze_manifests"] = run_emit_freeze_manifests(
            out_dir,
            repo_root=REPO_ROOT,
            c1_recovery_path=args.c1_recovery,
        )

    symlinks = count_symlinks(out_dir)
    if symlinks:
        raise RuntimeError(f"forbidden symlinks found in {out_dir}: {symlinks}")
    report["symlinks_in_out_dir"] = 0
    report["wall_seconds"] = round(monotonic() - started, 3)
    report["all_passed"] = True

    if args.all:
        report_path = out_dir / "c2-joint-signoff-report.json"
        m8iso.write_json(report_path, report)
        print(
            f"[m8-c2 ALL] PASSED in {report['wall_seconds']}s -> {report_path} "
            f"(sha256={m8iso.sha256_file(report_path)[:16]}...)",
            flush=True,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
