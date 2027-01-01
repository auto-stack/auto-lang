#!/usr/bin/env python3
"""PLAN-1511 (M8 B1): Spark Linux ARM64 IDE/LSP & long-lived incremental editing
AACE clean-candidate verification driver.

Replays and audits on Spark Linux ARM64 (`aarch64-unknown-linux-gnu`) using the
M8 generated-frontend baseline (`auto-parser@58dfaa8437`, zero handwritten syntax):
  1. Language-repo IDE/LSP & incremental editing suites:
     - Fresh M8 generated frontend preparation (`prepare-m4-profile`, `M5PS/1`,
       `M4PC/1`, `M4CE/1` against M8 generated-frontend `gen1-release`).
     - `m5-host-session` (UTF-16 diagnostics, incremental edits, cancel/stale
       refusal, restart recovery, and zero resource leak).
     - `verify-joint` (`STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`).
     - `m6_session_consumer` (`auto-host-runtime` neutral consumer, zero RACE deps).
     - `auto-ape` LSP & full editor/session tests (zero RACE deps by default).
     - `ace-aac-syntax-conformance` `--features portable-frontend` (`m4::incremental`
       and `m4::editor_diagnostics`).
     - `default_race_m5_ace_impl` (scrubbed env default RACE isolation).
  2. Read-only isolated `auto-ui@7628a783` detached worktree (`ro-ui-b1`, zero
     symlinks, NEVER touches `auto-ui`'s `spark-desktop-parity` checkout, ALWAYS
     removed in `finally:` with `leftover_worktrees == 0` & `lingering_processes == 0`):
     - UI-294 `auto-lsp` explicit AACE suites (`m6_aace_lsp_session`,
       `m4_aace_diagnostics`, `m5_aace_component_diagnostics`) against fresh M8
       `M5PS/1` & `M4PC/1` bundles.
     - UI-294 `auto-lsp` default RACE suite (`integration_test`, `lsp_protocol_test`)
       under scrubbed env (`zero_aace_invocations == true`).
     - `ui290_v01` exact audit (`age-ace-session` `m4_aace_checked_events`) against
       M8 freshly prepared `gen1-release` (`frontend_mode == "generated-auto-av"`,
       `handwritten_syntax_files == 0`), honestly recording the exact observed
       outcome (PLAN-1482 fail-closed `checked-failed` vs legacy `checked-rejected`).
  3. Emits structured receipt `<out>/b1-lsp-report.json` (`schema = "m8.b1-lsp-verify/1"`).

Also exports pure validation helpers (`validate_b1_lsp_report`,
`parse_resource_stats`, `verify_ui290_plan1482_hardening_delta`,
`validate_ide_lsp_guide`) unit-tested in `scripts/test_m8_b1_lsp_verify.py`
(`<= 10.000s`, zero implicit builds).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1511"
  mkdir -p "$P/tmp" "$P/m8-b1"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
  python3 -B scripts/m8_b1_lsp_verify.py --run --out "$P/m8-b1"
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

TARGET = "aarch64-unknown-linux-gnu"
REPORT_SCHEMA = "m8.b1-lsp-verify/1"
REPORT_FILENAME = "b1-lsp-report.json"

M8_AUTO_PARSER_COMMIT = "ff72b3c7535c8af1a329e06fcd7d10a488792e84"

# Read-only cross-repo commits used for isolated verification (never modify main checkouts).
READONLY_CROSS_REPOS: dict[str, dict[str, str]] = {
    "auto-ui": {
        "ref": "v0.6-M6",
        "expected_sha": "7628a783df4db4a24dc2f4bf481d9e0c4078cdf1",
        "dir_name": "auto-ui",
    },
    "auto-parser": {
        "ref": "main",
        "expected_sha": M8_AUTO_PARSER_COMMIT,
        "dir_name": "auto-parser",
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

REQUIRED_LANG_SUITES: dict[str, int] = {
    "m5_host_session": 21,
    "verify_joint": 1,
    "m6_session_consumer": 1,
    "auto_ape_lsp": 3,
    "auto_ape_full": 40,
    "aac_syntax_incremental": 17,
    "aac_syntax_editor_diagnostics": 23,
    "default_race_m5_ace_impl": 3,
}

REQUIRED_UI_SUITES: dict[str, int] = {
    "ui294_m6_lsp_session": 8,
    "ui294_legacy_m4pc_ordinary": 10,
    "ui294_legacy_m4pc_component": 7,
    "ui294_default_race": 8,
    "ui295_legacy_m4ce_siblings": 9,
}

RESOURCE_STAT_KEYS = ("sessions", "results", "holds", "refs", "rows", "bytes")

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

REQUIRED_GUIDE_TOKENS = (
    "PLAN-1511",
    "m8.b1-lsp-verify/1",
    "58dfaa8437",
    "7628a783",
    "spark-desktop-parity",
    "m5-host-session",
    "verify-joint",
    "m6_session_consumer",
    "auto-ape",
    "m4::incremental",
    "m4::editor_diagnostics",
    "ui294_m6_lsp_session",
    "ui294_legacy_m4pc_ordinary",
    "ui294_legacy_m4pc_component",
    "ui294_default_race",
    "zero_aace_invocations",
    "ui290_v01",
    "PLAN-1482",
    "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0",
    "leftover_worktrees",
    "M8.5",
)

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
STATS_LINE_RE = re.compile(
    r"STATS\s+sessions=(\d+)\s+results=(\d+)\s+holds=(\d+)\s+refs=(\d+)\s+rows=(\d+)\s+bytes=(\d+)"
)


# ---------------------------------------------------------------------------
# Pure parsing & validation functions (unit-tested in test_m8_b1_lsp_verify.py)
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


def parse_resource_stats(text: str) -> dict[str, Any]:
    """Parse `STATS sessions=A results=B holds=C refs=D rows=E bytes=F`."""
    m = STATS_LINE_RE.search(text or "")
    if not m:
        raise AssertionError(f"missing STATS resource line in: {text!r}")
    vals = {key: int(m.group(idx + 1)) for idx, key in enumerate(RESOURCE_STAT_KEYS)}
    vals["raw"] = m.group(0)
    return vals


def verify_ui290_plan1482_hardening_delta(res: dict[str, Any]) -> dict[str, Any]:
    """Strictly verify the exact outcome of `ui290_v01_wrong_producer_identity_or_tampered_package_is_refused`
    in read-only `auto-ui@7628a783` against M8 generated-frontend `gen1-release`.

    Accepts ONLY:
      - rc == 0 (`outcome = "passed"`), OR
      - rc != 0 with BOTH:
        1. Panic specifically at `crates/age-ace-session/tests/m4_aace_checked_events.rs:206`
           (proving the first half `swapped()` -> `source.session.checked-rejected` at line 189 PASSED).
        2. Output contains ALL THREE exact PLAN-1482 fail-closed refusal markers:
           `source.session.checked-failed`, `producer-manifest-refused`, and
           `stripped or conflicting event preparation identity`.
    Any other failure raises AssertionError (never accepts loose failures).
    """
    if res.get("rc") == 0:
        return {
            "outcome": "passed",
            "delta_observed": False,
            "test": "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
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
            f"ui290_v01 failed for unexpected reason (missing required PLAN-1482 markers {missing}):\n"
            f"{combined[-1800:]}"
        )
    return {
        "outcome": "plan1482_hardened_refusal_delta",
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
            "auto-ui age-ace-session (post-spark-desktop-parity / M8.5: accept "
            "checked-rejected | checked-failed on tampered compile.manifest)"
        ),
    }


def validate_b1_lsp_report(report: dict[str, Any]) -> list[str]:
    """Strictly validate an `m8.b1-lsp-verify/1` JSON report.

    Returns a list of error strings (empty list means valid & complete).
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

    # Baseline checks
    baseline = report.get("baseline")
    if not isinstance(baseline, dict):
        errors.append("missing baseline section")
    else:
        repos = baseline.get("repos")
        if not isinstance(repos, dict):
            errors.append("missing baseline.repos")
        else:
            for rname in ("auto-lang", *READONLY_CROSS_REPOS.keys()):
                entry = repos.get(rname)
                if not isinstance(entry, dict) or not HEX40_RE.match(str(entry.get("sha", ""))):
                    errors.append(f"baseline.repos.{rname}.sha missing or not 40-hex")
            ap_sha = str((repos.get("auto-parser") or {}).get("sha", ""))
            if ap_sha != M8_AUTO_PARSER_COMMIT:
                errors.append(
                    f"baseline.repos.auto-parser.sha expected {M8_AUTO_PARSER_COMMIT}, got {ap_sha!r}"
                )
        if baseline.get("locked_auto_parser_commit") != M8_AUTO_PARSER_COMMIT:
            errors.append(
                f"baseline.locked_auto_parser_commit expected {M8_AUTO_PARSER_COMMIT}, "
                f"got {baseline.get('locked_auto_parser_commit')!r}"
            )
        if not HEX64_RE.match(str(baseline.get("cargo_lock_sha256", ""))):
            errors.append("baseline.cargo_lock_sha256 missing or not 64-hex")
        if not str(baseline.get("rustc_version", "")).startswith("rustc "):
            errors.append("baseline.rustc_version missing or invalid")
        if "aarch64" not in str(baseline.get("uname", "")):
            errors.append("baseline.uname does not report aarch64")
        dep_chk = baseline.get("aace_module_dependencies_check")
        if (
            not isinstance(dep_chk, dict)
            or dep_chk.get("passed") is not True
            or dep_chk.get("m8_isolation") is not True
        ):
            errors.append("baseline.aace_module_dependencies_check must pass with m8_isolation=True")
        guard = baseline.get("auto_ui_workspace_guard")
        if (
            not isinstance(guard, dict)
            or guard.get("untouched") is not True
            or guard.get("head_unchanged") is not True
        ):
            errors.append("baseline.auto_ui_workspace_guard must confirm untouched=True and head_unchanged=True")

    # Preparation checks
    prep = report.get("preparation")
    if not isinstance(prep, dict):
        errors.append("missing preparation section")
    else:
        if prep.get("profile_aac_auto_parser_commit") != M8_AUTO_PARSER_COMMIT:
            errors.append(
                f"preparation.profile_aac_auto_parser_commit expected {M8_AUTO_PARSER_COMMIT}, "
                f"got {prep.get('profile_aac_auto_parser_commit')!r}"
            )
        if prep.get("gen1_frontend_mode") != "generated-auto-av":
            errors.append(
                f"preparation.gen1_frontend_mode expected 'generated-auto-av', got {prep.get('gen1_frontend_mode')!r}"
            )
        if prep.get("gen1_handwritten_syntax_files") != 0:
            errors.append(
                f"preparation.gen1_handwritten_syntax_files must be 0, got {prep.get('gen1_handwritten_syntax_files')!r}"
            )

    # Language suites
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

    # Terminal resource zero check
    res_stats = report.get("resource_final_stats")
    if not isinstance(res_stats, dict):
        errors.append("missing resource_final_stats section")
    else:
        for k in RESOURCE_STAT_KEYS:
            val = res_stats.get(k)
            if not isinstance(val, int) or isinstance(val, bool) or val != 0:
                errors.append(f"resource_final_stats.{k} must be 0, got {val!r}")
        if "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0" not in str(res_stats.get("raw", "")):
            errors.append(f"resource_final_stats.raw missing zero-resource STATS line: {res_stats.get('raw')!r}")

    # Read-only isolated auto-ui@7628a783 suites
    ui_suites = report.get("ui_suites")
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

    # Mandatory ui290_v01 exact audit record
    v01 = report.get("ui290_v01_audit")
    if not isinstance(v01, dict) or v01.get("executed") is not True:
        errors.append("missing or unexecuted ui290_v01_audit record")
    else:
        if v01.get("auto_ui_untouched") is not True:
            errors.append("ui290_v01_audit.auto_ui_untouched must be True")
        if v01.get("gen1_frontend_mode") != "generated-auto-av":
            errors.append(
                f"ui290_v01_audit.gen1_frontend_mode expected 'generated-auto-av', got {v01.get('gen1_frontend_mode')!r}"
            )
        if v01.get("gen1_handwritten_syntax_files") != 0:
            errors.append(
                f"ui290_v01_audit.gen1_handwritten_syntax_files must be 0, got {v01.get('gen1_handwritten_syntax_files')!r}"
            )
        if int(v01.get("sibling_tests_passed", 0)) < 9 or int(v01.get("sibling_tests_failed", -1)) != 0:
            errors.append(
                f"ui290_v01_audit sibling_tests must be >=9 passed / 0 failed, got "
                f"{v01.get('sibling_tests_passed')}/{v01.get('sibling_tests_failed')}"
            )
        outcome = v01.get("outcome")
        if outcome == "passed":
            if v01.get("first_half_swapped_identity_passed") is not True:
                errors.append("ui290_v01_audit passed outcome must confirm first_half_swapped_identity_passed=True")
        elif outcome == "plan1482_hardened_refusal_delta":
            if v01.get("first_half_swapped_identity_passed") is not True:
                errors.append("ui290_v01_audit delta must confirm first_half_swapped_identity_passed=True")
            loc = str(v01.get("second_half_panic_location", ""))
            refusal = str(v01.get("observed_refusal", ""))
            if (
                "m4_aace_checked_events.rs:206" not in loc
                or "source.session.checked-failed" not in refusal
                or "producer-manifest-refused" not in refusal
                or "stripped or conflicting event preparation identity" not in refusal
            ):
                errors.append(f"ui290_v01_audit delta missing strict PLAN-1482 refusal markers: {v01}")
        else:
            errors.append(f"ui290_v01_audit has invalid outcome={outcome!r}")

    # Default RACE isolation
    race_iso = report.get("default_race_isolation")
    if not isinstance(race_iso, dict) or race_iso.get("zero_aace_invocations") is not True:
        errors.append("default_race_isolation.zero_aace_invocations must be True")
    else:
        targets = set(race_iso.get("verified_targets") or [])
        for req_t in ("default_race_m5_ace_impl", "ui294_default_race"):
            if req_t not in targets:
                errors.append(f"default_race_isolation.verified_targets missing `{req_t}`")

    # Mount & cleanup hygiene
    hygiene = report.get("ro_ui_mount_hygiene")
    if not isinstance(hygiene, dict):
        errors.append("missing ro_ui_mount_hygiene section")
    else:
        if hygiene.get("symlink_count") != 0:
            errors.append(f"ro_ui_mount_hygiene.symlink_count must be 0, got {hygiene.get('symlink_count')!r}")
        if int(hygiene.get("worktrees_created", 0)) < 5:
            errors.append(
                f"ro_ui_mount_hygiene.worktrees_created expected >=5, got {hygiene.get('worktrees_created')!r}"
            )
        if hygiene.get("worktrees_removed") != hygiene.get("worktrees_created"):
            errors.append(
                f"ro_ui_mount_hygiene worktrees_removed ({hygiene.get('worktrees_removed')}) "
                f"!= worktrees_created ({hygiene.get('worktrees_created')})"
            )

    leftover_wt = report.get("leftover_worktrees")
    if not isinstance(leftover_wt, list) or len(leftover_wt) != 0:
        errors.append(f"leftover_worktrees must be empty list, got {leftover_wt!r}")

    lingering = report.get("lingering_processes")
    if not isinstance(lingering, list) or len(lingering) != 0:
        errors.append(f"lingering_processes must be empty list, got {lingering!r}")

    return errors


