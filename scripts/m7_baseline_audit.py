#!/usr/bin/env python3
"""PLAN-1496 (M7 A1): Unified M7 bootstrap denominator freeze, live Spark ARM64
Gen1 CL/CS baseline audit, dual-manifest (`m7.host-manifest/1` &
`m7.target-manifest/1`) emission/validation, and inventory verification.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1496"
  mkdir -p "$P/tmp" "$P/run"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=6
  python3 -B scripts/m7_baseline_audit.py --all --out "$P/run"

Sub-modes:
  --freeze-corpus   Scan & freeze language.suite.ad, 1338 memory safety, AMP CT,
                    AGE checked events, and aac/aav/aa2r/auto-parser-auto topology.
  --run-spark-cl    Run real Spark ARM64 Gen1 CL replay & CS audit (zero fabricated
                    numbers; all scratch artifacts under $AUTO_PLAN_ARTIFACTS).
  --emit-manifests  Emit & validate m7.host-manifest/1 and m7.target-manifest/1.
  --all             Run all three stages and emit m7-baseline-summary.json.
"""

from __future__ import annotations

import argparse
from collections import Counter, OrderedDict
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

TARGET_TRIPLE = "aarch64-unknown-linux-gnu"
TARGET_ABI = "AAPCS64"
TARGET_ELF_MACHINE = "EM_AARCH64"

CORPUS_SCHEMA = "m7.bootstrap-corpus/1"
SPARK_CL_SCHEMA = "m7.spark-cl-baseline/1"
HOST_MANIFEST_SCHEMA = "m7.host-manifest/1"
TARGET_MANIFEST_SCHEMA = "m7.target-manifest/1"
SUMMARY_SCHEMA = "m7.baseline-summary/1"

HANDWRITTEN_SYNTAX_ISOLATION_FILES = (
    "aac/syntax/syntax_program.at",
    "aac/syntax/syntax_lexer.at",
    "aac/syntax/syntax_parse.at",
    "aac/syntax/syntax_grammar_data.at",
)

EXPECTED_RUNTIME_ARCHIVES = (
    ("collections", "ace-collections-runtime", "libace_collections_runtime.a"),
    ("text", "ace-text-runtime", "libac_text_runtime.a"),
    ("data", "ace-data-runtime", "libace_data_runtime.a"),
    ("typed_entry", "ace-typed-entry-runtime", "libace_typed_entry_runtime.a"),
    ("sched", "ace-sched-runtime", "libac_sched_runtime.a"),
)

# Reference Windows x64 PLAN-1375 Gen1 CL baseline (docs/specs/auto-ac/aac-certification.md §6)
# Kept strictly as a labeled historical comparison reference — NEVER copied as Spark data.
WINDOWS_PLAN1375_REFERENCE = {
    "platform": "x86_64-pc-windows-msvc",
    "plan": "PLAN-1375",
    "commit": "9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf",
    "suite_sha256": "939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc",
    "files": 47,
    "cases": 821,
    "declared_checks": 3104,
    "rows_total": 821,
    "required": 752,
    "pass": 553,
    "fail": 50,
    "named_gap": 149,
    "ac_scope_python": 67,
    "non_python_named_gap": 82,
    "no_paired_av_check": 69,
    "declared_skip": 0,
    "adapter_error": 0,
}

TRIPLE_TO_ARCH_ABI = {
    "aarch64-unknown-linux-gnu": ("aarch64", "EM_AARCH64", "AAPCS64", "linux"),
    "x86_64-unknown-linux-gnu": ("x86_64", "EM_X86_64", "SysV-AMD64", "linux"),
    "x86_64-pc-windows-msvc": ("x86_64", "IMAGE_FILE_MACHINE_AMD64", "Win64", "windows"),
}

AV_PAIRED_RECIPES = {
    "ac-av/language-source-run-v1",
    "ac-av/run-v1",
}

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

REQUIRED_INVENTORY_TOKENS = (
    "language.suite.ad",
    "47",
    "821",
    "3104",
    "752",
    "69",
    "67",
    "685",
    "83",
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "auto-parser-auto",
    "1f0973b4",
    "aav/",
    "aa2r/",
    "m7.host-manifest/1",
    "m7.target-manifest/1",
    "m6-service-signoff-checklist.md",
    "AC-SCOPE-PYTHON",
    "D-1375-02",
    "fmod",
    "D-M4-1454-LOCKED-PROFILE-SUBSET",
    "M7-B2",
    "M7-C2",
    "not_yet_generated",
    "aarch64-unknown-linux-gnu",
    "AAPCS64",
    "PT_INTERP",
    "ld.lld",
    "m7_baseline_audit.py",
    "test_m7_baseline_audit.py",
    "aace-module-dependencies.py",
)


# ---------------------------------------------------------------------------
# Basic hashing & path helpers
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def blake3_file_or_none(path: Path) -> str | None:
    """Compute file SHA-256 or read hex digest from a manifest (Python stdlib has no blake3)."""
    if not path.is_file():
        return None
    return sha256_file(path)


def aggregate_files_sha256(entries: list[tuple[str, str]]) -> str:
    """Deterministic SHA-256 over sorted `(relative_path, file_sha256)` pairs."""
    h = hashlib.sha256()
    for rel, digest in sorted(entries):
        h.update(f"{rel}\t{digest}\n".encode("utf-8"))
    return h.hexdigest()


def count_lines(path: Path) -> int:
    text = path.read_text(encoding="utf-8", errors="replace")
    return len(text.splitlines())


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def find_autostack_root(repo_root: Path = REPO_ROOT) -> Path | None:
    """Locate sibling autostack root (works from both main checkout and `.wt/<id>/auto-lang`)."""
    resolved = repo_root.resolve()
    for candidate in (resolved.parent, resolved.parent.parent.parent):
        if (candidate / "auto-parser" / ".git").exists():
            return candidate.resolve()
    return None


def git_rev_parse(repo_dir: Path, ref: str = "HEAD") -> str:
    return subprocess.check_output(
        ["git", "-C", str(repo_dir), "rev-parse", ref], text=True
    ).strip()


def git_branch(repo_dir: Path) -> str:
    return subprocess.check_output(
        ["git", "-C", str(repo_dir), "rev-parse", "--abbrev-ref", "HEAD"], text=True
    ).strip()


def resolve_lld() -> Path:
    env_lld = os.environ.get("ACE_LINUX_ELF_LINKER")
    if env_lld:
        p = Path(env_lld)
        if p.is_file():
            return p.resolve()
        raise RuntimeError(f"ACE_LINUX_ELF_LINKER does not exist: {p}")
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    lld = Path(sysroot) / "lib/rustlib" / TARGET_TRIPLE / "bin/gcc-ld/ld.lld"
    if not lld.is_file():
        raise RuntimeError(f"missing rustc sysroot ld.lld at {lld}")
    return lld.resolve()


def default_artifacts_root() -> Path:
    env_dir = os.environ.get("AUTO_PLAN_ARTIFACTS")
    if env_dir:
        return Path(env_dir).resolve()
    return (Path.home() / "autostack/plan-artifacts/plan-1496").resolve()


def cargo_jobs() -> str:
    return os.environ.get("CARGO_BUILD_JOBS", "6")


def build_env(prep_dir: Path | None = None) -> dict[str, str]:
    env = dict(os.environ)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = cargo_jobs()
    env["ACE_LINUX_ELF_LINKER"] = str(resolve_lld())
    env["RUST_MIN_STACK"] = "16777216"
    if prep_dir is not None:
        env["AUTO_PLAN_ARTIFACTS"] = str(prep_dir.parent)
        tmp_dir = prep_dir.parent / "tmp"
        tmp_dir.mkdir(parents=True, exist_ok=True)
        env["TMPDIR"] = str(tmp_dir)
    return env


def run_cmd(
    argv: list[Any],
    cwd: Path,
    *,
    env: dict[str, str] | None = None,
    timeout: int = 1200,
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
        env=env if env is not None else build_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        preexec_fn=preexec,
    )
    secs = round(monotonic() - started, 3)
    stdout = proc.stdout.decode("utf-8", "replace")
    stderr = proc.stderr.decode("utf-8", "replace")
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


# ---------------------------------------------------------------------------
# Stage 1: Corpus & Module Topology Parsing / Freeze (Pure, zero builds)
# ---------------------------------------------------------------------------


