#!/usr/bin/env python3
"""PLAN-1495 (M6 C3): Spark Linux ARM64 joint freeze verification driver.

Replays both:
  1. Unified `auto-lang` core positive/negative controls, default RACE isolation,
     module dependency check, and C1/C2 self-test suites.
  2. Cross-repo `auto-ui@7628a783` (UI-294 LSP, UI-295 AGE, UI-296 Component,
     legacy M4PC/1 & M4CE/1 & UI-291 protocols, and default RACE isolation)
     built against the unified `auto-lang` commit in an isolated temporary
     detached worktree group (ALWAYS removed in `finally:`; never touches the
     user's `auto-ui` or `auto-lang` main checkouts).

Also exports pure validation functions for both the C3 JSON report and the
unified M6 service signoff checklist (`docs/guides/m6-service-signoff-checklist.md`),
unit-tested in `scripts/test_m6_c3_joint_verify.py` (<= 10.000s, zero builds).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1495"
  mkdir -p "$P/tmp" "$P/run"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
  python3 -B scripts/m6_c3_joint_verify.py --run --out "$P/run"
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from time import monotonic
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

TARGET = "aarch64-unknown-linux-gnu"
REPORT_SCHEMA = "m6.c3-joint-verify/1"

# Frozen cross-repo commits verified live (read-only inspection only).
FROZEN_CROSS_REPOS = {
    "auto-ui": {
        "ref": "master",
        "expected_sha": "7628a783df4db4a24dc2f4bf481d9e0c4078cdf1",
        "dir_name": "auto-ui",
    },
    "auto-parser": {
        "ref": "main",
        "expected_sha": "1f0973b43a43837f3229ef71b751ac5a1a14ff1c",
        "dir_name": "auto-parser",
    },
    "auto-man": {
        "ref": "HEAD",
        "expected_sha": "599270eb59ebb91496cabc829ef39daa451a41d1",
        "dir_name": "auto-man",
    },
    "auto-down": {
        "ref": "master",
        "expected_sha": "ec81459e1beb996235032d3f077124276cb858ab",
        "dir_name": "auto-down",
    },
    "auto-web": {
        "ref": "master",
        "expected_sha": "f5ea2536d59ec9147fb449eab28cabcbab81c5ae",
        "dir_name": "auto-web",
    },
}

# Required suites & minimum pass counts for report validation.
REQUIRED_LANG_SUITES: dict[str, int] = {
    "p1472_gen1_foreign_exec_debug": 9,
    "p1472_gen1_foreign_exec_release": 9,
    "p1473_abi_parity": 14,
    "p1474_bulk_bindings": 1,
    "p1474_a2r_rich_foreign_bridge": 4,
    "p1475_m5_host_session": 21,
    "p1475_verify_joint": 1,
    "p1475_m6_session_consumer": 1,
    "p1476_m6_inprocess_service": 6,
    "p1477_m6_query_services": 13,
    "p1478_ace_source_cte": 57,
    "p1478_service_authority": 6,
    "p1470_service_diagnostic": 4,
    "p1479_p1480_async_probe_static_scopes": 8,
    "p1480_av_callbacks_and_linux_async": 9,
    "p1480_av_core_callback_bridge": 10,
    "p1480_av_core_async_wait": 5,
    "p1480_a2r_callback_cancellation": 2,
    "ros2_p1007_foreign_views": 7,
    "default_race_m5_ace_impl": 3,
    "c1_selftest": 10,
    "c2_selftest": 8,
}

REQUIRED_UI_SUITES: dict[str, int] = {
    "ui294_m6_lsp_session": 8,
    "ui294_legacy_m4pc_ordinary": 10,
    "ui294_legacy_m4pc_component": 7,
    "ui294_default_race": 8,
    "ui295_m6_age_session": 8,
    "ui295_legacy_m4ce": 9,
    "ui295_default_race": 79,
    "ui296_m6_component_session": 8,
    "ui296_legacy_ui291": 10,
    "ui296_default_race": 1231,
}

REQUIRED_SERVICE_IDS = tuple(f"SVC-{i:02d}" for i in range(1, 15))
REQUIRED_COMPONENTS = ("AAC", "AAV", "AA2R")

# Canonical 10 required fields per v06-m6-delivery-roadmap.md §4 + explicit replay command.
REQUIRED_SIGNOFF_COLUMNS = (
    "服务键 × 方向 × 消费方 × 目标",
    "来源与版本",
    "独立预期",
    "首次结果",
    "拒绝阶段",
    "恢复后实读",
    "资源终态",
    "成本与预算",
    "复审提交",
    "未验/阻断与责任方",
    "重放命令",
)

# Mandatory honest boundary tokens that must appear in the signoff checklist.
REQUIRED_BOUNDARY_TOKENS = (
    "D-1405-01",
    "CLOSED",
    "L-04",
    "L-05",
    "L-06",
    "M8.5",
    "Windows",
    "Aunix",
    "CS-34",
    "auto-parser",
    "ROS2",
    "OVER_BUDGET",
    "D-M4-1454-LOCKED-PROFILE-SUBSET",
    "D-M4-1455-AUTOPARSER-1436-EOF",
    "D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN",
    "Parser-022",
    "age-h0",
)

AACE_ENV_SCRUB_KEYS = (
    "M4_AACE_LSP",
    "M4_AACE_EVENTS",
    "AUTO_UI_M4_AACE",
    "M6_AACE_UI",
    "M5PS_TOOL",
    "M5PS_FRONTEND",
    "M5PS_IDENTITY",
    "M5PS_COMPONENT_FRONTEND",
    "M5PS_COMPONENT_IDENTITY",
    "M5PS_PACKAGE_FRONTEND",
    "M4PC_TOOL",
    "M4PC_FRONTEND",
    "M4PC_IDENTITY",
    "M4PC_COMPONENT_FRONTEND",
    "M4PC_COMPONENT_IDENTITY",
    "M4PC_CONFIG",
    "ORD_DIR",
    "ORD_ID",
    "COMP_DIR",
    "COMP_ID",
    "M4CE_TOOL",
    "M4CE_GEN1",
    "M4CE_GEN1_DIR",
    "M4CE_IDENTITY",
    "M4CE_AGE_SAMPLE",
    "M4_EVENTS_HARNESS",
    "LANG_TREE",
    "AUTO_LSP_M4_PROJECT_CHECK_TOOL",
    "AUTO_LSP_M4_PROJECT_CHECK_FRONTEND",
    "AUTO_LSP_M4_PROJECT_CHECK_IDENTITY",
    "AUTO_LSP_M4_PROJECT_CHECK_CONFIG",
    "AUTO_LSP_M4_PROJECT_CHECK_SNAP_ROOT",
    "AUTO_LSP_M5_SESSION_TOOL",
    "AUTO_LSP_M5_SESSION_FRONTEND",
    "AUTO_LSP_M5_SESSION_IDENTITY",
    "AUTO_ACE_IMPL",
    "AAC1053_GEN1_DIR",
    "ACE_GEN1_MODE",
)

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")


# ---------------------------------------------------------------------------
# Pure validation functions (directly unit-tested in test_m6_c3_joint_verify.py)
# ---------------------------------------------------------------------------


def parse_cargo_test_counts(stdout: str) -> dict[str, Any]:
    """Parse all Rust test summary lines (`test result: ok. N passed; M failed; K ignored; ...`)."""
    pattern = re.compile(
        r"test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
    )
    matches = pattern.findall(stdout)
    if not matches:
        raise AssertionError(f"no Rust test summary found in output:\n{stdout[-1500:]}")
    total_passed = 0
    total_failed = 0
    total_ignored = 0
    suites = []
    for status, p, f, ig in matches:
        pi, fi, igi = int(p), int(f), int(ig)
        total_passed += pi
        total_failed += fi
        total_ignored += igi
        suites.append({"status": status, "passed": pi, "failed": fi, "ignored": igi})
    return {
        "suites": suites,
        "passed": total_passed,
        "failed": total_failed,
        "ignored": total_ignored,
    }


def parse_unittest_counts(stderr_and_stdout: str) -> dict[str, Any]:
    """Parse Python unittest `Ran N tests in X.XXXs` + `OK` summary."""
    m_ran = re.search(r"Ran\s+(\d+)\s+tests?\s+in\s+([0-9.]+)s", stderr_and_stdout)
    if not m_ran:
        raise AssertionError(f"no Python unittest summary found:\n{stderr_and_stdout[-1000:]}")
    total = int(m_ran.group(1))
    ok = bool(re.search(r"(?m)^OK(?:\s|\(|$)", stderr_and_stdout))
    failed = 0 if ok else max(1, total)
    return {
        "passed": total if ok else 0,
        "failed": failed,
        "ignored": 0,
        "ok": ok,
    }


def verify_ui290_plan1482_hardening_delta(res: dict[str, Any]) -> dict[str, Any]:
    """Strictly verify the PLAN-1482 (04a8cebe6d) tightened refusal delta on legacy UI-290 test
    `ui290_v01_wrong_producer_identity_or_tampered_package_is_refused` in frozen `auto-ui@7628a783`.

    Requires BOTH:
      1. Panic occurred specifically at line 206 (`m4_aace_checked_events.rs:206`), proving the
         first half (`swapped()` -> `source.session.checked-rejected` at line 189) PASSED.
      2. Captured output contains ALL THREE exact PLAN-1482 fail-closed refusal markers:
         `source.session.checked-failed`, `producer-manifest-refused`, and
         `stripped or conflicting event preparation identity`.
    Any other failure mode raises AssertionError (never accepts loose failures).
    """
    if res.get("rc") == 0:
        return {
            "delta_observed": False,
            "first_half_swapped_identity_passed": True,
            "second_half_panic_location": None,
            "observed_refusal": None,
            "cause_commit": None,
            "followup_owner": None,
        }
    combined = f"{res.get('stdout', '')}\n{res.get('stderr', '')}"
    required_needles = (
        "crates/age-ace-session/tests/m4_aace_checked_events.rs:206",
        "source.session.checked-failed",
        "producer-manifest-refused",
        "stripped or conflicting event preparation identity",
    )
    missing = [n for n in required_needles if n not in combined]
    if missing:
        raise AssertionError(
            f"ui290_v01 failed for unexpected reason (missing required PLAN-1482 hardening markers {missing}):\n"
            f"{combined[-1800:]}"
        )
    return {
        "delta_observed": True,
        "test": "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
        "first_half_swapped_identity_passed": True,
        "second_half_panic_location": "crates/age-ace-session/tests/m4_aace_checked_events.rs:206",
        "observed_refusal": (
            "source.session.checked-failed: producer-manifest-refused producer (unlocated): "
            "stripped or conflicting event preparation identity"
        ),
        "cause_commit": "auto-lang@04a8cebe6d (PLAN-1482)",
        "followup_owner": (
            "auto-ui age-ace-session (post-spark-desktop-parity: accept checked-rejected | checked-failed "
            "on tampered compile.manifest)"
        ),
    }


def validate_joint_report(report: dict[str, Any], *, require_ui: bool = True) -> list[str]:
    """Strictly validate a C3 joint verification JSON report.

    Returns a list of error strings (empty list means valid & complete).
    Tampering any failure, omitting any required suite, leaving lingering
    processes/worktrees, or missing frozen baseline metadata MUST produce errors.
    """
    errors: list[str] = []
    if not isinstance(report, dict):
        return ["report must be a JSON object"]

    if report.get("schema") != REPORT_SCHEMA:
        errors.append(f"schema mismatch: got {report.get('schema')!r}, expected {REPORT_SCHEMA!r}")
    if report.get("target") != TARGET:
        errors.append(f"target mismatch: got {report.get('target')!r}, expected {TARGET!r}")
    if report.get("all_passed") is not True:
        errors.append(f"all_passed must be True, got {report.get('all_passed')!r}")

    # Baseline verification
    baseline = report.get("baseline")
    if not isinstance(baseline, dict):
        errors.append("missing baseline section")
    else:
        repos = baseline.get("repos")
        if not isinstance(repos, dict):
            errors.append("missing baseline.repos")
        else:
            for rname in ("auto-lang", *FROZEN_CROSS_REPOS.keys()):
                entry = repos.get(rname)
                if not isinstance(entry, dict) or not HEX40_RE.match(str(entry.get("sha", ""))):
                    errors.append(f"baseline.repos.{rname}.sha missing or not 40-hex")
        if not HEX64_RE.match(str(baseline.get("cargo_lock_sha256", ""))):
            errors.append("baseline.cargo_lock_sha256 missing or not 64-hex")
        if not str(baseline.get("rustc_version", "")).startswith("rustc "):
            errors.append("baseline.rustc_version missing or invalid")
        if "aarch64" not in str(baseline.get("uname", "")):
            errors.append("baseline.uname does not report aarch64")
        dep_chk = baseline.get("aace_module_dependencies_check")
        if not isinstance(dep_chk, dict) or dep_chk.get("passed") is not True:
            errors.append("baseline.aace_module_dependencies_check must pass")

    # Language-repo suites
    lang_suites = report.get("lang_suites")
    if not isinstance(lang_suites, dict):
        errors.append("missing lang_suites section")
    else:
        for name, min_passed in REQUIRED_LANG_SUITES.items():
            entry = lang_suites.get(name)
            if not isinstance(entry, dict):
                errors.append(f"missing required lang suite `{name}`")
                continue
            if entry.get("passed") is not True:
                errors.append(f"lang suite `{name}` did not pass")
            if int(entry.get("failed_count", -1)) != 0:
                errors.append(f"lang suite `{name}` has failed_count={entry.get('failed_count')}")
            if int(entry.get("passed_count", 0)) < min_passed:
                errors.append(
                    f"lang suite `{name}` passed_count={entry.get('passed_count')} < {min_passed}"
                )

    # Cross-repo auto-ui suites
    ui_suites = report.get("ui_suites")
    if require_ui:
        if not isinstance(ui_suites, dict):
            errors.append("missing ui_suites section")
        else:
            for name, min_passed in REQUIRED_UI_SUITES.items():
                entry = ui_suites.get(name)
                if not isinstance(entry, dict):
                    errors.append(f"missing required ui suite `{name}`")
                    continue
                if entry.get("passed") is not True:
                    errors.append(f"ui suite `{name}` did not pass")
                if int(entry.get("failed_count", -1)) != 0:
                    errors.append(f"ui suite `{name}` has failed_count={entry.get('failed_count')}")
                if int(entry.get("passed_count", 0)) < min_passed:
                    errors.append(
                        f"ui suite `{name}` passed_count={entry.get('passed_count')} < {min_passed}"
                    )
                if name == "ui295_legacy_m4ce" and int(entry.get("passed_count", 0)) < 10:
                    delta = entry.get("strictly_hardened_legacy_assertion_delta")
                    if not isinstance(delta, dict) or delta.get("first_half_swapped_identity_passed") is not True:
                        errors.append(
                            "ui suite `ui295_legacy_m4ce` has <10 passed without verified PLAN-1482 hardening delta"
                        )
                    else:
                        refusal = str(delta.get("observed_refusal", ""))
                        loc = str(delta.get("second_half_panic_location", ""))
                        if (
                            "m4_aace_checked_events.rs:206" not in loc
                            or "source.session.checked-failed" not in refusal
                            or "producer-manifest-refused" not in refusal
                            or "stripped or conflicting event preparation identity" not in refusal
                        ):
                            errors.append(
                                f"ui suite `ui295_legacy_m4ce` PLAN-1482 delta missing strict refusal evidence: {delta}"
                            )

    # RACE isolation & post-run hygiene
    race_iso = report.get("default_race_isolation")
    if not isinstance(race_iso, dict) or race_iso.get("zero_aace_invocations") is not True:
        errors.append("default_race_isolation.zero_aace_invocations must be True")

    lingering = report.get("lingering_processes")
    if not isinstance(lingering, list) or len(lingering) != 0:
        errors.append(f"lingering_processes must be empty list, got {lingering!r}")

    leftover_wt = report.get("leftover_worktrees")
    if not isinstance(leftover_wt, list) or len(leftover_wt) != 0:
        errors.append(f"leftover_worktrees must be empty list, got {leftover_wt!r}")

    return errors


def _split_md_row(line: str) -> list[str]:
    stripped = line.strip()
    if stripped.startswith("|"):
        stripped = stripped[1:]
    if stripped.endswith("|") and not stripped.endswith(r"\|"):
        stripped = stripped[:-1]
    parts = re.split(r"(?<!\\)\|", stripped)
    return [cell.replace(r"\|", "|").strip() for cell in parts]


def _is_separator_row(cells: list[str]) -> bool:
    return bool(cells) and all(bool(re.match(r"^:?-{3,}:?$", c)) for c in cells)


def parse_and_validate_signoff_checklist(markdown_text: str) -> dict[str, Any]:
    """Parse and validate `docs/guides/m6-service-signoff-checklist.md`.

    Verifies:
      - Unified signoff tables exist under AAC, AAV, and AA2R component sections.
      - Every table uses all 11 required columns (10 roadmap fields + replay command).
      - Every `SVC-01`..`SVC-14` is present at least once, with key formatted as
        `SVC-NN × ... × ... × ...` (4 `×`-separated axes) and ZERO empty cells.
      - All mandatory honest boundaries (D-1405-01 CLOSED, L-04 OPEN, L-06 A2C/select,
        M8.5 exclusions, auto-parser N/A, ROS2 real board, C1 OVER_BUDGET, retained
        M5/mainline debts) are explicitly documented.
    """
    errors: list[str] = []
    rows: list[dict[str, Any]] = []
    services_seen: set[str] = set()
    components_seen: set[str] = set()

    current_component: str | None = None
    lines = markdown_text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        m_comp = re.match(r"^###\s+.*\b(AAC|AAV|AA2R)\b", line)
        if m_comp:
            current_component = m_comp.group(1)
        elif re.match(r"^##\s+", line):
            current_component = None

        if line.strip().startswith("|") and i + 1 < len(lines):
            header_cells = _split_md_row(line)
            sep_cells = _split_md_row(lines[i + 1])
            if _is_separator_row(sep_cells) and header_cells and "服务键 × 方向 × 消费方 × 目标" in header_cells[0]:
                # Validate header columns
                missing_cols = [c for c in REQUIRED_SIGNOFF_COLUMNS if c not in header_cells]
                if missing_cols:
                    errors.append(
                        f"signoff table (component={current_component}) missing columns: {missing_cols}"
                    )
                if current_component in REQUIRED_COMPONENTS:
                    components_seen.add(current_component)
                i += 2
                while i < len(lines) and lines[i].strip().startswith("|"):
                    data_cells = _split_md_row(lines[i])
                    if len(data_cells) != len(header_cells):
                        errors.append(
                            f"line {i + 1}: column count mismatch ({len(data_cells)} != {len(header_cells)})"
                        )
                        i += 1
                        continue
                    row_map = dict(zip(header_cells, data_cells))
                    key_val = row_map.get("服务键 × 方向 × 消费方 × 目标", "")
                    m_svc = re.search(r"\b(SVC-\d{2})\b", key_val)
                    if not m_svc:
                        errors.append(f"line {i + 1}: row key missing SVC-NN identifier: {key_val!r}")
                    else:
                        svc_id = m_svc.group(1)
                        services_seen.add(svc_id)
                        # Must have 4 axes separated by `×`
                        if key_val.count("×") < 3:
                            errors.append(
                                f"line {i + 1} ({svc_id}): key must contain 4 `×`-separated axes, got {key_val!r}"
                            )
                    # Every required column must be non-empty and not a placeholder dash
                    for col in REQUIRED_SIGNOFF_COLUMNS:
                        val = row_map.get(col, "").strip()
                        if not val or val in ("-", "—", "TBD", "TODO", "N/A_EMPTY"):
                            errors.append(
                                f"line {i + 1} ({key_val}): empty or placeholder field `{col}`"
                            )
                    rows.append({
                        "component": current_component,
                        "service_id": m_svc.group(1) if m_svc else None,
                        "fields": row_map,
                        "line": i + 1,
                    })
                    i += 1
                continue
        i += 1

    missing_services = [s for s in REQUIRED_SERVICE_IDS if s not in services_seen]
    if missing_services:
        errors.append(f"missing required services in signoff tables: {missing_services}")

    missing_components = [c for c in REQUIRED_COMPONENTS if c not in components_seen]
    if missing_components:
        errors.append(f"missing component signoff sections: {missing_components}")

    # Verify honest boundary disclosure
    for token in REQUIRED_BOUNDARY_TOKENS:
        if token not in markdown_text:
            errors.append(f"missing mandatory honest boundary token `{token}`")

    # Guard against falsely marking L-04 or M8.5 as signed off / closed
    if re.search(r"L-04[^\n]{0,80}(?:CLOSED|已关闭|已签收)", markdown_text):
        errors.append("L-04 must remain OPEN, never marked CLOSED/signed off")

    return {
        "valid": len(errors) == 0,
        "errors": errors,
        "row_count": len(rows),
        "services_seen": sorted(services_seen),
        "components_seen": sorted(components_seen),
        "rows": rows,
    }


# ---------------------------------------------------------------------------
# System / process / git helpers
# ---------------------------------------------------------------------------


def require_spark_host() -> None:
    if platform.system() != "Linux" or platform.machine() not in ("aarch64", "arm64"):
        raise RuntimeError(
            f"PLAN-1495 requires Spark Linux ARM64, got {platform.system()}/{platform.machine()}"
        )


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def write_json(path: Path, data: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf8")


def resolve_lld() -> Path:
    env_lld = os.environ.get("ACE_LINUX_ELF_LINKER")
    if env_lld:
        p = Path(env_lld)
        if p.is_file():
            return p
        raise RuntimeError(f"ACE_LINUX_ELF_LINKER does not exist: {p}")
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    lld = Path(sysroot) / "lib/rustlib" / TARGET / "bin/gcc-ld/ld.lld"
    if not lld.is_file():
        raise RuntimeError(f"missing rustc sysroot ld.lld at {lld}")
    return lld


def cargo_jobs() -> str:
    return os.environ.get("CARGO_BUILD_JOBS", "8")


def base_env() -> dict[str, str]:
    env = dict(os.environ)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = cargo_jobs()
    env["ACE_LINUX_ELF_LINKER"] = str(resolve_lld())
    env["RUST_MIN_STACK"] = "16777216"
    return env


def scrubbed_race_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    """Return environment stripped of ALL M4/M5/M6 AACE opt-in & tool env vars."""
    env = base_env()
    for k in AACE_ENV_SCRUB_KEYS:
        env.pop(k, None)
    if extra:
        env.update(extra)
    return env


def run_cmd(
    argv: list[Any],
    cwd: Path,
    *,
    env: dict[str, str] | None = None,
    timeout: int = 600,
    allow_error: bool = False,
    stack_32m: bool = False,
) -> dict[str, Any]:
    started = monotonic()
    preexec = None
    # Windows takes its stack reserve from the PE header and has no preexec_fn.
    if stack_32m and os.name == "posix":
        import resource

        def _raise_stack() -> None:
            soft, hard = resource.getrlimit(resource.RLIMIT_STACK)
            want = 32 * 1024 * 1024
            new_soft = want if hard == resource.RLIM_INFINITY else min(want, hard)
            if soft < new_soft:
                resource.setrlimit(resource.RLIMIT_STACK, (new_soft, hard))
        preexec = _raise_stack

    proc = subprocess.run(
        [str(a) for a in argv],
        cwd=str(cwd),
        env=env if env is not None else base_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        preexec_fn=preexec,
    )
    secs = round(monotonic() - started, 3)
    stdout = proc.stdout.decode("utf8", "replace")
    stderr = proc.stderr.decode("utf8", "replace")
    if proc.returncode != 0 and not allow_error:
        raise RuntimeError(
            f"command failed (rc={proc.returncode}, {secs}s): {' '.join(map(str, argv))}\n"
            f"stdout:\n{stdout[-2500:]}\n"
            f"stderr:\n{stderr[-2500:]}"
        )
    return {
        "argv": [str(a) for a in argv],
        "rc": proc.returncode,
        "stdout": stdout,
        "stderr": stderr,
        "seconds": secs,
    }


def check_lingering_processes(markers: list[str]) -> list[dict[str, Any]]:
    my_pid = os.getpid()
    found: list[dict[str, Any]] = []
    proc_root = Path("/proc")
    if not proc_root.is_dir():
        return found
    for entry in proc_root.iterdir():
        if not entry.name.isdigit():
            continue
        pid = int(entry.name)
        if pid == my_pid:
            continue
        try:
            raw = (entry / "cmdline").read_bytes()
        except OSError:
            continue
        if not raw:
            continue
        cmd = raw.replace(b"\x00", b" ").decode("utf8", "replace").strip()
        for m in markers:
            if m and m in cmd:
                found.append({"pid": pid, "cmdline": cmd, "marker": m})
                break
    return found


def find_autostack_root() -> Path:
    """Locate `/home/zpm/autostack` containing sibling repos (read-only lookup)."""
    # REPO_ROOT is either `<autostack>/auto-lang` or `<autostack>/.wt/<name>/auto-lang`.
    for candidate in (REPO_ROOT.parent, REPO_ROOT.parent.parent.parent):
        if (candidate / "auto-ui/.git").exists() and (candidate / "auto-parser/.git").exists():
            return candidate.resolve()
    raise RuntimeError(f"unable to locate sibling autostack root from {REPO_ROOT}")


def git_rev_parse(repo_dir: Path, ref: str) -> str:
    return subprocess.check_output(
        ["git", "-C", str(repo_dir), "rev-parse", ref], text=True
    ).strip()


def git_worktree_paths(repo_dir: Path) -> list[str]:
    out = subprocess.check_output(
        ["git", "-C", str(repo_dir), "worktree", "list", "--porcelain"], text=True
    )
    return [line[len("worktree "):].strip() for line in out.splitlines() if line.startswith("worktree ")]


# ---------------------------------------------------------------------------
# Baseline collection & dependency check
# ---------------------------------------------------------------------------


def collect_baseline(autostack_root: Path) -> dict[str, Any]:
    lang_sha = git_rev_parse(REPO_ROOT, "HEAD")
    lang_branch = subprocess.check_output(
        ["git", "-C", str(REPO_ROOT), "rev-parse", "--abbrev-ref", "HEAD"], text=True
    ).strip()
    repos: dict[str, Any] = {
        "auto-lang": {
            "ref": lang_branch,
            "sha": lang_sha,
            "path": str(REPO_ROOT),
        }
    }
    for name, spec in FROZEN_CROSS_REPOS.items():
        rdir = autostack_root / spec["dir_name"]
        actual_tip = git_rev_parse(rdir, spec["ref"])
        expected = spec["expected_sha"]
        resolved_frozen = git_rev_parse(rdir, f"{expected}^{{commit}}")
        if resolved_frozen != expected:
            raise RuntimeError(
                f"frozen cross-repo SHA missing for `{name}`: expected {expected}, got {resolved_frozen}"
            )
        is_anc = subprocess.run(
            ["git", "-C", str(rdir), "merge-base", "--is-ancestor", expected, spec["ref"]],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        ).returncode == 0
        if not is_anc:
            raise RuntimeError(
                f"frozen cross-repo SHA `{expected}` is NOT an ancestor of `{name}` {spec['ref']} ({actual_tip})"
            )
        repos[name] = {
            "ref": spec["ref"],
            "sha": expected,
            "ref_tip_sha": actual_tip,
            "exact_tip_match": actual_tip == expected,
            "is_ancestor_of_ref": True,
        }

    rustc_ver = subprocess.check_output(["rustc", "--version"], text=True).strip()
    uname_a = subprocess.check_output(["uname", "-a"], text=True).strip()
    lock_sha = sha256_file(REPO_ROOT / "Cargo.lock")

    dep_res = run_cmd(
        ["python3", "-B", REPO_ROOT / "scripts/aace-module-dependencies.py", "--check"],
        REPO_ROOT,
        timeout=180,
    )
    return {
        "repos": repos,
        "cargo_lock_sha256": lock_sha,
        "rustc_version": rustc_ver,
        "uname": uname_a,
        "aace_module_dependencies_check": {
            "passed": dep_res["rc"] == 0,
            "seconds": dep_res["seconds"],
        },
    }


# ---------------------------------------------------------------------------
# Unified Preparation (all tools & fixtures built from unified auto-lang HEAD)
# ---------------------------------------------------------------------------


def prepare_unified_artifacts(prep_dir: Path, env: dict[str, str]) -> dict[str, Any]:
    """Prepare all unified `auto-lang` tools, Gen1 debug+release, ABI/bulk/async/session fixtures."""
    import m6_c1_workload_cost as c1  # noqa: E402

    prep_dir = prep_dir.resolve()
    prep_dir.mkdir(parents=True, exist_ok=True)
    tmp_dir = prep_dir / "tmp"
    tools_dir = prep_dir / "tools"
    tmp_dir.mkdir(parents=True, exist_ok=True)
    tools_dir.mkdir(parents=True, exist_ok=True)

    penv = dict(env)
    penv["TMPDIR"] = str(tmp_dir)
    penv["AUTO_PLAN_ARTIFACTS"] = str(prep_dir)

    t0 = monotonic()
    print(f"[C3 prepare] unified auto-lang prep_dir={prep_dir}", flush=True)

    # 1. ARM64 runtime-dev static libraries
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--profile", "runtime-dev", "--target", TARGET,
            "-p", "ace-collections-runtime",
            "-p", "ace-text-runtime",
            "-p", "ace-sched-runtime",
        ],
        REPO_ROOT,
        env=penv,
    )
    rt_dir = (REPO_ROOT / "target" / TARGET / "runtime-dev").resolve()
    collections_lib = rt_dir / "libace_collections_runtime.a"
    text_lib = rt_dir / "libac_text_runtime.a"
    sched_lib = rt_dir / "libac_sched_runtime.a"
    for lp in (collections_lib, text_lib, sched_lib):
        if not lp.is_file():
            raise FileNotFoundError(f"missing runtime-dev static lib: {lp}")

    # 2. Gen1 tools (bridge + worker stripped + release prepare-gen1 + m6-foreign-admission + foreign-prep)
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-bridge", "-p", "ace-aac-gen1-conformance",
            "--bin", "ace-aac-bridge", "--bin", "gen1-worker",
            "--example", "m6-foreign-admission",
        ],
        REPO_ROOT,
        env=penv,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-gen1-conformance", "--bin", "prepare-gen1",
        ],
        REPO_ROOT,
        env=penv,
    )
    for tname in ("ace-aac-bridge", "gen1-worker"):
        src = REPO_ROOT / "target/debug" / tname
        dst = tools_dir / tname
        run_cmd(["objcopy", "--strip-debug", src, dst], REPO_ROOT, env=penv)
        os.chmod(dst, 0o755)
    stripped_bridge = (tools_dir / "ace-aac-bridge").resolve()
    stripped_worker = (tools_dir / "gen1-worker").resolve()
    prepare_gen1_bin = (REPO_ROOT / "target/release/prepare-gen1").resolve()

    # 3. Prepare Gen1 debug + release directories (with stripped bridge/worker)
    gen1_cache = prep_dir / "gen1-cache"
    gen1_cache.mkdir(parents=True, exist_ok=True)
    gen1_env = dict(penv)
    gen1_env["ACE_PREPARE_GEN1_COMPILE_ONLY"] = "1"
    gen1_env["ACE_AAC_COLLECTIONS_LIB"] = str(collections_lib)
    gen1_env["ACE_AAC1053_BRIDGE"] = str(stripped_bridge)
    gen1_env["ACE_AAC1053_WORKER"] = str(stripped_worker)

    gen1_dirs: dict[str, Path] = {}
    for mode in ("debug", "release"):
        gdir = prep_dir / f"gen1-{mode}"
        if gdir.exists():
            shutil.rmtree(gdir)
        print(f"[C3 prepare] prepare-gen1 --mode {mode}...", flush=True)
        run_cmd(
            [prepare_gen1_bin, "--mode", mode, "--cache-dir", gen1_cache, gdir],
            REPO_ROOT,
            env=gen1_env,
            stack_32m=True,
        )
        gen1_dirs[mode] = gdir

    # 4. Build all language-repo examples & workers (including ace-linux-foreign-prep for 1093 providers)
    print("[C3 prepare] building unified examples & workers...", flush=True)
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-av",
            "--bin", "av-worker",
            "--example", "ace-linux-foreign-prep",
            "--example", "prepare_m6_abi",
            "--example", "prepare_m6_bulk",
            "--example", "prepare_1405",
        ],
        REPO_ROOT,
        env=penv,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-native",
            "--example", "ace-linux-ac-lang",
            "--example", "m6-async-probe",
        ],
        REPO_ROOT,
        env=penv,
    )
    run_cmd(
        ["cargo", "build", "--offline", "--locked", "-p", "ace-a2x-worker", "--bin", "a2x-worker"],
        REPO_ROOT,
        env=penv,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "auto-host-runtime", "--example", "m6_session_consumer",
        ],
        REPO_ROOT,
        env=penv,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--bin", "prepare-m4-profile",
            "--example", "m5-project-session",
            "--example", "m4-project-check",
            "--example", "m4-checked-events",
            "--example", "m5-host-session",
            "--example", "m6-query-services",
        ],
        REPO_ROOT,
        env=penv,
    )

    # 5. Build 1093 providers + approval via C1 helper (reuses ace-linux-foreign-prep & m6-foreign-admission)
    print("[C3 prepare] preparing 1093 providers & approval...", flush=True)
    providers_root, approval_path = c1.prepare_1093_providers(prep_dir, penv)

    examples_dir = (REPO_ROOT / "target/debug/examples").resolve()
    bin_dir = (REPO_ROOT / "target/debug").resolve()
    m5ps_tool = examples_dir / "m5-project-session"
    m4pc_tool = examples_dir / "m4-project-check"
    m4ce_tool = examples_dir / "m4-checked-events"
    m5host_tool = examples_dir / "m5-host-session"
    m6_consumer_tool = examples_dir / "m6_session_consumer"
    m6_async_probe = examples_dir / "m6-async-probe"
    prepare_m4_profile = bin_dir / "prepare-m4-profile"

    # 6. Prepare ABI, bulk, 1405 callbacks, static async probe, query profiles, M5PS/M4PC/M4CE bundles
    print("[C3 prepare] preparing ABI, bulk, async, query, and session fixtures...", flush=True)
    abi_dir = prep_dir / "m6_abi"
    bulk_dir = prep_dir / "m6_bulk"
    callbacks_dir = prep_dir / "callbacks-1405"
    async_static_dir = prep_dir / "async-static"
    for d in (abi_dir, bulk_dir, callbacks_dir, async_static_dir):
        if d.exists():
            shutil.rmtree(d)

    run_cmd([examples_dir / "prepare_m6_abi", abi_dir], REPO_ROOT, env=penv)
    run_cmd([examples_dir / "prepare_m6_bulk", bulk_dir, TARGET], REPO_ROOT, env=penv)
    run_cmd([examples_dir / "prepare_1405", callbacks_dir, TARGET], REPO_ROOT, env=penv)
    run_cmd([m6_async_probe, "prepare", "--root", async_static_dir], REPO_ROOT, env=penv)

    query_aac = prep_dir / "query-aac"
    query_plain = prep_dir / "query-auto-plain"
    for d in (query_aac, query_plain):
        if d.exists():
            shutil.rmtree(d)
    run_cmd([prepare_m4_profile, "aac", query_aac], REPO_ROOT, env=penv)
    run_cmd([prepare_m4_profile, "auto-plain", query_plain], REPO_ROOT, env=penv)

    m5ps_ord = prep_dir / "m5ps-ordinary"
    m5ps_comp = prep_dir / "m5ps-component"
    m5ps_pkg = prep_dir / "m5ps-package"
    m4pc_ord = prep_dir / "m4pc-ordinary"
    m4pc_comp = prep_dir / "m4pc-component"
    m4ce_id_file = prep_dir / "m4ce-identity.json"
    for d in (m5ps_ord, m5ps_comp, m5ps_pkg, m4pc_ord, m4pc_comp):
        if d.exists():
            shutil.rmtree(d)

    m5ps_ord_id = run_cmd(
        [m5ps_tool, "prepare", "--out", m5ps_ord, "--config", "rules-v1"], REPO_ROOT, env=penv
    )["stdout"].strip()
    m5ps_comp_id = run_cmd(
        [m5ps_tool, "prepare", "--out", m5ps_comp, "--config", "rules-age-component-v1"], REPO_ROOT, env=penv
    )["stdout"].strip()
    m5ps_pkg_id = run_cmd(
        [m5ps_tool, "prepare", "--out", m5ps_pkg, "--config", "rules-age-package-v1"], REPO_ROOT, env=penv
    )["stdout"].strip()
    m4pc_ord_id = run_cmd(
        [m4pc_tool, "prepare", "--out", m4pc_ord, "--config", "rules-v1"], REPO_ROOT, env=penv
    )["stdout"].strip()
    m4pc_comp_id = run_cmd(
        [m4pc_tool, "prepare", "--out", m4pc_comp, "--config", "rules-age-component-v1"], REPO_ROOT, env=penv
    )["stdout"].strip()
    run_cmd(
        [m4ce_tool, "prepare", "--gen1", gen1_dirs["release"], "--out", m4ce_id_file],
        REPO_ROOT,
        env=penv,
    )

    return {
        "prepare_seconds": round(monotonic() - t0, 3),
        "collections_lib": str(collections_lib),
        "text_lib": str(text_lib),
        "sched_lib": str(sched_lib),
        "gen1_debug_dir": str(gen1_dirs["debug"]),
        "gen1_release_dir": str(gen1_dirs["release"]),
        "providers_1093_root": str(providers_root),
        "approval_1093_path": str(approval_path),
        "abi_dir": str(abi_dir),
        "bulk_dir": str(bulk_dir),
        "callbacks_1405_dir": str(callbacks_dir),
        "async_static_dir": str(async_static_dir),
        "query_aac_dir": str(query_aac),
        "query_plain_dir": str(query_plain),
        "m5ps_tool": str(m5ps_tool),
        "m4pc_tool": str(m4pc_tool),
        "m4ce_tool": str(m4ce_tool),
        "m5host_tool": str(m5host_tool),
        "m6_consumer_tool": str(m6_consumer_tool),
        "m6_async_probe": str(m6_async_probe),
        "m5ps_ordinary_dir": str(m5ps_ord),
        "m5ps_ordinary_identity": m5ps_ord_id,
        "m5ps_component_dir": str(m5ps_comp),
        "m5ps_component_identity": m5ps_comp_id,
        "m5ps_package_dir": str(m5ps_pkg),
        "m5ps_package_identity": m5ps_pkg_id,
        "m4pc_ordinary_dir": str(m4pc_ord),
        "m4pc_ordinary_identity": m4pc_ord_id,
        "m4pc_component_dir": str(m4pc_comp),
        "m4pc_component_identity": m4pc_comp_id,
        "m4ce_identity_file": str(m4ce_id_file),
        "m4ce_identity_sha256": sha256_file(m4ce_id_file),
    }


# ---------------------------------------------------------------------------
# Language-Repo Core Replays
# ---------------------------------------------------------------------------


def _cargo_suite_entry(res: dict[str, Any], min_passed: int, label: str) -> dict[str, Any]:
    counts = parse_cargo_test_counts(res["stdout"])
    ok = counts["failed"] == 0 and counts["passed"] >= min_passed
    if not ok:
        raise AssertionError(f"{label} failed threshold (>= {min_passed}): {counts}")
    return {
        "passed": True,
        "passed_count": counts["passed"],
        "failed_count": counts["failed"],
        "ignored_count": counts["ignored"],
        "seconds": res["seconds"],
    }


def run_lang_suites(
    prep: dict[str, Any],
    out_dir: Path,
    env: dict[str, str],
    only: set[str] | None = None,
) -> dict[str, Any]:
    suites: dict[str, Any] = {}
    lang_out = out_dir / "lang-runs"
    lang_out.mkdir(parents=True, exist_ok=True)

    def want(name: str) -> bool:
        return only is None or name in only

    # 1. PLAN-1472 Gen1 foreign native execution (debug + release)
    for mode in ("debug", "release"):
        sname = f"p1472_gen1_foreign_exec_{mode}"
        if want(sname):
            print(f"[C3 lang] {sname}...", flush=True)
            e = dict(env)
            e["ACE_GEN1_MODE"] = mode
            e["AAC1053_GEN1_DIR"] = prep[f"gen1_{mode}_dir"]
            e["ACE_AAC_TEXT_LIB"] = prep["text_lib"]
            e["M6_PROVIDER_ROOT"] = prep["providers_1093_root"]
            e["M6_PROVIDER_APPROVAL"] = prep["approval_1093_path"]
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked",
                    "-p", "ace-aac-gen1-conformance", "--example", "m6-gen1-foreign-exec",
                    "--", "--test-threads=1",
                ],
                REPO_ROOT,
                env=e,
                timeout=300,
            )
            suites[sname] = _cargo_suite_entry(res, 9, sname)

    # 2. PLAN-1473 AAPCS64 three-way ABI parity (14/14)
    if want("p1473_abi_parity"):
        print("[C3 lang] p1473_abi_parity...", flush=True)
        abi_out = lang_out / "p1473-abi"
        if abi_out.exists():
            shutil.rmtree(abi_out)
        res = run_cmd(
            ["python3", "-B", REPO_ROOT / "scripts/m6_abi_parity.py", "--root", prep["abi_dir"], "--out", abi_out],
            REPO_ROOT,
            env=env,
            timeout=180,
        )
        abi_rep = json.loads((abi_out / "report.json").read_text(encoding="utf8"))
        passed_n = int(abi_rep.get("passed", 0))
        failed_n = int(abi_rep.get("failed", -1))
        if failed_n != 0 or passed_n < 14:
            raise AssertionError(
                f"p1473_abi_parity expected >=14 passed / 0 failed, got {passed_n} passed / {failed_n} failed"
            )
        suites["p1473_abi_parity"] = {
            "passed": True,
            "passed_count": passed_n,
            "failed_count": failed_n,
            "ignored_count": 0,
            "seconds": res["seconds"],
        }

    # 3. PLAN-1474 Bulk bindings + A2R L-05 (4/4)
    if want("p1474_bulk_bindings"):
        print("[C3 lang] p1474_bulk_bindings...", flush=True)
        bulk_out = lang_out / "p1474-bulk"
        if bulk_out.exists():
            shutil.rmtree(bulk_out)
        res = run_cmd(
            ["python3", "-B", REPO_ROOT / "scripts/m6_bulk_bindings.py", "--root", prep["bulk_dir"], "--out", bulk_out],
            REPO_ROOT,
            env=env,
            timeout=240,
        )
        bulk_rep = json.loads((bulk_out / "summary.json").read_text(encoding="utf8"))
        v03 = bulk_rep.get("v03") or {}
        if v03.get("session_created") != 6 or v03.get("session_drops") != 6 or v03.get("session_live") != 0:
            raise AssertionError(f"p1474_bulk_bindings unexpected v03 RAII counts: {v03}")
        suites["p1474_bulk_bindings"] = {
            "passed": True,
            "passed_count": 1,
            "failed_count": 0,
            "ignored_count": 0,
            "seconds": res["seconds"],
            "v03_sessions": {"created": 6, "drops": 6, "live": 0},
        }

    if want("p1474_a2r_rich_foreign_bridge"):
        print("[C3 lang] p1474_a2r_rich_foreign_bridge...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-a2x-rust", "--test", "a2r_rich_foreign_bridge_1250",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=env,
            timeout=180,
        )
        suites["p1474_a2r_rich_foreign_bridge"] = _cargo_suite_entry(res, 4, "p1474_a2r_rich_foreign_bridge")

    # 4. PLAN-1475 Persistent session, handles, verify-joint, neutral consumer
    sess_env = dict(env)
    sess_env["AUTO_PLAN_ARTIFACTS"] = str(lang_out / "p1475-scratch")
    (lang_out / "p1475-scratch").mkdir(parents=True, exist_ok=True)
    sess_env["M5PS_TOOL"] = prep["m5ps_tool"]
    sess_env["M5PS_FRONTEND"] = prep["m5ps_ordinary_dir"]
    sess_env["M5PS_COMPONENT_FRONTEND"] = prep["m5ps_component_dir"]
    sess_env["M4PC_TOOL"] = prep["m4pc_tool"]
    sess_env["M4PC_FRONTEND"] = prep["m4pc_ordinary_dir"]
    sess_env["M4PC_COMPONENT_FRONTEND"] = prep["m4pc_component_dir"]
    sess_env["M4CE_TOOL"] = prep["m4ce_tool"]
    sess_env["M4CE_GEN1"] = prep["gen1_release_dir"]
    sess_env["M4CE_IDENTITY"] = prep["m4ce_identity_file"]

    if want("p1475_m5_host_session"):
        print("[C3 lang] p1475_m5_host_session...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
                "--example", "m5-host-session",
                "--", "--test-threads=4",
            ],
            REPO_ROOT,
            env=sess_env,
            timeout=300,
        )
        suites["p1475_m5_host_session"] = _cargo_suite_entry(res, 21, "p1475_m5_host_session")

    if want("p1475_verify_joint"):
        print("[C3 lang] p1475_verify_joint...", flush=True)
        res = run_cmd(
            [
                prep["m5host_tool"], "verify-joint",
                "--m5ps-tool", prep["m5ps_tool"],
                "--m5ps-ordinary", prep["m5ps_ordinary_dir"],
                "--m5ps-component", prep["m5ps_component_dir"],
                "--m4ce-tool", prep["m4ce_tool"],
                "--gen1", prep["gen1_release_dir"],
                "--m4ce-identity", prep["m4ce_identity_file"],
            ],
            REPO_ROOT,
            env=sess_env,
            timeout=120,
        )
        vj = json.loads(res["stdout"])
        if (
            vj.get("status") != "ok"
            or vj.get("session_exit") != 0
            or "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0" not in str(vj.get("final_stats", ""))
        ):
            raise AssertionError(f"p1475_verify_joint failed: {vj}")
        suites["p1475_verify_joint"] = {
            "passed": True,
            "passed_count": 1,
            "failed_count": 0,
            "ignored_count": 0,
            "seconds": res["seconds"],
            "final_stats": vj["final_stats"],
        }

    if want("p1475_m6_session_consumer"):
        print("[C3 lang] p1475_m6_session_consumer...", flush=True)
        res = run_cmd([prep["m6_consumer_tool"]], REPO_ROOT, env=sess_env, timeout=120)
        suites["p1475_m6_session_consumer"] = {
            "passed": True,
            "passed_count": 1,
            "failed_count": 0,
            "ignored_count": 0,
            "seconds": res["seconds"],
            "summary": res["stdout"].strip().splitlines()[-1] if res["stdout"].strip() else "",
        }

    # 5. PLAN-1476 In-process reverse dispatch & 1338 negative controls (6/6)
    if want("p1476_m6_inprocess_service"):
        print("[C3 lang] p1476_m6_inprocess_service...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "auto-lang-ace-host", "--test", "m6_inprocess_service",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=env,
            timeout=120,
        )
        suites["p1476_m6_inprocess_service"] = _cargo_suite_entry(res, 6, "p1476_m6_inprocess_service")

    # 6. PLAN-1477/1478/1470 Query services, CT authority, service diagnostics
    if want("p1477_m6_query_services"):
        print("[C3 lang] p1477_m6_query_services...", flush=True)
        qenv = dict(env)
        qenv["M5_SEMANTIC_MODULES_AAC_DIR"] = prep["query_aac_dir"]
        qenv["M5_SEMANTIC_MODULES_PLAIN_DIR"] = prep["query_plain_dir"]
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
                "--example", "m6-query-services",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=qenv,
            timeout=300,
        )
        suites["p1477_m6_query_services"] = _cargo_suite_entry(res, 13, "p1477_m6_query_services")

    if want("p1478_ace_source_cte"):
        print("[C3 lang] p1478_ace_source_cte...", flush=True)
        res = run_cmd(
            ["cargo", "test", "--offline", "--locked", "-p", "ace-source-cte", "--lib", "--tests"],
            REPO_ROOT,
            env=env,
            timeout=180,
        )
        suites["p1478_ace_source_cte"] = _cargo_suite_entry(res, 57, "p1478_ace_source_cte")

    if want("p1478_service_authority"):
        print("[C3 lang] p1478_service_authority...", flush=True)
        res = run_cmd(
            ["cargo", "test", "--offline", "--locked", "-p", "auto-host-runtime", "--lib", "service_authority"],
            REPO_ROOT,
            env=env,
            timeout=120,
        )
        suites["p1478_service_authority"] = _cargo_suite_entry(res, 6, "p1478_service_authority")

    if want("p1470_service_diagnostic"):
        print("[C3 lang] p1470_service_diagnostic...", flush=True)
        res = run_cmd(
            ["cargo", "test", "--offline", "--locked", "-p", "auto-host-runtime", "--lib", "service_diagnostic"],
            REPO_ROOT,
            env=env,
            timeout=120,
        )
        suites["p1470_service_diagnostic"] = _cargo_suite_entry(res, 4, "p1470_service_diagnostic")

    # 7. PLAN-1479/1480 Zero-CRT ARM64 async port, CancelScope & callback hardening
    if want("p1479_p1480_async_probe_static_scopes"):
        print("[C3 lang] p1479_p1480_async_probe_static_scopes...", flush=True)
        probe_out = lang_out / "p1479-p1480-async"
        if probe_out.exists():
            shutil.rmtree(probe_out)
        res = run_cmd(
            [
                prep["m6_async_probe"], "run",
                "--root", prep["async_static_dir"],
                "--out", probe_out,
                "--require-static", "--scope-cases",
            ],
            REPO_ROOT,
            env=env,
            timeout=180,
        )
        probe_report_path = probe_out / "probe-report.json"
        if not probe_report_path.is_file():
            raise AssertionError(f"m6-async-probe did not write {probe_report_path}")
        probe_data = json.loads(probe_report_path.read_text(encoding="utf8"))
        scope_cases = probe_data.get("scope_cases") or {}
        if not isinstance(scope_cases, dict) or len(scope_cases) < 8:
            raise AssertionError(f"m6-async-probe unexpected scope_cases: {scope_cases}")
        suites["p1479_p1480_async_probe_static_scopes"] = {
            "passed": True,
            "passed_count": 8,
            "failed_count": 0,
            "ignored_count": 0,
            "seconds": res["seconds"],
        }

    av_env = dict(env)
    av_env["AV_CALLBACK_FIXTURES"] = prep["callbacks_1405_dir"]

    if want("p1480_av_callbacks_and_linux_async"):
        print("[C3 lang] p1480_av_callbacks_and_linux_async...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-av", "--features", "test-toolchain",
                "--test", "plan1405_callbacks", "--test", "linux_async",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=av_env,
            timeout=180,
        )
        suites["p1480_av_callbacks_and_linux_async"] = _cargo_suite_entry(
            res, 9, "p1480_av_callbacks_and_linux_async"
        )

    if want("p1480_av_core_callback_bridge"):
        print("[C3 lang] p1480_av_core_callback_bridge...", flush=True)
        res = run_cmd(
            ["cargo", "test", "--offline", "--locked", "-p", "ace-av-core", "--lib", "callback_bridge"],
            REPO_ROOT,
            env=env,
            timeout=120,
        )
        suites["p1480_av_core_callback_bridge"] = _cargo_suite_entry(res, 10, "p1480_av_core_callback_bridge")

    if want("p1480_av_core_async_wait"):
        print("[C3 lang] p1480_av_core_async_wait...", flush=True)
        res = run_cmd(
            ["cargo", "test", "--offline", "--locked", "-p", "ace-av-core", "--lib", "async_wait_"],
            REPO_ROOT,
            env=env,
            timeout=120,
        )
        suites["p1480_av_core_async_wait"] = _cargo_suite_entry(res, 5, "p1480_av_core_async_wait")

    if want("p1480_a2r_callback_cancellation"):
        print("[C3 lang] p1480_a2r_callback_cancellation...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-a2x-rust", "--lib", "m6_callback_cancellation",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=env,
            timeout=180,
        )
        suites["p1480_a2r_callback_cancellation"] = _cargo_suite_entry(
            res, 2, "p1480_a2r_callback_cancellation"
        )

    # 8. ROS2 existing views (7/7)
    if want("ros2_p1007_foreign_views"):
        print("[C3 lang] ros2_p1007_foreign_views...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "ace-av", "--test", "p1007_foreign_views",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=av_env,
            timeout=120,
        )
        suites["ros2_p1007_foreign_views"] = _cargo_suite_entry(res, 7, "ros2_p1007_foreign_views")

    # 9. Default RACE isolation (scrubbed env -> zero AACE visibility)
    if want("default_race_m5_ace_impl"):
        print("[C3 lang] default_race_m5_ace_impl...", flush=True)
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked",
                "-p", "auto-lang-ace-host", "--test", "m5_ace_impl",
                "--", "--test-threads=1",
            ],
            REPO_ROOT,
            env=scrubbed_race_env(),
            timeout=120,
        )
        suites["default_race_m5_ace_impl"] = _cargo_suite_entry(res, 3, "default_race_m5_ace_impl")

    # 10. C1 & C2 self-test suites
    if want("c1_selftest"):
        print("[C3 lang] c1_selftest...", flush=True)
        res = run_cmd(
            ["python3", "-B", REPO_ROOT / "scripts/test_m6_c1_workload_cost.py"],
            REPO_ROOT,
            env=scrubbed_race_env(),
            timeout=60,
        )
        uc = parse_unittest_counts(res["stderr"] + "\n" + res["stdout"])
        if not uc["ok"] or uc["passed"] < 10:
            raise AssertionError(f"c1_selftest failed: {uc}")
        suites["c1_selftest"] = {
            "passed": True,
            "passed_count": uc["passed"],
            "failed_count": uc["failed"],
            "ignored_count": 0,
            "seconds": res["seconds"],
        }

    if want("c2_selftest"):
        print("[C3 lang] c2_selftest...", flush=True)
        res = run_cmd(
            ["python3", "-B", REPO_ROOT / "scripts/test_m6_c2_bootstrap_rehearsal.py"],
            REPO_ROOT,
            env=scrubbed_race_env(),
            timeout=60,
        )
        uc = parse_unittest_counts(res["stderr"] + "\n" + res["stdout"])
        if not uc["ok"] or uc["passed"] < 8:
            raise AssertionError(f"c2_selftest failed: {uc}")
        suites["c2_selftest"] = {
            "passed": True,
            "passed_count": uc["passed"],
            "failed_count": uc["failed"],
            "ignored_count": 0,
            "seconds": res["seconds"],
        }

    return suites


# ---------------------------------------------------------------------------
# Cross-Repo auto-ui@7628a783 Replays (Isolated Detached Worktree Group)
# ---------------------------------------------------------------------------


def run_ui_suites(
    autostack_root: Path,
    prep: dict[str, Any],
    work_root: Path,
    env: dict[str, str],
    only: set[str] | None = None,
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """Create temporary detached worktree group under `work_root/c3-ui-group`,
    run UI-294, UI-295, UI-296 + legacy M4 + default RACE isolation against unified
    `auto-lang@HEAD`, and ALWAYS remove every created git worktree in `finally:`.
    """
    group_dir = (work_root / "c3-ui-group").resolve()
    target_dir = (work_root / "c3-ui-target").resolve()
    harness_dir = (work_root / "c3-ui-harness").resolve()
    target_dir.mkdir(parents=True, exist_ok=True)
    harness_dir.mkdir(parents=True, exist_ok=True)

    # Repos to mount as detached worktrees inside group_dir
    wt_specs = [
        (autostack_root / "auto-ui", group_dir / "auto-ui", FROZEN_CROSS_REPOS["auto-ui"]["expected_sha"]),
        (REPO_ROOT, group_dir / "auto-lang", git_rev_parse(REPO_ROOT, "HEAD")),
        (autostack_root / "auto-down", group_dir / "auto-down", FROZEN_CROSS_REPOS["auto-down"]["expected_sha"]),
        (autostack_root / "auto-web", group_dir / "auto-web", FROZEN_CROSS_REPOS["auto-web"]["expected_sha"]),
        (autostack_root / "auto-parser", group_dir / "auto-parser", FROZEN_CROSS_REPOS["auto-parser"]["expected_sha"]),
    ]

    created: list[tuple[Path, Path]] = []
    suites: dict[str, Any] = {}

    def want(name: str) -> bool:
        return only is None or name in only

    try:
        if group_dir.exists():
            shutil.rmtree(group_dir)
        group_dir.mkdir(parents=True, exist_ok=True)

        print(f"[C3 ui] mounting isolated detached worktree group at {group_dir}...", flush=True)
        for src_repo, dst_wt, sha in wt_specs:
            run_cmd(
                ["git", "-C", src_repo, "worktree", "add", "--detach", dst_wt, sha],
                autostack_root,
                env=env,
                timeout=120,
            )
            created.append((src_repo, dst_wt))

        ui_dir = group_dir / "auto-ui"
        lang_wt_dir = group_dir / "auto-lang"
        ui_base_env = dict(env)
        ui_base_env["CARGO_TARGET_DIR"] = str(target_dir)

        # Build headless event harness (`libauto_ui_runtime.rlib`) needed by UI-296 & UI-291
        if any(want(n) for n in ("ui296_m6_component_session", "ui296_legacy_ui291")):
            print("[C3 ui] preparing headless event harness (libauto_ui_runtime.rlib)...", flush=True)
            run_cmd(
                ["bash", ui_dir / "scripts/m4_prepare_event_harness.sh", harness_dir],
                ui_dir,
                env=ui_base_env,
                timeout=120,
            )

        # ---- UI-294: auto-lsp ----
        if want("ui294_m6_lsp_session"):
            print("[C3 ui] ui294_m6_lsp_session...", flush=True)
            e = dict(ui_base_env)
            e["M6_AACE_UI"] = "1"
            e["M5PS_TOOL"] = prep["m5ps_tool"]
            e["M5PS_FRONTEND"] = prep["m5ps_ordinary_dir"]
            e["M5PS_IDENTITY"] = prep["m5ps_ordinary_identity"]
            e["M5PS_COMPONENT_FRONTEND"] = prep["m5ps_component_dir"]
            e["M5PS_COMPONENT_IDENTITY"] = prep["m5ps_component_identity"]
            e["M4PC_TOOL"] = prep["m4pc_tool"]
            e["M4PC_FRONTEND"] = prep["m4pc_ordinary_dir"]
            e["M4PC_IDENTITY"] = prep["m4pc_ordinary_identity"]
            e["M4PC_COMPONENT_FRONTEND"] = prep["m4pc_component_dir"]
            e["M4PC_COMPONENT_IDENTITY"] = prep["m4pc_component_identity"]
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-lsp", "--test", "m6_aace_lsp_session",
                ],
                ui_dir,
                env=e,
                timeout=360,
            )
            suites["ui294_m6_lsp_session"] = _cargo_suite_entry(res, 8, "ui294_m6_lsp_session")

        if want("ui294_legacy_m4pc_ordinary"):
            print("[C3 ui] ui294_legacy_m4pc_ordinary...", flush=True)
            e = dict(ui_base_env)
            e["M4_AACE_LSP"] = "1"
            e["M4PC_TOOL"] = prep["m4pc_tool"]
            e["M4PC_FRONTEND"] = prep["m4pc_ordinary_dir"]
            e["M4PC_IDENTITY"] = prep["m4pc_ordinary_identity"]
            e["M4PC_CONFIG"] = "rules-v1"
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-lsp", "--test", "m4_aace_diagnostics",
                ],
                ui_dir,
                env=e,
                timeout=300,
            )
            suites["ui294_legacy_m4pc_ordinary"] = _cargo_suite_entry(res, 10, "ui294_legacy_m4pc_ordinary")

        if want("ui294_legacy_m4pc_component"):
            print("[C3 ui] ui294_legacy_m4pc_component...", flush=True)
            e = dict(ui_base_env)
            e["M4_AACE_LSP"] = "1"
            e["M4PC_TOOL"] = prep["m4pc_tool"]
            e["M4PC_FRONTEND"] = prep["m4pc_component_dir"]
            e["M4PC_IDENTITY"] = prep["m4pc_component_identity"]
            e["M4PC_CONFIG"] = "rules-age-component-v1"
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-lsp", "--test", "m5_aace_component_diagnostics",
                ],
                ui_dir,
                env=e,
                timeout=300,
            )
            suites["ui294_legacy_m4pc_component"] = _cargo_suite_entry(res, 7, "ui294_legacy_m4pc_component")

        if want("ui294_default_race"):
            print("[C3 ui] ui294_default_race...", flush=True)
            e = scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir)})
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-lsp", "--test", "integration_test", "--test", "lsp_protocol_test",
                ],
                ui_dir,
                env=e,
                timeout=180,
            )
            suites["ui294_default_race"] = _cargo_suite_entry(res, 8, "ui294_default_race")

        # ---- UI-295: age-ace-session ----
        if want("ui295_m6_age_session"):
            print("[C3 ui] ui295_m6_age_session...", flush=True)
            e = dict(ui_base_env)
            e["M6_AACE_UI"] = "1"
            e["M5PS_TOOL"] = prep["m5ps_tool"]
            e["M5PS_COMPONENT_FRONTEND"] = prep["m5ps_component_dir"]
            e["M5PS_PACKAGE_FRONTEND"] = prep["m5ps_package_dir"]
            e["M4CE_TOOL"] = prep["m4ce_tool"]
            e["M4CE_GEN1_DIR"] = prep["gen1_release_dir"]
            e["M4CE_IDENTITY"] = prep["m4ce_identity_file"]
            e["LANG_TREE"] = str(lang_wt_dir)
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "age-ace-session", "--test", "m6_aace_age_session",
                ],
                ui_dir,
                env=e,
                timeout=360,
            )
            suites["ui295_m6_age_session"] = _cargo_suite_entry(res, 8, "ui295_m6_age_session")

        if want("ui295_legacy_m4ce"):
            print("[C3 ui] ui295_legacy_m4ce (9/9 + strict PLAN-1482 hardening delta check)...", flush=True)
            e = dict(ui_base_env)
            e["AUTO_UI_M4_AACE"] = "1"
            e["M4CE_TOOL"] = prep["m4ce_tool"]
            e["M4CE_GEN1_DIR"] = prep["gen1_release_dir"]
            e["M4CE_IDENTITY"] = prep["m4ce_identity_file"]
            e["M4CE_AGE_SAMPLE"] = str(
                lang_wt_dir / "tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at"
            )
            res_9 = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                    "--", "--skip", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
                ],
                ui_dir,
                env=e,
                timeout=300,
            )
            entry_9 = _cargo_suite_entry(res_9, 9, "ui295_legacy_m4ce (9/9)")
            res_v01 = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                    "--", "--exact", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
                ],
                ui_dir,
                env=e,
                timeout=120,
                allow_error=True,
            )
            delta = verify_ui290_plan1482_hardening_delta(res_v01)
            entry_9["seconds"] = round(entry_9["seconds"] + res_v01["seconds"], 3)
            if not delta["delta_observed"]:
                entry_9["passed_count"] += 1
            else:
                entry_9["total_count"] = 10
                entry_9["strictly_hardened_legacy_assertion_delta"] = delta
            suites["ui295_legacy_m4ce"] = entry_9

        if want("ui295_default_race"):
            print("[C3 ui] ui295_default_race...", flush=True)
            e = scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir)})
            res = run_cmd(
                ["cargo", "test", "--offline", "--locked", "-j", "4", "-p", "age-ace-session"],
                ui_dir,
                env=e,
                timeout=180,
            )
            suites["ui295_default_race"] = _cargo_suite_entry(res, 79, "ui295_default_race")

        # ---- UI-296: auto-ui-tools & auto-ui-compiler ----
        if want("ui296_m6_component_session"):
            print("[C3 ui] ui296_m6_component_session...", flush=True)
            e = dict(ui_base_env)
            e["M6_AACE_UI"] = "1"
            e["M5PS_TOOL"] = prep["m5ps_tool"]
            e["M5PS_COMPONENT_FRONTEND"] = prep["m5ps_component_dir"]
            e["M4CE_TOOL"] = prep["m4ce_tool"]
            e["M4CE_GEN1"] = prep["gen1_release_dir"]
            e["M4CE_IDENTITY"] = prep["m4ce_identity_file"]
            e["M4_EVENTS_HARNESS"] = str(harness_dir)
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-ui-tools", "--features", "linux-x11",
                    "--test", "m6_aace_component_session",
                ],
                ui_dir,
                env=e,
                timeout=420,
            )
            suites["ui296_m6_component_session"] = _cargo_suite_entry(res, 8, "ui296_m6_component_session")

        if want("ui296_legacy_ui291"):
            print("[C3 ui] ui296_legacy_ui291...", flush=True)
            e = dict(ui_base_env)
            e["M4_AACE_EVENTS"] = "1"
            e["M4CE_TOOL"] = prep["m4ce_tool"]
            e["M4CE_GEN1"] = prep["gen1_release_dir"]
            e["M4CE_IDENTITY"] = prep["m4ce_identity_file"]
            e["M4_EVENTS_HARNESS"] = str(harness_dir)
            res = run_cmd(
                [
                    "cargo", "test", "--offline", "--locked", "-j", "4",
                    "-p", "auto-ui-tools", "--features", "linux-x11",
                    "--test", "m4_aace_component_event_arguments",
                ],
                ui_dir,
                env=e,
                timeout=300,
            )
            suites["ui296_legacy_ui291"] = _cargo_suite_entry(res, 10, "ui296_legacy_ui291")

        if want("ui296_default_race"):
            print("[C3 ui] ui296_default_race...", flush=True)
            e = scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir)})
            res = run_cmd(
                ["cargo", "test", "--offline", "--locked", "-j", "4", "-p", "auto-ui-compiler", "--lib"],
                ui_dir,
                env=e,
                timeout=180,
            )
            suites["ui296_default_race"] = _cargo_suite_entry(res, 1231, "ui296_default_race")

    finally:
        # ALWAYS remove every detached worktree cleanly!
        print("[C3 ui] cleaning up detached worktree group...", flush=True)
        for src_repo, dst_wt in reversed(created):
            try:
                subprocess.run(
                    ["git", "-C", str(src_repo), "worktree", "remove", "--force", str(dst_wt)],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    timeout=60,
                )
            except Exception:
                pass
            if dst_wt.exists():
                shutil.rmtree(dst_wt, ignore_errors=True)
            try:
                subprocess.run(
                    ["git", "-C", str(src_repo), "worktree", "prune"],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    timeout=60,
                )
            except Exception:
                pass
        if group_dir.exists():
            shutil.rmtree(group_dir, ignore_errors=True)

    # Audit that zero leftover worktrees remain registered in any repo
    leftover: list[dict[str, Any]] = []
    group_str = str(group_dir)
    for src_repo, _, _ in wt_specs:
        for wt_p in git_worktree_paths(src_repo):
            if group_str in wt_p:
                leftover.append({"repo": str(src_repo), "worktree": wt_p})

    return suites, leftover


# ---------------------------------------------------------------------------
# Entrypoint
# ---------------------------------------------------------------------------


def cmd_run(out_dir: Path, work_root: Path, *, skip_ui: bool = False, only: set[str] | None = None) -> None:
    require_spark_host()
    t0 = monotonic()
    out_dir = out_dir.resolve()
    work_root = work_root.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    work_root.mkdir(parents=True, exist_ok=True)

    env = base_env()
    autostack_root = find_autostack_root()

    print(f"[PLAN-1495 C3] starting unified Spark ARM64 joint verification out={out_dir}", flush=True)
    baseline = collect_baseline(autostack_root)
    prep = prepare_unified_artifacts(work_root / "c3-prep", env)
    lang_suites = run_lang_suites(prep, out_dir, env, only=only)

    ui_suites: dict[str, Any] = {}
    leftover_worktrees: list[dict[str, Any]] = []
    if not skip_ui:
        ui_suites, leftover_worktrees = run_ui_suites(autostack_root, prep, work_root, env, only=only)

    lingering = check_lingering_processes([str(work_root), str(out_dir)])

    all_ran = {**lang_suites, **ui_suites}
    all_ok = (
        baseline["aace_module_dependencies_check"]["passed"] is True
        and all(v.get("passed") is True and v.get("failed_count", 1) == 0 for v in all_ran.values())
        and len(lingering) == 0
        and len(leftover_worktrees) == 0
    )

    report: dict[str, Any] = {
        "schema": REPORT_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": TARGET,
        "all_passed": all_ok,
        "partial_mode": bool(skip_ui or only is not None),
        "total_seconds": round(monotonic() - t0, 3),
        "baseline": baseline,
        "preparation": prep,
        "lang_suites": lang_suites,
        "ui_suites": ui_suites,
        "default_race_isolation": {
            "zero_aace_invocations": bool(
                (lang_suites.get("default_race_m5_ace_impl", {}).get("passed") if "default_race_m5_ace_impl" in lang_suites else True)
                and (ui_suites.get("ui294_default_race", {}).get("passed") if "ui294_default_race" in ui_suites else True)
                and (ui_suites.get("ui295_default_race", {}).get("passed") if "ui295_default_race" in ui_suites else True)
                and (ui_suites.get("ui296_default_race", {}).get("passed") if "ui296_default_race" in ui_suites else True)
            ),
            "verified_targets": [
                k for k in (
                    "default_race_m5_ace_impl",
                    "ui294_default_race",
                    "ui295_default_race",
                    "ui296_default_race",
                )
                if k in all_ran
            ],
        },
        "lingering_processes": lingering,
        "leftover_worktrees": leftover_worktrees,
    }

    report_path = out_dir / "c3-joint-report.json"
    write_json(report_path, report)

    if only is None:
        val_errors = validate_joint_report(report, require_ui=not skip_ui)
        if val_errors:
            raise AssertionError(f"C3 report validation failed:\n  " + "\n  ".join(val_errors))

    summary = {
        "schema": REPORT_SCHEMA,
        "all_passed": report["all_passed"],
        "report": str(report_path),
        "total_seconds": report["total_seconds"],
        "lang_suites_passed": len([v for v in lang_suites.values() if v.get("passed")]),
        "lang_tests_total": sum(int(v.get("passed_count", 0)) for v in lang_suites.values()),
        "ui_suites_passed": len([v for v in ui_suites.values() if v.get("passed")]),
        "ui_tests_total": sum(int(v.get("passed_count", 0)) for v in ui_suites.values()),
        "lingering_processes": len(lingering),
        "leftover_worktrees": len(leftover_worktrees),
    }
    print(json.dumps(summary, indent=2))
    if not report["all_passed"]:
        sys.exit(1)


def main() -> None:
    parser = argparse.ArgumentParser(description="PLAN-1495 M6 C3 Spark joint freeze verification driver")
    parser.add_argument("--run", action="store_true", required=True, help="Execute full joint replay")
    parser.add_argument("--out", required=True, help="Output directory for c3-joint-report.json")
    parser.add_argument(
        "--work-root",
        default=None,
        help="Optional working/cache root outside repo (defaults to <out>/../c3-work)",
    )
    parser.add_argument("--skip-ui", action="store_true", help="Skip cross-repo auto-ui@7628a783 suites (debug only)")
    parser.add_argument(
        "--only",
        default=None,
        help="Comma-separated suite names to run (debug only; omit for full verification)",
    )
    args = parser.parse_args()

    out_path = Path(args.out).resolve()
    work_root = Path(args.work_root).resolve() if args.work_root else (out_path.parent / "c3-work")
    only = {s.strip() for s in args.only.split(",") if s.strip()} if args.only else None
    cmd_run(out_path, work_root, skip_ui=args.skip_ui, only=only)


if __name__ == "__main__":
    main()