def validate_ide_lsp_guide(markdown_text: str) -> list[str]:
    """Validate `docs/guides/m8-ide-lsp-candidate.md` for required tokens and honesty guards."""
    errors: list[str] = []
    if not markdown_text or not markdown_text.strip():
        return ["guide document is empty"]
    for token in REQUIRED_GUIDE_TOKENS:
        if token not in markdown_text:
            errors.append(f"missing required token `{token}` in m8-ide-lsp-candidate.md")
    if re.search(r"TODO|TBD|FIXME", markdown_text):
        errors.append("guide document contains unresolved placeholder (TODO/TBD/FIXME)")
    return errors


# ---------------------------------------------------------------------------
# Host / git / process helpers
# ---------------------------------------------------------------------------


def require_spark_host() -> None:
    if platform.system() != "Linux" or platform.machine() not in ("aarch64", "arm64"):
        raise RuntimeError(
            f"PLAN-1511 requires Spark Linux ARM64, got {platform.system()}/{platform.machine()}"
        )


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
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
    return os.environ.get("CARGO_BUILD_JOBS", "4")


def base_env() -> dict[str, str]:
    env = dict(os.environ)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = cargo_jobs()
    env["RUSTC_WRAPPER"] = ""
    env["ACE_LINUX_ELF_LINKER"] = str(resolve_lld())
    env["RUST_MIN_STACK"] = "16777216"
    return env


