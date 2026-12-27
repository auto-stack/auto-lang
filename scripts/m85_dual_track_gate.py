#!/usr/bin/env python3
"""PLAN-1517 (M8.5-A1): Spark ARM64 Dual-Track Explicit Selector, Cross-Track
Cache/Handle/Failure Isolation Gate, and Diff Schema (`m85.dual-track-parity/1`
& `m85.a1-isolation-receipt/1`).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1517"
  mkdir -p "$P/tmp" "$P/m85-a1"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  # 1. Run full 8-step alternating RACE <-> AACE switch & fault-injection drill
  python3 -B scripts/m85_dual_track_gate.py --run --out "$P/m85-a1"

  # 2. Validate a dual-track parity report (`m85.dual-track-parity/1`)
  python3 -B scripts/m85_dual_track_gate.py --validate-parity <parity.json>

  # 3. Validate an A1 isolation receipt (`m85.a1-isolation-receipt/1`)
  python3 -B scripts/m85_dual_track_gate.py --validate-isolation "$P/m85-a1/a1-isolation-receipt.json"
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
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

import m8_c2_joint_signoff as m8c2  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402
import m8_sdk_package as m8sdk  # noqa: E402

DUAL_TRACK_PARITY_SCHEMA = "m85.dual-track-parity/1"
A1_ISOLATION_RECEIPT_SCHEMA = "m85.a1-isolation-receipt/1"
FREEZE_MANIFEST_SCHEMA = "m8.m85-migration-freeze/1"
SDK_MANIFEST_SCHEMA = "m8.aace-sdk/1"

TARGET_TRIPLE = "aarch64-unknown-linux-gnu"
DEFAULT_PRODUCT_IMPL = "RACE"

VALID_PARITY_CLASSES: tuple[str, ...] = (
    "EXACT_MATCH",
    "APPROVED_BOUNDARY",
    "AACE_IMPROVEMENT",
    "UNRESOLVED_DIFF",
    "FAIL",
)

# Frozen M8.5-A1 fail-closed isolation error codes (SD-1517-01).
ERR_CACHE_COLLISION = "M85_ISO_CACHE_COLLISION"
ERR_SILENT_FALLBACK = "M85_ISO_SILENT_FALLBACK"
ERR_DROPPED_CASE = "M85_ISO_DROPPED_CASE"
ERR_MERGED_EXPECTATION = "M85_ISO_MERGED_EXPECTATION"
ERR_HANDWRITTEN_TAMPERED = "M85_ISO_HANDWRITTEN_TAMPERED"
ERR_DEFAULT_NOT_RACE = "M85_ISO_DEFAULT_NOT_RACE"
ERR_HANDLE_OR_ALLOC_LEAK = "M85_ISO_HANDLE_OR_ALLOC_LEAK"

FAIL_CLOSED_ERROR_CODES: tuple[str, ...] = (
    ERR_CACHE_COLLISION,
    ERR_SILENT_FALLBACK,
    ERR_DROPPED_CASE,
    ERR_MERGED_EXPECTATION,
    ERR_HANDWRITTEN_TAMPERED,
    ERR_DEFAULT_NOT_RACE,
)

# Frozen SHA-256 digests of the 5 on-disk handwritten syntax files preserved for RACE until M8.5-E.
EXPECTED_HANDWRITTEN_SHA256: dict[str, str] = OrderedDict(m8c2.EXPECTED_HANDWRITTEN_SHA256)

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
CARGO_TEST_SUMMARY_RE = re.compile(
    r"test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
)

MERGED_EXPECTATION_MARKERS: tuple[str, ...] = (
    "same_as_race",
    "matches_race",
    "match_race",
    "from_race",
    "copy_from_race",
    "derived_from_race",
    "race_observed",
    "equals_race",
    "same as race",
    "matches race",
)

REQUIRED_CONTRACT_DOC_TOKENS: tuple[str, ...] = (
    DUAL_TRACK_PARITY_SCHEMA,
    A1_ISOLATION_RECEIPT_SCHEMA,
    FREEZE_MANIFEST_SCHEMA,
    SDK_MANIFEST_SCHEMA,
    TARGET_TRIPLE,
    "SD-1517-01",
    "PLAN-1517",
    "RACE",
    "AACE",
    "EXACT_MATCH",
    "APPROVED_BOUNDARY",
    "AACE_IMPROVEMENT",
    "UNRESOLVED_DIFF",
    "FAIL",
    ERR_CACHE_COLLISION,
    ERR_SILENT_FALLBACK,
    ERR_DROPPED_CASE,
    ERR_MERGED_EXPECTATION,
    ERR_HANDWRITTEN_TAMPERED,
    ERR_DEFAULT_NOT_RACE,
    "independent_expected",
    "race_observed",
    "aace_observed",
    "parity_class",
    "shared_with_race",
    "aav_live_allocs",
    "m85_dual_track_gate.py",
    "test_m85_dual_track_gate.py",
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
)


# ---------------------------------------------------------------------------
# Basic utilities
# ---------------------------------------------------------------------------


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def is_hex64(val: Any) -> bool:
    return isinstance(val, str) and bool(HEX64_RE.match(val))


def is_strict_int(val: Any) -> bool:
    return isinstance(val, int) and not isinstance(val, bool)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def _violation(code: str, category: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([
        ("code", code),
        ("category", category),
        ("where", where),
        ("detail", detail),
    ])


def _normalize_ns(ns: str) -> str:
    cleaned = ns.strip().replace("\\", "/")
    while "//" in cleaned:
        cleaned = cleaned.replace("//", "/")
    return cleaned.rstrip("/")


def _namespaces_overlap(a: str, b: str) -> bool:
    na = _normalize_ns(a)
    nb = _normalize_ns(b)
    if not na or not nb:
        return True
    return na == nb or na.startswith(nb + "/") or nb.startswith(na + "/")


def _paths_overlap(a: str, b: str) -> bool:
    na = os.path.normpath(a.strip())
    nb = os.path.normpath(b.strip())
    if not na or not nb or na == "." or nb == ".":
        return True
    return na == nb or na.startswith(nb + os.sep) or nb.startswith(na + os.sep)


def count_symlinks(root: Path) -> list[str]:
    found: list[str] = []
    if root.is_symlink():
        found.append(str(root))
        return found
    if not root.exists():
        return found
    for base, dirs, files in os.walk(root, followlinks=False):
        bp = Path(base)
        for name in sorted(dirs) + sorted(files):
            p = bp / name
            if p.is_symlink():
                found.append(p.relative_to(root).as_posix())
    return found


def compute_project_source_sha256(project_dir: Path) -> str:
    """Deterministic SHA-256 over all `.at` source files in a project directory."""
    entries: list[tuple[str, str]] = []
    for base, dirs, files in os.walk(project_dir, followlinks=False):
        dirs[:] = sorted(dirs)
        bp = Path(base)
        for name in sorted(files):
            if name.endswith(".at"):
                fp = bp / name
                rel = fp.relative_to(project_dir).as_posix()
                entries.append((rel, sha256_file(fp)))
    h = hashlib.sha256()
    for rel, dig in sorted(entries):
        h.update(f"{rel}\t{dig}\n".encode("utf-8"))
    return h.hexdigest()


def verify_handwritten_syntax_on_disk(repo_root: Path) -> dict[str, Any]:
    """Verify the 5 on-disk handwritten syntax files match the frozen M8 SHA-256 digests."""
    files: list[dict[str, Any]] = []
    missing: list[str] = []
    mismatches: list[str] = []
    for rel, expected_sha in EXPECTED_HANDWRITTEN_SHA256.items():
        fp = repo_root / rel
        if not fp.is_file() or fp.is_symlink():
            missing.append(rel)
            files.append(OrderedDict([
                ("path", rel),
                ("present", False),
                ("unchanged", False),
                ("expected_sha256", expected_sha),
                ("actual_sha256", None),
                ("bytes", 0),
            ]))
            continue
        raw = fp.read_bytes()
        actual_sha = sha256_bytes(raw)
        unchanged = actual_sha == expected_sha
        if not unchanged:
            mismatches.append(rel)
        files.append(OrderedDict([
            ("path", rel),
            ("present", True),
            ("unchanged", unchanged),
            ("expected_sha256", expected_sha),
            ("actual_sha256", actual_sha),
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


def _check_handwritten_record(hw: Any, where: str) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []
    if not isinstance(hw, dict):
        return [_violation(ERR_HANDWRITTEN_TAMPERED, "handwritten_syntax", where,
                           "handwritten_syntax_on_disk must be an object")]
    if hw.get("all_present") is not True or hw.get("all_unchanged") is not True:
        violations.append(_violation(
            ERR_HANDWRITTEN_TAMPERED,
            "handwritten_syntax",
            where,
            f"handwritten syntax files must be all_present=True and all_unchanged=True "
            f"(missing={hw.get('missing')}, mismatches={hw.get('mismatches')})",
        ))
    items = hw.get("files")
    if not isinstance(items, list):
        violations.append(_violation(
            ERR_HANDWRITTEN_TAMPERED, "handwritten_syntax", f"{where}.files", "missing files list"
        ))
        return violations
    by_path = {item.get("path"): item for item in items if isinstance(item, dict)}
    for rel, expected_sha in EXPECTED_HANDWRITTEN_SHA256.items():
        entry = by_path.get(rel)
        if entry is None:
            violations.append(_violation(
                ERR_HANDWRITTEN_TAMPERED, "handwritten_syntax", f"{where}.{rel}",
                f"missing handwritten syntax record for `{rel}`",
            ))
            continue
        if entry.get("present") is not True or entry.get("actual_sha256") != expected_sha:
            violations.append(_violation(
                ERR_HANDWRITTEN_TAMPERED,
                "handwritten_syntax",
                f"{where}.{rel}",
                f"handwritten syntax `{rel}` SHA-256 mismatch: expected `{expected_sha}`, "
                f"got `{entry.get('actual_sha256')}`",
            ))
    return violations


def _check_handwritten_disk(repo_root: Path, where: str) -> list[dict[str, str]]:
    hw = verify_handwritten_syntax_on_disk(repo_root)
    violations: list[dict[str, str]] = []
    for rel in hw["missing"]:
        violations.append(_violation(
            ERR_HANDWRITTEN_TAMPERED,
            "handwritten_syntax",
            f"{where}:{rel}",
            f"on-disk handwritten syntax file missing or symlink: `{rel}`",
        ))
    for rel in hw["mismatches"]:
        actual = next((f["actual_sha256"] for f in hw["files"] if f["path"] == rel), None)
        violations.append(_violation(
            ERR_HANDWRITTEN_TAMPERED,
            "handwritten_syntax",
            f"{where}:{rel}",
            f"on-disk handwritten syntax `{rel}` tampered: expected `{EXPECTED_HANDWRITTEN_SHA256[rel]}`, "
            f"got `{actual}`",
        ))
    return violations


def _contains_merged_expectation_marker(val: Any) -> str | None:
    if isinstance(val, str):
        low = val.strip().lower()
        for marker in MERGED_EXPECTATION_MARKERS:
            if marker in low:
                return marker
        return None
    if isinstance(val, dict):
        for k, v in val.items():
            kl = str(k).strip().lower()
            if kl in ("same_as_race", "matches_race", "merged_with_race", "expected_equals_race", "from_race") and v:
                return kl
            if kl in ("source", "origin", "derivation", "oracle") and isinstance(v, str) and v.strip().lower() == "race":
                return f"{kl}=race"
            hit = _contains_merged_expectation_marker(v)
            if hit:
                return hit
    if isinstance(val, list):
        for elem in val:
            hit = _contains_merged_expectation_marker(elem)
            if hit:
                return hit
    return None


def _validate_cache_isolation_block(cache_iso: Any, where: str) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []
    if not isinstance(cache_iso, dict):
        return [_violation(ERR_CACHE_COLLISION, "cache_isolation", where, "cache_isolation must be an object")]
    if cache_iso.get("shared_with_race") is not False:
        violations.append(_violation(
            ERR_CACHE_COLLISION,
            "cache_isolation",
            f"{where}.shared_with_race",
            f"shared_with_race must be false, got {cache_iso.get('shared_with_race')!r}",
        ))
    race_ns = cache_iso.get("race_cache_namespace")
    aace_ns = cache_iso.get("aace_cache_namespace")
    if not isinstance(race_ns, str) or not race_ns.strip():
        violations.append(_violation(
            ERR_CACHE_COLLISION, "cache_isolation", f"{where}.race_cache_namespace",
            "race_cache_namespace must be a non-empty string",
        ))
    if not isinstance(aace_ns, str) or not aace_ns.strip():
        violations.append(_violation(
            ERR_CACHE_COLLISION, "cache_isolation", f"{where}.aace_cache_namespace",
            "aace_cache_namespace must be a non-empty string",
        ))
    if isinstance(race_ns, str) and isinstance(aace_ns, str) and race_ns.strip() and aace_ns.strip():
        if _namespaces_overlap(race_ns, aace_ns):
            violations.append(_violation(
                ERR_CACHE_COLLISION,
                "cache_isolation",
                where,
                f"RACE cache namespace `{race_ns}` collides or overlaps with AACE cache namespace `{aace_ns}`",
            ))
    race_dir = cache_iso.get("race_cache_dir")
    aace_dir = cache_iso.get("aace_cache_dir")
    if race_dir is not None or aace_dir is not None:
        if not isinstance(race_dir, str) or not isinstance(aace_dir, str) or _paths_overlap(race_dir, aace_dir):
            violations.append(_violation(
                ERR_CACHE_COLLISION,
                "cache_isolation",
                where,
                f"RACE cache dir `{race_dir}` collides or overlaps with AACE cache dir `{aace_dir}`",
            ))
    return violations


def _validate_baseline_block(baseline: Any, where: str) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []
    if not isinstance(baseline, dict):
        return [_violation("M85_PARITY_MISSING_BASELINE", "baseline", where,
                           "baseline reference object (PLAN-1516 freeze manifest + PLAN-1510 SDK) is required")]
    if baseline.get("freeze_manifest_schema") != FREEZE_MANIFEST_SCHEMA:
        violations.append(_violation(
            "M85_PARITY_BAD_BASELINE",
            "baseline",
            f"{where}.freeze_manifest_schema",
            f"expected `{FREEZE_MANIFEST_SCHEMA}`, got {baseline.get('freeze_manifest_schema')!r}",
        ))
    if not is_hex64(baseline.get("freeze_manifest_sha256")):
        violations.append(_violation(
            "M85_PARITY_BAD_BASELINE",
            "baseline",
            f"{where}.freeze_manifest_sha256",
            "freeze_manifest_sha256 must be a 64-hex SHA-256 digest",
        ))
    if baseline.get("sdk_manifest_schema") != SDK_MANIFEST_SCHEMA:
        violations.append(_violation(
            "M85_PARITY_BAD_BASELINE",
            "baseline",
            f"{where}.sdk_manifest_schema",
            f"expected `{SDK_MANIFEST_SCHEMA}`, got {baseline.get('sdk_manifest_schema')!r}",
        ))
    if not is_hex64(baseline.get("sdk_digest")):
        violations.append(_violation(
            "M85_PARITY_BAD_BASELINE",
            "baseline",
            f"{where}.sdk_digest",
            "sdk_digest must be a 64-hex SHA-256 digest",
        ))
    return violations


# ---------------------------------------------------------------------------
# Strict Schema Validators: `m85.dual-track-parity/1` & `m85.a1-isolation-receipt/1`
# ---------------------------------------------------------------------------


def validate_dual_track_report(
    report: dict[str, Any],
    *,
    expected_case_ids: set[str] | None = None,
    repo_root: Path | None = None,
) -> list[dict[str, str]]:
    """Strictly validate a `m85.dual-track-parity/1` dual-track parity report.

    Enforces:
      - Schema `m85.dual-track-parity/1`, target `aarch64-unknown-linux-gnu`,
        default_product_impl == `RACE` (`M85_ISO_DEFAULT_NOT_RACE`);
      - PLAN-1516 freeze manifest (`m8.m85-migration-freeze/1`) and PLAN-1510 offline
        SDK (`m8.aace-sdk/1`) baseline references;
      - Non-overlapping RACE/AACE cache namespaces (`M85_ISO_CACHE_COLLISION`);
      - Separate `independent_expected`, `race_observed`, `aace_observed`, and
        `parity_class` per case (`M85_ISO_MERGED_EXPECTATION`);
      - Zero silent fallback across tracks (`M85_ISO_SILENT_FALLBACK`);
      - Zero dropped or missing cases (`M85_ISO_DROPPED_CASE`);
      - Identical `same_source_sha256` and `budget_profile` across tracks;
      - 5/5 handwritten syntax file SHA-256 preservation (`M85_ISO_HANDWRITTEN_TAMPERED`).
    """
    violations: list[dict[str, str]] = []
    if not isinstance(report, dict):
        return [_violation("M85_PARITY_BAD_ROOT", "schema", "report", "report must be a JSON object")]

    if report.get("schema") != DUAL_TRACK_PARITY_SCHEMA:
        violations.append(_violation(
            "M85_PARITY_BAD_SCHEMA",
            "schema",
            "report.schema",
            f"expected `{DUAL_TRACK_PARITY_SCHEMA}`, got {report.get('schema')!r}",
        ))
    if report.get("target_triple") != TARGET_TRIPLE:
        violations.append(_violation(
            "M85_PARITY_WRONG_TARGET",
            "target",
            "report.target_triple",
            f"expected `{TARGET_TRIPLE}`, got {report.get('target_triple')!r}",
        ))
    if report.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        violations.append(_violation(
            ERR_DEFAULT_NOT_RACE,
            "policy",
            "report.default_product_impl",
            f"product default must stay `{DEFAULT_PRODUCT_IMPL}` until M8.5-E, "
            f"got {report.get('default_product_impl')!r}",
        ))
    policy = report.get("policy")
    if isinstance(policy, dict) and "default_product_impl" in policy:
        if policy.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
            violations.append(_violation(
                ERR_DEFAULT_NOT_RACE,
                "policy",
                "report.policy.default_product_impl",
                f"policy.default_product_impl must be `{DEFAULT_PRODUCT_IMPL}`, "
                f"got {policy.get('default_product_impl')!r}",
            ))

    if "baseline" in report:
        violations.extend(_validate_baseline_block(report.get("baseline"), "report.baseline"))
    else:
        violations.append(_violation(
            "M85_PARITY_MISSING_BASELINE",
            "baseline",
            "report.baseline",
            "missing baseline references (`m8.m85-migration-freeze/1` + `m8.aace-sdk/1`)",
        ))

    violations.extend(_validate_cache_isolation_block(report.get("cache_isolation"), "report.cache_isolation"))

    cases_dropped = report.get("cases_dropped", 0)
    if not is_strict_int(cases_dropped) or cases_dropped != 0:
        violations.append(_violation(
            ERR_DROPPED_CASE,
            "completeness",
            "report.cases_dropped",
            f"cases_dropped must be 0, got {cases_dropped!r}",
        ))

    cases = report.get("cases")
    if not isinstance(cases, list) or len(cases) == 0:
        violations.append(_violation(
            ERR_DROPPED_CASE,
            "completeness",
            "report.cases",
            "cases must be a non-empty list",
        ))
        cases = []

    cases_expected = report.get("cases_expected")
    if cases_expected is not None:
        if not is_strict_int(cases_expected) or len(cases) < cases_expected:
            violations.append(_violation(
                ERR_DROPPED_CASE,
                "completeness",
                "report.cases_expected",
                f"expected at least {cases_expected!r} cases, found {len(cases)}",
            ))

    seen_case_ids: set[str] = set()
    for idx, case in enumerate(cases):
        cwhere = f"report.cases[{idx}]"
        if not isinstance(case, dict):
            violations.append(_violation("M85_PARITY_BAD_CASE", "case", cwhere, "case must be an object"))
            continue

        cid = case.get("case_id")
        if not isinstance(cid, str) or not cid.strip():
            violations.append(_violation("M85_PARITY_BAD_CASE", "case", f"{cwhere}.case_id",
                                         "case_id must be a non-empty string"))
        elif cid in seen_case_ids:
            violations.append(_violation("M85_PARITY_DUPLICATE_CASE", "case", f"{cwhere}.case_id",
                                         f"duplicate case_id `{cid}`"))
        else:
            seen_case_ids.add(cid)
            cwhere = f"report.cases[{cid}]"

        # Case-level merged expectation guard
        for forbidden_key in ("expected_equals_race", "merged_with_race", "same_as_race"):
            if case.get(forbidden_key):
                violations.append(_violation(
                    ERR_MERGED_EXPECTATION,
                    "independent_expected",
                    f"{cwhere}.{forbidden_key}",
                    f"forbidden merged expectation flag `{forbidden_key}` set",
                ))

        # Source SHA-256 and budget profile parity
        src_sha = case.get("same_source_sha256")
        if not is_hex64(src_sha):
            violations.append(_violation(
                "M85_PARITY_BAD_SOURCE_SHA",
                "determinism",
                f"{cwhere}.same_source_sha256",
                f"same_source_sha256 must be 64-hex, got {src_sha!r}",
            ))

        budget_profile = case.get("budget_profile")
        if budget_profile is None or (isinstance(budget_profile, str) and not budget_profile.strip()):
            violations.append(_violation(
                "M85_PARITY_MISSING_BUDGET",
                "determinism",
                f"{cwhere}.budget_profile",
                "budget_profile must be non-empty",
            ))

        # Independent expected block (MUST be separate from RACE observation)
        indep = case.get("independent_expected")
        if not isinstance(indep, dict):
            violations.append(_violation(
                ERR_MERGED_EXPECTATION,
                "independent_expected",
                f"{cwhere}.independent_expected",
                "independent_expected must be an object separate from race_observed",
            ))
        else:
            outcome = indep.get("outcome")
            val_or_code = indep.get("value_or_code")
            if not isinstance(outcome, str) or not outcome.strip():
                violations.append(_violation(
                    ERR_MERGED_EXPECTATION,
                    "independent_expected",
                    f"{cwhere}.independent_expected.outcome",
                    "independent_expected.outcome must be a non-empty string",
                ))
            if val_or_code is None or (isinstance(val_or_code, str) and not val_or_code.strip()):
                violations.append(_violation(
                    ERR_MERGED_EXPECTATION,
                    "independent_expected",
                    f"{cwhere}.independent_expected.value_or_code",
                    "independent_expected.value_or_code must be present",
                ))
            marker = _contains_merged_expectation_marker(indep)
            if marker is not None:
                violations.append(_violation(
                    ERR_MERGED_EXPECTATION,
                    "independent_expected",
                    f"{cwhere}.independent_expected",
                    f"independent_expected references RACE output (`{marker}`); must be derived independently",
                ))

        # RACE observed block
        race_obs = case.get("race_observed")
        if not isinstance(race_obs, dict):
            violations.append(_violation(
                ERR_DROPPED_CASE, "race_observed", f"{cwhere}.race_observed", "missing race_observed object"
            ))
        else:
            if race_obs.get("ace_impl") != "rust":
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.race_observed.ace_impl",
                    f"race_observed.ace_impl must be `rust`, got {race_obs.get('ace_impl')!r}",
                ))
            if not is_strict_int(race_obs.get("aace_invocations")) or race_obs.get("aace_invocations") != 0:
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.race_observed.aace_invocations",
                    f"RACE track leaked into AACE: aace_invocations={race_obs.get('aace_invocations')!r}",
                ))
            if race_obs.get("sdk_probed") is not False:
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.race_observed.sdk_probed",
                    f"RACE track must never probe AACE SDK: sdk_probed={race_obs.get('sdk_probed')!r}",
                ))
            if "race_invocations" in race_obs:
                if not is_strict_int(race_obs.get("race_invocations")) or race_obs["race_invocations"] < 1:
                    violations.append(_violation(
                        ERR_SILENT_FALLBACK,
                        "track_isolation",
                        f"{cwhere}.race_observed.race_invocations",
                        f"race_observed.race_invocations must be >= 1, got {race_obs.get('race_invocations')!r}",
                    ))
            if "source_sha256" in race_obs and race_obs["source_sha256"] != src_sha:
                violations.append(_violation(
                    "M85_PARITY_SOURCE_MISMATCH",
                    "determinism",
                    f"{cwhere}.race_observed.source_sha256",
                    "race_observed.source_sha256 disagrees with same_source_sha256",
                ))
            if "budget_profile" in race_obs and race_obs["budget_profile"] != budget_profile:
                violations.append(_violation(
                    "M85_PARITY_BUDGET_MISMATCH",
                    "determinism",
                    f"{cwhere}.race_observed.budget_profile",
                    "race_observed.budget_profile disagrees with case budget_profile",
                ))

        # AACE observed block
        aace_obs = case.get("aace_observed")
        if not isinstance(aace_obs, dict):
            violations.append(_violation(
                ERR_DROPPED_CASE, "aace_observed", f"{cwhere}.aace_observed", "missing aace_observed object"
            ))
        else:
            if aace_obs.get("ace_impl") != "auto":
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.aace_observed.ace_impl",
                    f"aace_observed.ace_impl must be `auto`, got {aace_obs.get('ace_impl')!r}",
                ))
            if not is_strict_int(aace_obs.get("race_invocations")) or aace_obs.get("race_invocations") != 0:
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.aace_observed.race_invocations",
                    f"AACE track silently fell back to RACE: race_invocations={aace_obs.get('race_invocations')!r}",
                ))
            if not is_strict_int(aace_obs.get("project_rs_invocations")) or aace_obs.get("project_rs_invocations") != 0:
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.aace_observed.project_rs_invocations",
                    f"AACE track invoked Rust project.rs: project_rs_invocations={aace_obs.get('project_rs_invocations')!r}",
                ))
            if not is_strict_int(aace_obs.get("aace_invocations")) or aace_obs.get("aace_invocations") < 1:
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "track_isolation",
                    f"{cwhere}.aace_observed.aace_invocations",
                    f"aace_observed.aace_invocations must be >= 1, got {aace_obs.get('aace_invocations')!r}",
                ))
            if "source_sha256" in aace_obs and aace_obs["source_sha256"] != src_sha:
                violations.append(_violation(
                    "M85_PARITY_SOURCE_MISMATCH",
                    "determinism",
                    f"{cwhere}.aace_observed.source_sha256",
                    "aace_observed.source_sha256 disagrees with same_source_sha256",
                ))
            if "budget_profile" in aace_obs and aace_obs["budget_profile"] != budget_profile:
                violations.append(_violation(
                    "M85_PARITY_BUDGET_MISMATCH",
                    "determinism",
                    f"{cwhere}.aace_observed.budget_profile",
                    "aace_observed.budget_profile disagrees with case budget_profile",
                ))

        # Parity class
        pclass = case.get("parity_class")
        if pclass not in VALID_PARITY_CLASSES:
            violations.append(_violation(
                "M85_PARITY_BAD_CLASS",
                "parity_class",
                f"{cwhere}.parity_class",
                f"invalid parity_class {pclass!r}; expected one of {VALID_PARITY_CLASSES}",
            ))

    if expected_case_ids is not None:
        missing_ids = sorted(expected_case_ids - seen_case_ids)
        for mid in missing_ids:
            violations.append(_violation(
                ERR_DROPPED_CASE,
                "completeness",
                f"report.cases[{mid}]",
                f"expected case_id `{mid}` was dropped or omitted from dual-track parity report",
            ))

    if "handwritten_syntax_on_disk" in report:
        violations.extend(
            _check_handwritten_record(report["handwritten_syntax_on_disk"], "report.handwritten_syntax_on_disk")
        )

    if repo_root is not None:
        violations.extend(_check_handwritten_disk(repo_root, "disk"))

    return violations


def validate_isolation_receipt(
    receipt: dict[str, Any],
    repo_root: Path | None = None,
) -> list[dict[str, str]]:
    """Strictly validate a `m85.a1-isolation-receipt/1` 8-step alternating switch receipt."""
    violations: list[dict[str, str]] = []
    if not isinstance(receipt, dict):
        return [_violation("M85_RECEIPT_BAD_ROOT", "schema", "receipt", "receipt must be a JSON object")]

    if receipt.get("schema") != A1_ISOLATION_RECEIPT_SCHEMA:
        violations.append(_violation(
            "M85_RECEIPT_BAD_SCHEMA",
            "schema",
            "receipt.schema",
            f"expected `{A1_ISOLATION_RECEIPT_SCHEMA}`, got {receipt.get('schema')!r}",
        ))
    if receipt.get("target_triple") != TARGET_TRIPLE:
        violations.append(_violation(
            "M85_RECEIPT_WRONG_TARGET",
            "target",
            "receipt.target_triple",
            f"expected `{TARGET_TRIPLE}`, got {receipt.get('target_triple')!r}",
        ))
    if receipt.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        violations.append(_violation(
            ERR_DEFAULT_NOT_RACE,
            "policy",
            "receipt.default_product_impl",
            f"default_product_impl must be `{DEFAULT_PRODUCT_IMPL}`, got {receipt.get('default_product_impl')!r}",
        ))
    if receipt.get("passed") is not True:
        violations.append(_violation(
            "M85_RECEIPT_NOT_PASSED",
            "verdict",
            "receipt.passed",
            f"receipt.passed must be true, got {receipt.get('passed')!r}",
        ))
    if not is_strict_int(receipt.get("symlinks_found")) or receipt.get("symlinks_found") != 0:
        violations.append(_violation(
            "M85_RECEIPT_SYMLINK_FOUND",
            "hygiene",
            "receipt.symlinks_found",
            f"symlinks_found must be 0, got {receipt.get('symlinks_found')!r}",
        ))

    baseline = receipt.get("baseline")
    violations.extend(_validate_baseline_block(baseline, "receipt.baseline"))
    if isinstance(baseline, dict):
        if baseline.get("freeze_manifest_valid") is not True:
            violations.append(_violation(
                "M85_RECEIPT_BASELINE_INVALID",
                "baseline",
                "receipt.baseline.freeze_manifest_valid",
                "PLAN-1516 freeze manifest validation must pass",
            ))
        if baseline.get("sdk_valid") is not True:
            violations.append(_violation(
                "M85_RECEIPT_BASELINE_INVALID",
                "baseline",
                "receipt.baseline.sdk_valid",
                "PLAN-1510 offline SDK validation must pass",
            ))

    cache_iso = receipt.get("cache_isolation")
    violations.extend(_validate_cache_isolation_block(cache_iso, "receipt.cache_isolation"))
    if isinstance(cache_iso, dict) and cache_iso.get("race_poison_ignored_by_aace") is not True:
        violations.append(_violation(
            ERR_CACHE_COLLISION,
            "cache_isolation",
            "receipt.cache_isolation.race_poison_ignored_by_aace",
            "AACE must ignore and leave untouched the RACE cache poison sentinel",
        ))

    steps = receipt.get("steps")
    if not isinstance(steps, list) or len(steps) != 8:
        violations.append(_violation(
            "M85_RECEIPT_STEPS_INCOMPLETE",
            "steps",
            "receipt.steps",
            f"expected exactly 8 steps, found {len(steps) if isinstance(steps, list) else type(steps).__name__}",
        ))
        steps_by_num: dict[int, dict[str, Any]] = {}
    else:
        steps_by_num = {}
        for idx, st in enumerate(steps, start=1):
            if not isinstance(st, dict):
                violations.append(_violation(
                    "M85_RECEIPT_BAD_STEP", "steps", f"receipt.steps[{idx}]", "step must be an object"
                ))
                continue
            snum = st.get("step")
            if snum != idx:
                violations.append(_violation(
                    "M85_RECEIPT_STEP_ORDER",
                    "steps",
                    f"receipt.steps[{idx - 1}].step",
                    f"expected step {idx}, got {snum!r}",
                ))
            if st.get("passed") is not True:
                violations.append(_violation(
                    "M85_RECEIPT_STEP_FAILED",
                    "steps",
                    f"receipt.steps[{idx}]",
                    f"step {idx} (`{st.get('name')}`) did not pass",
                ))
            if is_strict_int(snum):
                steps_by_num[snum] = st

    # Step 1: Omitted --ace-impl (default RACE)
    s1 = steps_by_num.get(1)
    if s1:
        if (
            s1.get("ace_impl") != "rust"
            or s1.get("origin") != "default_omitted"
            or s1.get("sdk_probed") is not False
            or s1.get("aace_invocations") != 0
            or not is_strict_int(s1.get("race_invocations"))
            or s1.get("race_invocations", 0) < 1
        ):
            violations.append(_violation(
                ERR_DEFAULT_NOT_RACE if s1.get("ace_impl") != "rust" else ERR_SILENT_FALLBACK,
                "step_1",
                "receipt.steps[1]",
                f"step 1 default RACE invariant violated: {s1}",
            ))

    # Step 2: Explicit --ace-impl=rust + RACE poison file
    s2 = steps_by_num.get(2)
    if s2:
        if (
            s2.get("ace_impl") != "rust"
            or s2.get("origin") != "cli_flag"
            or s2.get("sdk_probed") is not False
            or s2.get("aace_invocations") != 0
            or not is_strict_int(s2.get("race_invocations"))
            or s2.get("race_invocations", 0) < 1
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK, "step_2", "receipt.steps[2]", f"step 2 explicit RACE invariant violated: {s2}"
            ))
        if s2.get("poison_written") is not True or not is_hex64(s2.get("poison_sha256")):
            violations.append(_violation(
                ERR_CACHE_COLLISION, "step_2", "receipt.steps[2]", "step 2 must write a verified RACE poison file"
            ))

    # Step 3: Explicit --ace-impl=auto check + run + build on same source & cache root
    s3 = steps_by_num.get(3)
    if s3:
        ops = s3.get("ops")
        if not isinstance(ops, dict):
            violations.append(_violation("M85_RECEIPT_BAD_STEP", "step_3", "receipt.steps[3].ops", "missing ops dict"))
        else:
            for op_name in ("check", "run", "build"):
                op = ops.get(op_name)
                if not isinstance(op, dict):
                    violations.append(_violation(
                        "M85_RECEIPT_BAD_STEP", "step_3", f"receipt.steps[3].ops.{op_name}", f"missing op `{op_name}`"
                    ))
                    continue
                if (
                    op.get("ok") is not True
                    or op.get("ace_impl") != "auto"
                    or op.get("race_invocations") != 0
                    or op.get("project_rs_invocations") != 0
                    or not is_strict_int(op.get("aace_invocations"))
                    or op.get("aace_invocations", 0) < 1
                ):
                    violations.append(_violation(
                        ERR_SILENT_FALLBACK,
                        "step_3",
                        f"receipt.steps[3].ops.{op_name}",
                        f"AACE `{op_name}` isolation invariant violated: {op}",
                    ))
            run_op = ops.get("run") or {}
            if not is_strict_int(run_op.get("aav_live_allocs")) or run_op.get("aav_live_allocs") != 0:
                violations.append(_violation(
                    ERR_HANDLE_OR_ALLOC_LEAK,
                    "step_3",
                    "receipt.steps[3].ops.run.aav_live_allocs",
                    f"expected aav_live_allocs == 0, got {run_op.get('aav_live_allocs')!r}",
                ))
            build_op = ops.get("build") or {}
            if build_op.get("elf_static_aarch64") is not True:
                violations.append(_violation(
                    "M85_RECEIPT_BAD_ELF",
                    "step_3",
                    "receipt.steps[3].ops.build.elf_static_aarch64",
                    "built ELF must be static EM_AARCH64",
                ))
        if s3.get("cache_disjoint_from_race") is not True or s3.get("race_poison_untouched") is not True:
            violations.append(_violation(
                ERR_CACHE_COLLISION,
                "step_3",
                "receipt.steps[3]",
                "step 3 must prove cache disjointness and untouched RACE poison file",
            ))

    # Step 4: Invalid & conflicting selector fail-closed
    s4 = steps_by_num.get(4)
    if s4:
        for sub in ("bogus_selector", "conflicting_selector"):
            sub_rec = s4.get(sub)
            if not isinstance(sub_rec, dict):
                violations.append(_violation("M85_RECEIPT_BAD_STEP", "step_4", f"receipt.steps[4].{sub}", f"missing {sub}"))
                continue
            if (
                sub_rec.get("exit_code", 0) == 0
                or sub_rec.get("ok") is not False
                or sub_rec.get("race_invocations") != 0
                or sub_rec.get("aace_invocations") != 0
                or sub_rec.get("sdk_probed") is not False
            ):
                violations.append(_violation(
                    ERR_SILENT_FALLBACK,
                    "step_4",
                    f"receipt.steps[4].{sub}",
                    f"invalid selector `{sub}` must fail closed with 0 invocations: {sub_rec}",
                ))

    # Step 5: 1-byte tampered SDK fail-closed with zero fallback to RACE
    s5 = steps_by_num.get(5)
    if s5:
        if (
            s5.get("exit_code", 0) == 0
            or s5.get("ok") is not False
            or s5.get("race_invocations") != 0
            or s5.get("project_rs_invocations") != 0
            or s5.get("aace_invocations") != 0
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK,
                "step_5",
                "receipt.steps[5]",
                f"tampered SDK must fail closed without falling back to RACE: {s5}",
            ))

    # Step 6: Immediate switch back to RACE after AACE tamper failure
    s6 = steps_by_num.get(6)
    if s6:
        if (
            s6.get("ok") is not True
            or s6.get("ace_impl") != "rust"
            or s6.get("aace_invocations") != 0
            or s6.get("sdk_probed") is not False
            or not is_strict_int(s6.get("race_invocations"))
            or s6.get("race_invocations", 0) < 1
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK,
                "step_6",
                "receipt.steps[6]",
                f"RACE recovery after AACE tamper failure violated isolation: {s6}",
            ))

    # Step 7: Semantic error on both tracks, then clean restore & AACE run
    s7 = steps_by_num.get(7)
    if s7:
        race_err = s7.get("race_semantic_error") or {}
        aace_err = s7.get("aace_semantic_error") or {}
        restored = s7.get("restored_aace_run") or {}
        if (
            race_err.get("ok") is not False
            or race_err.get("verdict") != "diagnostics"
            or race_err.get("aace_invocations") != 0
            or race_err.get("sdk_probed") is not False
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK, "step_7", "receipt.steps[7].race_semantic_error",
                f"RACE semantic-error isolation violated: {race_err}",
            ))
        if (
            aace_err.get("ok") is not False
            or aace_err.get("verdict") != "diagnostics"
            or aace_err.get("race_invocations") != 0
            or aace_err.get("project_rs_invocations") != 0
            or not is_strict_int(aace_err.get("aace_invocations"))
            or aace_err.get("aace_invocations", 0) < 1
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK, "step_7", "receipt.steps[7].aace_semantic_error",
                f"AACE semantic-error isolation violated: {aace_err}",
            ))
        if (
            restored.get("ok") is not True
            or restored.get("race_invocations") != 0
            or restored.get("project_rs_invocations") != 0
            or not is_strict_int(restored.get("aace_invocations"))
            or restored.get("aace_invocations", 0) < 1
        ):
            violations.append(_violation(
                ERR_SILENT_FALLBACK, "step_7", "receipt.steps[7].restored_aace_run",
                f"restored AACE run failed or leaked: {restored}",
            ))
        if not is_strict_int(restored.get("aav_live_allocs")) or restored.get("aav_live_allocs") != 0:
            violations.append(_violation(
                ERR_HANDLE_OR_ALLOC_LEAK,
                "step_7",
                "receipt.steps[7].restored_aace_run.aav_live_allocs",
                f"restored AACE run leaked allocs: {restored.get('aav_live_allocs')!r}",
            ))

    # Step 8: auto-host-runtime tests + 5 handwritten SHA-256 + 0 symlinks
    s8 = steps_by_num.get(8)
    if s8:
        ace_impl_t = s8.get("ace_impl_tests") or {}
        aace_cli_t = s8.get("aace_cli_tests") or {}
        if (
            not is_strict_int(ace_impl_t.get("passed"))
            or ace_impl_t.get("passed", 0) < 1
            or ace_impl_t.get("failed") != 0
            or ace_impl_t.get("exit_code") != 0
        ):
            violations.append(_violation(
                "M85_RECEIPT_RUST_TESTS_FAILED", "step_8", "receipt.steps[8].ace_impl_tests",
                f"auto-host-runtime ace_impl tests did not pass cleanly: {ace_impl_t}",
            ))
        if (
            not is_strict_int(aace_cli_t.get("passed"))
            or aace_cli_t.get("passed", 0) < 1
            or aace_cli_t.get("failed") != 0
            or aace_cli_t.get("exit_code") != 0
        ):
            violations.append(_violation(
                "M85_RECEIPT_RUST_TESTS_FAILED", "step_8", "receipt.steps[8].aace_cli_tests",
                f"auto-host-runtime aace_cli tests did not pass cleanly: {aace_cli_t}",
            ))
        if s8.get("symlinks_found") != 0:
            violations.append(_violation(
                "M85_RECEIPT_SYMLINK_FOUND", "step_8", "receipt.steps[8].symlinks_found",
                f"step 8 reported symlinks_found={s8.get('symlinks_found')!r}",
            ))

    # Embedded parity report must satisfy `m85.dual-track-parity/1`
    parity_report = receipt.get("parity_report")
    if not isinstance(parity_report, dict):
        violations.append(_violation(
            "M85_RECEIPT_MISSING_PARITY", "parity_report", "receipt.parity_report",
            "receipt must embed a valid m85.dual-track-parity/1 report",
        ))
    else:
        for v in validate_dual_track_report(parity_report, repo_root=None):
            violations.append(_violation(v["code"], v["category"], f"receipt.parity_report->{v['where']}", v["detail"]))

    violations.extend(_check_handwritten_record(
        receipt.get("handwritten_syntax_on_disk"), "receipt.handwritten_syntax_on_disk"
    ))
    if repo_root is not None:
        violations.extend(_check_handwritten_disk(repo_root, "disk"))

    return violations


def validate_contract_doc(
    doc_path: Path,
    receipt: dict[str, Any] | None = None,
) -> list[dict[str, str]]:
    """Verify `docs/guides/m85-dual-track-contract.md` carries all frozen tokens and SHA-256 digests."""
    violations: list[dict[str, str]] = []
    if not doc_path.is_file():
        return [_violation("M85_DOC_MISSING", "doc", str(doc_path), "contract guide markdown is missing")]
    text = doc_path.read_text(encoding="utf-8", errors="replace")
    for token in REQUIRED_CONTRACT_DOC_TOKENS:
        if token not in text:
            violations.append(_violation(
                "M85_DOC_MISSING_TOKEN",
                "doc",
                doc_path.name,
                f"required token `{token}` missing from {doc_path.name}",
            ))
    for rel, expected_sha in EXPECTED_HANDWRITTEN_SHA256.items():
        if expected_sha not in text:
            violations.append(_violation(
                ERR_HANDWRITTEN_TAMPERED,
                "doc",
                f"{doc_path.name}:{rel}",
                f"full frozen SHA-256 `{expected_sha}` for `{rel}` missing from {doc_path.name}",
            ))
    if receipt is not None:
        sdk_dig = (receipt.get("baseline") or {}).get("sdk_digest")
        if isinstance(sdk_dig, str) and sdk_dig[:16] not in text:
            violations.append(_violation(
                "M85_DOC_DRIFT",
                "doc",
                doc_path.name,
                f"SDK digest prefix `{sdk_dig[:16]}` not recorded in {doc_path.name}",
            ))
        frz_sha = (receipt.get("baseline") or {}).get("freeze_manifest_sha256")
        if isinstance(frz_sha, str) and frz_sha[:16] not in text:
            violations.append(_violation(
                "M85_DOC_DRIFT",
                "doc",
                doc_path.name,
                f"freeze manifest SHA-256 prefix `{frz_sha[:16]}` not recorded in {doc_path.name}",
            ))
    return violations


# ---------------------------------------------------------------------------
# Live 8-Step Alternating Switch & Fault-Injection Runner (`--run`)
# ---------------------------------------------------------------------------


def _locate_cli_binary(explicit: Path | None, repo_root: Path) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"m8-aace-cli binary missing at {explicit}")
        return explicit.resolve()
    autostack_root = m8iso.find_autostack_root(repo_root)
    candidates: list[Path] = [
        repo_root / "target/debug/examples/m8-aace-cli",
        repo_root / "target/release/examples/m8-aace-cli",
    ]
    env_p = os.environ.get("AUTO_PLAN_ARTIFACTS")
    if env_p:
        candidates.append(Path(env_p) / "target/debug/examples/m8-aace-cli")
    if autostack_root is not None:
        candidates.append(autostack_root / "auto-lang/target/debug/examples/m8-aace-cli")
        candidates.append(autostack_root / "auto-lang/target/release/examples/m8-aace-cli")
    candidates.append(Path.home() / "autostack/auto-lang/target/debug/examples/m8-aace-cli")
    for cand in candidates:
        if cand.is_file():
            return cand.resolve()
    raise FileNotFoundError(
        "PREPARATION_REQUIRED: m8-aace-cli binary missing. "
        "Build offline with `cargo build --offline -p auto-lang-ace-host --example m8-aace-cli`."
    )


def _default_sdk_path(repo_root: Path) -> Path:
    autostack_root = m8iso.find_autostack_root(repo_root)
    if autostack_root is not None:
        cand = autostack_root / "plan-artifacts/plan-1510/sdk-v1"
        if cand.is_dir():
            return cand
    return Path.home() / "autostack/plan-artifacts/plan-1510/sdk-v1"


def _default_freeze_manifest_path(repo_root: Path) -> Path:
    autostack_root = m8iso.find_autostack_root(repo_root)
    if autostack_root is not None:
        cand = autostack_root / "plan-artifacts/plan-1516/m8-c2-final/m85-migration-freeze-manifest.json"
        if cand.is_file():
            return cand
    return Path.home() / "autostack/plan-artifacts/plan-1516/m8-c2-final/m85-migration-freeze-manifest.json"


def _run_cargo_lib_tests(repo_root: Path, filter_name: str, target_dir: Path) -> dict[str, Any]:
    env = os.environ.copy()
    env["CARGO_NET_OFFLINE"] = "true"
    env["RUSTC_WRAPPER"] = ""
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    env["CARGO_TARGET_DIR"] = str(target_dir)
    cmd = ["cargo", "test", "-p", "auto-host-runtime", "--offline", "--lib", filter_name]
    t0 = monotonic()
    proc = subprocess.run(cmd, cwd=str(repo_root), env=env, capture_output=True, text=True)
    wall = round(monotonic() - t0, 3)
    combined = proc.stdout + "\n" + proc.stderr
    m = CARGO_TEST_SUMMARY_RE.search(combined)
    passed = int(m.group(2)) if m else 0
    failed = int(m.group(3)) if m else -1
    ignored = int(m.group(4)) if m else 0
    return OrderedDict([
        ("command", " ".join(cmd)),
        ("exit_code", proc.returncode),
        ("passed", passed),
        ("failed", failed),
        ("ignored", ignored),
        ("wall_seconds", wall),
    ])


def _write_valid_dual_track_project(proj_dir: Path) -> tuple[str, dict[str, str]]:
    """Create a deterministic multi-module Auto project whose independent mathematical result is 42."""
    proj_dir.mkdir(parents=True, exist_ok=True)
    main_src = (
        "use app.util.compute\n"
        "fn main() int {\n"
        "    let base = 10\n"
        "    return compute(base, 4) + 2\n"
        "}\n"
    )
    util_src = (
        "pub fn compute(a int, b int) int {\n"
        "    var acc = 0\n"
        "    var i = 0\n"
        "    for (i < b) {\n"
        "        acc = acc + a\n"
        "        i = i + 1\n"
        "    }\n"
        "    return acc\n"
        "}\n"
    )
    (proj_dir / "main.at").write_text(main_src, encoding="utf-8")
    (proj_dir / "util.at").write_text(util_src, encoding="utf-8")
    return compute_project_source_sha256(proj_dir), {"main.at": main_src, "util.at": util_src}


def _write_semantic_error_util(proj_dir: Path) -> str:
    err_src = (
        "pub fn compute(a int, b int) int {\n"
        "    return undefined_m85_symbol + a + b\n"
        "}\n"
    )
    (proj_dir / "util.at").write_text(err_src, encoding="utf-8")
    return compute_project_source_sha256(proj_dir)


def run_a1_isolation_drill(
    out_dir: Path,
    *,
    cli_override: Path | None = None,
    sdk_path: Path | None = None,
    freeze_manifest_path: Path | None = None,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Execute the full 8-step alternating RACE <-> AACE switch & fault-injection drill."""
    drill_t0 = monotonic()
    repo_root = repo_root.resolve()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    cli_bin = _locate_cli_binary(cli_override, repo_root)
    sdk_dir = (sdk_path or _default_sdk_path(repo_root)).resolve()
    freeze_path = (freeze_manifest_path or _default_freeze_manifest_path(repo_root)).resolve()

    # 0. Validate PLAN-1516 freeze manifest & PLAN-1510 offline SDK (read-only)
    if not freeze_path.is_file():
        raise FileNotFoundError(f"PLAN-1516 freeze manifest missing at {freeze_path}")
    freeze_data = json.loads(freeze_path.read_text(encoding="utf-8"))
    freeze_errs = m8c2.validate_m85_freeze_manifest(freeze_data)
    if freeze_errs:
        raise RuntimeError(f"PLAN-1516 freeze manifest failed validation: {freeze_errs}")
    freeze_sha = sha256_file(freeze_path)

    sdk_val = m8sdk.validate_sdk_dir(sdk_dir)
    if not sdk_val.get("valid"):
        raise RuntimeError(f"PLAN-1510 offline SDK failed validation: {sdk_val.get('errors')}")
    sdk_manifest = json.loads((sdk_dir / m8sdk.SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    sdk_digest = sdk_manifest["sdk_digest"]
    sdk_version = sdk_manifest["sdk_version"]

    # Prepare clean workdir, project, and shared cache root
    work_dir = out_dir / "work"
    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True, exist_ok=True)

    proj_dir = work_dir / "dual-track-proj"
    valid_source_sha, valid_sources = _write_valid_dual_track_project(proj_dir)

    shared_cache_root = work_dir / "shared-cache-root"
    race_cache_dir = shared_cache_root / "race"
    aace_cache_root = shared_cache_root / "aace"
    race_cache_dir.mkdir(parents=True, exist_ok=True)
    aace_cache_root.mkdir(parents=True, exist_ok=True)

    budget_profile = "m85-a1-default-fuel-1000000"
    nonexistent_sdk = work_dir / "nonexistent-sdk-must-not-probe"

    steps: list[dict[str, Any]] = []

    # ------------------------------------------------------------------
    # Step 1: Omitted --ace-impl (default RACE) check
    # ------------------------------------------------------------------
    t0 = monotonic()
    rc1, rec1, stderr1 = m8sdk._run_cli(
        cli_bin,
        ["check", "--project", str(proj_dir), "--sdk-root", str(nonexistent_sdk)],
        work_dir,
    )
    step1_ok = (
        rc1 == 0
        and rec1.get("ok") is True
        and rec1.get("verdict") == "clean"
        and rec1.get("ace_impl") == "rust"
        and rec1.get("origin") == "default_omitted"
        and rec1.get("sdk_probed") is False
        and rec1.get("aace_invocations") == 0
        and rec1.get("race_invocations", 0) >= 1
    )
    steps.append(OrderedDict([
        ("step", 1),
        ("name", "default_omitted_race_check"),
        ("passed", step1_ok),
        ("exit_code", rc1),
        ("ok", rec1.get("ok")),
        ("verdict", rec1.get("verdict")),
        ("ace_impl", rec1.get("ace_impl")),
        ("origin", rec1.get("origin")),
        ("sdk_probed", rec1.get("sdk_probed")),
        ("race_invocations", rec1.get("race_invocations")),
        ("aace_invocations", rec1.get("aace_invocations")),
        ("wall_seconds", round(monotonic() - t0, 3)),
        ("stderr", stderr1.strip() if not step1_ok else ""),
    ]))

    # ------------------------------------------------------------------
    # Step 2: Explicit --ace-impl=rust check + write RACE cache poison sentinel
    # ------------------------------------------------------------------
    t0 = monotonic()
    rc2, rec2, stderr2 = m8sdk._run_cli(
        cli_bin,
        ["--ace-impl=rust", "check", "--project", str(proj_dir), "--sdk-root", str(nonexistent_sdk)],
        work_dir,
    )
    poison_path = race_cache_dir / TARGET_TRIPLE / "race-default" / "poison-sentinel.bin"
    poison_path.parent.mkdir(parents=True, exist_ok=True)
    poison_payload = b"M85-A1-RACE-CACHE-POISON-SENTINEL::MUST-NOT-BE-READ-BY-AACE\x00\xff\xfe\x01"
    poison_path.write_bytes(poison_payload)
    poison_sha = sha256_file(poison_path)
    step2_ok = (
        rc2 == 0
        and rec2.get("ok") is True
        and rec2.get("verdict") == "clean"
        and rec2.get("ace_impl") == "rust"
        and rec2.get("origin") == "cli_flag"
        and rec2.get("sdk_probed") is False
        and rec2.get("aace_invocations") == 0
        and rec2.get("race_invocations", 0) >= 1
        and poison_path.is_file()
    )
    steps.append(OrderedDict([
        ("step", 2),
        ("name", "explicit_race_check_and_cache_poison"),
        ("passed", step2_ok),
        ("exit_code", rc2),
        ("ok", rec2.get("ok")),
        ("verdict", rec2.get("verdict")),
        ("ace_impl", rec2.get("ace_impl")),
        ("origin", rec2.get("origin")),
        ("sdk_probed", rec2.get("sdk_probed")),
        ("race_invocations", rec2.get("race_invocations")),
        ("aace_invocations", rec2.get("aace_invocations")),
        ("poison_written", poison_path.is_file()),
        ("poison_path", str(poison_path)),
        ("poison_sha256", poison_sha),
        ("wall_seconds", round(monotonic() - t0, 3)),
        ("stderr", stderr2.strip() if not step2_ok else ""),
    ]))

    # ------------------------------------------------------------------
    # Step 3: Explicit --ace-impl=auto check + run + build --verify-run
    #         on SAME source & SAME shared-cache-root + live collision rejection probe
    # ------------------------------------------------------------------
    t0 = monotonic()
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(aace_cache_root),
        "--race-cache-dir", str(race_cache_dir),
    ]
    rc3_chk, rec3_chk, _ = m8sdk._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj_dir)], work_dir)
    rc3_run, rec3_run, _ = m8sdk._run_cli(cli_bin, [*common_auto, "run", "--project", str(proj_dir)], work_dir)
    built_elf = work_dir / "out-bin/dual-track-app.elf"
    rc3_bld, rec3_bld, _ = m8sdk._run_cli(
        cli_bin,
        [*common_auto, "build", "--project", str(proj_dir), "--out", str(built_elf), "--verify-run"],
        work_dir,
    )
    # Also probe live cache collision rejection when pointing AACE cache at RACE cache
    rc3_col, rec3_col, _ = m8sdk._run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(sdk_dir),
            "--cache-dir", str(race_cache_dir),
            "--race-cache-dir", str(race_cache_dir),
            "check", "--project", str(proj_dir),
        ],
        work_dir,
    )

    aace_actual_cache_dir = str(rec3_run.get("cache_dir") or rec3_chk.get("cache_dir") or "")
    cache_disjoint = bool(aace_actual_cache_dir) and not _paths_overlap(str(race_cache_dir), aace_actual_cache_dir)
    poison_after_sha = sha256_file(poison_path) if poison_path.is_file() else ""
    poison_untouched = poison_after_sha == poison_sha
    collision_rejected = (
        rc3_col != 0
        and rec3_col.get("ok") is False
        and (rec3_col.get("error") or {}).get("code") == "aace.cache/race-collision"
        and rec3_col.get("race_invocations") == 0
        and rec3_col.get("aace_invocations") == 0
    )

    def _compact_auto_op(rc: int, rec: dict[str, Any], extra: dict[str, Any] | None = None) -> dict[str, Any]:
        out: dict[str, Any] = OrderedDict([
            ("exit_code", rc),
            ("ok", rec.get("ok")),
            ("verdict", rec.get("verdict")),
            ("ace_impl", rec.get("ace_impl")),
            ("origin", rec.get("origin")),
            ("sdk_probed", rec.get("sdk_probed")),
            ("cache_key", rec.get("cache_key")),
            ("cache_dir", rec.get("cache_dir")),
            ("race_invocations", rec.get("race_invocations")),
            ("project_rs_invocations", rec.get("project_rs_invocations")),
            ("aace_invocations", rec.get("aace_invocations")),
        ])
        if extra:
            out.update(extra)
        return out

    op_chk = _compact_auto_op(rc3_chk, rec3_chk, {"hir_sha256": rec3_chk.get("hir_sha256")})
    op_run = _compact_auto_op(rc3_run, rec3_run, {
        "abc_sha256": rec3_run.get("abc_sha256"),
        "aav_status": rec3_run.get("aav_status"),
        "aav_result": rec3_run.get("aav_result"),
        "aav_steps": rec3_run.get("aav_steps"),
        "aav_live_allocs": rec3_run.get("aav_live_allocs"),
    })
    op_bld = _compact_auto_op(rc3_bld, rec3_bld, {
        "elf_sha256": rec3_bld.get("elf_sha256"),
        "elf_bytes": rec3_bld.get("elf_bytes"),
        "elf_static_aarch64": rec3_bld.get("elf_static_aarch64"),
        "verify_run_exit_code": rec3_bld.get("verify_run_exit_code"),
        "verify_run_result": rec3_bld.get("verify_run_result"),
    })

    step3_ok = (
        rc3_chk == 0 and rec3_chk.get("ok") is True and rec3_chk.get("verdict") == "clean"
        and rec3_chk.get("ace_impl") == "auto" and rec3_chk.get("race_invocations") == 0
        and rec3_chk.get("project_rs_invocations") == 0 and rec3_chk.get("aace_invocations", 0) >= 1
        and rc3_run == 0 and rec3_run.get("ok") is True and rec3_run.get("aav_result") == "i32:42"
        and rec3_run.get("aav_live_allocs") == 0 and rec3_run.get("race_invocations") == 0
        and rec3_run.get("project_rs_invocations") == 0 and rec3_run.get("aace_invocations", 0) >= 1
        and rc3_bld == 0 and rec3_bld.get("ok") is True and rec3_bld.get("elf_static_aarch64") is True
        and rec3_bld.get("verify_run_exit_code") == 42 and rec3_bld.get("race_invocations") == 0
        and rec3_bld.get("project_rs_invocations") == 0 and rec3_bld.get("aace_invocations", 0) >= 1
        and cache_disjoint
        and poison_untouched
        and collision_rejected
    )
    steps.append(OrderedDict([
        ("step", 3),
        ("name", "explicit_aace_check_run_build_same_source_and_cache_root"),
        ("passed", step3_ok),
        ("independent_expected_value", 42),
        ("cache_disjoint_from_race", cache_disjoint),
        ("race_poison_untouched", poison_untouched),
        ("race_poison_sha256_after", poison_after_sha),
        ("live_cache_collision_rejected", collision_rejected),
        ("live_cache_collision_code", (rec3_col.get("error") or {}).get("code")),
        ("ops", OrderedDict([
            ("check", op_chk),
            ("run", op_run),
            ("build", op_bld),
        ])),
        ("wall_seconds", round(monotonic() - t0, 3)),
    ]))

    # ------------------------------------------------------------------
    # Step 4: Invalid selector (`bogus`) and conflicting (`rust` + `auto`)
    # ------------------------------------------------------------------
    t0 = monotonic()
    rc4_bogus, rec4_bogus, _ = m8sdk._run_cli(
        cli_bin, ["--ace-impl=bogus", "check", "--project", str(proj_dir)], work_dir
    )
    rc4_conf, rec4_conf, _ = m8sdk._run_cli(
        cli_bin, ["--ace-impl=rust", "--ace-impl=auto", "check", "--project", str(proj_dir)], work_dir
    )
    bogus_ok = (
        rc4_bogus != 0
        and rec4_bogus.get("ok") is False
        and rec4_bogus.get("race_invocations") == 0
        and rec4_bogus.get("aace_invocations") == 0
        and rec4_bogus.get("sdk_probed") is False
        and (rec4_bogus.get("error") or {}).get("code") == "ace.impl/unknown"
    )
    conf_ok = (
        rc4_conf != 0
        and rec4_conf.get("ok") is False
        and rec4_conf.get("race_invocations") == 0
        and rec4_conf.get("aace_invocations") == 0
        and rec4_conf.get("sdk_probed") is False
        and (rec4_conf.get("error") or {}).get("code") == "ace.impl/conflict"
    )
    steps.append(OrderedDict([
        ("step", 4),
        ("name", "invalid_and_conflicting_selector_fail_closed"),
        ("passed", bogus_ok and conf_ok),
        ("bogus_selector", OrderedDict([
            ("exit_code", rc4_bogus),
            ("ok", rec4_bogus.get("ok")),
            ("error_code", (rec4_bogus.get("error") or {}).get("code")),
            ("race_invocations", rec4_bogus.get("race_invocations")),
            ("aace_invocations", rec4_bogus.get("aace_invocations")),
            ("sdk_probed", rec4_bogus.get("sdk_probed")),
        ])),
        ("conflicting_selector", OrderedDict([
            ("exit_code", rc4_conf),
            ("ok", rec4_conf.get("ok")),
            ("error_code", (rec4_conf.get("error") or {}).get("code")),
            ("race_invocations", rec4_conf.get("race_invocations")),
            ("aace_invocations", rec4_conf.get("aace_invocations")),
            ("sdk_probed", rec4_conf.get("sdk_probed")),
        ])),
        ("wall_seconds", round(monotonic() - t0, 3)),
    ]))

    # ------------------------------------------------------------------
    # Step 5: 1-byte tampered SDK copy in `$P/tmp` -> AACE fail-closed, 0 RACE fallback
    # ------------------------------------------------------------------
    t0 = monotonic()
    tmp_root = Path(os.environ.get("TMPDIR") or str(out_dir.parent / "tmp")).resolve()
    tmp_root.mkdir(parents=True, exist_ok=True)
    tampered_sdk = tmp_root / "m85-a1-tampered-sdk"
    if tampered_sdk.exists():
        shutil.rmtree(tampered_sdk)
    shutil.copytree(sdk_dir, tampered_sdk, symlinks=False)
    aav_bin = tampered_sdk / "bin/aav"
    raw_aav = bytearray(aav_bin.read_bytes())
    raw_aav[-1] ^= 0x01
    aav_bin.write_bytes(bytes(raw_aav))

    rc5, rec5, _ = m8sdk._run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(tampered_sdk),
            "--cache-dir", str(aace_cache_root),
            "--race-cache-dir", str(race_cache_dir),
            "run", "--project", str(proj_dir),
        ],
        work_dir,
    )
    step5_ok = (
        rc5 != 0
        and rec5.get("ok") is False
        and (rec5.get("error") or {}).get("code") == "aace.sdk/digest-mismatch"
        and rec5.get("race_invocations") == 0
        and rec5.get("project_rs_invocations") == 0
        and rec5.get("aace_invocations") == 0
    )
    steps.append(OrderedDict([
        ("step", 5),
        ("name", "tampered_sdk_1byte_fail_closed_zero_fallback"),
        ("passed", step5_ok),
        ("tampered_sdk_dir", str(tampered_sdk)),
        ("tampered_file", "bin/aav"),
        ("exit_code", rc5),
        ("ok", rec5.get("ok")),
        ("error_code", (rec5.get("error") or {}).get("code")),
        ("race_invocations", rec5.get("race_invocations")),
        ("project_rs_invocations", rec5.get("project_rs_invocations")),
        ("aace_invocations", rec5.get("aace_invocations")),
        ("wall_seconds", round(monotonic() - t0, 3)),
    ]))

    # ------------------------------------------------------------------
    # Step 6: Immediately switch back to --ace-impl=rust on SAME source & cache root
    # ------------------------------------------------------------------
    t0 = monotonic()
    rc6, rec6, stderr6 = m8sdk._run_cli(
        cli_bin,
        ["--ace-impl=rust", "check", "--project", str(proj_dir), "--sdk-root", str(tampered_sdk)],
        work_dir,
    )
    step6_ok = (
        rc6 == 0
        and rec6.get("ok") is True
        and rec6.get("verdict") == "clean"
        and rec6.get("ace_impl") == "rust"
        and rec6.get("origin") == "cli_flag"
        and rec6.get("sdk_probed") is False
        and rec6.get("aace_invocations") == 0
        and rec6.get("race_invocations", 0) >= 1
    )
    steps.append(OrderedDict([
        ("step", 6),
        ("name", "immediate_race_recovery_after_aace_tamper_failure"),
        ("passed", step6_ok),
        ("exit_code", rc6),
        ("ok", rec6.get("ok")),
        ("verdict", rec6.get("verdict")),
        ("ace_impl", rec6.get("ace_impl")),
        ("origin", rec6.get("origin")),
        ("sdk_probed", rec6.get("sdk_probed")),
        ("race_invocations", rec6.get("race_invocations")),
        ("aace_invocations", rec6.get("aace_invocations")),
        ("wall_seconds", round(monotonic() - t0, 3)),
        ("stderr", stderr6.strip() if not step6_ok else ""),
    ]))

    # ------------------------------------------------------------------
    # Step 7: Semantic error on BOTH tracks, then restore valid source & clean AACE run
    # ------------------------------------------------------------------
    t0 = monotonic()
    err_source_sha = _write_semantic_error_util(proj_dir)
    rc7_race, rec7_race, _ = m8sdk._run_cli(
        cli_bin, ["--ace-impl=rust", "check", "--project", str(proj_dir)], work_dir
    )
    rc7_aace, rec7_aace, _ = m8sdk._run_cli(
        cli_bin, [*common_auto, "check", "--project", str(proj_dir)], work_dir
    )
    # Restore clean valid source and verify SHA matches original
    (proj_dir / "util.at").write_text(valid_sources["util.at"], encoding="utf-8")
    restored_source_sha = compute_project_source_sha256(proj_dir)
    rc7_restored, rec7_restored, _ = m8sdk._run_cli(
        cli_bin, [*common_auto, "run", "--project", str(proj_dir)], work_dir
    )

    race_err_ok = (
        rc7_race != 0
        and rec7_race.get("ok") is False
        and rec7_race.get("verdict") == "diagnostics"
        and len(rec7_race.get("diagnostics") or []) >= 1
        and rec7_race.get("ace_impl") == "rust"
        and rec7_race.get("aace_invocations") == 0
        and rec7_race.get("sdk_probed") is False
        and rec7_race.get("race_invocations", 0) >= 1
    )
    aace_err_ok = (
        rc7_aace != 0
        and rec7_aace.get("ok") is False
        and rec7_aace.get("verdict") == "diagnostics"
        and len(rec7_aace.get("diagnostics") or []) >= 1
        and rec7_aace.get("ace_impl") == "auto"
        and rec7_aace.get("race_invocations") == 0
        and rec7_aace.get("project_rs_invocations") == 0
        and rec7_aace.get("aace_invocations", 0) >= 1
    )
    restored_ok = (
        restored_source_sha == valid_source_sha
        and rc7_restored == 0
        and rec7_restored.get("ok") is True
        and rec7_restored.get("aav_status") == "OK"
        and rec7_restored.get("aav_result") == "i32:42"
        and rec7_restored.get("aav_live_allocs") == 0
        and rec7_restored.get("race_invocations") == 0
        and rec7_restored.get("project_rs_invocations") == 0
        and rec7_restored.get("aace_invocations", 0) >= 1
    )
    steps.append(OrderedDict([
        ("step", 7),
        ("name", "dual_track_semantic_error_isolation_and_clean_recovery"),
        ("passed", race_err_ok and aace_err_ok and restored_ok),
        ("error_source_sha256", err_source_sha),
        ("restored_source_sha256", restored_source_sha),
        ("race_semantic_error", OrderedDict([
            ("exit_code", rc7_race),
            ("ok", rec7_race.get("ok")),
            ("verdict", rec7_race.get("verdict")),
            ("diagnostics_count", len(rec7_race.get("diagnostics") or [])),
            ("first_diag_code", (rec7_race.get("diagnostics") or [{}])[0].get("code")),
            ("ace_impl", rec7_race.get("ace_impl")),
            ("sdk_probed", rec7_race.get("sdk_probed")),
            ("race_invocations", rec7_race.get("race_invocations")),
            ("aace_invocations", rec7_race.get("aace_invocations")),
        ])),
        ("aace_semantic_error", OrderedDict([
            ("exit_code", rc7_aace),
            ("ok", rec7_aace.get("ok")),
            ("verdict", rec7_aace.get("verdict")),
            ("diagnostics_count", len(rec7_aace.get("diagnostics") or [])),
            ("first_diag_code", (rec7_aace.get("diagnostics") or [{}])[0].get("code")),
            ("ace_impl", rec7_aace.get("ace_impl")),
            ("race_invocations", rec7_aace.get("race_invocations")),
            ("project_rs_invocations", rec7_aace.get("project_rs_invocations")),
            ("aace_invocations", rec7_aace.get("aace_invocations")),
        ])),
        ("restored_aace_run", OrderedDict([
            ("exit_code", rc7_restored),
            ("ok", rec7_restored.get("ok")),
            ("verdict", rec7_restored.get("verdict")),
            ("aav_status", rec7_restored.get("aav_status")),
            ("aav_result", rec7_restored.get("aav_result")),
            ("aav_live_allocs", rec7_restored.get("aav_live_allocs")),
            ("race_invocations", rec7_restored.get("race_invocations")),
            ("project_rs_invocations", rec7_restored.get("project_rs_invocations")),
            ("aace_invocations", rec7_restored.get("aace_invocations")),
        ])),
        ("wall_seconds", round(monotonic() - t0, 3)),
    ]))

    # ------------------------------------------------------------------
    # Step 8: auto-host-runtime ace_impl & aace_cli tests + 5 handwritten SHA-256 + 0 symlinks
    # ------------------------------------------------------------------
    t0 = monotonic()
    cargo_target = Path(
        os.environ.get("CARGO_TARGET_DIR")
        or (str(Path(os.environ["AUTO_PLAN_ARTIFACTS"]) / "target") if os.environ.get("AUTO_PLAN_ARTIFACTS") else str(out_dir.parent / "target"))
    ).resolve()
    ace_impl_res = _run_cargo_lib_tests(repo_root, "ace_impl", cargo_target)
    aace_cli_res = _run_cargo_lib_tests(repo_root, "aace_cli", cargo_target)
    hw_disk = verify_handwritten_syntax_on_disk(repo_root)
    symlinks = count_symlinks(out_dir) + count_symlinks(tampered_sdk)

    step8_ok = (
        ace_impl_res["exit_code"] == 0 and ace_impl_res["passed"] > 0 and ace_impl_res["failed"] == 0
        and aace_cli_res["exit_code"] == 0 and aace_cli_res["passed"] > 0 and aace_cli_res["failed"] == 0
        and hw_disk["all_unchanged"] is True
        and len(symlinks) == 0
    )
    steps.append(OrderedDict([
        ("step", 8),
        ("name", "auto_host_runtime_tests_handwritten_integrity_and_symlink_audit"),
        ("passed", step8_ok),
        ("ace_impl_tests", ace_impl_res),
        ("aace_cli_tests", aace_cli_res),
        ("handwritten_all_unchanged", hw_disk["all_unchanged"]),
        ("symlinks_found", len(symlinks)),
        ("wall_seconds", round(monotonic() - t0, 3)),
    ]))

    # Clean up temporary tampered SDK after symlink check? Keep or remove; removing avoids stale clutter,
    # or keeping is fine since it has 0 symlinks. Let's keep it cleanly under $P/tmp/m85-a1-tampered-sdk.

    # Build embedded `m85.dual-track-parity/1` report from real live drill observations
    baseline_block = OrderedDict([
        ("freeze_manifest_schema", FREEZE_MANIFEST_SCHEMA),
        ("freeze_manifest_path", str(freeze_path)),
        ("freeze_manifest_sha256", freeze_sha),
        ("freeze_manifest_valid", True),
        ("sdk_manifest_schema", SDK_MANIFEST_SCHEMA),
        ("sdk_root", str(sdk_dir)),
        ("sdk_version", sdk_version),
        ("sdk_digest", sdk_digest),
        ("sdk_valid", True),
    ])

    cache_iso_block = OrderedDict([
        ("shared_with_race", False),
        ("shared_cache_root", str(shared_cache_root)),
        ("race_cache_namespace", f"cache/race/{TARGET_TRIPLE}/race-default"),
        ("aace_cache_namespace", f"cache/aace/{TARGET_TRIPLE}/{sdk_digest[:12]}"),
        ("race_cache_dir", str(race_cache_dir)),
        ("aace_cache_dir", aace_actual_cache_dir),
        ("race_poison_ignored_by_aace", poison_untouched),
    ])

    parity_report = OrderedDict([
        ("schema", DUAL_TRACK_PARITY_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("plan_id", "PLAN-1517"),
        ("station", "M8.5-A"),
        ("target_triple", TARGET_TRIPLE),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("baseline", OrderedDict([
            ("freeze_manifest_schema", FREEZE_MANIFEST_SCHEMA),
            ("freeze_manifest_sha256", freeze_sha),
            ("sdk_manifest_schema", SDK_MANIFEST_SCHEMA),
            ("sdk_digest", sdk_digest),
        ])),
        ("cache_isolation", OrderedDict([
            ("shared_with_race", False),
            ("race_cache_namespace", f"cache/race/{TARGET_TRIPLE}/race-default"),
            ("aace_cache_namespace", f"cache/aace/{TARGET_TRIPLE}/{sdk_digest[:12]}"),
            ("race_cache_dir", str(race_cache_dir)),
            ("aace_cache_dir", aace_actual_cache_dir),
        ])),
        ("cases_expected", 2),
        ("cases_dropped", 0),
        ("cases", [
            OrderedDict([
                ("case_id", "a1_multimodule_compute_42"),
                ("same_source_sha256", valid_source_sha),
                ("budget_profile", budget_profile),
                ("independent_expected", OrderedDict([
                    ("outcome", "clean_and_value"),
                    ("value_or_code", 42),
                    ("derivation", "10 * 4 + 2 = 42 from mathematical spec"),
                ])),
                ("race_observed", OrderedDict([
                    ("ace_impl", rec2.get("ace_impl")),
                    ("origin", rec2.get("origin")),
                    ("outcome", rec2.get("verdict")),
                    ("ok", rec2.get("ok")),
                    ("sdk_probed", rec2.get("sdk_probed")),
                    ("race_invocations", rec2.get("race_invocations")),
                    ("aace_invocations", rec2.get("aace_invocations")),
                    ("source_sha256", valid_source_sha),
                    ("budget_profile", budget_profile),
                ])),
                ("aace_observed", OrderedDict([
                    ("ace_impl", rec3_run.get("ace_impl")),
                    ("origin", rec3_run.get("origin")),
                    ("outcome", "clean_and_value"),
                    ("check_verdict", rec3_chk.get("verdict")),
                    ("aav_result", rec3_run.get("aav_result")),
                    ("aav_live_allocs", rec3_run.get("aav_live_allocs")),
                    ("elf_exit_code", rec3_bld.get("verify_run_exit_code")),
                    ("elf_static_aarch64", rec3_bld.get("elf_static_aarch64")),
                    ("race_invocations", rec3_run.get("race_invocations")),
                    ("project_rs_invocations", rec3_run.get("project_rs_invocations")),
                    ("aace_invocations", rec3_run.get("aace_invocations")),
                    ("source_sha256", valid_source_sha),
                    ("budget_profile", budget_profile),
                ])),
                ("parity_class", "EXACT_MATCH"),
            ]),
            OrderedDict([
                ("case_id", "a1_semantic_unresolved_symbol"),
                ("same_source_sha256", err_source_sha),
                ("budget_profile", budget_profile),
                ("independent_expected", OrderedDict([
                    ("outcome", "diagnostics"),
                    ("value_or_code", "unresolved_identifier"),
                    ("derivation", "undefined_m85_symbol is unbound in module app.util"),
                ])),
                ("race_observed", OrderedDict([
                    ("ace_impl", rec7_race.get("ace_impl")),
                    ("origin", rec7_race.get("origin")),
                    ("outcome", rec7_race.get("verdict")),
                    ("diagnostics_count", len(rec7_race.get("diagnostics") or [])),
                    ("first_diag_code", (rec7_race.get("diagnostics") or [{}])[0].get("code")),
                    ("sdk_probed", rec7_race.get("sdk_probed")),
                    ("race_invocations", rec7_race.get("race_invocations")),
                    ("aace_invocations", rec7_race.get("aace_invocations")),
                    ("source_sha256", err_source_sha),
                    ("budget_profile", budget_profile),
                ])),
                ("aace_observed", OrderedDict([
                    ("ace_impl", rec7_aace.get("ace_impl")),
                    ("origin", rec7_aace.get("origin")),
                    ("outcome", rec7_aace.get("verdict")),
                    ("diagnostics_count", len(rec7_aace.get("diagnostics") or [])),
                    ("first_diag_code", (rec7_aace.get("diagnostics") or [{}])[0].get("code")),
                    ("race_invocations", rec7_aace.get("race_invocations")),
                    ("project_rs_invocations", rec7_aace.get("project_rs_invocations")),
                    ("aace_invocations", rec7_aace.get("aace_invocations")),
                    ("source_sha256", err_source_sha),
                    ("budget_profile", budget_profile),
                ])),
                ("parity_class", "EXACT_MATCH"),
            ]),
        ]),
        ("handwritten_syntax_on_disk", hw_disk),
    ])

    all_steps_passed = all(s["passed"] is True for s in steps)
    receipt = OrderedDict([
        ("schema", A1_ISOLATION_RECEIPT_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("plan_id", "PLAN-1517"),
        ("spec_delta", "SD-1517-01"),
        ("station", "M8.5-A"),
        ("target_triple", TARGET_TRIPLE),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine()),
            ("python_version", platform.python_version()),
        ])),
        ("cli_binary", str(cli_bin)),
        ("passed", all_steps_passed),
        ("symlinks_found", len(symlinks)),
        ("total_wall_seconds", round(monotonic() - drill_t0, 3)),
        ("baseline", baseline_block),
        ("cache_isolation", cache_iso_block),
        ("steps", steps),
        ("parity_report", parity_report),
        ("handwritten_syntax_on_disk", hw_disk),
    ])

    # Self-validate with our own strict validators before writing!
    self_violations = validate_isolation_receipt(receipt, repo_root=repo_root)
    if self_violations:
        receipt["passed"] = False
        receipt["self_validation_violations"] = self_violations

    receipt_path = out_dir / "a1-isolation-receipt.json"
    write_json(receipt_path, receipt)
    write_json(out_dir / "a1-parity-report.json", parity_report)

    # Final symlink check after writing receipts
    final_symlinks = count_symlinks(out_dir)
    if final_symlinks:
        receipt["passed"] = False
        receipt["symlinks_found"] = len(final_symlinks)
        write_json(receipt_path, receipt)

    return receipt


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--run", action="store_true", help="run live 8-step alternating switch & isolation drill")
    group.add_argument("--validate-parity", type=Path, metavar="JSON",
                       help="validate a m85.dual-track-parity/1 JSON file")
    group.add_argument("--validate-isolation", type=Path, metavar="JSON",
                       help="validate a m85.a1-isolation-receipt/1 JSON file")
    group.add_argument("--verify-doc", type=Path, metavar="MD",
                       help="verify docs/guides/m85-dual-track-contract.md tokens and SHA-256 digests")

    parser.add_argument("--out", type=Path, help="output directory for --run")
    parser.add_argument("--cli", type=Path, default=None, help="explicit path to m8-aace-cli executable")
    parser.add_argument("--sdk", type=Path, default=None, help="explicit path to offline m8.aace-sdk/1 directory")
    parser.add_argument("--freeze-manifest", type=Path, default=None,
                        help="explicit path to PLAN-1516 m85-migration-freeze-manifest.json")
    parser.add_argument("--repo", type=Path, default=REPO_ROOT, help="auto-lang repository root")
    parser.add_argument("--no-disk-check", action="store_true",
                        help="skip on-disk 5-file handwritten syntax check during --validate-*")
    args = parser.parse_args(argv)

    repo_root = None if args.no_disk_check else args.repo.resolve()

    if args.run:
        if args.out is None:
            parser.error("--run requires --out <dir>")
        receipt = run_a1_isolation_drill(
            args.out,
            cli_override=args.cli,
            sdk_path=args.sdk,
            freeze_manifest_path=args.freeze_manifest,
            repo_root=args.repo,
        )
        receipt_path = args.out.resolve() / "a1-isolation-receipt.json"
        s8 = receipt["steps"][7]
        summary = OrderedDict([
            ("schema", receipt["schema"]),
            ("passed", receipt["passed"]),
            ("receipt_path", str(receipt_path)),
            ("receipt_sha256", sha256_file(receipt_path)),
            ("steps_passed", sum(1 for s in receipt["steps"] if s["passed"])),
            ("steps_total", len(receipt["steps"])),
            ("symlinks_found", receipt["symlinks_found"]),
            ("handwritten_all_unchanged", receipt["handwritten_syntax_on_disk"]["all_unchanged"]),
            ("ace_impl_tests_passed", s8["ace_impl_tests"]["passed"]),
            ("aace_cli_tests_passed", s8["aace_cli_tests"]["passed"]),
            ("total_wall_seconds", receipt["total_wall_seconds"]),
        ])
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        return 0 if receipt["passed"] else 1

    if args.validate_parity is not None:
        data = json.loads(args.validate_parity.read_text(encoding="utf-8"))
        violations = validate_dual_track_report(data, repo_root=repo_root)
        if not violations:
            print(f"m85_dual_track_gate --validate-parity: PASS ({args.validate_parity})")
            return 0
        print(f"m85_dual_track_gate --validate-parity: FAIL ({len(violations)} violations)")
        for v in violations:
            print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")
        return 1

    if args.validate_isolation is not None:
        data = json.loads(args.validate_isolation.read_text(encoding="utf-8"))
        violations = validate_isolation_receipt(data, repo_root=repo_root)
        if not violations:
            print(f"m85_dual_track_gate --validate-isolation: PASS ({args.validate_isolation})")
            return 0
        print(f"m85_dual_track_gate --validate-isolation: FAIL ({len(violations)} violations)")
        for v in violations:
            print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")
        return 1

    if args.verify_doc is not None:
        violations = validate_contract_doc(args.verify_doc)
        if not violations:
            print(f"m85_dual_track_gate --verify-doc: PASS ({args.verify_doc})")
            return 0
        print(f"m85_dual_track_gate --verify-doc: FAIL ({len(violations)} violations)")
        for v in violations:
            print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")
        return 1

    return 2


if __name__ == "__main__":
    raise SystemExit(main())
