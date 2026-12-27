#!/usr/bin/env python3
"""PLAN-1506 (M7 C3): Clean rebuild without handwritten syntax machine,
Spark Linux ARM64 Debug (Direct AC / Cranelift) vs Release (AA2R / rustc-LLVM)
performance comparison, final verified dual manifests (`m7.host-manifest/1` &
`m7.target-manifest/1`), and unified M7 signoff verification.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1506"
  mkdir -p "$P/tmp" "$P/m7-c3"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""
  python3 -B scripts/m7_c3_joint_verify.py --all --out "$P/m7-c3"

Sub-modes:
  --clean-rebuild   Construct isolated zero-handwritten-syntax AACE closure under
                    `<out>/clean-closure/`, assert 0 legacy syntax files & 0
                    `use app.syntax_*` imports, verify repo handwritten files stay
                    intact on disk, and run fresh clean-cache builds + full E2E
                    & fault-recovery suites for generated frontend, AAV, and AA2R.
  --perf            Build Spark ARM64 runtimes & release Gen1 tools, run fresh
                    cold `prepare-gen1 --mode debug` vs `--mode release` (with
                    Boot) into `<out>/perf/{debug,release}`, and benchmark both
                    on identical real workloads (`spark_gen1`, representative
                    Auto programs, plus `aav`/`aa2r` native ELF64 metrics).
  --dual-manifests  Emit and validate final `m7.host-manifest/1`
                    (`aa2r_recovery_snapshot.state = "verified"`) and
                    `m7.target-manifest/1`, plus cross-target mixing refusal.
  --all             Run all three stages and emit `m7-c3-summary.json`.
"""

from __future__ import annotations

import argparse
import copy
from datetime import datetime, timezone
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

CLEAN_REBUILD_SCHEMA = "m7.c3-clean-rebuild/1"
PERF_SCHEMA = "m7.c3-perf-debug-vs-release/1"
SUMMARY_SCHEMA = "m7.c3-joint-verify/1"

FORBIDDEN_HANDWRITTEN_FILENAMES = (
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
)

# Frozen on-disk handwritten syntax files kept untouched in the repo for RACE reference until M8.5-E.
REPO_HANDWRITTEN_DISK_FILES = (
    "aac/syntax/syntax_program.at",
    "aac/syntax/syntax_lexer.at",
    "aac/syntax/syntax_parse.at",
    "aac/syntax/syntax_grammar_data.at",
    "aac/syntax/syntax_frontend.at",
)

EXPECTED_GENERATED_FRONTEND_FILES = (
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
)

EXPECTED_PURE_AUTO_GENERATOR_FILES = (
    "gx_tpl_rt.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_ast.at",
    "gx_crypto.at",
    "gx_atom.at",
    "gx_emit_tables.at",
    "gx_emit_modules.at",
    "gx_compile.at",
    "grammar_frontend_gen.at",
)

# Verified PLAN-1505 (M7-C2) zero-seed AA2R offline recovery metadata.
PLAN1505_VERIFIED_RECOVERY = {
    "state": "verified",
    "owner": "M7-C2",
    "verified_by_plan": "PLAN-1505",
    "impl_commit": "80bc122270",
    "review_commit": "a5f1b4ea85",
    "snapshot_files_count": 120,
    "snapshot_components": {
        "aa2r_recovered": 16,
        "aav_recovered": 14,
        "autoparser_recovered": 18,
        "aac_recovered": 72,
    },
    "snapshot_cargo_lock_sha256": "e37fb7ea8a1e3fcae87fe456e9c6291f18a04569f9986a7c3712df3c2e7bdc2a",
    "external_dependencies": 0,
    "manual_rs_edits": 0,
    "offline_build_seconds": 53.72,
    "contract": (
        "AA2R self-transpiles full AACE closure (120 files, 0 external deps, 0 RACE, 0 manual .rs edits) "
        "into an offline Rust workspace; rebuilt via `CARGO_NET_OFFLINE=true cargo build --offline --locked --release` "
        "under minimal PATH with zero Auto binaries and verified 4-way (5/5 frontend regen byte-exact, "
        "120/120 gen1==gen2 byte-exact, AAC 788B gcd ABC byte-exact, AAV full ABC/AGE/CTE parity)."
    ),
}

BENCHMARK_WORKLOADS: tuple[dict[str, Any], ...] = (
    {
        "id": "arith_14",
        "kind": "valid",
        "description": "Minimal scalar arithmetic expression",
        "source": "fn main() int {\n    return 2 + 3 * 4\n}\n",
        "expect_report_prefix": "MIR aac.base-mir/1 ",
    },
    {
        "id": "gcd_loop",
        "kind": "valid",
        "description": "Euclid GCD loop with helper function",
        "source": (
            "fn gcd(a int, b int) int {\n"
            "    var x = a\n"
            "    var y = b\n"
            "    for y != 0 {\n"
            "        let t = y\n"
            "        y = x % y\n"
            "        x = t\n"
            "    }\n"
            "    return x\n"
            "}\n"
            "fn main() int {\n"
            "    return gcd(1071, 462) * 3 + 7\n"
            "}\n"
        ),
        "expect_report_prefix": "MIR aac.base-mir/1 ",
    },
    {
        "id": "fib_iter",
        "kind": "valid",
        "description": "Iterative Fibonacci sum across 30 terms",
        "source": (
            "fn fib(n int) int {\n"
            "    var a = 0\n"
            "    var b = 1\n"
            "    var i = 0\n"
            "    for i < n {\n"
            "        let next = a + b\n"
            "        a = b\n"
            "        b = next\n"
            "        i = i + 1\n"
            "    }\n"
            "    return a\n"
            "}\n"
            "fn main() int {\n"
            "    return fib(20) + fib(10)\n"
            "}\n"
        ),
        "expect_report_prefix": "MIR aac.base-mir/1 ",
    },
    {
        "id": "record_methods",
        "kind": "valid",
        "description": "Nominal record construction, field update and helper calls",
        "source": (
            "type Pair {\n"
            "    left int\n"
            "    right int\n"
            "}\n"
            "fn step(p Pair, k int) Pair {\n"
            "    return Pair(p.left + k, p.right + p.left)\n"
            "}\n"
            "fn main() int {\n"
            "    var acc = Pair(1, 2)\n"
            "    var i = 1\n"
            "    for i <= 10 {\n"
            "        acc = step(acc, i)\n"
            "        i = i + 1\n"
            "    }\n"
            "    return acc.left + acc.right\n"
            "}\n"
        ),
        "expect_report_prefix": "MIR aac.base-mir/1 ",
    },
    {
        "id": "error_unresolved",
        "kind": "error",
        "description": "Fail-closed unresolved binding diagnostic",
        "source": "fn main() int {\n    return missing_name\n}\n",
        "expect_report_prefix": "ERROR bind.unresolved ",
    },
)

REQUIRED_SIGNOFF_TOKENS = (
    "v0.6-M7",
    "aarch64-unknown-linux-gnu",
    "RACE",
    "aace-dev",
    "PLAN-1496",
    "PLAN-1497",
    "PLAN-1498",
    "PLAN-1499",
    "PLAN-1500",
    "PLAN-1501",
    "PLAN-1502",
    "PLAN-1503",
    "PLAN-1504",
    "PLAN-1505",
    "PLAN-1506",
    "216385f974",
    "12,983,416",
    "1,279,696",
    "1713488671",
    "635 PASS",
    "31 FAIL",
    "86 named_gap",
    "0 adapter_error",
    "3,391,640",
    "120",
    "53.72",
    "e37fb7ea8a1e3fca",
    "788",
    "generated-auto-av",
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
    "m7.host-manifest/1",
    "m7.target-manifest/1",
    "verified",
    "AC-SCOPE-PYTHON",
    "D-M7-B2-01",
    "gx_crypto.at",
    "M8.5",
    "m7_c3_joint_verify.py",
    "test_m7_c3_joint_verify.py",
)