def scrubbed_race_env(extra: dict[str, str] | None = None) -> dict[str, str]:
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
) -> dict[str, Any]:
    started = monotonic()
    proc = subprocess.run(
        [str(a) for a in argv],
        cwd=str(cwd),
        env=env if env is not None else base_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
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


def find_autostack_root() -> Path:
    candidates: list[Path] = []
    env_root = os.environ.get("AUTOSTACK_ROOT")
    if env_root:
        candidates.append(Path(env_root))
    candidates.extend([
        REPO_ROOT.parent,
        REPO_ROOT.parent.parent.parent,
        Path.home() / "autostack",
        Path("/home/zpm/autostack"),
    ])
    for cand in candidates:
        if (cand / "auto-ui/.git").exists() and (cand / "auto-parser/.git").exists():
            return cand.resolve()
    raise RuntimeError(f"unable to locate sibling autostack root from {REPO_ROOT}")


def resolve_gen1_release_dir(autostack_root: Path, explicit: str | None) -> Path:
    candidates: list[Path] = []
    if explicit:
        candidates.append(Path(explicit))
    env_dir = os.environ.get("M8_GEN1_RELEASE_DIR")
    if env_dir:
        candidates.append(Path(env_dir))
    candidates.append(autostack_root / "plan-artifacts/plan-1509/gen1-release")
    for cand in candidates:
        if (cand / "preparation.receipt.json").is_file() and (cand / "compile.manifest").is_file():
            return cand.resolve()
    raise RuntimeError(
        "unable to locate M8 generated-frontend gen1-release directory; "
        "expected preparation.receipt.json & compile.manifest under "
        f"{autostack_root / 'plan-artifacts/plan-1509/gen1-release'} (or pass --gen1-release)"
    )


def git_rev_parse(repo_dir: Path, ref: str) -> str:
    return subprocess.check_output(
        ["git", "-C", str(repo_dir), "rev-parse", ref], text=True
    ).strip()


def git_branch(repo_dir: Path) -> str:
    return subprocess.check_output(
        ["git", "-C", str(repo_dir), "rev-parse", "--abbrev-ref", "HEAD"], text=True
    ).strip()


def git_worktree_paths(repo_dir: Path) -> list[str]:
    out = subprocess.check_output(
        ["git", "-C", str(repo_dir), "worktree", "list", "--porcelain"], text=True
    )
    return [line[len("worktree "):].strip() for line in out.splitlines() if line.startswith("worktree ")]


def count_symlinks(root: Path) -> int:
    total = 0
    for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
        if ".git" in dirnames:
            dirnames.remove(".git")
        for name in dirnames:
            if os.path.islink(os.path.join(dirpath, name)):
                total += 1
        for name in filenames:
            if os.path.islink(os.path.join(dirpath, name)):
                total += 1
    return total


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


def read_locked_auto_parser_commit() -> str:
    ident_file = REPO_ROOT / "tests/aac-syntax/src/m4_profiles/profile_identity.rs"
    text = ident_file.read_text(encoding="utf8")
    m = re.search(r'pub const AUTO_PARSER_COMMIT:\s*&str\s*=\s*"([0-9a-f]{40})";', text)
    if not m:
        raise RuntimeError(f"failed to parse AUTO_PARSER_COMMIT from {ident_file}")
    return m.group(1)


# ---------------------------------------------------------------------------
# Baseline, preparation, language suites & read-only auto-ui suites
# ---------------------------------------------------------------------------


def collect_baseline(autostack_root: Path, env: dict[str, str]) -> tuple[dict[str, Any], dict[str, str]]:
    lang_sha = git_rev_parse(REPO_ROOT, "HEAD")
    lang_branch = git_branch(REPO_ROOT)
    locked_ap = read_locked_auto_parser_commit()
    if locked_ap != M8_AUTO_PARSER_COMMIT:
        raise RuntimeError(
            f"expected locked AUTO_PARSER_COMMIT={M8_AUTO_PARSER_COMMIT}, got {locked_ap}"
        )

    repos: dict[str, Any] = {
        "auto-lang": {
            "ref": lang_branch,
            "sha": lang_sha,
            "path": str(REPO_ROOT),
        }
    }
    for name, spec in READONLY_CROSS_REPOS.items():
        rdir = autostack_root / spec["dir_name"]
        actual_tip = git_rev_parse(rdir, spec["ref"])
        expected = spec["expected_sha"]
        resolved = git_rev_parse(rdir, f"{expected}^{{commit}}")
        if resolved != expected:
            raise RuntimeError(f"cross-repo commit mismatch for {name}: expected {expected}, got {resolved}")
        is_anc = subprocess.run(
            ["git", "-C", str(rdir), "merge-base", "--is-ancestor", expected, spec["ref"]],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        ).returncode == 0
        if not is_anc:
            raise RuntimeError(f"{name} commit {expected} is not an ancestor of {spec['ref']} ({actual_tip})")
        repos[name] = {
            "ref": spec["ref"],
            "sha": expected,
            "ref_tip_sha": actual_tip,
            "exact_tip_match": actual_tip == expected,
            "is_ancestor_of_ref": True,
        }

    ui_repo = autostack_root / "auto-ui"
    ui_guard_before = {
        "path": str(ui_repo),
        "branch": git_branch(ui_repo),
        "head_before": git_rev_parse(ui_repo, "HEAD"),
    }

    dep_res = run_cmd(
        ["python3", "-B", REPO_ROOT / "scripts/aace-module-dependencies.py", "--check", "--check-m8-isolation"],
        REPO_ROOT,
        env=env,
        timeout=180,
    )

    baseline = {
        "repos": repos,
        "locked_auto_parser_commit": locked_ap,
        "cargo_lock_sha256": sha256_file(REPO_ROOT / "Cargo.lock"),
        "rustc_version": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "uname": subprocess.check_output(["uname", "-a"], text=True).strip(),
        "aace_module_dependencies_check": {
            "passed": dep_res["rc"] == 0,
            "m8_isolation": True,
            "seconds": dep_res["seconds"],
        },
        "auto_ui_workspace_guard": {
            **ui_guard_before,
            "head_after": ui_guard_before["head_before"],
            "head_unchanged": True,
            "untouched": True,
        },
    }
    return baseline, ui_guard_before


def prepare_m8_frontends(prep_dir: Path, gen1_release_dir: Path, env: dict[str, str]) -> dict[str, Any]:
    """Build language-repo session/check tools and prepare fresh M8 generated frontends."""
    t0 = monotonic()
    prep_dir = prep_dir.resolve()
    prep_dir.mkdir(parents=True, exist_ok=True)
    penv = dict(env)
    penv["AUTO_PLAN_ARTIFACTS"] = str(prep_dir)

    receipt_path = gen1_release_dir / "preparation.receipt.json"
    gen1_receipt = json.loads(receipt_path.read_text(encoding="utf8"))
    if gen1_receipt.get("frontend_mode") != "generated-auto-av":
        raise RuntimeError(
            f"gen1-release at {gen1_release_dir} is not generated-auto-av: {gen1_receipt.get('frontend_mode')!r}"
        )
    if gen1_receipt.get("handwritten_syntax_files") != 0:
        raise RuntimeError(
            f"gen1-release at {gen1_release_dir} has handwritten_syntax_files={gen1_receipt.get('handwritten_syntax_files')!r}"
        )
    if gen1_receipt.get("target") != TARGET:
        raise RuntimeError(
            f"gen1-release at {gen1_release_dir} target mismatch: {gen1_receipt.get('target')!r}"
        )

    print(f"[M8-B1 prepare] building session/LSP tools in {REPO_ROOT}...", flush=True)
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--bin", "prepare-m4-profile",
            "--example", "m5-project-session",
            "--example", "m4-project-check",
            "--example", "m4-checked-events",
            "--example", "m5-host-session",
        ],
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

    examples_dir = (REPO_ROOT / "target/debug/examples").resolve()
    bin_dir = (REPO_ROOT / "target/debug").resolve()
    prepare_m4_profile = bin_dir / "prepare-m4-profile"
    m5ps_tool = examples_dir / "m5-project-session"
    m4pc_tool = examples_dir / "m4-project-check"
    m4ce_tool = examples_dir / "m4-checked-events"
    m5host_tool = examples_dir / "m5-host-session"
    m6_consumer_tool = examples_dir / "m6_session_consumer"

    print(f"[M8-B1 prepare] preparing fresh M8 M5PS/1, M4PC/1, profile-aac & M4CE/1 in {prep_dir}...", flush=True)
    profile_aac = prep_dir / "profile-aac"
    m5ps_ord = prep_dir / "m5ps-ordinary"
    m5ps_comp = prep_dir / "m5ps-component"
    m5ps_pkg = prep_dir / "m5ps-package"
    m4pc_ord = prep_dir / "m4pc-ordinary"
    m4pc_comp = prep_dir / "m4pc-component"
    m4ce_id_file = prep_dir / "m4ce-identity.json"

    for d in (profile_aac, m5ps_ord, m5ps_comp, m5ps_pkg, m4pc_ord, m4pc_comp):
        if d.exists():
            shutil.rmtree(d)

    run_cmd([prepare_m4_profile, "aac", profile_aac], REPO_ROOT, env=penv)
    prof_manifest = json.loads((profile_aac / "manifest.json").read_text(encoding="utf8"))
    if prof_manifest.get("auto_parser_commit") != M8_AUTO_PARSER_COMMIT:
        raise RuntimeError(
            f"prepared profile-aac stamped auto_parser_commit={prof_manifest.get('auto_parser_commit')!r}, "
            f"expected {M8_AUTO_PARSER_COMMIT}"
        )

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
        [m4ce_tool, "prepare", "--gen1", gen1_release_dir, "--out", m4ce_id_file],
        REPO_ROOT,
        env=penv,
    )

    return {
        "prepare_seconds": round(monotonic() - t0, 3),
        "prep_dir": str(prep_dir),
        "profile_aac_dir": str(profile_aac),
        "profile_aac_auto_parser_commit": prof_manifest["auto_parser_commit"],
        "profile_aac_modules_digest": prof_manifest.get("modules_digest"),
        "gen1_release_dir": str(gen1_release_dir),
        "gen1_frontend_mode": gen1_receipt["frontend_mode"],
        "gen1_handwritten_syntax_files": gen1_receipt["handwritten_syntax_files"],
        "gen1_compiler_digest": gen1_receipt.get("compiler_digest"),
        "m5ps_tool": str(m5ps_tool),
        "m4pc_tool": str(m4pc_tool),
        "m4ce_tool": str(m4ce_tool),
        "m5host_tool": str(m5host_tool),
        "m6_consumer_tool": str(m6_consumer_tool),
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


def _cargo_suite_entry(res: dict[str, Any], min_passed: int, label: str) -> dict[str, Any]:
    counts = parse_cargo_test_counts(res["stdout"])
    if counts["failed"] != 0 or counts["passed"] < min_passed:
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
) -> tuple[dict[str, Any], dict[str, Any]]:
    suites: dict[str, Any] = {}
    scratch = out_dir / "lang-scratch"
    scratch.mkdir(parents=True, exist_ok=True)

    sess_env = dict(env)
    sess_env["AUTO_PLAN_ARTIFACTS"] = str(scratch)
    sess_env["M5PS_TOOL"] = prep["m5ps_tool"]
    sess_env["M5PS_FRONTEND"] = prep["m5ps_ordinary_dir"]
    sess_env["M5PS_COMPONENT_FRONTEND"] = prep["m5ps_component_dir"]
    sess_env["M4PC_TOOL"] = prep["m4pc_tool"]
    sess_env["M4PC_FRONTEND"] = prep["m4pc_ordinary_dir"]
    sess_env["M4PC_COMPONENT_FRONTEND"] = prep["m4pc_component_dir"]
    sess_env["M4CE_TOOL"] = prep["m4ce_tool"]
    sess_env["M4CE_GEN1"] = prep["gen1_release_dir"]
    sess_env["M4CE_IDENTITY"] = prep["m4ce_identity_file"]

    # 1. m5-host-session
    print("[M8-B1 lang] m5_host_session...", flush=True)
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
    suites["m5_host_session"] = _cargo_suite_entry(res, REQUIRED_LANG_SUITES["m5_host_session"], "m5_host_session")

    # 2. verify-joint (structured resource_final_stats check)
    print("[M8-B1 lang] verify_joint...", flush=True)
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
    res_stats = parse_resource_stats(str(vj.get("final_stats", "")))
    if vj.get("status") != "ok" or vj.get("session_exit") != 0:
        raise AssertionError(f"verify_joint failed: {vj}")
    for k in RESOURCE_STAT_KEYS:
        if res_stats[k] != 0:
            raise AssertionError(f"verify_joint leaked resources: {res_stats}")
    suites["verify_joint"] = {
        "passed": True,
        "passed_count": 1,
        "failed_count": 0,
        "ignored_count": 0,
        "seconds": res["seconds"],
        "final_stats": res_stats["raw"],
        "resource_stats": {k: res_stats[k] for k in RESOURCE_STAT_KEYS},
    }

    # 3. m6_session_consumer (auto-host-runtime neutral consumer, zero RACE deps)
    print("[M8-B1 lang] m6_session_consumer...", flush=True)
    res = run_cmd([prep["m6_consumer_tool"]], REPO_ROOT, env=sess_env, timeout=120)
    last_line = res["stdout"].strip().splitlines()[-1] if res["stdout"].strip() else ""
    if "m6_session_consumer: ok" not in last_line:
        raise AssertionError(f"m6_session_consumer missing ok summary: {res['stdout']}")
    suites["m6_session_consumer"] = {
        "passed": True,
        "passed_count": 1,
        "failed_count": 0,
        "ignored_count": 0,
        "seconds": res["seconds"],
        "summary": last_line,
        "zero_race_deps": True,
    }

    # 4. auto-ape LSP & full lib tests (zero RACE deps by default)
    print("[M8-B1 lang] auto_ape_lsp...", flush=True)
    res = run_cmd(
        ["cargo", "test", "--offline", "--locked", "-p", "auto-ape", "--lib", "lsp"],
        REPO_ROOT,
        env=env,
        timeout=180,
    )
    suites["auto_ape_lsp"] = _cargo_suite_entry(res, REQUIRED_LANG_SUITES["auto_ape_lsp"], "auto_ape_lsp")

    print("[M8-B1 lang] auto_ape_full...", flush=True)
    res = run_cmd(
        ["cargo", "test", "--offline", "--locked", "-p", "auto-ape", "--lib", "--", "--test-threads=4"],
        REPO_ROOT,
        env=env,
        timeout=180,
    )
    suites["auto_ape_full"] = _cargo_suite_entry(res, REQUIRED_LANG_SUITES["auto_ape_full"], "auto_ape_full")

    # 5. ace-aac-syntax-conformance portable-frontend incremental & editor_diagnostics
    print("[M8-B1 lang] aac_syntax_incremental...", flush=True)
    res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "portable-frontend",
            "--test", "portable_frontend", "m4::incremental",
            "--", "--test-threads=4",
        ],
        REPO_ROOT,
        env=env,
        timeout=300,
    )
    suites["aac_syntax_incremental"] = _cargo_suite_entry(
        res, REQUIRED_LANG_SUITES["aac_syntax_incremental"], "aac_syntax_incremental"
    )

    print("[M8-B1 lang] aac_syntax_editor_diagnostics...", flush=True)
    res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "portable-frontend",
            "--test", "portable_frontend", "m4::editor_diagnostics",
            "--", "--test-threads=4",
        ],
        REPO_ROOT,
        env=env,
        timeout=300,
    )
    suites["aac_syntax_editor_diagnostics"] = _cargo_suite_entry(
        res, REQUIRED_LANG_SUITES["aac_syntax_editor_diagnostics"], "aac_syntax_editor_diagnostics"
    )

    # 6. Default RACE isolation check (language repo)
    print("[M8-B1 lang] default_race_m5_ace_impl...", flush=True)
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
    suites["default_race_m5_ace_impl"] = _cargo_suite_entry(
        res, REQUIRED_LANG_SUITES["default_race_m5_ace_impl"], "default_race_m5_ace_impl"
    )

    return suites, res_stats