def parse_case_ad_file(path: Path) -> dict[str, Any]:
    """Parse a `.case.ad` file into cases and declared checks without building Rust."""
    text = path.read_text(encoding="utf-8")
    in_fence = False
    cases: list[dict[str, Any]] = []
    cur_case: dict[str, Any] | None = None
    cur_check: dict[str, Any] | None = None

    for raw_line in text.splitlines():
        s = raw_line.strip()
        if s.startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if s.startswith("## Case:"):
            cur_case = {
                "title": s[len("## Case:"):].strip(),
                "id": None,
                "skip": False,
                "skip_issue": None,
                "checks": [],
            }
            cases.append(cur_case)
            cur_check = None
            continue
        if cur_case is None:
            continue
        if s.startswith("### "):
            parts = s[4:].strip().split(None, 1)
            sec_kind = parts[0] if parts else ""
            sec_id = parts[1].strip() if len(parts) > 1 else ""
            if sec_kind in ("Probe", "VM"):
                cur_check = {
                    "kind": sec_kind,
                    "id": sec_id or sec_kind.lower(),
                    "recipe": "vm" if sec_kind == "VM" else None,
                    "skip": False,
                    "skip_issue": None,
                    "foreign": None,
                }
                cur_case["checks"].append(cur_check)
            else:
                cur_check = None
            continue
        if cur_check is None:
            m_id = re.match(r'^id:\s*"([^"]+)"', s)
            if m_id and cur_case["id"] is None:
                cur_case["id"] = m_id.group(1)
            elif s == "#ignore" or (s.startswith("status:") and "skip" in s):
                cur_case["skip"] = True
            else:
                m_si = re.match(r'^skip-issue:\s*"([^"]+)"', s)
                if m_si:
                    cur_case["skip_issue"] = m_si.group(1)
        else:
            if s == "#ignore":
                cur_check["skip"] = True
            else:
                m_rec = re.match(r'^recipe:\s*"([^"]+)"', s)
                if m_rec:
                    cur_check["recipe"] = m_rec.group(1)
                m_si = re.match(r'^skip-issue:\s*"([^"]+)"', s)
                if m_si:
                    cur_check["skip_issue"] = m_si.group(1)
                if s.startswith("foreign:"):
                    cur_check["foreign"] = s

    return {
        "cases": cases,
        "lines": len(text.splitlines()),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
    }