FORBIDDEN_SYNTAX_IMPORT_RE = re.compile(r"^\s*use\s+app\.syntax_[A-Za-z0-9_]+", re.MULTILINE)
CARGO_TEST_SUMMARY_RE = re.compile(
    r"test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
)


# ---------------------------------------------------------------------------
# Environment & Parsing Helpers
# ---------------------------------------------------------------------------


def clean_build_env(artifacts_dir: Path | None = None) -> dict[str, str]:
    env = m7.build_env()
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = os.environ.get("CARGO_BUILD_JOBS", "4")
    env["RUSTC_WRAPPER"] = ""
    if artifacts_dir is not None:
        artifacts_dir.mkdir(parents=True, exist_ok=True)
        tmp_dir = artifacts_dir / "tmp"
        tmp_dir.mkdir(parents=True, exist_ok=True)
        env["AUTO_PLAN_ARTIFACTS"] = str(artifacts_dir.resolve())
        env["TMPDIR"] = str(tmp_dir.resolve())
    return env


def strip_auto_comments(text: str) -> str:
    """Remove `/* ... */` block comments and `// ...` line comments while preserving line count."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_str = False
    while i < n:
        ch = text[i]
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                if text[i] == "\n":
                    out.append("\n")
                i += 1
            i = min(n, i + 2)
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def parse_cargo_test_counts(output: str) -> dict[str, Any]:
    matches = CARGO_TEST_SUMMARY_RE.findall(output)
    if not matches:
        return {"ok": False, "passed": 0, "failed": 0, "ignored": 0, "summaries": 0}
    passed = sum(int(m[1]) for m in matches)
    failed = sum(int(m[2]) for m in matches)
    ignored = sum(int(m[3]) for m in matches)
    all_ok = all(m[0] == "ok" for m in matches) and failed == 0
    return {
        "ok": all_ok,
        "passed": passed,
        "failed": failed,
        "ignored": ignored,
        "summaries": len(matches),
    }


def resolve_parser_root(repo_root: Path = REPO_ROOT) -> Path:
    root = m7.find_autostack_root(repo_root)
    if root is None:
        raise FileNotFoundError(f"could not locate sibling auto-parser repo for {repo_root}")
    parser = (root / "auto-parser").resolve()
    if not (parser / "bootstrap/auto-parser-auto").is_dir():
        raise FileNotFoundError(f"missing bootstrap/auto-parser-auto under {parser}")
    return parser


def _copy_file_no_symlink(src: Path, dst: Path) -> None:
    if src.is_symlink():
        raise ValueError(f"refusing to copy symlink source: {src}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst, follow_symlinks=False)


# ---------------------------------------------------------------------------
# Stage 1: Zero-Handwritten-Syntax Clean Closure Construction & Audit
# ---------------------------------------------------------------------------


def build_clean_closure(
    repo_root: Path,
    parser_root: Path,
    dest_dir: Path,
) -> dict[str, Any]:
    """Construct an isolated copy of the default AACE closure with ZERO handwritten
    syntax files and ZERO legacy handwritten adapter (`aac/semantics/semantic_frontend.at`).
    """
    dest_dir = dest_dir.resolve()
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)

    # 1. Generated 5-module `aac` frontend + generated semantic adapter + semantic driver.
    gen_src_dir = repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac"
    for fname in EXPECTED_GENERATED_FRONTEND_FILES:
        src = gen_src_dir / fname
        if not src.is_file():
            raise FileNotFoundError(f"missing locked generated frontend module: {src}")
        _copy_file_no_symlink(src, dest_dir / "generated-frontend/aac" / fname)

    gen_adapter = repo_root / "tests/aac-syntax/aace_generated_frontend.at"
    if not gen_adapter.is_file():
        raise FileNotFoundError(f"missing generated frontend adapter: {gen_adapter}")
    _copy_file_no_symlink(gen_adapter, dest_dir / "aac/semantics/semantic_frontend.at")

    sem_driver = repo_root / "tests/aac-syntax/semantic_driver.at"
    if not sem_driver.is_file():
        raise FileNotFoundError(f"missing semantic driver: {sem_driver}")
    _copy_file_no_symlink(sem_driver, dest_dir / "driver/semantic_driver.at")

    # 2. AAC semantics / hir / mir / support / source_{position,catalog} / cte factory
    #    Explicitly skipping legacy handwritten adapter `aac/semantics/semantic_frontend.at`.
    for sub in ("aac/semantics", "aac/hir", "aac/mir", "aac/support"):
        sdir = repo_root / sub
        for p in sorted(sdir.rglob("*.at")):
            rel = p.relative_to(repo_root).as_posix()
            if rel == "aac/semantics/semantic_frontend.at":
                continue
            _copy_file_no_symlink(p, dest_dir / rel)

    for rel in (
        "aac/source/source_position.at",
        "aac/source/source_catalog.at",
        "aac/host/cte-entry/factory.at",
    ):
        src = repo_root / rel
        if not src.is_file():
            raise FileNotFoundError(f"missing default closure file: {src}")
        _copy_file_no_symlink(src, dest_dir / rel)

    # 3. Pure Auto `aav/` and `aa2r/`
    for root_name in ("aav", "aa2r"):
        sdir = repo_root / root_name
        if not sdir.is_dir():
            raise FileNotFoundError(f"missing M7 pure-Auto root: {sdir}")
        for p in sorted(sdir.rglob("*.at")):
            rel = p.relative_to(repo_root).as_posix()
            _copy_file_no_symlink(p, dest_dir / rel)

    # 4. Pure Auto `auto-parser/bootstrap/auto-parser-auto/` (10 generator modules)
    apa_src = parser_root / "bootstrap/auto-parser-auto"
    for fname in EXPECTED_PURE_AUTO_GENERATOR_FILES:
        src = apa_src / fname
        if not src.is_file():
            raise FileNotFoundError(f"missing pure-Auto generator module: {src}")
        _copy_file_no_symlink(src, dest_dir / "auto-parser-auto" / fname)

    return audit_clean_closure(dest_dir)


def audit_clean_closure(clean_dir: Path) -> dict[str, Any]:
    """Fail-closed audit proving physical absence of all 5 handwritten syntax files,
    zero `use app.syntax_*` imports, zero symlinks, and presence of all generated components.
    """
    clean_dir = clean_dir.resolve()
    errors: list[str] = []
    symlinks: list[str] = []
    forbidden_files_found: list[str] = []
    forbidden_imports_found: list[dict[str, Any]] = []
    at_files: list[Path] = []

    if not clean_dir.is_dir():
        return {
            "valid": False,
            "errors": [f"clean closure directory does not exist: {clean_dir}"],
            "symlinks_count": 0,
            "forbidden_files_found": [],
            "forbidden_imports_found": [],
            "total_at_files": 0,
        }

    for p in sorted(clean_dir.rglob("*")):
        rel = p.relative_to(clean_dir).as_posix()
        if p.is_symlink():
            symlinks.append(rel)
            errors.append(f"symlink forbidden in clean closure: {rel}")
            continue
        if not p.is_file():
            continue
        if p.name in FORBIDDEN_HANDWRITTEN_FILENAMES:
            forbidden_files_found.append(rel)
            errors.append(f"forbidden legacy handwritten syntax file present: {rel}")
        if p.suffix == ".at":
            at_files.append(p)
            text = p.read_text(encoding="utf-8")
            stripped = strip_auto_comments(text)
            for m in FORBIDDEN_SYNTAX_IMPORT_RE.finditer(stripped):
                line_no = stripped[: m.start()].count("\n") + 1
                stmt = m.group(0).strip()
                forbidden_imports_found.append({
                    "file": rel,
                    "line": line_no,
                    "import": stmt,
                })
                errors.append(f"forbidden `use app.syntax_*` import in {rel}:{line_no}: {stmt}")

    # Verify required generated frontend modules & marker exist.
    for fname in EXPECTED_GENERATED_FRONTEND_FILES:
        gp = clean_dir / "generated-frontend/aac" / fname
        if not gp.is_file() or gp.stat().st_size == 0:
            errors.append(f"missing required generated frontend module: generated-frontend/aac/{fname}")

    adapter_p = clean_dir / "aac/semantics/semantic_frontend.at"
    if not adapter_p.is_file():
        errors.append("missing generated frontend adapter: aac/semantics/semantic_frontend.at")
    else:
        adapter_txt = adapter_p.read_text(encoding="utf-8")
        if '"generated-auto-av"' not in adapter_txt:
            errors.append("aac/semantics/semantic_frontend.at missing generated-auto-av identity marker")

    for fname in EXPECTED_PURE_AUTO_GENERATOR_FILES:
        ap = clean_dir / "auto-parser-auto" / fname
        if not ap.is_file() or ap.stat().st_size == 0:
            errors.append(f"missing pure-Auto generator file: auto-parser-auto/{fname}")

    # Per-component counts & aggregate SHA-256
    component_counts: dict[str, dict[str, int]] = {}
    hashes: list[tuple[str, str]] = []
    total_lines = 0
    total_bytes = 0
    for p in at_files:
        rel = p.relative_to(clean_dir).as_posix()
        top = rel.split("/")[0]
        if top == "aac" and "/" in rel:
            comp = "/".join(rel.split("/")[:2])
        else:
            comp = top
        lines = m7.count_lines(p)
        nbytes = p.stat().st_size
        total_lines += lines
        total_bytes += nbytes
        hashes.append((rel, m7.sha256_file(p)))
        bucket = component_counts.setdefault(comp, {"files": 0, "lines": 0, "bytes": 0})
        bucket["files"] += 1
        bucket["lines"] += lines
        bucket["bytes"] += nbytes

    for req_comp in ("generated-frontend", "aac/semantics", "aac/hir", "aac/mir", "aac/support", "aav", "aa2r", "auto-parser-auto"):
        if component_counts.get(req_comp, {}).get("files", 0) == 0:
            errors.append(f"empty or missing clean-closure component: {req_comp}")

    return {
        "valid": len(errors) == 0,
        "errors": errors,
        "clean_dir": str(clean_dir),
        "symlinks_count": len(symlinks),
        "forbidden_files_checked": list(FORBIDDEN_HANDWRITTEN_FILENAMES),
        "forbidden_files_found": forbidden_files_found,
        "forbidden_imports_found": forbidden_imports_found,
        "total_at_files": len(at_files),
        "total_lines": total_lines,
        "total_bytes": total_bytes,
        "aggregate_sha256": m7.aggregate_files_sha256(hashes),
        "components": dict(sorted(component_counts.items())),
    }


def audit_repo_handwritten_intact(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Confirm legacy handwritten syntax files remain physically intact on disk in the repo for RACE."""
    records: list[dict[str, Any]] = []
    missing: list[str] = []
    for rel in REPO_HANDWRITTEN_DISK_FILES:
        p = repo_root / rel
        if not p.is_file():
            missing.append(rel)
            continue
        records.append({
            "path": rel,
            "lines": m7.count_lines(p),
            "bytes": p.stat().st_size,
            "sha256": m7.sha256_file(p),
        })
    return {
        "intact": len(missing) == 0 and len(records) == len(REPO_HANDWRITTEN_DISK_FILES),
        "missing": missing,
        "files_count": len(records),
        "files": records,
    }