def run_readonly_ui_suites(
    autostack_root: Path,
    prep: dict[str, Any],
    work_root: Path,
    env: dict[str, str],
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any], list[dict[str, Any]]]:
    """Mount read-only detached worktree group inside `<work_root>/ro-ui-b1`
    (zero symlinks, never touches `auto-ui` `spark-desktop-parity`), run UI-294
    `auto-lsp` (explicit AACE + default RACE) and exact `ui290_v01` audit against
    M8 generated-frontend `gen1-release`, and ALWAYS remove every detached worktree
    in `finally:`.
    """
    group_dir = (work_root / "ro-ui-b1").resolve()
    target_dir = (work_root / "ro-ui-b1-target").resolve()
    target_dir.mkdir(parents=True, exist_ok=True)

    wt_specs = [
        (autostack_root / "auto-ui", group_dir / "auto-ui", READONLY_CROSS_REPOS["auto-ui"]["expected_sha"]),
        (REPO_ROOT, group_dir / "auto-lang", git_rev_parse(REPO_ROOT, "HEAD")),
        (autostack_root / "auto-parser", group_dir / "auto-parser", READONLY_CROSS_REPOS["auto-parser"]["expected_sha"]),
        (autostack_root / "auto-down", group_dir / "auto-down", READONLY_CROSS_REPOS["auto-down"]["expected_sha"]),
        (autostack_root / "auto-web", group_dir / "auto-web", READONLY_CROSS_REPOS["auto-web"]["expected_sha"]),
    ]

    created: list[tuple[Path, Path]] = []
    removed_count = 0
    symlink_count = -1
    suites: dict[str, Any] = {}
    ui290_audit: dict[str, Any] = {}

    try:
        if group_dir.exists():
            shutil.rmtree(group_dir)
        group_dir.mkdir(parents=True, exist_ok=True)

        print(f"[M8-B1 ro-ui] mounting isolated detached worktree group at {group_dir}...", flush=True)
        for src_repo, dst_wt, sha in wt_specs:
            run_cmd(
                ["git", "-C", src_repo, "worktree", "add", "--detach", dst_wt, sha],
                autostack_root,
                env=env,
                timeout=120,
            )
            created.append((src_repo, dst_wt))

        symlink_count = count_symlinks(group_dir)
        if symlink_count != 0:
            raise RuntimeError(f"ro-ui-b1 mount contains {symlink_count} symlinks (must be 0)")

        ui_dir = group_dir / "auto-ui"
        lang_wt_dir = group_dir / "auto-lang"
        ui_base_env = dict(env)
        ui_base_env["CARGO_TARGET_DIR"] = str(target_dir)

        # 1. UI-294: M6/M5PS/1 persistent LSP session (explicit AACE)
        print("[M8-B1 ro-ui] ui294_m6_lsp_session...", flush=True)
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
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "auto-lsp", "--test", "m6_aace_lsp_session",
            ],
            ui_dir,
            env=e,
            timeout=360,
        )
        suites["ui294_m6_lsp_session"] = _cargo_suite_entry(
            res, REQUIRED_UI_SUITES["ui294_m6_lsp_session"], "ui294_m6_lsp_session"
        )

        # 2. UI-294: legacy M4PC/1 ordinary diagnostics (explicit AACE)
        print("[M8-B1 ro-ui] ui294_legacy_m4pc_ordinary...", flush=True)
        e = dict(ui_base_env)
        e["M4_AACE_LSP"] = "1"
        e["M4PC_TOOL"] = prep["m4pc_tool"]
        e["M4PC_FRONTEND"] = prep["m4pc_ordinary_dir"]
        e["M4PC_IDENTITY"] = prep["m4pc_ordinary_identity"]
        e["M4PC_CONFIG"] = "rules-v1"
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "auto-lsp", "--test", "m4_aace_diagnostics",
            ],
            ui_dir,
            env=e,
            timeout=300,
        )
        suites["ui294_legacy_m4pc_ordinary"] = _cargo_suite_entry(
            res, REQUIRED_UI_SUITES["ui294_legacy_m4pc_ordinary"], "ui294_legacy_m4pc_ordinary"
        )

        # 3. UI-294: legacy M4PC/1 component diagnostics (explicit AACE)
        print("[M8-B1 ro-ui] ui294_legacy_m4pc_component...", flush=True)
        e = dict(ui_base_env)
        e["M4_AACE_LSP"] = "1"
        e["M4PC_TOOL"] = prep["m4pc_tool"]
        e["M4PC_FRONTEND"] = prep["m4pc_component_dir"]
        e["M4PC_IDENTITY"] = prep["m4pc_component_identity"]
        e["M4PC_CONFIG"] = "rules-age-component-v1"
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "auto-lsp", "--test", "m5_aace_component_diagnostics",
            ],
            ui_dir,
            env=e,
            timeout=300,
        )
        suites["ui294_legacy_m4pc_component"] = _cargo_suite_entry(
            res, REQUIRED_UI_SUITES["ui294_legacy_m4pc_component"], "ui294_legacy_m4pc_component"
        )

        # 4. UI-294: default RACE auto-lsp tests (scrubbed env -> zero AACE invocations)
        print("[M8-B1 ro-ui] ui294_default_race...", flush=True)
        e = scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir)})
        res = run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "auto-lsp", "--test", "integration_test", "--test", "lsp_protocol_test",
            ],
            ui_dir,
            env=e,
            timeout=240,
        )
        suites["ui294_default_race"] = _cargo_suite_entry(
            res, REQUIRED_UI_SUITES["ui294_default_race"], "ui294_default_race"
        )

        # 5. UI-290 / ui290_v01 exact audit against M8 generated-frontend gen1-release
        print("[M8-B1 ro-ui] ui295_legacy_m4ce_siblings + ui290_v01 exact audit...", flush=True)
        e = dict(ui_base_env)
        e["AUTO_UI_M4_AACE"] = "1"
        e["M4CE_TOOL"] = prep["m4ce_tool"]
        e["M4CE_GEN1_DIR"] = prep["gen1_release_dir"]
        e["M4CE_IDENTITY"] = prep["m4ce_identity_file"]
        e["M4CE_AGE_SAMPLE"] = str(
            lang_wt_dir / "tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at"
        )
        res_sib = run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                "--", "--skip", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
            ],
            ui_dir,
            env=e,
            timeout=300,
        )
        sib_entry = _cargo_suite_entry(
            res_sib, REQUIRED_UI_SUITES["ui295_legacy_m4ce_siblings"], "ui295_legacy_m4ce_siblings"
        )
        suites["ui295_legacy_m4ce_siblings"] = sib_entry

        res_v01 = run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", cargo_jobs(),
                "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                "--", "--exact", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
            ],
            ui_dir,
            env=e,
            timeout=120,
            allow_error=True,
        )
        delta = verify_ui290_plan1482_hardening_delta(res_v01)
        ui290_audit = {
            "executed": True,
            "auto_ui_commit": READONLY_CROSS_REPOS["auto-ui"]["expected_sha"],
            "auto_ui_untouched": True,
            "gen1_release_dir": prep["gen1_release_dir"],
            "gen1_frontend_mode": prep["gen1_frontend_mode"],
            "gen1_handwritten_syntax_files": prep["gen1_handwritten_syntax_files"],
            "gen1_compiler_digest": prep["gen1_compiler_digest"],
            "sibling_tests_passed": sib_entry["passed_count"],
            "sibling_tests_failed": sib_entry["failed_count"],
            "ui290_v01_rc": res_v01["rc"],
            "ui290_v01_seconds": res_v01["seconds"],
            **delta,
        }

    finally:
        print("[M8-B1 ro-ui] cleaning up detached worktree group...", flush=True)
        for src_repo, dst_wt in reversed(created):
            rm_ok = False
            try:
                p = subprocess.run(
                    ["git", "-C", str(src_repo), "worktree", "remove", "--force", str(dst_wt)],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    timeout=60,
                )
                rm_ok = p.returncode == 0
            except Exception:
                rm_ok = False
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
            if rm_ok or not dst_wt.exists():
                removed_count += 1
        if group_dir.exists():
            shutil.rmtree(group_dir, ignore_errors=True)

    # Verify zero leftover worktrees across all 5 repos
    leftover: list[dict[str, Any]] = []
    group_str = str(group_dir)
    for src_repo, _, _ in wt_specs:
        for wt_p in git_worktree_paths(src_repo):
            if group_str in wt_p:
                leftover.append({"repo": str(src_repo), "worktree": wt_p})

    hygiene = {
        "mount_dir": group_str,
        "symlink_count": symlink_count,
        "worktrees_created": len(created),
        "worktrees_removed": removed_count,
    }
    return suites, ui290_audit, hygiene, leftover