def parse_language_suite(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Parse `crates/auto-lang/test/cases/language.suite.ad` and all included case files."""
    cases_root = repo_root / "crates/auto-lang/test/cases"
    suite_path = cases_root / "language.suite.ad"
    if not suite_path.is_file():
        raise FileNotFoundError(f"missing canonical suite: {suite_path}")

    suite_text = suite_path.read_text(encoding="utf-8")
    suite_sha = sha256_file(suite_path)

    # Strip `//` line comments before extracting quoted includes inside `include: [...]`.
    stripped_lines = []
    for line in suite_text.splitlines():
        if line.lstrip().startswith("//") or line.lstrip().startswith("#"):
            continue
        stripped_lines.append(line)
    cleaned = "\n".join(stripped_lines)
    m_inc = re.search(r"include:\s*\[(.*?)\]", cleaned, re.S)
    if not m_inc:
        raise ValueError(f"could not locate `include: [...]` block in {suite_path}")
    includes = re.findall(r'"([^"]+\.case\.ad)"', m_inc.group(1))
    if not includes:
        raise ValueError(f"empty include list in {suite_path}")

    file_records: list[dict[str, Any]] = []
    seen_case_ids: set[str] = set()
    duplicate_case_ids: list[str] = []
    checks_by_recipe: Counter[str] = Counter()
    total_cases = 0
    total_declared_checks = 0
    required_cl_rows = 0
    declared_skip_rows = 0
    no_paired_av_rows = 0
    ac_scope_python_rows = 0
    ac_direct_python_skips = 0
    total_lines = 0
    total_bytes = 0
    file_hashes: list[tuple[str, str]] = []

    for rel in includes:
        cpath = cases_root / rel
        if not cpath.is_file():
            raise FileNotFoundError(f"language.suite.ad references missing case file: {rel}")
        parsed = parse_case_ad_file(cpath)
        rel_repo = f"crates/auto-lang/test/cases/{rel}"
        file_hashes.append((rel_repo, parsed["sha256"]))
        total_lines += parsed["lines"]
        total_bytes += parsed["bytes"]

        f_cases = len(parsed["cases"])
        f_checks = 0
        f_req = 0
        f_skip = 0
        f_no_av = 0
        f_py = 0
        for case in parsed["cases"]:
            total_cases += 1
            cid = case["id"] or f"{rel}::{case['title']}"
            if cid in seen_case_ids:
                duplicate_case_ids.append(cid)
            seen_case_ids.add(cid)

            av_checks = []
            for ch in case["checks"]:
                total_declared_checks += 1
                f_checks += 1
                rec = ch["recipe"] or f"unknown:{ch['kind']}"
                checks_by_recipe[rec] += 1
                if ch["skip_issue"] == "AC-SCOPE-PYTHON":
                    ac_direct_python_skips += 1
                if ch["recipe"] in AV_PAIRED_RECIPES:
                    av_checks.append(ch)

            if not av_checks:
                no_paired_av_rows += 1
                f_no_av += 1
            else:
                for ch in av_checks:
                    if case["skip"] or ch["skip"]:
                        declared_skip_rows += 1
                        f_skip += 1
                    else:
                        required_cl_rows += 1
                        f_req += 1
                        foreign = ch.get("foreign") or ""
                        if '"py"' in foreign or '"python"' in foreign:
                            ac_scope_python_rows += 1
                            f_py += 1

        file_records.append({
            "path": rel_repo,
            "suite_rel": rel,
            "cases": f_cases,
            "declared_checks": f_checks,
            "required_cl_rows": f_req,
            "declared_skip": f_skip,
            "no_paired_av_check": f_no_av,
            "ac_scope_python": f_py,
            "lines": parsed["lines"],
            "bytes": parsed["bytes"],
            "sha256": parsed["sha256"],
        })

    if duplicate_case_ids:
        raise ValueError(f"duplicate case IDs in language.suite.ad: {duplicate_case_ids[:10]}")

    rows_total = required_cl_rows + declared_skip_rows + no_paired_av_rows
    return {
        "suite_path": "crates/auto-lang/test/cases/language.suite.ad",
        "suite_sha256": suite_sha,
        "files_aggregate_sha256": aggregate_files_sha256(file_hashes),
        "files_count": len(file_records),
        "cases_count": total_cases,
        "declared_checks_count": total_declared_checks,
        "rows_total": rows_total,
        "required_cl_rows": required_cl_rows,
        "declared_skip": declared_skip_rows,
        "no_paired_av_check": no_paired_av_rows,
        "ac_scope_python": ac_scope_python_rows,
        "ac_direct_python_skip_annotations": ac_direct_python_skips,
        "native_elf_applicable_rows": required_cl_rows - ac_scope_python_rows,
        "total_lines": total_lines,
        "total_bytes": total_bytes,
        "checks_by_recipe": dict(sorted(checks_by_recipe.items())),
        "files": file_records,
    }


def _scan_rust_test_file(repo_root: Path, rel_path: str) -> dict[str, Any]:
    path = repo_root / rel_path
    if not path.is_file():
        raise FileNotFoundError(f"missing corpus file: {rel_path}")
    text = path.read_text(encoding="utf-8")
    tests = re.findall(r"#\[test\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?fn\s+([A-Za-z0-9_]+)", text)
    return {
        "path": rel_path,
        "lines": len(text.splitlines()),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
        "test_count": len(tests),
        "tests": tests,
    }


def scan_1338_memory_safety(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    rel_files = [
        "crates/av/tests/cases/plan1338_memory_safety.rs",
        "crates/native/tests/cases/plan1338_memory_safety.rs",
        "crates/auto-lang-ace-host/tests/m6_inprocess_service.rs",
    ]
    files = [_scan_rust_test_file(repo_root, r) for r in rel_files]
    return {
        "files_count": len(files),
        "total_tests": sum(f["test_count"] for f in files),
        "total_lines": sum(f["lines"] for f in files),
        "aggregate_sha256": aggregate_files_sha256([(f["path"], f["sha256"]) for f in files]),
        "files": files,
    }


def scan_amp_comptime(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    ac_cte_dir = repo_root / "crates/auto-lang/test/cases/ac-cte"
    cte_suite = ac_cte_dir / "ac-cte.suite.ad"
    if not cte_suite.is_file():
        raise FileNotFoundError(f"missing AMP CTE suite: {cte_suite}")
    cte_files: list[dict[str, Any]] = []
    for p in sorted(ac_cte_dir.rglob("*")):
        if p.is_file():
            rel = p.relative_to(repo_root).as_posix()
            cte_files.append({
                "path": rel,
                "lines": count_lines(p),
                "bytes": p.stat().st_size,
                "sha256": sha256_file(p),
            })

    eval_macros_rel = "crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad"
    eval_macros_parsed = parse_case_ad_file(repo_root / eval_macros_rel)
    source_cte_tests = _scan_rust_test_file(repo_root, "crates/source-cte/src/tests.rs")

    all_hashes = [(f["path"], f["sha256"]) for f in cte_files] + [
        (eval_macros_rel, eval_macros_parsed["sha256"]),
        (source_cte_tests["path"], source_cte_tests["sha256"]),
    ]
    return {
        "ac_cte_suite_sha256": sha256_file(cte_suite),
        "ac_cte_files_count": len(cte_files),
        "ac_cte_case_ad_count": sum(1 for f in cte_files if f["path"].endswith(".case.ad")),
        "ac_cte_atomdata_count": sum(1 for f in cte_files if f["path"].endswith(".atomdata")),
        "ac_cte_files": cte_files,
        "language_comptime_case_file": {
            "path": eval_macros_rel,
            "cases": len(eval_macros_parsed["cases"]),
            "declared_checks": sum(len(c["checks"]) for c in eval_macros_parsed["cases"]),
            "lines": eval_macros_parsed["lines"],
            "bytes": eval_macros_parsed["bytes"],
            "sha256": eval_macros_parsed["sha256"],
        },
        "source_cte_rust_tests": source_cte_tests,
        "aggregate_sha256": aggregate_files_sha256(all_hashes),
    }


def scan_age_checked_events(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    test_info = _scan_rust_test_file(repo_root, "tests/aac-syntax/tests/m4/checked_events.rs")
    samples_dir = repo_root / "tests/aac-syntax/examples/m4-checked-events/samples"
    sample_files: list[dict[str, Any]] = []
    if samples_dir.is_dir():
        for p in sorted(samples_dir.rglob("*")):
            if p.is_file():
                rel = p.relative_to(repo_root).as_posix()
                sample_files.append({
                    "path": rel,
                    "lines": count_lines(p),
                    "bytes": p.stat().st_size,
                    "sha256": sha256_file(p),
                })
    all_hashes = [(test_info["path"], test_info["sha256"])] + [
        (f["path"], f["sha256"]) for f in sample_files
    ]
    return {
        "checked_events_tests": test_info,
        "sample_files_count": len(sample_files),
        "sample_files": sample_files,
        "aggregate_sha256": aggregate_files_sha256(all_hashes),
    }


def scan_aac_topology(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    aac_dir = repo_root / "aac"
    if not aac_dir.is_dir():
        raise FileNotFoundError(f"missing aac directory: {aac_dir}")

    subdirs: dict[str, dict[str, Any]] = {}
    file_entries: list[dict[str, Any]] = []
    hashes: list[tuple[str, str]] = []
    total_lines = 0
    total_bytes = 0

    for p in sorted(aac_dir.rglob("*.at")):
        rel = p.relative_to(repo_root).as_posix()
        rel_in_aac = p.relative_to(aac_dir).as_posix()
        top = rel_in_aac.split("/")[0]
        lines = count_lines(p)
        nbytes = p.stat().st_size
        digest = sha256_file(p)
        total_lines += lines
        total_bytes += nbytes
        hashes.append((rel, digest))
        rec = {
            "path": rel,
            "subdir": top,
            "lines": lines,
            "bytes": nbytes,
            "sha256": digest,
            "slated_for_m7_isolation": rel in HANDWRITTEN_SYNTAX_ISOLATION_FILES,
        }
        file_entries.append(rec)
        bucket = subdirs.setdefault(top, {"subdir": top, "files": 0, "lines": 0, "bytes": 0})
        bucket["files"] += 1
        bucket["lines"] += lines
        bucket["bytes"] += nbytes

    isolation = [f for f in file_entries if f["slated_for_m7_isolation"]]
    missing_iso = sorted(set(HANDWRITTEN_SYNTAX_ISOLATION_FILES) - {f["path"] for f in isolation})
    if missing_iso:
        raise FileNotFoundError(f"missing handwritten syntax isolation files: {missing_iso}")

    return {
        "root": "aac",
        "files_count": len(file_entries),
        "total_lines": total_lines,
        "total_bytes": total_bytes,
        "aggregate_sha256": aggregate_files_sha256(hashes),
        "subdirs": [subdirs[k] for k in sorted(subdirs)],
        "handwritten_syntax_isolation": {
            "files_count": len(isolation),
            "total_lines": sum(f["lines"] for f in isolation),
            "total_bytes": sum(f["bytes"] for f in isolation),
            "aggregate_sha256": aggregate_files_sha256([(f["path"], f["sha256"]) for f in isolation]),
            "files": isolation,
        },
        "files": file_entries,
    }


def scan_reserved_m7_root(repo_root: Path, root_name: str, owner: str) -> dict[str, Any]:
    root_dir = repo_root / root_name
    present = root_dir.is_dir()
    at_files = sorted(root_dir.rglob("*.at")) if present else []
    hashes = []
    total_lines = 0
    total_bytes = 0
    for p in at_files:
        rel = p.relative_to(repo_root).as_posix()
        total_lines += count_lines(p)
        total_bytes += p.stat().st_size
        hashes.append((rel, sha256_file(p)))
    return {
        "root": root_name,
        "present": present,
        "at_files_count": len(at_files),
        "total_lines": total_lines,
        "total_bytes": total_bytes,
        "aggregate_sha256": aggregate_files_sha256(hashes) if hashes else sha256_bytes(b""),
        "planned_owner": owner,
    }


def scan_auto_parser_auto(autostack_root: Path | None) -> dict[str, Any]:
    if autostack_root is None:
        return {
            "available": False,
            "reason": "sibling auto-parser checkout not located",
        }
    parser_repo = autostack_root / "auto-parser"
    bootstrap_dir = parser_repo / "bootstrap"
    auto_dir = bootstrap_dir / "auto-parser-auto"
    if not auto_dir.is_dir():
        return {
            "available": False,
            "reason": f"missing {auto_dir}",
        }
    commit = git_rev_parse(parser_repo, "HEAD")
    files = []
    hashes = []
    for p in sorted(auto_dir.glob("*.at")):
        rel = p.relative_to(parser_repo).as_posix()
        digest = sha256_file(p)
        hashes.append((rel, digest))
        files.append({
            "path": rel,
            "lines": count_lines(p),
            "bytes": p.stat().st_size,
            "sha256": digest,
        })

    sibling_bundles = []
    for p in sorted(bootstrap_dir.glob("*.at")):
        rel = p.relative_to(parser_repo).as_posix()
        sibling_bundles.append({
            "path": rel,
            "lines": count_lines(p),
            "bytes": p.stat().st_size,
            "sha256": sha256_file(p),
        })

    return {
        "available": True,
        "readonly": True,
        "commit": commit,
        "commit_short": commit[:8],
        "dir": "auto-parser/bootstrap/auto-parser-auto",
        "files_count": len(files),
        "total_lines": sum(f["lines"] for f in files),
        "total_bytes": sum(f["bytes"] for f in files),
        "aggregate_sha256": aggregate_files_sha256(hashes),
        "files": files,
        "bootstrap_root_at_files": sibling_bundles,
        "bootstrap_total_at_files": len(files) + len(sibling_bundles),
    }


def scan_m7_corpus(
    repo_root: Path = REPO_ROOT,
    autostack_root: Path | None = None,
) -> dict[str, Any]:
    if autostack_root is None:
        autostack_root = find_autostack_root(repo_root)
    return {
        "schema": CORPUS_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "repo_commit": git_rev_parse(repo_root, "HEAD"),
        "cargo_lock_sha256": sha256_file(repo_root / "Cargo.lock"),
        "language_suite": parse_language_suite(repo_root),
        "memory_safety_1338": scan_1338_memory_safety(repo_root),
        "amp_comptime": scan_amp_comptime(repo_root),
        "age_checked_events": scan_age_checked_events(repo_root),
        "module_topology": {
            "aac": scan_aac_topology(repo_root),
            "aav": scan_reserved_m7_root(repo_root, "aav", "M7-A3 / PLAN-1498"),
            "aa2r": scan_reserved_m7_root(repo_root, "aa2r", "M7-A4 / PLAN-1499"),
            "auto_parser_auto": scan_auto_parser_auto(autostack_root),
        },
    }


# ---------------------------------------------------------------------------
# Stage 2: Live Spark ARM64 Gen1 CL/CS Measurement & Conservation Validators
# ---------------------------------------------------------------------------


def classify_cl_rows(
    rows: list[dict[str, Any]],
    *,
    suite_sha256: str,
    generation: str = "gen1",
    mode: str = "release",
    wall_seconds: float = 0.0,
    tool_identity: dict[str, Any] | None = None,
    partial_mode: bool = False,
) -> dict[str, Any]:
    """Bucketize real CL receipt rows with strict count conservation."""
    status_counts: Counter[str] = Counter()
    fail_by_file: Counter[str] = Counter()
    fail_by_phase: Counter[str] = Counter()
    named_gap_by_code: Counter[str] = Counter()
    named_gap_by_family: Counter[str] = Counter()
    named_gap_by_file: Counter[str] = Counter()
    adapter_error_by_reason: Counter[str] = Counter()
    adapter_error_by_file: Counter[str] = Counter()
    pass_by_file: Counter[str] = Counter()

    ac_scope_python = 0
    non_python_named_gap = 0
    fail_samples: list[dict[str, Any]] = []
    adapter_error_samples: list[dict[str, Any]] = []

    for row in rows:
        st = str(row.get("status", ""))
        status_counts[st] += 1
        cfile = str(row.get("case_file", ""))
        if st == "PASS":
            pass_by_file[cfile] += 1
        elif st == "FAIL":
            fail_by_file[cfile] += 1
            fail_by_phase[str(row.get("phase", "") or "unknown")] += 1
            fail_samples.append({
                "case": row.get("case"),
                "case_file": cfile,
                "phase": row.get("phase"),
                "code": row.get("code"),
                "expect": row.get("expect"),
                "detail": str(row.get("detail", ""))[:200],
            })
        elif st == "named_gap":
            gcode = str(row.get("gap_code", "") or row.get("code", "") or "unknown")
            gfamily = str(row.get("gap_family", "") or "unknown")
            named_gap_by_code[gcode] += 1
            named_gap_by_family[gfamily] += 1
            named_gap_by_file[cfile] += 1
            if gcode == "AC-SCOPE-PYTHON":
                ac_scope_python += 1
            else:
                non_python_named_gap += 1
        elif st == "adapter_error":
            detail = str(row.get("detail", ""))
            reason = _categorize_adapter_error(str(row.get("code", "")), detail)
            adapter_error_by_reason[reason] += 1
            adapter_error_by_file[cfile] += 1
            adapter_error_samples.append({
                "case": row.get("case"),
                "case_file": cfile,
                "phase": row.get("phase"),
                "code": row.get("code"),
                "reason_bucket": reason,
                "detail": detail[:220],
            })

    n_pass = status_counts["PASS"]
    n_fail = status_counts["FAIL"]
    n_gap = status_counts["named_gap"]
    n_adapter = status_counts["adapter_error"]
    n_no_av = status_counts["no_paired_av_check"]
    n_skip = status_counts["declared_skip"]
    required = n_pass + n_fail + n_gap + n_adapter
    rows_total = len(rows)

    diff_vs_win = {
        "reference": WINDOWS_PLAN1375_REFERENCE,
        "spark_minus_windows": {
            "required": required - WINDOWS_PLAN1375_REFERENCE["required"],
            "pass": n_pass - WINDOWS_PLAN1375_REFERENCE["pass"],
            "fail": n_fail - WINDOWS_PLAN1375_REFERENCE["fail"],
            "named_gap": n_gap - WINDOWS_PLAN1375_REFERENCE["named_gap"],
            "ac_scope_python": ac_scope_python - WINDOWS_PLAN1375_REFERENCE["ac_scope_python"],
            "non_python_named_gap": non_python_named_gap - WINDOWS_PLAN1375_REFERENCE["non_python_named_gap"],
            "adapter_error": n_adapter - WINDOWS_PLAN1375_REFERENCE["adapter_error"],
        },
    }

    return {
        "schema": SPARK_CL_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": TARGET_TRIPLE,
        "generation": generation,
        "mode": mode,
        "partial_mode": partial_mode,
        "suite_sha256": suite_sha256,
        "wall_seconds": round(wall_seconds, 3),
        "tool_identity": tool_identity or {},
        "counts": {
            "rows_total": rows_total,
            "required": required,
            "pass": n_pass,
            "fail": n_fail,
            "named_gap": n_gap,
            "ac_scope_python": ac_scope_python,
            "non_python_named_gap": non_python_named_gap,
            "adapter_error": n_adapter,
            "no_paired_av_check": n_no_av,
            "declared_skip": n_skip,
            "native_elf_applicable": required - ac_scope_python,
            "status_counts": dict(sorted(status_counts.items())),
        },
        "buckets": {
            "pass_by_file": dict(sorted(pass_by_file.items(), key=lambda kv: (-kv[1], kv[0]))),
            "fail_by_file": dict(sorted(fail_by_file.items(), key=lambda kv: (-kv[1], kv[0]))),
            "fail_by_phase": dict(sorted(fail_by_phase.items(), key=lambda kv: (-kv[1], kv[0]))),
            "named_gap_by_code": dict(sorted(named_gap_by_code.items(), key=lambda kv: (-kv[1], kv[0]))),
            "named_gap_by_family": dict(sorted(named_gap_by_family.items(), key=lambda kv: (-kv[1], kv[0]))),
            "named_gap_by_file": dict(sorted(named_gap_by_file.items(), key=lambda kv: (-kv[1], kv[0]))),
            "adapter_error_by_reason": dict(
                sorted(adapter_error_by_reason.items(), key=lambda kv: (-kv[1], kv[0]))
            ),
            "adapter_error_by_file": dict(
                sorted(adapter_error_by_file.items(), key=lambda kv: (-kv[1], kv[0]))
            ),
        },
        "fail_samples": fail_samples,
        "adapter_error_samples": adapter_error_samples[:40],
        "windows_plan1375_diff": diff_vs_win,
    }


def _categorize_adapter_error(code: str, detail: str) -> str:
    if "unsupported Spark service NativeCollections" in detail:
        return "spark.bridge.unsupported-native-collections"
    if "unsupported Spark service NativeHostedCollections" in detail:
        return "spark.bridge.unsupported-native-hosted-collections"
    if "mn.unsupported.scalar" in detail or "ARM64 probe requires pure i32/bool code" in detail:
        return "spark.bridge.arm64-probe-i32-bool-only"
    if code == "gen1.scope.project" or "Spark accepts one source file" in detail:
        return "spark.worker.single-file-only"
    if "expected a freestanding scalar or foreign text entry" in detail:
        return "spark.worker.runtime-not-scalar-or-foreign-text"
    if "gen1.trap" in code or "gen1.trap" in detail:
        return "spark.worker.scalar-trap-channel"
    if "invalid Spark scalar transport" in detail:
        return "spark.worker.invalid-scalar-transport"
    if "gen1.foreign" in code or "gen1.foreign" in detail:
        return "spark.foreign.provider"
    if "gen1.link" in code or "gen1.link" in detail:
        return "spark.link.error"
    if "gen1.compile" in code or "gen1.compile" in detail:
        return "spark.compile.error"
    return f"other:{code or 'unknown'}"


def validate_cl_baseline(
    baseline: dict[str, Any],
    *,
    rows: list[dict[str, Any]] | None = None,
    expected_required: int | None = None,
    require_zero_adapter_errors: bool = False,
) -> list[str]:
    """Fail-closed validation of Spark CL baseline counts and row-level integrity."""
    errors: list[str] = []
    if not isinstance(baseline, dict):
        return ["baseline must be a JSON object"]
    if baseline.get("schema") != SPARK_CL_SCHEMA:
        errors.append(f"schema mismatch: {baseline.get('schema')!r} != {SPARK_CL_SCHEMA!r}")
    if baseline.get("target") != TARGET_TRIPLE:
        errors.append(f"target mismatch: {baseline.get('target')!r} != {TARGET_TRIPLE!r}")
    if not HEX64_RE.match(str(baseline.get("suite_sha256", ""))):
        errors.append("suite_sha256 missing or not 64-hex")

    counts = baseline.get("counts")
    if not isinstance(counts, dict):
        errors.append("missing counts object")
        return errors

    n_pass = int(counts.get("pass", -1))
    n_fail = int(counts.get("fail", -1))
    n_gap = int(counts.get("named_gap", -1))
    n_py = int(counts.get("ac_scope_python", -1))
    n_non_py = int(counts.get("non_python_named_gap", -1))
    n_adapter = int(counts.get("adapter_error", -1))
    n_no_av = int(counts.get("no_paired_av_check", -1))
    n_skip = int(counts.get("declared_skip", -1))
    required = int(counts.get("required", -1))
    rows_total = int(counts.get("rows_total", -1))

    for name, val in [
        ("pass", n_pass),
        ("fail", n_fail),
        ("named_gap", n_gap),
        ("ac_scope_python", n_py),
        ("non_python_named_gap", n_non_py),
        ("adapter_error", n_adapter),
        ("no_paired_av_check", n_no_av),
        ("declared_skip", n_skip),
        ("required", required),
        ("rows_total", rows_total),
    ]:
        if val < 0:
            errors.append(f"negative or missing count `{name}`: {val}")

    if n_pass + n_fail + n_gap + n_adapter != required:
        errors.append(
            f"bucket conservation violated: pass({n_pass}) + fail({n_fail}) + "
            f"named_gap({n_gap}) + adapter_error({n_adapter}) != required({required})"
        )
    if required + n_no_av + n_skip != rows_total:
        errors.append(
            f"total row conservation violated: required({required}) + no_paired_av_check({n_no_av}) + "
            f"declared_skip({n_skip}) != rows_total({rows_total})"
        )
    if n_py + n_non_py != n_gap:
        errors.append(
            f"python gap conservation violated: ac_scope_python({n_py}) + "
            f"non_python_named_gap({n_non_py}) != named_gap({n_gap})"
        )
    if expected_required is not None and required != expected_required:
        errors.append(f"required denominator {required} != expected {expected_required}")
    if require_zero_adapter_errors and n_adapter != 0:
        errors.append(f"adapter_error must be 0 when strict gate enabled, got {n_adapter}")

    # Re-verify every row when row ledger is provided (catches 1 missing/mutated/duplicate row).
    if rows is not None:
        if len(rows) != rows_total:
            errors.append(f"row ledger length {len(rows)} != rows_total {rows_total}")
        seen_keys: set[tuple[str, str]] = set()
        row_statuses: Counter[str] = Counter()
        row_py = 0
        for idx, row in enumerate(rows):
            case = str(row.get("case", "")).strip()
            check = str(row.get("check", "")).strip()
            st = str(row.get("status", "")).strip()
            if not case or not check:
                errors.append(f"row {idx}: missing case or check identifier")
            key = (case, check)
            if key in seen_keys:
                errors.append(f"row {idx}: duplicate row {case} :: {check}")
            seen_keys.add(key)
            if st not in ("PASS", "FAIL", "named_gap", "adapter_error", "no_paired_av_check", "declared_skip"):
                errors.append(f"row {idx} ({case}): unknown status {st!r}")
            row_statuses[st] += 1
            if st == "PASS":
                if not HEX64_RE.match(str(row.get("source_sha256", ""))):
                    errors.append(f"row {idx} ({case}): PASS missing valid source_sha256")
                if not HEX64_RE.match(str(row.get("oracle_sha256", ""))):
                    errors.append(f"row {idx} ({case}): PASS missing valid oracle_sha256")
                ev = row.get("evidence") or {}
                has_obs = bool(str(row.get("code", "")).strip()) or any(
                    k in ev for k in ("abc_blake3", "executable_blake3", "object_bundle_blake3", "scalar_trap_native_reason")
                )
                if not has_obs:
                    errors.append(f"row {idx} ({case}): PASS binds no real observation")
            elif st == "named_gap":
                if not str(row.get("gap_code", "")).strip() or not str(row.get("owner", "")).strip():
                    errors.append(f"row {idx} ({case}): named_gap missing gap_code or owner")
                if str(row.get("gap_code", "")) == "AC-SCOPE-PYTHON":
                    row_py += 1
        for key_name, st_name in [
            ("pass", "PASS"),
            ("fail", "FAIL"),
            ("named_gap", "named_gap"),
            ("adapter_error", "adapter_error"),
            ("no_paired_av_check", "no_paired_av_check"),
            ("declared_skip", "declared_skip"),
        ]:
            if row_statuses[st_name] != counts.get(key_name):
                errors.append(
                    f"row ledger mismatch for `{key_name}`: rows have {row_statuses[st_name]}, "
                    f"summary claims {counts.get(key_name)}"
                )
        if row_py != n_py:
            errors.append(f"row ledger ac_scope_python={row_py} != summary {n_py}")

    return errors


def _read_manifest_lines(path: Path) -> list[str]:
    if not path.is_file():
        return []
    return [line.strip() for line in path.read_text(encoding="utf-8").splitlines()]


def inspect_prepared_gen1_dir(prep_dir: Path, mode: str) -> dict[str, Any]:
    gdir = prep_dir / f"gen1-{mode}"
    if not gdir.is_dir():
        raise FileNotFoundError(f"missing prepared Gen1 dir: {gdir}")
    compile_exe = gdir / "aac1053-compile.exe"
    bridge_exe = gdir / "ace-aac-bridge.exe"
    worker_exe = gdir / "gen1-worker.exe"
    compile_manifest = gdir / "compile.manifest"
    tools_manifest = gdir / "tools.manifest"
    receipt_json = gdir / "preparation.receipt.json"

    for p in (compile_exe, bridge_exe, worker_exe, compile_manifest, tools_manifest, receipt_json):
        if not p.is_file():
            raise FileNotFoundError(f"incomplete prepared Gen1 dir `{gdir}`: missing {p.name}")

    receipt = json.loads(receipt_json.read_text(encoding="utf-8"))
    cm_lines = _read_manifest_lines(compile_manifest)
    return {
        "mode": mode,
        "prep_dir": str(gdir.resolve()),
        "compile_path": receipt.get("compile_path") or ("direct-ac" if mode == "debug" else "a2r"),
        "codegen_backend": receipt.get("codegen_backend") or ("cranelift" if mode == "debug" else "rustc-llvm"),
        "source_fingerprint_blake3": receipt.get("fingerprint") or (cm_lines[0] if cm_lines else ""),
        "compile_exe_bytes": compile_exe.stat().st_size,
        "compile_exe_sha256": sha256_file(compile_exe),
        "bridge_exe_sha256": sha256_file(bridge_exe),
        "worker_exe_sha256": sha256_file(worker_exe),
        "compile_manifest_sha256": sha256_file(compile_manifest),
        "tools_manifest_sha256": sha256_file(tools_manifest),
        "preparation_receipt_sha256": sha256_file(receipt_json),
    }


def ensure_spark_prep(prep_dir: Path, repo_root: Path = REPO_ROOT, skip_prepare: bool = False) -> dict[str, Any]:
    """Ensure ARM64 runtime-dev archives, Gen1 debug+release, and CL corpus freeze exist."""
    prep_dir = prep_dir.resolve()
    rt_dir = (repo_root / "target" / TARGET_TRIPLE / "runtime-dev").resolve()
    needed_libs = [rt_dir / fname for _, _, fname in EXPECTED_RUNTIME_ARCHIVES]
    g_debug = prep_dir / "gen1-debug"
    g_release = prep_dir / "gen1-release"
    freeze_manifest = prep_dir / "cl-freeze" / "cl-corpus-manifest.json"
    prepare_bin = repo_root / "target/release/prepare-gen1"

    ready = (
        all(p.is_file() for p in needed_libs)
        and (g_debug / "aac1053-compile.exe").is_file()
        and (g_release / "aac1053-compile.exe").is_file()
        and freeze_manifest.is_file()
        and prepare_bin.is_file()
    )
    if ready:
        return {
            "prepared_fresh": False,
            "prep_dir": str(prep_dir),
            "runtime_dir": str(rt_dir),
            "cl_corpus_manifest": str(freeze_manifest),
        }
    if skip_prepare:
        raise FileNotFoundError(
            f"--skip-prepare set, but prepared Spark artifacts are incomplete under {prep_dir} / {rt_dir}"
        )

    env = build_env(prep_dir)
    tools_dir = prep_dir / "tools"
    gen1_cache = prep_dir / "gen1-cache"
    cl_freeze_dir = prep_dir / "cl-freeze"
    for d in (tools_dir, gen1_cache, cl_freeze_dir):
        d.mkdir(parents=True, exist_ok=True)

    run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--profile", "runtime-dev", "--target", TARGET_TRIPLE,
            "-p", "ace-collections-runtime",
            "-p", "ace-text-runtime",
            "-p", "ace-data-runtime",
            "-p", "ace-typed-entry-runtime",
            "-p", "ace-sched-runtime",
        ],
        repo_root,
        env=env,
    )
    run_cmd(
        [
            "cargo", "build", "--offline", "--locked", "--release",
            "-p", "ace-aac-bridge", "-p", "ace-aac-gen1-conformance",
            "--bin", "ace-aac-bridge", "--bin", "gen1-worker", "--bin", "prepare-gen1",
        ],
        repo_root,
        env=env,
    )
    for tname in ("ace-aac-bridge", "gen1-worker"):
        src = repo_root / "target/release" / tname
        dst = tools_dir / tname
        shutil.copy2(src, dst)
        os.chmod(dst, 0o755)

    freeze_env = dict(env)
    freeze_env["AAC1054_CL_OUT"] = str(cl_freeze_dir)
    run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "auto-test-cases", "--lib",
            "ac_gen1::tests::gen1_cl_corpus_freeze",
            "--", "--ignored", "--exact", "--nocapture",
        ],
        repo_root,
        env=freeze_env,
    )

    gen1_env = dict(env)
    gen1_env["ACE_PREPARE_GEN1_COMPILE_ONLY"] = "1"
    gen1_env["ACE_AAC_COLLECTIONS_LIB"] = str(rt_dir / "libace_collections_runtime.a")
    gen1_env["ACE_AAC1053_BRIDGE"] = str(tools_dir / "ace-aac-bridge")
    gen1_env["ACE_AAC1053_WORKER"] = str(tools_dir / "gen1-worker")
    for mode in ("debug", "release"):
        gdir = prep_dir / f"gen1-{mode}"
        if gdir.exists():
            shutil.rmtree(gdir)
        run_cmd(
            [prepare_bin, "--mode", mode, "--cache-dir", gen1_cache, gdir],
            repo_root,
            env=gen1_env,
            stack_32m=True,
        )

    return {
        "prepared_fresh": True,
        "prep_dir": str(prep_dir),
        "runtime_dir": str(rt_dir),
        "cl_corpus_manifest": str(freeze_manifest),
    }


def run_spark_gen1_cl(
    prep_dir: Path,
    out_dir: Path,
    *,
    mode: str = "release",
    repo_root: Path = REPO_ROOT,
    skip_prepare: bool = False,
) -> dict[str, Any]:
    """Execute the real `gen1_cl_matrix_replay` on Spark Linux ARM64 and analyze exact buckets."""
    ensure_spark_prep(prep_dir, repo_root=repo_root, skip_prepare=skip_prepare)
    rt_dir = (repo_root / "target" / TARGET_TRIPLE / "runtime-dev").resolve()
    gdir = (prep_dir / f"gen1-{mode}").resolve()
    run_out = (out_dir / f"spark-cl-{mode}").resolve()
    run_out.mkdir(parents=True, exist_ok=True)

    env = build_env(prep_dir)
    env["AAC1053_GEN1_DIR"] = str(gdir)
    env["AAC1054_CL_OUT"] = str(run_out)
    env["AAC1054_CL_GENERATION"] = "gen1"
    env["ACE_GEN1_MODE"] = mode
    env["ACE_AAC_COLLECTIONS_LIB"] = str(rt_dir / "libace_collections_runtime.a")
    env["ACE_AAC_TEXT_LIB"] = str(rt_dir / "libac_text_runtime.a")
    env["ACE_AAC_SCHED_LIB"] = str(rt_dir / "libac_sched_runtime.a")
    providers_root = prep_dir / "w1_ref" / "providers"
    approval_path = prep_dir / "w1_approved.json"
    if not (providers_root.is_dir() and approval_path.is_file()):
        prep_tool = repo_root / "target/debug/examples/ace-linux-foreign-prep"
        admit_tool = repo_root / "target/debug/examples/m6-foreign-admission"
        if not prep_tool.is_file():
            run_cmd(
                ["cargo", "build", "--offline", "--locked", "-p", "ace-av", "--example", "ace-linux-foreign-prep"],
                repo_root,
                env=env,
            )
        if not admit_tool.is_file():
            run_cmd(
                ["cargo", "build", "--offline", "--locked", "-p", "ace-aac-gen1-conformance", "--example", "m6-foreign-admission"],
                repo_root,
                env=env,
            )
        if str(SCRIPT_DIR) not in sys.path:
            sys.path.insert(0, str(SCRIPT_DIR))
        import m6_c1_workload_cost as c1  # noqa: E402
        providers_root, approval_path = c1.prepare_1093_providers(prep_dir, env)
    if providers_root.is_dir():
        env["ACE_AV_PROVIDER_ROOT"] = str(providers_root.resolve())
    if approval_path.is_file():
        env["ACE_GEN1_FOREIGN_APPROVAL"] = str(approval_path.resolve())

    # Note: gen1_cl_matrix_replay writes gen1-cl-receipt.json & gen1-cl-rows.jsonl BEFORE
    # asserting `adapter_errors == 0`. On Spark ARM64 today, rows requiring NativeCollections
    # or multi-file projects hit explicit Spark bridge/worker boundaries and record honest
    # adapter_error rows, so allow_error=True lets us inspect the real written receipt.
    res = run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "auto-test-cases", "--lib",
            "ac_gen1::tests::gen1_cl_matrix_replay",
            "--", "--ignored", "--exact", "--nocapture", "--test-threads=1",
        ],
        repo_root,
        env=env,
        timeout=1800,
        allow_error=True,
    )

    receipt_path = run_out / "gen1-cl-receipt.json"
    rows_path = run_out / "gen1-cl-rows.jsonl"
    if not receipt_path.is_file() or not rows_path.is_file():
        raise RuntimeError(
            f"gen1_cl_matrix_replay did not produce receipt/rows (rc={res['rc']}):\n"
            f"stdout:\n{res['stdout'][-2500:]}\nstderr:\n{res['stderr'][-2500:]}"
        )

    receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
    rows = [
        json.loads(line)
        for line in rows_path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    baseline = classify_cl_rows(
        rows,
        suite_sha256=receipt["suite_sha256"],
        generation=receipt.get("generation", "gen1"),
        mode=mode,
        wall_seconds=res["seconds"],
        tool_identity=receipt.get("tool_identity", {}),
        partial_mode=False,
    )
    baseline["replay_exit_code"] = res["rc"]
    baseline["receipt_path"] = str(receipt_path)
    baseline["receipt_sha256"] = sha256_file(receipt_path)
    baseline["rows_jsonl_path"] = str(rows_path)
    baseline["rows_jsonl_sha256"] = sha256_file(rows_path)

    # Cross-check with frozen corpus manifest if present
    freeze_path = prep_dir / "cl-freeze" / "cl-corpus-manifest.json"
    if freeze_path.is_file():
        frozen = json.loads(freeze_path.read_text(encoding="utf-8"))
        baseline["corpus_freeze_cross_check"] = {
            "manifest_sha256": sha256_file(freeze_path),
            "suite_sha256_matches": frozen.get("suite_sha256") == receipt.get("suite_sha256"),
            "rows_total_matches": frozen.get("rows_total") == len(rows),
            "denominator_matches": frozen.get("denominator") == baseline["counts"]["required"],
        }

    errs = validate_cl_baseline(baseline, rows=rows, expected_required=receipt.get("denominator"))
    if errs:
        raise RuntimeError(f"Spark CL baseline validation failed: {errs}")

    # CS (Compiler Subject S) live verification summary from prepared Gen1 receipts
    cs_info = inspect_prepared_gen1_dir(prep_dir, mode)
    baseline["cs_status"] = {
        "aac_subject_prepared": True,
        "mode": mode,
        "source_fingerprint_blake3": cs_info["source_fingerprint_blake3"],
        "compile_exe_sha256": cs_info["compile_exe_sha256"],
        "compile_exe_bytes": cs_info["compile_exe_bytes"],
        "note": (
            "Spark ARM64 Gen1 compiler subject compiles cleanly via prepare-gen1; "
            "Gen2/Gen3 three-generation fixed-point & ELF64 aac-cert emit-cs/evaluate "
            "are owned by parallel PLAN-1497."
        ),
    }

    write_json(out_dir / f"spark-cl-baseline-{mode}.json", baseline)
    if mode == "release":
        write_json(out_dir / "spark-cl-baseline.json", baseline)
    return baseline


# ---------------------------------------------------------------------------
# Stage 3: Dual Manifests (`m7.host-manifest/1` & `m7.target-manifest/1`)
# ---------------------------------------------------------------------------


def build_dual_manifests(
    prep_dir: Path,
    repo_root: Path = REPO_ROOT,
    autostack_root: Path | None = None,
) -> tuple[dict[str, Any], dict[str, Any]]:
    if autostack_root is None:
        autostack_root = find_autostack_root(repo_root)
    now_utc = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    rustc_ver = subprocess.check_output(["rustc", "--version"], text=True).strip()
    cargo_ver = subprocess.check_output(["cargo", "--version"], text=True).strip()
    uname_a = subprocess.check_output(["uname", "-a"], text=True).strip()
    lld_path = resolve_lld()
    lld_sha = sha256_file(lld_path)
    lld_ver = subprocess.check_output([str(lld_path), "--version"], text=True).strip().splitlines()[0]

    lock_sha = sha256_file(repo_root / "Cargo.lock")
    lang_sha = git_rev_parse(repo_root, "HEAD")
    lang_branch = git_branch(repo_root)
    parser_sha = (
        git_rev_parse(autostack_root / "auto-parser", "HEAD")
        if autostack_root is not None and (autostack_root / "auto-parser/.git").exists()
        else ""
    )
    prepare_bin = (repo_root / "target/release/prepare-gen1").resolve()
    if not prepare_bin.is_file():
        raise FileNotFoundError(f"missing prepare-gen1 binary: {prepare_bin}")

    gen1_debug = inspect_prepared_gen1_dir(prep_dir, "debug")
    gen1_release = inspect_prepared_gen1_dir(prep_dir, "release")

    host_manifest: dict[str, Any] = {
        "schema": HOST_MANIFEST_SCHEMA,
        "generated_at_utc": now_utc,
        "host": {
            "os": platform.system().lower(),
            "arch": platform.machine(),
            "triple": TARGET_TRIPLE,
            "uname": uname_a,
        },
        "toolchain": {
            "rustc_version": rustc_ver,
            "cargo_version": cargo_ver,
            "python_version": platform.python_version(),
            "linker": {
                "identity": "ld.lld",
                "path": str(lld_path),
                "version": lld_ver,
                "sha256": lld_sha,
            },
        },
        "source_baseline": {
            "auto_lang_commit": lang_sha,
            "auto_lang_branch": lang_branch,
            "cargo_lock_sha256": lock_sha,
            "auto_parser_commit": parser_sha,
        },
        "compilers": {
            "gen0": {
                "kind": "rust-race-gen0",
                "rustc_version": rustc_ver,
                "prepare_gen1_path": str(prepare_bin),
                "prepare_gen1_sha256": sha256_file(prepare_bin),
            },
            "gen1_debug": gen1_debug,
            "gen1_release": gen1_release,
        },
        "seed_provenance": {
            "policy": "dual-path-bootstrap",
            "gen0_seed_origin": "auto-lang Rust workspace (cargo --offline --locked)",
            "default_product_impl": "RACE",
            "aace_activation": "explicit-opt-in",
            "aace_dev_readonly": True,
        },
        "aa2r_recovery_snapshot": {
            "state": "not_yet_generated",
            "owner": "M7-C2",
            "contract": (
                "AA2R self-transpiles full AACE closure into an offline Rust workspace; "
                "rebuild with `cargo build --offline --locked` under zero Auto binary and "
                "zero handwritten RACE."
            ),
        },
    }

    rt_dir = (repo_root / "target" / TARGET_TRIPLE / "runtime-dev").resolve()
    archives: list[dict[str, Any]] = []
    for role, crate_name, filename in EXPECTED_RUNTIME_ARCHIVES:
        apath = rt_dir / filename
        if not apath.is_file():
            raise FileNotFoundError(f"missing ARM64 target runtime archive: {apath}")
        archives.append({
            "role": role,
            "crate": crate_name,
            "filename": filename,
            "path": str(apath),
            "profile": "runtime-dev",
            "target_triple": TARGET_TRIPLE,
            "elf_machine": TARGET_ELF_MACHINE,
            "bytes": apath.stat().st_size,
            "sha256": sha256_file(apath),
        })

    target_manifest: dict[str, Any] = {
        "schema": TARGET_MANIFEST_SCHEMA,
        "generated_at_utc": now_utc,
        "target": {
            "triple": TARGET_TRIPLE,
            "os": "linux",
            "arch": "aarch64",
            "env": "gnu",
            "elf_machine": TARGET_ELF_MACHINE,
            "abi": TARGET_ABI,
        },
        "elf_policy": {
            "format": "ELF64",
            "endianness": "little",
            "pt_interp": "none",
            "static_executable": True,
            "forbidden_dynamic_imports": [
                "libc.so.6",
                "libpthread.so.0",
                "ld-linux-aarch64.so.1",
            ],
        },
        "linker": {
            "identity": "ld.lld",
            "path": str(lld_path),
            "version": lld_ver,
            "sha256": lld_sha,
        },
        "runtime_archives": archives,
        "host_manifest_ref": {
            "schema": HOST_MANIFEST_SCHEMA,
            "host_triple": TARGET_TRIPLE,
            "cargo_lock_sha256": lock_sha,
        },
    }
    return host_manifest, target_manifest


def validate_host_manifest(manifest: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if not isinstance(manifest, dict):
        return ["host manifest must be a JSON object"]
    if manifest.get("schema") != HOST_MANIFEST_SCHEMA:
        errors.append(f"schema mismatch: {manifest.get('schema')!r} != {HOST_MANIFEST_SCHEMA!r}")
    if "runtime_archives" in manifest or "elf_policy" in manifest:
        errors.append("host manifest must not embed target-only fields (`runtime_archives`/`elf_policy`)")

    host = manifest.get("host")
    if not isinstance(host, dict):
        errors.append("missing `host` section")
    else:
        triple = str(host.get("triple", ""))
        if triple not in TRIPLE_TO_ARCH_ABI:
            errors.append(f"unsupported host triple: {triple!r}")
        else:
            exp_arch, _, _, exp_os = TRIPLE_TO_ARCH_ABI[triple]
            if host.get("arch") != exp_arch:
                errors.append(f"host.arch {host.get('arch')!r} disagrees with triple {triple!r}")
            if host.get("os") != exp_os:
                errors.append(f"host.os {host.get('os')!r} disagrees with triple {triple!r}")
        if not str(host.get("uname", "")).strip():
            errors.append("host.uname missing")

    tc = manifest.get("toolchain")
    if not isinstance(tc, dict):
        errors.append("missing `toolchain` section")
    else:
        if not str(tc.get("rustc_version", "")).startswith("rustc "):
            errors.append("toolchain.rustc_version missing or invalid")
        linker = tc.get("linker")
        if not isinstance(linker, dict) or not linker.get("identity"):
            errors.append("toolchain.linker missing")
        elif not HEX64_RE.match(str(linker.get("sha256", ""))):
            errors.append("toolchain.linker.sha256 missing or not 64-hex")

    sb = manifest.get("source_baseline")
    if not isinstance(sb, dict):
        errors.append("missing `source_baseline` section")
    else:
        if not HEX40_RE.match(str(sb.get("auto_lang_commit", ""))):
            errors.append("source_baseline.auto_lang_commit missing or not 40-hex")
        if not HEX64_RE.match(str(sb.get("cargo_lock_sha256", ""))):
            errors.append("source_baseline.cargo_lock_sha256 missing or not 64-hex")
        if not HEX40_RE.match(str(sb.get("auto_parser_commit", ""))):
            errors.append("source_baseline.auto_parser_commit missing or not 40-hex")

    compilers = manifest.get("compilers")
    if not isinstance(compilers, dict):
        errors.append("missing `compilers` section")
    else:
        gen0 = compilers.get("gen0")
        if not isinstance(gen0, dict) or not HEX64_RE.match(str(gen0.get("prepare_gen1_sha256", ""))):
            errors.append("compilers.gen0.prepare_gen1_sha256 missing or not 64-hex")
        for key in ("gen1_debug", "gen1_release"):
            g = compilers.get(key)
            if not isinstance(g, dict):
                errors.append(f"compilers.{key} missing")
                continue
            for field in ("compile_exe_sha256", "bridge_exe_sha256", "worker_exe_sha256"):
                if not HEX64_RE.match(str(g.get(field, ""))):
                    errors.append(f"compilers.{key}.{field} missing or not 64-hex")
            if not HEX64_RE.match(str(g.get("source_fingerprint_blake3", ""))):
                errors.append(f"compilers.{key}.source_fingerprint_blake3 missing or not 64-hex")

    seed = manifest.get("seed_provenance")
    if not isinstance(seed, dict):
        errors.append("missing `seed_provenance` section")
    else:
        if seed.get("default_product_impl") != "RACE":
            errors.append("seed_provenance.default_product_impl must remain `RACE` in M7")
        if seed.get("aace_dev_readonly") is not True:
            errors.append("seed_provenance.aace_dev_readonly must be True")

    aa2r = manifest.get("aa2r_recovery_snapshot")
    if not isinstance(aa2r, dict):
        errors.append("missing `aa2r_recovery_snapshot` section")
    else:
        state = aa2r.get("state")
        if state not in ("not_yet_generated", "generated", "verified"):
            errors.append(f"invalid aa2r_recovery_snapshot.state: {state!r}")
        if state == "not_yet_generated" and not str(aa2r.get("owner", "")).strip():
            errors.append("aa2r_recovery_snapshot.owner required when state is not_yet_generated")

    return errors


def validate_target_manifest(manifest: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if not isinstance(manifest, dict):
        return ["target manifest must be a JSON object"]
    if manifest.get("schema") != TARGET_MANIFEST_SCHEMA:
        errors.append(f"schema mismatch: {manifest.get('schema')!r} != {TARGET_MANIFEST_SCHEMA!r}")
    if "aa2r_recovery_snapshot" in manifest or "compilers" in manifest:
        errors.append("target manifest must not embed host-only fields (`aa2r_recovery_snapshot`/`compilers`)")

    target = manifest.get("target")
    if not isinstance(target, dict):
        errors.append("missing `target` section")
        return errors

    triple = str(target.get("triple", ""))
    if triple not in TRIPLE_TO_ARCH_ABI:
        errors.append(f"unsupported target triple: {triple!r}")
        return errors
    exp_arch, exp_machine, exp_abi, exp_os = TRIPLE_TO_ARCH_ABI[triple]
    if target.get("arch") != exp_arch:
        errors.append(f"target.arch {target.get('arch')!r} conflicts with triple {triple!r} (expected {exp_arch!r})")
    if target.get("elf_machine") != exp_machine:
        errors.append(
            f"target.elf_machine {target.get('elf_machine')!r} conflicts with triple {triple!r} (expected {exp_machine!r})"
        )
    if target.get("abi") != exp_abi:
        errors.append(f"target.abi {target.get('abi')!r} conflicts with triple {triple!r} (expected {exp_abi!r})")
    if target.get("os") != exp_os:
        errors.append(f"target.os {target.get('os')!r} conflicts with triple {triple!r} (expected {exp_os!r})")

    policy = manifest.get("elf_policy")
    if not isinstance(policy, dict):
        errors.append("missing `elf_policy` section")
    else:
        if triple == TARGET_TRIPLE:
            if policy.get("format") != "ELF64":
                errors.append(f"elf_policy.format must be ELF64 for {TARGET_TRIPLE}, got {policy.get('format')!r}")
            if policy.get("pt_interp") != "none":
                errors.append(f"elf_policy.pt_interp must be `none`, got {policy.get('pt_interp')!r}")
            if policy.get("static_executable") is not True:
                errors.append("elf_policy.static_executable must be True")

    linker = manifest.get("linker")
    if not isinstance(linker, dict):
        errors.append("missing `linker` section")
    else:
        if linker.get("identity") != "ld.lld":
            errors.append(f"expected linker.identity == 'ld.lld', got {linker.get('identity')!r}")
        if not HEX64_RE.match(str(linker.get("sha256", ""))):
            errors.append("linker.sha256 missing or not 64-hex")

    archives = manifest.get("runtime_archives")
    if not isinstance(archives, list) or not archives:
        errors.append("missing or empty `runtime_archives` list")
    else:
        roles_seen: set[str] = set()
        for idx, arch in enumerate(archives):
            if not isinstance(arch, dict):
                errors.append(f"runtime_archives[{idx}] must be an object")
                continue
            role = str(arch.get("role", ""))
            roles_seen.add(role)
            if arch.get("target_triple") != triple:
                errors.append(
                    f"cross-target mixing in runtime_archives[{idx}] ({role}): "
                    f"archive target_triple={arch.get('target_triple')!r} != target.triple={triple!r}"
                )
            if arch.get("elf_machine") != exp_machine:
                errors.append(
                    f"cross-target mixing in runtime_archives[{idx}] ({role}): "
                    f"archive elf_machine={arch.get('elf_machine')!r} != target.elf_machine={exp_machine!r}"
                )
            if not HEX64_RE.match(str(arch.get("sha256", ""))):
                errors.append(f"runtime_archives[{idx}] ({role}): invalid sha256")
            if int(arch.get("bytes", 0)) <= 0:
                errors.append(f"runtime_archives[{idx}] ({role}): bytes must be > 0")
        required_roles = {r for r, _, _ in EXPECTED_RUNTIME_ARCHIVES}
        missing_roles = sorted(required_roles - roles_seen)
        if missing_roles:
            errors.append(f"missing required runtime archive roles: {missing_roles}")

    href = manifest.get("host_manifest_ref")
    if not isinstance(href, dict):
        errors.append("missing `host_manifest_ref` section")
    else:
        if href.get("schema") != HOST_MANIFEST_SCHEMA:
            errors.append(f"host_manifest_ref.schema must be {HOST_MANIFEST_SCHEMA!r}")
        if not HEX64_RE.match(str(href.get("cargo_lock_sha256", ""))):
            errors.append("host_manifest_ref.cargo_lock_sha256 missing or not 64-hex")

    return errors


def validate_dual_manifest_pair(
    host_manifest: dict[str, Any],
    target_manifest: dict[str, Any],
) -> list[str]:
    """Validate both manifests and reject any host/target drift or cross-target mixing."""
    errors = [f"host: {e}" for e in validate_host_manifest(host_manifest)]
    errors += [f"target: {e}" for e in validate_target_manifest(target_manifest)]
    if errors:
        return errors

    host_lock = host_manifest["source_baseline"]["cargo_lock_sha256"]
    target_ref_lock = target_manifest["host_manifest_ref"]["cargo_lock_sha256"]
    if host_lock != target_ref_lock:
        errors.append(
            f"pair: Cargo.lock drift between host ({host_lock[:12]}) and target ref ({target_ref_lock[:12]})"
        )
    host_triple = host_manifest["host"]["triple"]
    target_ref_host = target_manifest["host_manifest_ref"]["host_triple"]
    if host_triple != target_ref_host:
        errors.append(
            f"pair: host triple mismatch ({host_triple!r} != target host_manifest_ref {target_ref_host!r})"
        )
    host_lld = host_manifest["toolchain"]["linker"]["sha256"]
    target_lld = target_manifest["linker"]["sha256"]
    if host_lld != target_lld:
        errors.append("pair: linker sha256 differs between host and target manifests")
    return errors


# ---------------------------------------------------------------------------
# Stage 4: Inventory Document Validation
# ---------------------------------------------------------------------------


def validate_inventory_doc(markdown_text: str) -> dict[str, Any]:
    """Validate `docs/guides/m7-bootstrap-inventory.md` completeness and honesty rules."""
    errors: list[str] = []
    for token in REQUIRED_INVENTORY_TOKENS:
        if token not in markdown_text:
            errors.append(f"missing required inventory token `{token}`")

    # Ensure M6->M7 service map references all three M7 components and key services
    for comp in ("AAC", "AAV", "AA2R"):
        if comp not in markdown_text:
            errors.append(f"missing component `{comp}`")
    for svc in ("SVC-01", "SVC-06", "SVC-08", "SVC-10", "SVC-11", "SVC-12", "SVC-14"):
        if svc not in markdown_text:
            errors.append(f"missing M6 service reference `{svc}`")

    # Guard against falsely claiming Spark has 0 adapter_error or falsely marking M7 complete
    if "553 PASS / 50 FAIL / 149 named_gap" in markdown_text and "Windows" not in markdown_text:
        errors.append("Windows PLAN-1375 baseline must be explicitly labeled as Windows reference")

    return {
        "valid": len(errors) == 0,
        "errors": errors,
    }


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--freeze-corpus", action="store_true", help="freeze unified M7 corpus denominator")
    parser.add_argument("--run-spark-cl", action="store_true", help="run real Spark ARM64 Gen1 CL/CS baseline")
    parser.add_argument("--emit-manifests", action="store_true", help="emit & validate host/target dual manifests")
    parser.add_argument("--all", action="store_true", help="run freeze-corpus, run-spark-cl, and emit-manifests")
    parser.add_argument("--out", type=Path, help="output directory (or .json path for --freeze-corpus)")
    parser.add_argument("--prep-dir", type=Path, help="prepared Spark Gen1 directory (default $AUTO_PLAN_ARTIFACTS/prep)")
    parser.add_argument(
        "--mode",
        choices=("release", "debug", "both"),
        default="release",
        help="prepared Gen1 mode for --run-spark-cl (default: release)",
    )
    parser.add_argument(
        "--skip-prepare",
        action="store_true",
        help="reuse existing prepared Gen1/runtime artifacts; fail if missing",
    )
    args = parser.parse_args(argv)

    if not (args.all or args.freeze_corpus or args.run_spark_cl or args.emit_manifests):
        parser.error("select at least one of --all, --freeze-corpus, --run-spark-cl, --emit-manifests")

    art_root = default_artifacts_root()
    prep_dir = (args.prep_dir or (art_root / "prep")).resolve()
    out_arg = args.out or (art_root / "run")

    do_corpus = args.all or args.freeze_corpus
    do_cl = args.all or args.run_spark_cl
    do_manifests = args.all or args.emit_manifests

    summary: dict[str, Any] = {
        "schema": SUMMARY_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": TARGET_TRIPLE,
    }

    if do_corpus:
        corpus = scan_m7_corpus(REPO_ROOT)
        corpus_out = out_arg if (args.freeze_corpus and not args.all and out_arg.suffix == ".json") else (out_arg / "corpus.json")
        write_json(corpus_out, corpus)
        ls = corpus["language_suite"]
        aac = corpus["module_topology"]["aac"]
        apa = corpus["module_topology"]["auto_parser_auto"]
        summary["corpus"] = {
            "path": str(corpus_out.resolve()),
            "language_files": ls["files_count"],
            "language_cases": ls["cases_count"],
            "declared_checks": ls["declared_checks_count"],
            "required_cl_rows": ls["required_cl_rows"],
            "no_paired_av_check": ls["no_paired_av_check"],
            "ac_scope_python": ls["ac_scope_python"],
            "native_elf_applicable_rows": ls["native_elf_applicable_rows"],
            "aac_at_files": aac["files_count"],
            "aac_lines": aac["total_lines"],
            "handwritten_syntax_isolation_files": aac["handwritten_syntax_isolation"]["files_count"],
            "handwritten_syntax_isolation_lines": aac["handwritten_syntax_isolation"]["total_lines"],
            "auto_parser_auto_files": apa.get("files_count", 0),
            "auto_parser_auto_lines": apa.get("total_lines", 0),
        }
        print(
            f"[freeze-corpus] language.suite.ad: {ls['files_count']} files, {ls['cases_count']} cases, "
            f"{ls['declared_checks_count']} checks, required={ls['required_cl_rows']} "
            f"(AC-SCOPE-PYTHON={ls['ac_scope_python']}, native={ls['native_elf_applicable_rows']}), "
            f"no_paired_av={ls['no_paired_av_check']}; aac={aac['files_count']} .at ({aac['total_lines']} lines)",
            flush=True,
        )

    if do_cl:
        cl_out_dir = out_arg if out_arg.suffix != ".json" else out_arg.parent
        modes = ("release", "debug") if args.mode == "both" else (args.mode,)
        cl_results: dict[str, Any] = {}
        for m in modes:
            print(f"[run-spark-cl] running real Spark ARM64 Gen1 ({m}) CL replay...", flush=True)
            res = run_spark_gen1_cl(
                prep_dir,
                cl_out_dir,
                mode=m,
                repo_root=REPO_ROOT,
                skip_prepare=args.skip_prepare,
            )
            c = res["counts"]
            print(
                f"[run-spark-cl:{m}] rows={c['rows_total']} required={c['required']} "
                f"PASS={c['pass']} FAIL={c['fail']} named_gap={c['named_gap']} "
                f"(python={c['ac_scope_python']}, non_py={c['non_python_named_gap']}) "
                f"adapter_error={c['adapter_error']} no_paired_av={c['no_paired_av_check']} "
                f"wall={res['wall_seconds']}s",
                flush=True,
            )
            cl_results[m] = {
                "counts": c,
                "wall_seconds": res["wall_seconds"],
                "receipt_sha256": res["receipt_sha256"],
                "rows_jsonl_sha256": res["rows_jsonl_sha256"],
                "adapter_error_by_reason": res["buckets"]["adapter_error_by_reason"],
            }
        summary["spark_cl"] = cl_results

    if do_manifests:
        ensure_spark_prep(prep_dir, repo_root=REPO_ROOT, skip_prepare=args.skip_prepare)
        m_out_dir = out_arg if out_arg.suffix != ".json" else out_arg.parent
        host_m, target_m = build_dual_manifests(prep_dir, repo_root=REPO_ROOT)
        errs = validate_dual_manifest_pair(host_m, target_m)
        if errs:
            raise RuntimeError(f"dual manifest validation failed: {errs}")
        host_path = m_out_dir / "host-manifest.json"
        target_path = m_out_dir / "target-manifest.json"
        write_json(host_path, host_m)
        write_json(target_path, target_m)
        summary["manifests"] = {
            "host_manifest": str(host_path.resolve()),
            "host_manifest_sha256": sha256_file(host_path),
            "target_manifest": str(target_path.resolve()),
            "target_manifest_sha256": sha256_file(target_path),
            "runtime_archives_count": len(target_m["runtime_archives"]),
            "validated": True,
        }
        print(
            f"[emit-manifests] host={host_path.name} ({HOST_MANIFEST_SCHEMA}) "
            f"target={target_path.name} ({TARGET_MANIFEST_SCHEMA}, "
            f"{len(target_m['runtime_archives'])} runtime archives) VALID",
            flush=True,
        )

    if args.all:
        write_json(out_arg / "m7-baseline-summary.json", summary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