def ensure_runtime_archives(repo_root: Path, env: dict[str, str]) -> Path:
    rt_dir = (repo_root / "target" / m7.TARGET_TRIPLE / "runtime-dev").resolve()
    m7.run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--profile", "runtime-dev", "--target", m7.TARGET_TRIPLE,
            "-p", "ace-collections-runtime",
            "-p", "ace-text-runtime",
            "-p", "ace-data-runtime",
            "-p", "ace-typed-entry-runtime",
            "-p", "ace-sched-runtime",
        ],
        repo_root,
        env=env,
    )
    for _, _, fname in m7.EXPECTED_RUNTIME_ARCHIVES:
        if not (rt_dir / fname).is_file():
            raise FileNotFoundError(f"missing runtime archive after build: {rt_dir / fname}")
    return rt_dir


def _stage_isolated_parser_workspace(
    parser_root: Path,
    repo_root: Path,
    dest_dir: Path,
) -> Path:
    """Copy `auto-parser` build sources into an isolated scratch workspace so `auto-parser/Cargo.lock`
    and the `auto-parser` worktree remain 100% untouched (zero symlinks, zero repo mutations).
    """
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)

    for fname in ("Cargo.toml", "Cargo.lock"):
        src = parser_root / fname
        if src.is_file():
            _copy_file_no_symlink(src, dest_dir / fname)
    for sub in ("crates", "bootstrap", "grammars", "overlays", "dialects"):
        sdir = parser_root / sub
        if sdir.is_dir():
            for p in sorted(sdir.rglob("*")):
                if p.is_file():
                    _copy_file_no_symlink(p, dest_dir / p.relative_to(parser_root))

    cargo_toml = dest_dir / "Cargo.toml"
    toml_text = cargo_toml.read_text(encoding="utf-8")
    abs_crates = (repo_root / "crates").resolve().as_posix() + "/"
    toml_text = toml_text.replace("../auto-lang/crates/", abs_crates)
    cargo_toml.write_text(toml_text, encoding="utf-8")
    return dest_dir