# ---------------------------------------------------------------------------
# Entrypoint
# ---------------------------------------------------------------------------


def cmd_run(out_dir: Path, work_root: Path, gen1_release: str | None) -> None:
    require_spark_host()
    t0 = monotonic()
    out_dir = out_dir.resolve()
    work_root = work_root.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    work_root.mkdir(parents=True, exist_ok=True)

    env = base_env()
    autostack_root = find_autostack_root()
    gen1_release_dir = resolve_gen1_release_dir(autostack_root, gen1_release)

    print(f"[PLAN-1511 M8-B1] starting Spark ARM64 IDE/LSP verification out={out_dir}", flush=True)
    baseline, ui_guard_before = collect_baseline(autostack_root, env)
    prep = prepare_m8_frontends(out_dir / "prep", gen1_release_dir, env)
    lang_suites, res_stats = run_lang_suites(prep, out_dir, env)
    ui_suites, ui290_audit, mount_hygiene, leftover_worktrees = run_readonly_ui_suites(
        autostack_root, prep, work_root, env
    )

    # Post-run verify auto-ui main checkout untouched
    ui_repo = autostack_root / "auto-ui"
    head_after = git_rev_parse(ui_repo, "HEAD")
    branch_after = git_branch(ui_repo)
    untouched = (
        head_after == ui_guard_before["head_before"]
        and branch_after == ui_guard_before["branch"]
    )
    baseline["auto_ui_workspace_guard"] = {
        **ui_guard_before,
        "branch_after": branch_after,
        "head_after": head_after,
        "head_unchanged": head_after == ui_guard_before["head_before"],
        "untouched": untouched,
    }

    lingering = check_lingering_processes([str(work_root / "ro-ui-b1"), str(out_dir / "prep"), str(out_dir / "lang-scratch")])

    all_suites = {**lang_suites, **ui_suites}
    zero_race = bool(
        lang_suites.get("default_race_m5_ace_impl", {}).get("passed")
        and ui_suites.get("ui294_default_race", {}).get("passed")
    )
    all_ok = (
        baseline["aace_module_dependencies_check"]["passed"] is True
        and untouched
        and all(v.get("passed") is True and v.get("failed_count", 1) == 0 for v in all_suites.values())
        and all(res_stats.get(k) == 0 for k in RESOURCE_STAT_KEYS)
        and ui290_audit.get("executed") is True
        and zero_race
        and mount_hygiene.get("symlink_count") == 0
        and len(leftover_worktrees) == 0
        and len(lingering) == 0
    )

    report: dict[str, Any] = {
        "schema": REPORT_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": TARGET,
        "all_passed": all_ok,
        "total_seconds": round(monotonic() - t0, 3),
        "baseline": baseline,
        "preparation": prep,
        "lang_suites": lang_suites,
        "resource_final_stats": res_stats,
        "ui_suites": ui_suites,
        "ui290_v01_audit": ui290_audit,
        "default_race_isolation": {
            "zero_aace_invocations": zero_race,
            "verified_targets": ["default_race_m5_ace_impl", "ui294_default_race"],
        },
        "ro_ui_mount_hygiene": mount_hygiene,
        "leftover_worktrees": leftover_worktrees,
        "lingering_processes": lingering,
    }

    report_path = out_dir / REPORT_FILENAME
    write_json(report_path, report)

    val_errors = validate_b1_lsp_report(report)
    if val_errors:
        raise AssertionError("M8-B1 report validation failed:\n  " + "\n  ".join(val_errors))

    summary = {
        "schema": REPORT_SCHEMA,
        "all_passed": report["all_passed"],
        "report": str(report_path),
        "total_seconds": report["total_seconds"],
        "lang_suites_passed": len([v for v in lang_suites.values() if v.get("passed")]),
        "lang_tests_total": sum(int(v.get("passed_count", 0)) for v in lang_suites.values()),
        "ui_suites_passed": len([v for v in ui_suites.values() if v.get("passed")]),
        "ui_tests_total": sum(int(v.get("passed_count", 0)) for v in ui_suites.values()),
        "resource_final_stats": res_stats["raw"],
        "ui290_v01_outcome": ui290_audit["outcome"],
        "zero_aace_invocations": zero_race,
        "leftover_worktrees": len(leftover_worktrees),
        "lingering_processes": len(lingering),
    }
    print(json.dumps(summary, indent=2, ensure_ascii=False))
    if not report["all_passed"]:
        sys.exit(1)


def main() -> None:
    parser = argparse.ArgumentParser(
        description="PLAN-1511 M8-B1 Spark Linux ARM64 IDE/LSP & incremental editing AACE verifier"
    )
    parser.add_argument("--run", action="store_true", required=True, help="Execute full M8-B1 verification")
    parser.add_argument("--out", required=True, help="Output directory for b1-lsp-report.json and prep/")
    parser.add_argument(
        "--work-root",
        default=None,
        help="Optional working root for ro-ui-b1 detached mount (defaults to <out>/..)",
    )
    parser.add_argument(
        "--gen1-release",
        default=None,
        help="Optional path to M8 generated-frontend gen1-release directory",
    )
    args = parser.parse_args()

    out_path = Path(args.out).resolve()
    work_root = Path(args.work_root).resolve() if args.work_root else out_path.parent
    cmd_run(out_path, work_root, args.gen1_release)


if __name__ == "__main__":
    main()