def run_clean_rebuild(
    out_dir: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Execute full `--clean-rebuild` proof into `<out_dir>/clean-closure` & `<out_dir>/clean-run`."""
    started = monotonic()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    parser_root = resolve_parser_root(repo_root)

    clean_closure_dir = out_dir / "clean-closure"
    closure_audit = build_clean_closure(repo_root, parser_root, clean_closure_dir)
    if not closure_audit["valid"]:
        raise RuntimeError(f"clean closure audit failed: {closure_audit['errors']}")

    repo_intact = audit_repo_handwritten_intact(repo_root)
    if not repo_intact["intact"]:
        raise RuntimeError(f"repo legacy handwritten files must remain intact on disk: {repo_intact['missing']}")

    clean_run_dir = out_dir / "clean-run"
    if clean_run_dir.exists():
        shutil.rmtree(clean_run_dir)
    clean_run_dir.mkdir(parents=True, exist_ok=True)

    env = clean_build_env(clean_run_dir)
    rt_dir = ensure_runtime_archives(repo_root, env)
    env["ACE_AAC_COLLECTIONS_LIB"] = str(rt_dir / "libace_collections_runtime.a")

    gen_bin_dir = clean_run_dir / "plan022-gen-bin"
    closures_dir = clean_run_dir / "m7-closures"
    aav_bin_dir = clean_run_dir / "aav-bin"
    aa2r_bin_dir = clean_run_dir / "aa2r-bin"

    steps: dict[str, Any] = {}

    # 1. Fresh clean-cache pure-Auto generator build (in isolated copy so auto-parser/Cargo.lock stays untouched)
    print("[clean-rebuild] 1/8 prepare_plan022_generator ...", flush=True)
    isolated_parser = _stage_isolated_parser_workspace(
        parser_root, repo_root, clean_run_dir / "parser-build"
    )
    parser_env = dict(env)
    parser_env["CARGO_TARGET_DIR"] = str((clean_run_dir / "parser-target").resolve())
    r_gen = m7.run_cmd(
        [
            "cargo", "run", "--offline",
            "-p", "auto-parser-dialect", "--example", "prepare_plan022_generator",
            "--", "--out", str(gen_bin_dir),
        ],
        isolated_parser,
        env=parser_env,
    )
    gen_bin = gen_bin_dir / "auto-parser-auto-native"
    steps["prepare_plan022_generator"] = {
        "seconds": r_gen["seconds"],
        "binary": str(gen_bin),
        "bytes": gen_bin.stat().st_size,
        "sha256": m7.sha256_file(gen_bin),
    }

    # 2. Fresh clean-cache generated frontend closures build
    print("[clean-rebuild] 2/8 prepare_m7_frontend_closures ...", flush=True)
    r_fc = m7.run_cmd(
        [
            "cargo", "run", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--example", "prepare_m7_frontend_closures",
            "--", "--out", str(closures_dir),
        ],
        repo_root,
        env=env,
    )
    sem_bin = closures_dir / "semantic-default.bin"
    steps["prepare_m7_frontend_closures"] = {
        "seconds": r_fc["seconds"],
        "semantic_default_binary": str(sem_bin),
        "semantic_default_bytes": sem_bin.stat().st_size,
        "semantic_default_sha256": m7.sha256_file(sem_bin),
        "manifest_sha256": m7.sha256_file(closures_dir / "manifest.json"),
    }

    # 3. Generated frontend default & fault recovery test suite (6/6)
    print("[clean-rebuild] 3/8 m7_generated_frontend_default ...", flush=True)
    fe_env = dict(env)
    fe_env["AUTO_PARSER_AUTO_NATIVE_BIN"] = str(gen_bin)
    fe_env["AUTO_M7_CLOSURES_DIR"] = str(closures_dir)
    r_fe = m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--test", "m7_generated_frontend_default",
            "--", "--test-threads=1",
        ],
        repo_root,
        env=fe_env,
    )
    fe_counts = parse_cargo_test_counts(r_fe["stdout"] + "\n" + r_fe["stderr"])
    if not fe_counts["ok"] or fe_counts["passed"] < 6:
        raise RuntimeError(f"m7_generated_frontend_default unexpected counts: {fe_counts}")
    steps["m7_generated_frontend_default"] = {
        "seconds": r_fe["seconds"],
        **fe_counts,
        "includes_fault_recovery": "v03 fail-closed missing/tampered/wrong-version/handwritten-substitution + v06 generated-auto-av E2E",
    }

    # 4. Fresh clean-cache pure-Auto AAV static ELF64 build
    print("[clean-rebuild] 4/8 prepare_m7_aav ...", flush=True)
    r_aav_prep = m7.run_cmd(
        [
            "cargo", "run", "--offline", "--locked",
            "-p", "ace-av", "--example", "prepare_m7_aav",
            "--", str(aav_bin_dir),
        ],
        repo_root,
        env=env,
    )
    aav_bin = aav_bin_dir / "aav"
    steps["prepare_m7_aav"] = {
        "seconds": r_aav_prep["seconds"],
        "binary": str(aav_bin),
        "bytes": aav_bin.stat().st_size,
        "sha256": m7.sha256_file(aav_bin),
    }

    # 5. AAV core + full diff & CTE fault recovery (9/9 + 9/9)
    aav_env = dict(env)
    aav_env["M7_AAV_BIN"] = str(aav_bin)
    print("[clean-rebuild] 5/8 m7_aav_core_diff & m7_aav_full_diff ...", flush=True)
    r_aav_core = m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--test", "m7_aav_core_diff",
            "--", "--test-threads=1",
        ],
        repo_root,
        env=aav_env,
    )
    aav_core_counts = parse_cargo_test_counts(r_aav_core["stdout"] + "\n" + r_aav_core["stderr"])
    if not aav_core_counts["ok"] or aav_core_counts["passed"] < 9:
        raise RuntimeError(f"m7_aav_core_diff unexpected counts: {aav_core_counts}")
    steps["m7_aav_core_diff"] = {"seconds": r_aav_core["seconds"], **aav_core_counts}

    r_aav_full = m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--test", "m7_aav_full_diff",
            "--", "--test-threads=1",
        ],
        repo_root,
        env=aav_env,
    )
    aav_full_counts = parse_cargo_test_counts(r_aav_full["stdout"] + "\n" + r_aav_full["stderr"])
    if not aav_full_counts["ok"] or aav_full_counts["passed"] < 9:
        raise RuntimeError(f"m7_aav_full_diff unexpected counts: {aav_full_counts}")
    steps["m7_aav_full_diff"] = {
        "seconds": r_aav_full["seconds"],
        **aav_full_counts,
        "includes_fault_recovery": "AGE atomic rollback + CTE cte.foreign-forbidden zero external calls",
    }

    # 6. Fresh clean-cache pure-Auto AA2R static ELF64 + self-transpilation fixed-point build
    print("[clean-rebuild] 6/8 prepare_m7_aa2r ...", flush=True)
    r_aa2r_prep = m7.run_cmd(
        [
            "cargo", "run", "--offline", "--locked",
            "-p", "ace-a2x-rust", "--example", "prepare_m7_aa2r",
            "--", str(aa2r_bin_dir),
        ],
        repo_root,
        env=env,
    )
    aa2r_bin = aa2r_bin_dir / "aa2r"
    aa2r_rec = aa2r_bin_dir / "aa2r-recovered"
    steps["prepare_m7_aa2r"] = {
        "seconds": r_aa2r_prep["seconds"],
        "binary": str(aa2r_bin),
        "bytes": aa2r_bin.stat().st_size,
        "sha256": m7.sha256_file(aa2r_bin),
        "recovered_binary": str(aa2r_rec),
        "recovered_bytes": aa2r_rec.stat().st_size if aa2r_rec.is_file() else 0,
        "recovered_sha256": m7.sha256_file(aa2r_rec) if aa2r_rec.is_file() else "",
    }

    # 7 & 8. AA2R core + full diff & fault recovery (14/14 + 10/10)
    aa2r_env = dict(env)
    aa2r_env["M7_AA2R_BIN"] = str(aa2r_bin)
    print("[clean-rebuild] 7/8 m7_aa2r_core_diff ...", flush=True)
    r_aa2r_core = m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-a2x-rust", "--test", "m7_aa2r_core_diff",
            "--", "--test-threads=1",
        ],
        repo_root,
        env=aa2r_env,
    )
    aa2r_core_counts = parse_cargo_test_counts(r_aa2r_core["stdout"] + "\n" + r_aa2r_core["stderr"])
    if not aa2r_core_counts["ok"] or aa2r_core_counts["passed"] < 14:
        raise RuntimeError(f"m7_aa2r_core_diff unexpected counts: {aa2r_core_counts}")
    steps["m7_aa2r_core_diff"] = {"seconds": r_aa2r_core["seconds"], **aa2r_core_counts}

    print("[clean-rebuild] 8/8 m7_aa2r_full_diff ...", flush=True)
    r_aa2r_full = m7.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-a2x-rust", "--test", "m7_aa2r_full_diff",
            "--", "--test-threads=1",
        ],
        repo_root,
        env=aa2r_env,
    )
    aa2r_full_counts = parse_cargo_test_counts(r_aa2r_full["stdout"] + "\n" + r_aa2r_full["stderr"])
    if not aa2r_full_counts["ok"] or aa2r_full_counts["passed"] < 10:
        raise RuntimeError(f"m7_aa2r_full_diff unexpected counts: {aa2r_full_counts}")
    steps["m7_aa2r_full_diff"] = {
        "seconds": r_aa2r_full["seconds"],
        **aa2r_full_counts,
        "includes_fault_recovery": "AA2R_REJECT:INVALID_FFI_FN & malformed HIR zero-output refusal + RAII live=0",
    }

    total_tests_passed = (
        fe_counts["passed"]
        + aav_core_counts["passed"]
        + aav_full_counts["passed"]
        + aa2r_core_counts["passed"]
        + aa2r_full_counts["passed"]
    )
    receipt: dict[str, Any] = {
        "schema": CLEAN_REBUILD_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": m7.TARGET_TRIPLE,
        "repo_commit": m7.git_rev_parse(repo_root, "HEAD"),
        "parser_commit": m7.git_rev_parse(parser_root, "HEAD"),
        "cargo_lock_sha256": m7.sha256_file(repo_root / "Cargo.lock"),
        "clean_closure": closure_audit,
        "repo_handwritten_intact": repo_intact,
        "clean_run_dir": str(clean_run_dir),
        "steps": steps,
        "totals": {
            "suites_passed": 5,
            "tests_passed": total_tests_passed,
            "tests_failed": 0,
            "wall_seconds": round(monotonic() - started, 3),
        },
        "all_passed": True,
    }
    m7.write_json(out_dir / "clean-rebuild-receipt.json", receipt)
    print(
        f"[clean-rebuild] DONE: {closure_audit['total_at_files']} .at files (0 handwritten, 0 syntax_* imports), "
        f"5/5 suites ({total_tests_passed} tests PASS), wall={receipt['totals']['wall_seconds']}s",
        flush=True,
    )
    return receipt


# ---------------------------------------------------------------------------
# Stage 2: Real Spark ARM64 Debug vs Release Performance Comparison
# ---------------------------------------------------------------------------


def inspect_gen1_dir(gdir: Path, mode: str) -> dict[str, Any]:
    gdir = gdir.resolve()
    compile_exe = gdir / "aac1053-compile.exe"
    bridge_exe = gdir / "ace-aac-bridge.exe"
    worker_exe = gdir / "gen1-worker.exe"
    compile_manifest = gdir / "compile.manifest"
    tools_manifest = gdir / "tools.manifest"
    receipt_json = gdir / "preparation.receipt.json"
    boot_exe = gdir / "aac1053-gen1.exe"

    for p in (compile_exe, bridge_exe, worker_exe, compile_manifest, tools_manifest, receipt_json):
        if not p.is_file():
            raise FileNotFoundError(f"incomplete prepared Gen1 dir `{gdir}`: missing {p.name}")

    receipt = json.loads(receipt_json.read_text(encoding="utf-8"))
    cm_lines = [line.strip() for line in compile_manifest.read_text(encoding="utf-8").splitlines()]
    info: dict[str, Any] = {
        "mode": mode,
        "prep_dir": str(gdir),
        "compile_path": receipt.get("compile_path") or ("direct-ac" if mode == "debug" else "a2r"),
        "codegen_backend": receipt.get("codegen_backend") or ("cranelift" if mode == "debug" else "rustc-llvm"),
        "source_fingerprint_blake3": receipt.get("fingerprint") or (cm_lines[0] if cm_lines else ""),
        "compile_exe_bytes": compile_exe.stat().st_size,
        "compile_exe_sha256": m7.sha256_file(compile_exe),
        "bridge_exe_sha256": m7.sha256_file(bridge_exe),
        "worker_exe_sha256": m7.sha256_file(worker_exe),
        "compile_manifest_sha256": m7.sha256_file(compile_manifest),
        "tools_manifest_sha256": m7.sha256_file(tools_manifest),
        "preparation_receipt_sha256": m7.sha256_file(receipt_json),
    }
    if boot_exe.is_file():
        info["boot_exe_bytes"] = boot_exe.stat().st_size
        info["boot_exe_sha256"] = m7.sha256_file(boot_exe)
    return info


def _bench_compile_workload(
    compile_exe: Path,
    workload: dict[str, Any],
    work_dir: Path,
    *,
    repeats: int = 3,
) -> dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    src_path = work_dir / f"{workload['id']}.at"
    src_path.write_text(workload["source"], encoding="utf-8")

    timings_ms: list[float] = []
    report_text = ""
    abc_bytes: int | None = None
    abc_sha256: str | None = None

    for i in range(repeats):
        out_report = work_dir / f"{workload['id']}-{i}.report.txt"
        out_abc = work_dir / f"{workload['id']}-{i}.abc"
        for p in (out_report, out_abc):
            if p.exists():
                p.unlink()
        env = dict(os.environ)
        env["A2X_RT_BUDGET"] = "33554432"
        env["AAC1047_INPUT"] = str(src_path)
        env["AAC1047_OUTPUT"] = str(out_report)
        env["AAC1047_TYPED"] = "1"
        env["AAC1047_HIR"] = "mir"
        env["AAC1055_ABC"] = str(out_abc)
        for k in (
            "AAC1047_PROJECT",
            "AAC1047_STEPS",
            "AAC1047_ARTIFACT",
            "AAC1047_STAGED",
            "AAC1047_FOREIGN_PATH",
            "AAC1047_FOREIGN_AUTHORITY",
        ):
            env.pop(k, None)

        t0 = monotonic()
        proc = subprocess.run(
            [str(compile_exe)],
            cwd=str(work_dir),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=60,
        )
        elapsed_ms = round((monotonic() - t0) * 1000.0, 3)
        if proc.returncode != 0:
            raise RuntimeError(
                f"compile workload {workload['id']} failed (rc={proc.returncode}): "
                f"{proc.stderr.decode('utf-8', 'replace')[-1000:]}"
            )
        if not out_report.is_file():
            raise RuntimeError(f"compile workload {workload['id']} wrote no report")
        cur_report = out_report.read_text(encoding="utf-8").strip()
        if not cur_report.startswith(workload["expect_report_prefix"]):
            raise RuntimeError(
                f"workload {workload['id']} unexpected report {cur_report!r} "
                f"(expected prefix {workload['expect_report_prefix']!r})"
            )
        cur_abc_bytes = out_abc.stat().st_size if out_abc.is_file() else None
        cur_abc_sha = m7.sha256_file(out_abc) if out_abc.is_file() else None
        if workload["kind"] == "valid":
            if cur_abc_bytes is None or cur_abc_bytes == 0:
                raise RuntimeError(f"valid workload {workload['id']} produced no ABC")
        else:
            if cur_abc_bytes is not None:
                raise RuntimeError(f"error workload {workload['id']} unexpectedly produced ABC")

        if i == 0:
            report_text = cur_report
            abc_bytes = cur_abc_bytes
            abc_sha256 = cur_abc_sha
        else:
            if cur_report != report_text or cur_abc_sha != abc_sha256:
                raise RuntimeError(f"workload {workload['id']} non-deterministic across repeats")
        timings_ms.append(elapsed_ms)

    return {
        "id": workload["id"],
        "kind": workload["kind"],
        "description": workload["description"],
        "repeats": repeats,
        "samples_ms": timings_ms,
        "median_ms": round(statistics.median(timings_ms), 3),
        "min_ms": min(timings_ms),
        "max_ms": max(timings_ms),
        "report": report_text,
        "abc_bytes": abc_bytes,
        "abc_sha256": abc_sha256,
    }


def run_perf_comparison(
    out_dir: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Execute real Spark ARM64 `debug` vs `release` preparation and workload benchmarks."""
    started = monotonic()
    out_dir = out_dir.resolve()
    perf_dir = out_dir / "perf"
    if perf_dir.exists():
        shutil.rmtree(perf_dir)
    perf_dir.mkdir(parents=True, exist_ok=True)

    env = clean_build_env(out_dir)
    rt_dir = ensure_runtime_archives(repo_root, env)

    print("[perf] 1/5 building release prepare-gen1 / ace-aac-bridge / gen1-worker ...", flush=True)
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

    # Pre-compile spark_gen1 test binary so benchmark measures execution only.
    print("[perf] 2/5 pre-compiling spark_gen1 test binary ...", flush=True)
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

    modes_data: dict[str, Any] = {}
    for mode in ("debug", "release"):
        gdir = perf_dir / mode
        warm_dir = perf_dir / f"warm-{mode}"
        print(f"[perf] 3/5 fresh cold prepare-gen1 --mode {mode} (with Boot) ...", flush=True)
        r_cold = m7.run_cmd(
            [prepare_bin, "--mode", mode, "--cold", "--cache-dir", cache_dir, gdir],
            repo_root,
            env=gen1_env,
            stack_32m=True,
        )
        # Warm cache-hit reopen (compile-only, no boot rebuild) to measure pure cache hit latency.
        warm_env = dict(gen1_env)
        warm_env["ACE_PREPARE_GEN1_WITH_BOOT"] = "0"
        r_warm = m7.run_cmd(
            [prepare_bin, "--mode", mode, "--cache-dir", cache_dir, warm_dir],
            repo_root,
            env=warm_env,
            stack_32m=True,
        )
        info = inspect_gen1_dir(gdir, mode)
        modes_data[mode] = {
            **info,
            "cold_prep_with_boot_seconds": r_cold["seconds"],
            "warm_cache_hit_seconds": r_warm["seconds"],
        }

    # Verify both modes share the exact same AAC source fingerprint.
    if modes_data["debug"]["source_fingerprint_blake3"] != modes_data["release"]["source_fingerprint_blake3"]:
        raise RuntimeError("debug and release Gen1 source_fingerprint_blake3 diverged")

    # 4. Run spark_gen1 (--test-threads=1) for both debug and release
    spark_gen1_bench: dict[str, Any] = {}
    for mode in ("debug", "release"):
        print(f"[perf] 4/5 benchmarking spark_gen1 ({mode}) ...", flush=True)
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
        counts = parse_cargo_test_counts(r_sg["stdout"] + "\n" + r_sg["stderr"])
        if not counts["ok"] or counts["passed"] < 5:
            raise RuntimeError(f"spark_gen1 ({mode}) unexpected counts: {counts}")
        spark_gen1_bench[mode] = {
            "seconds": r_sg["seconds"],
            **counts,
        }

    # 5. Benchmark per-case compile latency on representative Auto programs
    print("[perf] 5/5 benchmarking per-case compile latency (debug vs release) ...", flush=True)
    workloads_out: list[dict[str, Any]] = []
    bench_work = perf_dir / "workloads"
    for wl in BENCHMARK_WORKLOADS:
        d_res = _bench_compile_workload(
            perf_dir / "debug" / "aac1053-compile.exe",
            wl,
            bench_work / "debug" / wl["id"],
            repeats=3,
        )
        r_res = _bench_compile_workload(
            perf_dir / "release" / "aac1053-compile.exe",
            wl,
            bench_work / "release" / wl["id"],
            repeats=3,
        )
        # Assert byte-exact report & ABC parity between debug (Cranelift) and release (rustc-LLVM)!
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
        workloads_out.append({
            "id": wl["id"],
            "kind": wl["kind"],
            "description": wl["description"],
            "report": d_res["report"],
            "abc_bytes": d_res["abc_bytes"],
            "abc_sha256": d_res["abc_sha256"],
            "parity_exact": True,
            "debug_median_ms": d_res["median_ms"],
            "debug_samples_ms": d_res["samples_ms"],
            "release_median_ms": r_res["median_ms"],
            "release_samples_ms": r_res["samples_ms"],
            "release_speedup_x": speedup,
        })

    # Include AAV & AA2R native ELF64 metrics from clean-rebuild receipt if available.
    native_components: dict[str, Any] = {}
    cr_path = out_dir / "clean-rebuild-receipt.json"
    if cr_path.is_file():
        cr = json.loads(cr_path.read_text(encoding="utf-8"))
        st = cr.get("steps", {})
        if "prepare_m7_aav" in st:
            native_components["aav"] = {
                "pipeline": "direct-ac/cranelift-static-elf64",
                "prep_seconds": st["prepare_m7_aav"]["seconds"],
                "binary_bytes": st["prepare_m7_aav"]["bytes"],
                "binary_sha256": st["prepare_m7_aav"]["sha256"],
                "core_diff_seconds": st.get("m7_aav_core_diff", {}).get("seconds"),
                "core_diff_passed": st.get("m7_aav_core_diff", {}).get("passed"),
                "full_diff_seconds": st.get("m7_aav_full_diff", {}).get("seconds"),
                "full_diff_passed": st.get("m7_aav_full_diff", {}).get("passed"),
            }
        if "prepare_m7_aa2r" in st:
            native_components["aa2r"] = {
                "pipeline": "direct-ac/cranelift-static-elf64",
                "prep_seconds": st["prepare_m7_aa2r"]["seconds"],
                "binary_bytes": st["prepare_m7_aa2r"]["bytes"],
                "binary_sha256": st["prepare_m7_aa2r"]["sha256"],
                "recovered_bytes": st["prepare_m7_aa2r"].get("recovered_bytes"),
                "recovered_sha256": st["prepare_m7_aa2r"].get("recovered_sha256"),
                "core_diff_seconds": st.get("m7_aa2r_core_diff", {}).get("seconds"),
                "core_diff_passed": st.get("m7_aa2r_core_diff", {}).get("passed"),
                "full_diff_seconds": st.get("m7_aa2r_full_diff", {}).get("seconds"),
                "full_diff_passed": st.get("m7_aa2r_full_diff", {}).get("passed"),
            }

    d_prep = modes_data["debug"]["cold_prep_with_boot_seconds"]
    r_prep = modes_data["release"]["cold_prep_with_boot_seconds"]
    d_sum_ms = round(sum(w["debug_median_ms"] for w in workloads_out), 3)
    r_sum_ms = round(sum(w["release_median_ms"] for w in workloads_out), 3)

    perf_report: dict[str, Any] = {
        "schema": PERF_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": m7.TARGET_TRIPLE,
        "repo_commit": m7.git_rev_parse(repo_root, "HEAD"),
        "cargo_lock_sha256": m7.sha256_file(repo_root / "Cargo.lock"),
        "runtime_profile": "runtime-dev",
        "tools_build_seconds": r_tools["seconds"],
        "modes": modes_data,
        "spark_gen1": spark_gen1_bench,
        "compile_workloads": workloads_out,
        "native_components": native_components,
        "ratios": {
            "release_vs_debug_cold_prep_ratio": round(r_prep / d_prep, 2) if d_prep > 0 else 0.0,
            "debug_vs_release_compile_exe_size_ratio": round(
                modes_data["debug"]["compile_exe_bytes"] / modes_data["release"]["compile_exe_bytes"], 3
            ),
            "debug_workloads_median_sum_ms": d_sum_ms,
            "release_workloads_median_sum_ms": r_sum_ms,
            "release_compile_speedup_over_debug_x": round(d_sum_ms / r_sum_ms, 2) if r_sum_ms > 0 else 0.0,
            "spark_gen1_debug_vs_release_ratio": round(
                spark_gen1_bench["debug"]["seconds"] / spark_gen1_bench["release"]["seconds"], 2
            )
            if spark_gen1_bench["release"]["seconds"] > 0
            else 0.0,
        },
        "wall_seconds": round(monotonic() - started, 3),
        "all_passed": True,
    }
    m7.write_json(out_dir / "perf-debug-vs-release.json", perf_report)
    print(
        f"[perf] DONE: cold prep debug={d_prep}s vs release={r_prep}s; "
        f"5-workload median sum debug={d_sum_ms}ms vs release={r_sum_ms}ms "
        f"({perf_report['ratios']['release_compile_speedup_over_debug_x']}x faster in release)",
        flush=True,
    )
    return perf_report


# ---------------------------------------------------------------------------
# Stage 3: Final Verified Dual Manifests & Cross-Target Negative Controls
# ---------------------------------------------------------------------------


def build_final_dual_manifests(
    perf_dir: Path,
    repo_root: Path = REPO_ROOT,
    parser_root: Path | None = None,
) -> tuple[dict[str, Any], dict[str, Any]]:
    """Build final M7-C3 `m7.host-manifest/1` (state=`verified`) and `m7.target-manifest/1`."""
    if parser_root is None:
        parser_root = resolve_parser_root(repo_root)
    now_utc = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    rustc_ver = subprocess.check_output(["rustc", "--version"], text=True).strip()
    cargo_ver = subprocess.check_output(["cargo", "--version"], text=True).strip()
    uname_a = subprocess.check_output(["uname", "-a"], text=True).strip()
    lld_path = m7.resolve_lld()
    lld_sha = m7.sha256_file(lld_path)
    lld_ver = subprocess.check_output([str(lld_path), "--version"], text=True).strip().splitlines()[0]

    lock_sha = m7.sha256_file(repo_root / "Cargo.lock")
    lang_sha = m7.git_rev_parse(repo_root, "HEAD")
    lang_branch = m7.git_branch(repo_root)
    parser_sha = m7.git_rev_parse(parser_root, "HEAD")

    prepare_bin = (repo_root / "target/release/prepare-gen1").resolve()
    if not prepare_bin.is_file():
        raise FileNotFoundError(f"missing prepare-gen1 binary: {prepare_bin}")

    gen1_debug = inspect_gen1_dir(perf_dir / "debug", "debug")
    gen1_release = inspect_gen1_dir(perf_dir / "release", "release")

    host_manifest: dict[str, Any] = {
        "schema": m7.HOST_MANIFEST_SCHEMA,
        "generated_at_utc": now_utc,
        "host": {
            "os": platform.system().lower(),
            "arch": platform.machine(),
            "triple": m7.TARGET_TRIPLE,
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
                "prepare_gen1_sha256": m7.sha256_file(prepare_bin),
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
        "aa2r_recovery_snapshot": copy.deepcopy(PLAN1505_VERIFIED_RECOVERY),
    }

    rt_dir = (repo_root / "target" / m7.TARGET_TRIPLE / "runtime-dev").resolve()
    archives: list[dict[str, Any]] = []
    for role, crate_name, filename in m7.EXPECTED_RUNTIME_ARCHIVES:
        apath = rt_dir / filename
        if not apath.is_file():
            raise FileNotFoundError(f"missing ARM64 target runtime archive: {apath}")
        archives.append({
            "role": role,
            "crate": crate_name,
            "filename": filename,
            "path": str(apath),
            "profile": "runtime-dev",
            "target_triple": m7.TARGET_TRIPLE,
            "elf_machine": m7.TARGET_ELF_MACHINE,
            "bytes": apath.stat().st_size,
            "sha256": m7.sha256_file(apath),
        })

    target_manifest: dict[str, Any] = {
        "schema": m7.TARGET_MANIFEST_SCHEMA,
        "generated_at_utc": now_utc,
        "target": {
            "triple": m7.TARGET_TRIPLE,
            "os": "linux",
            "arch": "aarch64",
            "env": "gnu",
            "elf_machine": m7.TARGET_ELF_MACHINE,
            "abi": m7.TARGET_ABI,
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
            "schema": m7.HOST_MANIFEST_SCHEMA,
            "host_triple": m7.TARGET_TRIPLE,
            "cargo_lock_sha256": lock_sha,
        },
    }
    return host_manifest, target_manifest


def validate_final_verified_dual_manifests(
    host_manifest: dict[str, Any],
    target_manifest: dict[str, Any],
) -> list[str]:
    """Strict M7-C3 final signoff validator: base dual-manifest rules PLUS verified recovery state."""
    errors = m7.validate_dual_manifest_pair(host_manifest, target_manifest)
    if errors:
        return errors
    aa2r = host_manifest.get("aa2r_recovery_snapshot", {})
    if aa2r.get("state") != "verified":
        errors.append(
            f"M7-C3 final host manifest requires aa2r_recovery_snapshot.state == 'verified', got {aa2r.get('state')!r}"
        )
    if not m7.HEX64_RE.match(str(aa2r.get("snapshot_cargo_lock_sha256", ""))):
        errors.append("M7-C3 final host manifest missing 64-hex aa2r_recovery_snapshot.snapshot_cargo_lock_sha256")
    if int(aa2r.get("snapshot_files_count", 0)) != 120:
        errors.append(f"expected snapshot_files_count == 120, got {aa2r.get('snapshot_files_count')!r}")
    if int(aa2r.get("external_dependencies", -1)) != 0:
        errors.append("aa2r_recovery_snapshot.external_dependencies must be 0")
    if int(aa2r.get("manual_rs_edits", -1)) != 0:
        errors.append("aa2r_recovery_snapshot.manual_rs_edits must be 0")
    return errors


def verify_dual_manifest_negative_controls(
    host_manifest: dict[str, Any],
    target_manifest: dict[str, Any],
) -> dict[str, Any]:
    """Run deterministic negative cross-target mixing & tamper refusal checks."""
    controls: list[dict[str, Any]] = []

    # 1. Cross-target x86_64 archive mixed into ARM64 target manifest
    bad_arch = copy.deepcopy(target_manifest)
    bad_arch["runtime_archives"][0]["elf_machine"] = "EM_X86_64"
    bad_arch["runtime_archives"][0]["target_triple"] = "x86_64-unknown-linux-gnu"
    errs_arch = m7.validate_dual_manifest_pair(host_manifest, bad_arch)
    ok_arch = any("cross-target mixing" in e for e in errs_arch)
    controls.append({"id": "cross_target_x86_archive", "rejected": ok_arch, "errors": errs_arch})

    # 2. Win64 ABI mixed into Linux ARM64 target manifest
    bad_abi = copy.deepcopy(target_manifest)
    bad_abi["target"]["abi"] = "Win64"
    errs_abi = m7.validate_dual_manifest_pair(host_manifest, bad_abi)
    ok_abi = any("target.abi" in e for e in errs_abi)
    controls.append({"id": "cross_target_win64_abi", "rejected": ok_abi, "errors": errs_abi})

    # 3. Dynamic PT_INTERP violates static ELF64 policy
    bad_interp = copy.deepcopy(target_manifest)
    bad_interp["elf_policy"]["pt_interp"] = "/lib/ld-linux-aarch64.so.1"
    errs_interp = m7.validate_dual_manifest_pair(host_manifest, bad_interp)
    ok_interp = any("pt_interp" in e for e in errs_interp)
    controls.append({"id": "dynamic_pt_interp", "rejected": ok_interp, "errors": errs_interp})

    # 4. Cargo.lock drift between host and target
    bad_lock = copy.deepcopy(target_manifest)
    bad_lock["host_manifest_ref"]["cargo_lock_sha256"] = "0" * 64
    errs_lock = m7.validate_dual_manifest_pair(host_manifest, bad_lock)
    ok_lock = any("Cargo.lock drift" in e for e in errs_lock)
    controls.append({"id": "cargo_lock_drift", "rejected": ok_lock, "errors": errs_lock})

    # 5. Unverified recovery state refused by final M7-C3 gate
    bad_state = copy.deepcopy(host_manifest)
    bad_state["aa2r_recovery_snapshot"]["state"] = "not_yet_generated"
    errs_state = validate_final_verified_dual_manifests(bad_state, target_manifest)
    ok_state = any("verified" in e for e in errs_state)
    controls.append({"id": "unverified_recovery_state", "rejected": ok_state, "errors": errs_state})

    all_rejected = all(c["rejected"] for c in controls)
    return {
        "all_rejected": all_rejected,
        "count": len(controls),
        "controls": controls,
    }


def run_dual_manifests(
    out_dir: Path,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    out_dir = out_dir.resolve()
    perf_dir = out_dir / "perf"
    if not (perf_dir / "debug/aac1053-compile.exe").is_file() or not (perf_dir / "release/aac1053-compile.exe").is_file():
        raise FileNotFoundError(
            f"missing prepared perf/{{debug,release}} under {perf_dir}; run --perf first"
        )
    host_m, target_m = build_final_dual_manifests(perf_dir, repo_root=repo_root)
    errs = validate_final_verified_dual_manifests(host_m, target_m)
    if errs:
        raise RuntimeError(f"final dual manifest validation failed: {errs}")
    neg = verify_dual_manifest_negative_controls(host_m, target_m)
    if not neg["all_rejected"]:
        raise RuntimeError(f"dual manifest negative controls failed: {neg}")

    host_path = out_dir / "host-manifest.json"
    target_path = out_dir / "target-manifest.json"
    m7.write_json(host_path, host_m)
    m7.write_json(target_path, target_m)
    print(
        f"[dual-manifests] DONE: host={host_path.name} (state={host_m['aa2r_recovery_snapshot']['state']}), "
        f"target={target_path.name} ({len(target_m['runtime_archives'])} archives), "
        f"negative_controls={neg['count']}/{neg['count']} rejected",
        flush=True,
    )
    return {
        "host_manifest": str(host_path),
        "host_manifest_sha256": m7.sha256_file(host_path),
        "target_manifest": str(target_path),
        "target_manifest_sha256": m7.sha256_file(target_path),
        "aa2r_recovery_state": host_m["aa2r_recovery_snapshot"]["state"],
        "runtime_archives_count": len(target_m["runtime_archives"]),
        "negative_controls": neg,
        "validated": True,
    }


# ---------------------------------------------------------------------------
# Stage 4: Signoff Checklist & Cross-Doc Validators (Pure, zero builds)
# ---------------------------------------------------------------------------


def validate_signoff_checklist_doc(markdown_text: str) -> dict[str, Any]:
    """Validate `docs/guides/m7-bootstrap-signoff-checklist.md` completeness and honesty."""
    errors: list[str] = []
    for token in REQUIRED_SIGNOFF_TOKENS:
        if token not in markdown_text:
            errors.append(f"missing required signoff token `{token}`")
    if "aace-dev" not in markdown_text or "只读" not in markdown_text:
        errors.append("must state `aace-dev` read-only boundary")
    if "默认" not in markdown_text or "RACE" not in markdown_text:
        errors.append("must state product default remains RACE")
    return {
        "valid": len(errors) == 0,
        "errors": errors,
    }


def validate_cross_doc_consistency(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Check cross-references between M7 signoff checklist, inventory, roadmaps, and Design 78."""
    errors: list[str] = []
    checks = [
        ("docs/guides/m7-bootstrap-signoff-checklist.md", ("v0.6-M7", "PLAN-1506", "m7.host-manifest/1")),
        ("docs/guides/m7-bootstrap-inventory.md", ("m7-bootstrap-signoff-checklist.md", "PLAN-1506")),
        ("docs/design/strategy/v06-m7-delivery-roadmap.md", ("m7-bootstrap-signoff-checklist.md", "v0.6-M7")),
        ("docs/roadmap-v0.6.md", ("m7-bootstrap-signoff-checklist.md", "v0.6-M7", "M8.5")),
        ("docs/design/78-v06-aace-and-product-architecture.md", ("m7-bootstrap-signoff-checklist.md", "v0.6-M7")),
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
    return {"valid": len(errors) == 0, "errors": errors}


# ---------------------------------------------------------------------------
# CLI Entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--clean-rebuild", action="store_true", help="run zero-handwritten-syntax clean rebuild proof")
    parser.add_argument("--perf", action="store_true", help="run real Spark ARM64 debug vs release performance comparison")
    parser.add_argument("--dual-manifests", action="store_true", help="emit & validate final verified dual manifests")
    parser.add_argument("--all", action="store_true", help="run all three stages and emit m7-c3-summary.json")
    parser.add_argument("--out", type=Path, required=True, help="output artifact root (e.g. $P/m7-c3)")
    args = parser.parse_args(argv)

    if not (args.all or args.clean_rebuild or args.perf or args.dual_manifests):
        parser.error("select at least one of --all, --clean-rebuild, --perf, --dual-manifests")

    started = monotonic()
    out_dir = args.out.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    summary: dict[str, Any] = {
        "schema": SUMMARY_SCHEMA,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "target": m7.TARGET_TRIPLE,
        "repo_commit": m7.git_rev_parse(REPO_ROOT, "HEAD"),
        "cargo_lock_sha256": m7.sha256_file(REPO_ROOT / "Cargo.lock"),
    }

    if args.all or args.clean_rebuild:
        cr = run_clean_rebuild(out_dir, repo_root=REPO_ROOT)
        summary["clean_rebuild"] = {
            "receipt": str(out_dir / "clean-rebuild-receipt.json"),
            "receipt_sha256": m7.sha256_file(out_dir / "clean-rebuild-receipt.json"),
            "total_at_files": cr["clean_closure"]["total_at_files"],
            "forbidden_files_found": len(cr["clean_closure"]["forbidden_files_found"]),
            "forbidden_imports_found": len(cr["clean_closure"]["forbidden_imports_found"]),
            "repo_handwritten_intact": cr["repo_handwritten_intact"]["intact"],
            "tests_passed": cr["totals"]["tests_passed"],
            "wall_seconds": cr["totals"]["wall_seconds"],
        }

    if args.all or args.perf:
        perf = run_perf_comparison(out_dir, repo_root=REPO_ROOT)
        summary["perf"] = {
            "receipt": str(out_dir / "perf-debug-vs-release.json"),
            "receipt_sha256": m7.sha256_file(out_dir / "perf-debug-vs-release.json"),
            "ratios": perf["ratios"],
            "wall_seconds": perf["wall_seconds"],
        }

    if args.all or args.dual_manifests:
        dm = run_dual_manifests(out_dir, repo_root=REPO_ROOT)
        summary["dual_manifests"] = dm

    summary["wall_seconds"] = round(monotonic() - started, 3)
    summary["all_passed"] = True
    if args.all or (
        (out_dir / "clean-rebuild-receipt.json").is_file()
        and (out_dir / "perf-debug-vs-release.json").is_file()
        and (out_dir / "host-manifest.json").is_file()
        and (out_dir / "target-manifest.json").is_file()
    ):
        if "clean_rebuild" not in summary and (out_dir / "clean-rebuild-receipt.json").is_file():
            cr = json.loads((out_dir / "clean-rebuild-receipt.json").read_text(encoding="utf-8"))
            summary["clean_rebuild"] = {
                "receipt": str(out_dir / "clean-rebuild-receipt.json"),
                "receipt_sha256": m7.sha256_file(out_dir / "clean-rebuild-receipt.json"),
                "total_at_files": cr["clean_closure"]["total_at_files"],
                "forbidden_files_found": len(cr["clean_closure"]["forbidden_files_found"]),
                "forbidden_imports_found": len(cr["clean_closure"]["forbidden_imports_found"]),
                "repo_handwritten_intact": cr["repo_handwritten_intact"]["intact"],
                "tests_passed": cr["totals"]["tests_passed"],
                "wall_seconds": cr["totals"]["wall_seconds"],
            }
        m7.write_json(out_dir / "m7-c3-summary.json", summary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
