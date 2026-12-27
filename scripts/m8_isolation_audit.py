#!/usr/bin/env python3
"""PLAN-1507 (M8 A1): M8 clean-candidate baseline freeze, 5-category RACE/bridge/
handwritten-syntax isolation audit gate, cache-key isolation verification, and
strict Schema validators for `m8.candidate-manifest/1` & `m8.three-path-recovery/1`.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1507"
  mkdir -p "$P/tmp" "$P/m8-a1"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" RUSTC_WRAPPER=""

  # 1. Freeze live cross-repo M8 starting baseline & honest debt scan
  python3 -B scripts/m8_isolation_audit.py --freeze-baseline --out "$P/m8-a1"

  # 2. Audit a candidate closure directory (and optional manifest)
  python3 -B scripts/m8_isolation_audit.py --audit-closure <dir> [--manifest <file>] --out "$P/m8-a1"

  # 3. Validate candidate manifest or three-path recovery receipt
  python3 -B scripts/m8_isolation_audit.py --validate-manifest <candidate.json>
  python3 -B scripts/m8_isolation_audit.py --validate-recovery <recovery.json>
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
import subprocess
import sys
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent

TARGET_TRIPLE = "aarch64-unknown-linux-gnu"
TARGET_ABI = "AAPCS64"
TARGET_ELF_MACHINE = "EM_AARCH64"

BASELINE_SCHEMA = "m8.baseline-inventory/1"
CLOSURE_AUDIT_SCHEMA = "m8.closure-audit/1"
CANDIDATE_MANIFEST_SCHEMA = "m8.candidate-manifest/1"
THREE_PATH_RECOVERY_SCHEMA = "m8.three-path-recovery/1"

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

SKIP_DIRS = {".git", "target", "node_modules", "__pycache__"}

# Five handwritten syntax files retired from AACE candidate closures (preserved on disk for RACE until M8.5-E).
HANDWRITTEN_SYNTAX_FILES = (
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
)
HANDWRITTEN_SYNTAX_REPO_PATHS = tuple(f"aac/syntax/{name}" for name in HANDWRITTEN_SYNTAX_FILES)
HANDWRITTEN_SYNTAX_STEMS = tuple(name[:-3] for name in HANDWRITTEN_SYNTAX_FILES)

# Plan-022 10-module pure-Auto grammar compiler & 5-module emitter in auto-parser/bootstrap/auto-parser-auto/.
PLAN022_AUTOPARSER_MODULES = (
    "grammar_frontend_gen.at",
    "gx_atom.at",
    "gx_compile.at",
    "gx_crypto.at",
    "gx_emit_modules.at",
    "gx_emit_tables.at",
    "gx_tpl_ast.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_rt.at",
)

# Five retirement categories strictly excluded from AACE candidate build inputs, runtime paths, and closures.
RETIREMENT_CATEGORIES = (
    "race_core_stack",
    "rust_project_rs",
    "autoparser_bridge",
    "rust_generator_cli",
    "handwritten_syntax",
)

# Explicit M6 native service catalog (SVC-01..SVC-14).
# `allowed_in_aace_candidate=True` services may remain in the AACE candidate closure under explicit whitelist;
# `SVC-04` (RACE CT transition) and `SVC-07` (RACE AV execution) are excluded from AACE candidate runtime.
M6_SERVICE_CATALOG: dict[str, dict[str, Any]] = OrderedDict([
    ("SVC-01", {
        "name": "Frontend assembly & offline SDK packaging",
        "allowed_in_aace_candidate": True,
        "role": "pure-auto-generator-and-file-handoff",
        "allowed_crates": ["auto-host-runtime"],
    }),
    ("SVC-02", {
        "name": "Project diagnostics & held session (M5PS/1, M4PC/1)",
        "allowed_in_aace_candidate": True,
        "role": "pure-auto-session-and-neutral-client",
        "allowed_crates": ["auto-host-runtime", "auto-diagnostics"],
    }),
    ("SVC-03", {
        "name": "Semantic query & F/T layered modules",
        "allowed_in_aace_candidate": True,
        "role": "pure-auto-ft-query",
        "allowed_crates": ["auto-host-runtime"],
    }),
    ("SVC-04", {
        "name": "RACE CT preparation & scheduling (ace-source-cte transition)",
        "allowed_in_aace_candidate": False,
        "role": "retired-race-transition-ct",
        "allowed_crates": [],
    }),
    ("SVC-05", {
        "name": "Restricted local bridge & AQ01/AR01 exchange",
        "allowed_in_aace_candidate": True,
        "role": "retained-native-bridge-service",
        "allowed_crates": ["ace-aac-bridge"],
    }),
    ("SVC-06", {
        "name": "Native machine codegen & static ELF64 link driver (Cranelift + ld.lld)",
        "allowed_in_aace_candidate": True,
        "role": "retained-native-backend-linker",
        "allowed_crates": [
            "ace-native",
            "ace-collections-runtime",
            "ace-text-runtime",
            "ace-data-runtime",
            "ace-typed-entry-runtime",
            "ace-sched-runtime",
            "ld.lld",
        ],
    }),
    ("SVC-07", {
        "name": "RACE AV bytecode execution & lowering reference (ace-av / ace-lowering)",
        "allowed_in_aace_candidate": False,
        "role": "retired-race-av-replaced-by-aav",
        "allowed_crates": [],
    }),
    ("SVC-08", {
        "name": "Gen1 foreign declaration admission & checked ABC verification",
        "allowed_in_aace_candidate": True,
        "role": "retained-native-foreign-admission",
        "allowed_crates": ["ace-aac-bridge", "ace-native", "auto-host-runtime"],
    }),
    ("SVC-09", {
        "name": "Host reverse calls, M4CE/1 & 4-source neutral diagnostics",
        "allowed_in_aace_candidate": True,
        "role": "retained-neutral-host-contract",
        "allowed_crates": ["auto-host-runtime", "auto-diagnostics", "auto-atom", "auto-val"],
    }),
    ("SVC-10", {
        "name": "Native async port, CancelScope & callback lease runtime",
        "allowed_in_aace_candidate": True,
        "role": "retained-native-async-runtime",
        "allowed_crates": ["ace-collections-runtime", "ace-native"],
    }),
    ("SVC-11", {
        "name": "AA2R generated Rust runtime stdlib (a2r-std & neutral a2r_std)",
        "allowed_in_aace_candidate": True,
        "role": "retained-aa2r-runtime-stdlib",
        "allowed_crates": ["a2r-std", "auto-host-runtime"],
    }),
    ("SVC-12", {
        "name": "AutoABI bidirectional FFI binding & marshaling",
        "allowed_in_aace_candidate": True,
        "role": "retained-native-abi-binding",
        "allowed_crates": ["auto-bindgen", "auto-host-runtime"],
    }),
    ("SVC-13", {
        "name": "Neutral implementation selection (--ace-impl) & product hooks (CS-34..37, CS-43)",
        "allowed_in_aace_candidate": True,
        "role": "retained-neutral-impl-selection",
        "allowed_crates": ["auto-host-runtime", "auto-ace-session", "auto-ace-config"],
    }),
    ("SVC-14", {
        "name": "External repo host adoption contract (auto-ui, auto-parser, auto-man, ROS2 ForeignView)",
        "allowed_in_aace_candidate": True,
        "role": "external-host-adoption-boundary",
        "allowed_crates": ["auto-host-runtime"],
    }),
])

ALLOWED_M6_SERVICE_IDS = frozenset(
    svc_id for svc_id, meta in M6_SERVICE_CATALOG.items() if meta["allowed_in_aace_candidate"]
)
RETIRED_M6_SERVICE_IDS = frozenset(
    svc_id for svc_id, meta in M6_SERVICE_CATALOG.items() if not meta["allowed_in_aace_candidate"]
)
ALLOWED_NATIVE_CRATE_WHITELIST = frozenset(
    crate
    for meta in M6_SERVICE_CATALOG.values()
    if meta["allowed_in_aace_candidate"]
    for crate in meta["allowed_crates"]
)

# Forbidden crates / modules / paths by retirement category.
FORBIDDEN_RACE_CORE_CRATES = frozenset({
    "ace-core",
    "ace_core",
    "ace-av",
    "ace_av",
    "ace-a2x-rust",
    "ace_a2x_rust",
    "ace-lowering",
    "ace_lowering",
    "ace-source-query",
    "ace_source_query",
    "ace-source-cte",
    "ace_source_cte",
    "auto-lang-ace-host",
    "auto_lang_ace_host",
})
FORBIDDEN_BRIDGE_CRATES = frozenset({
    "ace-frontend-autoparser",
    "ace_frontend_autoparser",
})
FORBIDDEN_RUST_GENERATOR_TOKENS = frozenset({
    "auto-parser-cli",
    "auto_parser_cli",
    "rust-autoparser-cli",
    "aace_codegen.rs",
    "auto-parser/crates/auto-parser",
})

# Regex detectors for source/config scanning (run after stripping comments and string literals on code files,
# and directly on Cargo.toml / JSON / manifest text).
RE_USE_APP_SYNTAX = re.compile(r"\buse\s+app\.syntax_[A-Za-z0-9_.]*")
RE_HANDWRITTEN_SYNTAX_REF = re.compile(
    r"\b(?:syntax_program|syntax_lexer|syntax_parse|syntax_grammar_data|syntax_frontend)\b"
)
RE_AUTOPARSER_BRIDGE = re.compile(r"\bace[-_]frontend[-_]autoparser\b")
RE_RUST_PROJECT_RS = re.compile(
    r"auto[-_]lang[-_]ace[-_]host(?:/src/project\.rs|::project\b)"
    r"|\bcrates/auto-lang-ace-host/src/project\.rs\b"
)
RE_RACE_CORE_CODE = re.compile(
    r"\b(?:ace_core|ace-core|ace_av|ace-av|ace_a2x_rust|ace-a2x-rust|"
    r"ace_lowering|ace-lowering|ace_source_query|ace-source-query|"
    r"ace_source_cte|ace-source-cte)\b"
)
RE_RUST_GENERATOR_CLI = re.compile(
    r"\b(?:auto[-_]parser[-_]cli|rust[-_]autoparser[-_]cli)\b"
    r"|aace_codegen\.rs\b"
    r"|auto-parser/crates/auto-parser\b"
    r"|target/(?:debug|release)/auto-parser\b"
)

THREE_RECOVERY_PATH_IDS = (
    "previous_ace",
    "aa2r_zero_seed_rust_snapshot",
    "frozen_compatible_race",
)
REQUIRED_REPLAY_RECEIPTS = (
    "product",
    "memory_safety_1338",
    "amp_persistence",
)

REQUIRED_INVENTORY_TOKENS = (
    "m8.baseline-inventory/1",
    "m8.candidate-manifest/1",
    "m8.three-path-recovery/1",
    "m8.closure-audit/1",
    "aarch64-unknown-linux-gnu",
    "RACE",
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
    "ace-frontend-autoparser",
    "crates/auto-lang-ace-host/src/project.rs",
    "gen1_modules()",
    "gen1_compile_modules()",
    "SVC-01",
    "SVC-04",
    "SVC-07",
    "SVC-14",
    "ace_impl",
    "frontend_identity",
    "target_triple",
    "previous_ace",
    "aa2r_zero_seed_rust_snapshot",
    "frozen_compatible_race",
    "D-M7-B2-01",
    "D-M7-B2-05",
    "gx_crypto.at",
    "ui290_v01",
    "CS-34",
    "CS-37",
    "m8_isolation_audit.py",
    "test_m8_isolation_audit.py",
    "aace-module-dependencies.py",
    "--check-m8-isolation",
)


# ---------------------------------------------------------------------------
# Basic helpers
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


def aggregate_files_sha256(entries: list[tuple[str, str]]) -> str:
    h = hashlib.sha256()
    for rel, digest in sorted(entries):
        h.update(f"{rel}\t{digest}\n".encode("utf-8"))
    return h.hexdigest()


def count_lines(path: Path) -> int:
    return len(path.read_text(encoding="utf-8", errors="replace").splitlines())


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def strip_comments_and_strings(source: str) -> str:
    """Blank out // comments, /* */ block comments, and quoted strings while preserving newlines."""
    out: list[str] = []
    i = 0
    n = len(source)
    while i < n:
        ch = source[i]
        if source.startswith("//", i):
            end = source.find("\n", i)
            end = n if end < 0 else end
            out.append(" " * (end - i))
            i = end
        elif source.startswith("/*", i):
            end = source.find("*/", i + 2)
            end = n - 2 if end < 0 else end
            body = source[i:end + 2]
            out.append("".join("\n" if c == "\n" else " " for c in body))
            i = end + 2
        elif ch in "\"'":
            quote = ch
            j = i + 1
            while j < n and source[j] != quote:
                if source[j] == "\\":
                    j += 1
                elif source[j] == "\n":
                    break
                j += 1
            if j >= n or source[j] != quote:
                out.append(" ")
                i += 1
                continue
            out.append(quote + " " * (j - i - 1) + quote)
            i = j + 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def line_of(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def git_output(repo_dir: Path, args: list[str]) -> str | None:
    try:
        proc = subprocess.run(
            ["git", "-C", str(repo_dir), *args],
            capture_output=True,
            text=True,
            check=True,
        )
        return proc.stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return None


def git_show_bytes(repo_dir: Path, spec: str) -> bytes | None:
    try:
        proc = subprocess.run(
            ["git", "-C", str(repo_dir), "show", spec],
            capture_output=True,
            check=True,
        )
        return proc.stdout
    except (OSError, subprocess.CalledProcessError):
        return None


def find_autostack_root(repo_root: Path = REPO_ROOT) -> Path | None:
    """Locate the autostack root containing sibling repos (works in main checkout and worktrees)."""
    env_root = os.environ.get("AUTOSTACK_ROOT")
    if env_root:
        cand = Path(env_root).resolve()
        if (cand / "auto-parser" / ".git").exists():
            return cand

    resolved = repo_root.resolve()
    candidates: list[Path] = [resolved.parent, resolved.parent.parent.parent]

    common_dir = git_output(resolved, ["rev-parse", "--git-common-dir"])
    if common_dir:
        cpath = Path(common_dir)
        if not cpath.is_absolute():
            cpath = (resolved / cpath).resolve()
        else:
            cpath = cpath.resolve()
        # Usually <autostack>/auto-lang/.git -> parent.parent is <autostack>
        candidates.append(cpath.parent.parent)

    candidates.append((Path.home() / "autostack").resolve())

    seen: set[Path] = set()
    for cand in candidates:
        if cand in seen:
            continue
        seen.add(cand)
        if (cand / "auto-parser" / ".git").exists():
            return cand
    return None


def _violation(code: str, category: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([
        ("code", code),
        ("category", category),
        ("where", where),
        ("detail", detail),
    ])


# ---------------------------------------------------------------------------
# Stage 1: Live Cross-Repo M8 Baseline Freeze (`--freeze-baseline`)
# ---------------------------------------------------------------------------


def _scan_at_tree(root_dir: Path, file_filter: set[str] | None = None) -> dict[str, Any]:
    if not root_dir.is_dir():
        return OrderedDict([
            ("available", False),
            ("files_count", 0),
            ("lines_total", 0),
            ("bytes_total", 0),
            ("aggregate_sha256", None),
        ])
    entries: list[tuple[str, str]] = []
    lines_total = 0
    bytes_total = 0
    for base, dirs, files in os.walk(root_dir):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in sorted(files):
            if not name.endswith(".at"):
                continue
            if file_filter is not None and name not in file_filter:
                continue
            fpath = Path(base) / name
            rel = fpath.relative_to(root_dir).as_posix()
            raw = fpath.read_bytes()
            entries.append((rel, sha256_bytes(raw)))
            bytes_total += len(raw)
            lines_total += len(raw.decode("utf-8", errors="replace").splitlines())
    return OrderedDict([
        ("available", True),
        ("files_count", len(entries)),
        ("lines_total", lines_total),
        ("bytes_total", bytes_total),
        ("aggregate_sha256", aggregate_files_sha256(entries)),
    ])


def _scan_repo_identity(repo_dir: Path, name: str, readonly: bool) -> dict[str, Any]:
    if not repo_dir.is_dir() or not (repo_dir / ".git").exists():
        return OrderedDict([
            ("name", name),
            ("available", False),
            ("readonly", readonly),
        ])
    head_commit = git_output(repo_dir, ["rev-parse", "HEAD"])
    head_branch = git_output(repo_dir, ["rev-parse", "--abbrev-ref", "HEAD"])
    default_branch = None
    default_branch_commit = None
    for candidate in ("master", "main"):
        rev = git_output(repo_dir, ["rev-parse", "--verify", f"{candidate}^{{commit}}"])
        if rev:
            default_branch = candidate
            default_branch_commit = rev
            break
    tags = OrderedDict()
    for tag in ("v0.6-M7", "v0.6-M3.5"):
        rev = git_output(repo_dir, ["rev-parse", "--verify", f"{tag}^{{commit}}"])
        if rev:
            tags[tag] = rev
    lock_path = repo_dir / "Cargo.lock"
    disk_lock_sha = sha256_file(lock_path) if lock_path.is_file() else None
    default_lock_sha = None
    if default_branch:
        blob = git_show_bytes(repo_dir, f"{default_branch}:Cargo.lock")
        if blob is not None:
            default_lock_sha = sha256_bytes(blob)
    return OrderedDict([
        ("name", name),
        ("available", True),
        ("readonly", readonly),
        ("head_commit", head_commit),
        ("head_branch", head_branch),
        ("default_branch", default_branch),
        ("default_branch_commit", default_branch_commit),
        ("tags", tags),
        ("cargo_lock_sha256", disk_lock_sha),
        ("default_branch_cargo_lock_sha256", default_lock_sha),
    ])


def _extract_rust_fn_body(source: str, fn_name: str) -> tuple[int, str] | None:
    """Extract (start_line_1based, body_text) of a top-level Rust function."""
    m = re.search(rf"^\s*pub\s+fn\s+{re.escape(fn_name)}\s*\(", source, re.M)
    if not m:
        return None
    brace = source.find("{", m.end())
    if brace < 0:
        return None
    depth = 0
    i = brace
    n = len(source)
    while i < n:
        ch = source[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return line_of(source, m.start()), source[m.start():i + 1]
        i += 1
    return None


def scan_gen1_handwritten_refs(repo_root: Path) -> dict[str, Any]:
    """Scan `tests/aac-gen1/src/lib.rs` for real remaining handwritten syntax refs."""
    lib_path = repo_root / "tests/aac-gen1/src/lib.rs"
    if not lib_path.is_file():
        return OrderedDict([
            ("file", "tests/aac-gen1/src/lib.rs"),
            ("available", False),
        ])
    text = lib_path.read_text(encoding="utf-8", errors="replace")

    gen1_found = _extract_rust_fn_body(text, "gen1_modules")
    gen1_retired: list[dict[str, Any]] = []
    gen1_all_syntax: list[str] = []
    gen1_start_line = None
    if gen1_found is not None:
        gen1_start_line, body = gen1_found
        for rel_idx, line in enumerate(body.splitlines()):
            abs_line = gen1_start_line + rel_idx
            for fname in HANDWRITTEN_SYNTAX_FILES:
                if f'"{fname}"' in line or f"/{fname}" in line:
                    if not any(item["file"] == fname for item in gen1_retired):
                        gen1_retired.append(OrderedDict([
                            ("file", fname),
                            ("line", abs_line),
                        ]))
            for m in re.finditer(r'"(syntax_[A-Za-z0-9_]+\.at)"', line):
                if m.group(1) not in gen1_all_syntax:
                    gen1_all_syntax.append(m.group(1))

    compile_found = _extract_rust_fn_body(text, "gen1_compile_modules")
    compile_start_line = None
    compile_uses_handwritten = False
    compile_call_line = None
    if compile_found is not None:
        compile_start_line, cbody = compile_found
        for rel_idx, line in enumerate(cbody.splitlines()):
            if "handwritten_semantic_modules" in line:
                compile_uses_handwritten = True
                compile_call_line = compile_start_line + rel_idx
                break

    return OrderedDict([
        ("file", "tests/aac-gen1/src/lib.rs"),
        ("available", True),
        ("gen1_modules", OrderedDict([
            ("fn_start_line", gen1_start_line),
            ("retired_handwritten_syntax_count", len(gen1_retired)),
            ("retired_handwritten_syntax_files", sorted(gen1_retired, key=lambda x: x["file"])),
            ("all_syntax_at_entries_count", len(gen1_all_syntax)),
            ("all_syntax_at_entries", sorted(gen1_all_syntax)),
        ])),
        ("gen1_compile_modules", OrderedDict([
            ("fn_start_line", compile_start_line),
            ("calls_handwritten_semantic_modules", compile_uses_handwritten),
            ("call_line", compile_call_line),
        ])),
    ])


def scan_repo_pattern_refs(
    repo_root: Path,
    roots: tuple[str, ...],
    pattern: re.Pattern[str],
    exts: tuple[str, ...] = (".rs", ".toml", ".at"),
) -> dict[str, Any]:
    """Scan workspace roots for exact file and line match counts (no git subprocess needed)."""
    per_file: list[dict[str, Any]] = []
    total_matches = 0
    for rel_root in roots:
        target = repo_root / rel_root
        if target.is_file():
            files_iter = [target]
        elif target.is_dir():
            files_iter = []
            for base, dirs, files in os.walk(target):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(files):
                    if name.endswith(exts):
                        files_iter.append(Path(base) / name)
        else:
            continue
        for fpath in files_iter:
            raw = fpath.read_text(encoding="utf-8", errors="replace")
            matches = 0
            first_line = None
            for idx, line in enumerate(raw.splitlines(), start=1):
                if pattern.search(line):
                    matches += 1
                    if first_line is None:
                        first_line = idx
            if matches > 0:
                total_matches += matches
                per_file.append(OrderedDict([
                    ("file", fpath.relative_to(repo_root).as_posix()),
                    ("matches", matches),
                    ("first_line", first_line),
                ]))
    per_file.sort(key=lambda x: x["file"])
    return OrderedDict([
        ("files_count", len(per_file)),
        ("matches_total", total_matches),
        ("files", per_file),
    ])


def freeze_baseline(repo_root: Path = REPO_ROOT, out_dir: Path | None = None) -> dict[str, Any]:
    """Collect real cross-repo M8 starting baseline and honest debt counts."""
    repo_root = repo_root.resolve()
    autostack_root = find_autostack_root(repo_root)

    repos = OrderedDict()
    repos["auto-lang"] = _scan_repo_identity(repo_root, "auto-lang", readonly=False)
    for sibling in ("auto-parser", "auto-ui", "auto-man", "auto-os"):
        sdir = (autostack_root / sibling) if autostack_root is not None else Path("/nonexistent")
        repos[sibling] = _scan_repo_identity(sdir, sibling, readonly=True)

    # Components
    components = OrderedDict()
    components["aac"] = _scan_at_tree(repo_root / "aac")
    components["aav"] = _scan_at_tree(repo_root / "aav")
    components["aa2r"] = _scan_at_tree(repo_root / "aa2r")

    apa_dir = (
        autostack_root / "auto-parser/bootstrap/auto-parser-auto"
        if autostack_root is not None
        else Path("/nonexistent")
    )
    components["auto_parser_auto_all"] = _scan_at_tree(apa_dir)
    components["auto_parser_auto_plan022"] = _scan_at_tree(
        apa_dir, file_filter=set(PLAN022_AUTOPARSER_MODULES)
    )
    components["generated_frontend_aac_fixture"] = _scan_at_tree(
        repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac"
    )

    # Handwritten syntax files on disk (must remain intact until M8.5-E)
    hw_files: list[dict[str, Any]] = []
    for rel in HANDWRITTEN_SYNTAX_REPO_PATHS:
        fpath = repo_root / rel
        if fpath.is_file():
            raw = fpath.read_bytes()
            hw_files.append(OrderedDict([
                ("path", rel),
                ("present", True),
                ("lines", len(raw.decode("utf-8", errors="replace").splitlines())),
                ("bytes", len(raw)),
                ("sha256", sha256_bytes(raw)),
            ]))
        else:
            hw_files.append(OrderedDict([
                ("path", rel),
                ("present", False),
                ("lines", 0),
                ("bytes", 0),
                ("sha256", None),
            ]))

    # Honest M8 starting gap scan
    gen1_scan = scan_gen1_handwritten_refs(repo_root)
    bridge_scan = scan_repo_pattern_refs(
        repo_root, ("Cargo.toml", "crates", "tests"), RE_AUTOPARSER_BRIDGE
    )
    project_rs_path = repo_root / "crates/auto-lang-ace-host/src/project.rs"
    project_rs_internal = scan_repo_pattern_refs(
        repo_root,
        ("crates/auto-lang-ace-host",),
        re.compile(r"\bcrate::project\b|\bpub\s+mod\s+project\s*;|\bauto_lang_ace_host::project\b"),
        exts=(".rs",),
    )
    project_rs_external = scan_repo_pattern_refs(
        repo_root,
        ("crates", "tests"),
        re.compile(r"\bauto_lang_ace_host::project\b|auto-lang-ace-host/src/project\.rs"),
        exts=(".rs", ".toml"),
    )
    merged_project_files: dict[str, dict[str, Any]] = {}
    for entry in project_rs_internal["files"] + project_rs_external["files"]:
        fname = entry["file"]
        if fname not in merged_project_files:
            merged_project_files[fname] = OrderedDict(entry)
        else:
            # Prefer the richer match record (internal already covers auto_lang_ace_host::project)
            if entry["matches"] > merged_project_files[fname]["matches"]:
                merged_project_files[fname] = OrderedDict(entry)
    merged_list = sorted(merged_project_files.values(), key=lambda x: x["file"])
    project_rs_refs = OrderedDict([
        ("files_count", len(merged_list)),
        ("matches_total", sum(x["matches"] for x in merged_list)),
        ("files", merged_list),
    ])
    neutral_facade_bridge_refs = scan_repo_pattern_refs(
        repo_root,
        ("crates/auto-host-runtime",),
        RE_AUTOPARSER_BRIDGE,
        exts=(".rs", ".toml"),
    )
    neutral_facade_project_refs = scan_repo_pattern_refs(
        repo_root,
        ("crates/auto-host-runtime",),
        re.compile(r"\bauto_lang_ace_host::project\b"),
        exts=(".rs", ".toml"),
    )

    baseline = OrderedDict([
        ("schema", BASELINE_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target_triple", TARGET_TRIPLE),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine()),
            ("python_version", platform.python_version()),
        ])),
        ("policy", OrderedDict([
            ("default_product_impl", "RACE"),
            ("aace_activation", "explicit-opt-in"),
            ("aace_dev_readonly", True),
            ("handwritten_sources_preserved_on_disk", all(item["present"] for item in hw_files)),
            ("platform_scope", "Spark Linux ARM64 only (cross-platform/cutover/delete -> M8.5)"),
        ])),
        ("repos", repos),
        ("components", components),
        ("handwritten_syntax_on_disk", OrderedDict([
            ("files_count", sum(1 for item in hw_files if item["present"])),
            ("expected_count", len(HANDWRITTEN_SYNTAX_REPO_PATHS)),
            ("all_present", all(item["present"] for item in hw_files)),
            ("files", hw_files),
        ])),
        ("starting_gaps", OrderedDict([
            ("gen1_handwritten_refs", gen1_scan),
            ("ace_frontend_autoparser_refs", bridge_scan),
            ("ace_host_project_rs", OrderedDict([
                ("path", "crates/auto-lang-ace-host/src/project.rs"),
                ("present", project_rs_path.is_file()),
                ("lines", count_lines(project_rs_path) if project_rs_path.is_file() else 0),
                ("bytes", project_rs_path.stat().st_size if project_rs_path.is_file() else 0),
                ("sha256", sha256_file(project_rs_path) if project_rs_path.is_file() else None),
                ("workspace_refs", project_rs_refs),
            ])),
            ("neutral_facade_cleanliness", OrderedDict([
                ("crate", "crates/auto-host-runtime"),
                ("autoparser_bridge_refs", neutral_facade_bridge_refs["matches_total"]),
                ("ace_host_project_refs", neutral_facade_project_refs["matches_total"]),
            ])),
            ("m7_handoff_debts", OrderedDict([
                ("d_m7_b2_static_aac_count", 8),
                ("d_m7_b2_ids", ["D-M7-B2-01", "D-M7-B2-02", "D-M7-B2-03", "D-M7-B2-04", "D-M7-B2-05"]),
                ("frozen_syntax_while_rows", 3),
                ("gx_crypto_str_eq_str_boundary", "aac/hir/core_hir.at vs gx_crypto.at (Str == str)"),
                ("ui290_v01_assertion_alignment", "auto-ui@master vs PLAN-1482"),
                ("product_hooks_pending_reconciliation", ["CS-34", "CS-35", "CS-36", "CS-37"]),
            ])),
        ])),
        ("allowed_m6_services", OrderedDict([
            ("allowed_ids", sorted(ALLOWED_M6_SERVICE_IDS)),
            ("retired_from_aace_ids", sorted(RETIRED_M6_SERVICE_IDS)),
            ("allowed_native_crates", sorted(ALLOWED_NATIVE_CRATE_WHITELIST)),
        ])),
    ])

    if out_dir is not None:
        write_json(out_dir / "baseline.json", baseline)
    return baseline


# ---------------------------------------------------------------------------
# Stage 2: Cache Isolation & Dual Schema Validators
# ---------------------------------------------------------------------------


def validate_cache_isolation(cache_cfg: Any, where: str = "cache_isolation") -> list[dict[str, str]]:
    """Verify strict RACE/AACE cache-key axis presence and physical namespace isolation."""
    violations: list[dict[str, str]] = []
    if not isinstance(cache_cfg, dict):
        return [_violation("M8_ISO_CACHE_KEY_INVALID", "cache_isolation", where,
                           "cache_isolation must be a JSON object")]

    ace_impl = cache_cfg.get("ace_impl")
    if ace_impl != "auto":
        violations.append(_violation(
            "M8_ISO_CACHE_KEY_COLLISION" if ace_impl == "rust" else "M8_ISO_CACHE_KEY_INVALID",
            "cache_isolation",
            f"{where}.ace_impl",
            f"AACE candidate cache_impl must be exact 'auto', got {ace_impl!r}",
        ))

    for axis in ("frontend_identity", "target_triple"):
        val = cache_cfg.get(axis)
        if not isinstance(val, str) or not val.strip():
            violations.append(_violation(
                "M8_ISO_CACHE_KEY_INVALID",
                "cache_isolation",
                f"{where}.{axis}",
                f"required cache isolation axis `{axis}` is missing or empty",
            ))

    if cache_cfg.get("shared_with_race") is not False:
        violations.append(_violation(
            "M8_ISO_CACHE_KEY_COLLISION",
            "cache_isolation",
            f"{where}.shared_with_race",
            f"shared_with_race must be false, got {cache_cfg.get('shared_with_race')!r}",
        ))

    aace_ns = cache_cfg.get("cache_namespace")
    race_ns = cache_cfg.get("race_cache_namespace")
    if not isinstance(aace_ns, str) or not aace_ns.strip():
        violations.append(_violation(
            "M8_ISO_CACHE_KEY_INVALID",
            "cache_isolation",
            f"{where}.cache_namespace",
            "cache_namespace must be a non-empty string",
        ))
    if not isinstance(race_ns, str) or not race_ns.strip():
        violations.append(_violation(
            "M8_ISO_CACHE_KEY_INVALID",
            "cache_isolation",
            f"{where}.race_cache_namespace",
            "race_cache_namespace must be declared so collision can be ruled out",
        ))
    if isinstance(aace_ns, str) and isinstance(race_ns, str) and aace_ns.strip() and race_ns.strip():
        a_norm = aace_ns.strip().rstrip("/")
        r_norm = race_ns.strip().rstrip("/")
        if a_norm == r_norm or a_norm.startswith(r_norm + "/") or r_norm.startswith(a_norm + "/"):
            violations.append(_violation(
                "M8_ISO_CACHE_KEY_COLLISION",
                "cache_isolation",
                f"{where}.cache_namespace",
                f"AACE cache namespace `{a_norm}` collides/overlaps with RACE `{r_norm}`",
            ))

    aace_key = cache_cfg.get("cache_key")
    race_key = cache_cfg.get("race_cache_key")
    if aace_key is not None and race_key is not None and aace_key == race_key:
        violations.append(_violation(
            "M8_ISO_CACHE_KEY_COLLISION",
            "cache_isolation",
            f"{where}.cache_key",
            f"AACE cache_key `{aace_key}` equals RACE cache_key",
        ))

    entries = cache_cfg.get("cache_entries")
    if entries is not None:
        if not isinstance(entries, list):
            violations.append(_violation(
                "M8_ISO_CACHE_KEY_INVALID",
                "cache_isolation",
                f"{where}.cache_entries",
                "cache_entries must be a list when present",
            ))
        else:
            for idx, entry in enumerate(entries):
                ewhere = f"{where}.cache_entries[{idx}]"
                if not isinstance(entry, dict):
                    violations.append(_violation("M8_ISO_CACHE_KEY_INVALID", "cache_isolation",
                                                 ewhere, "cache entry must be an object"))
                    continue
                if entry.get("ace_impl") != "auto":
                    violations.append(_violation(
                        "M8_ISO_CACHE_KEY_COLLISION",
                        "cache_isolation",
                        f"{ewhere}.ace_impl",
                        f"cache entry has non-AACE ace_impl={entry.get('ace_impl')!r}",
                    ))
                for req in ("frontend_identity", "target_triple"):
                    if not isinstance(entry.get(req), str) or not entry[req].strip():
                        violations.append(_violation(
                            "M8_ISO_CACHE_KEY_INVALID",
                            "cache_isolation",
                            f"{ewhere}.{req}",
                            f"cache entry missing required axis `{req}`",
                        ))
                if race_ns and isinstance(entry.get("namespace"), str):
                    ens = entry["namespace"].strip().rstrip("/")
                    r_norm = str(race_ns).strip().rstrip("/")
                    if ens == r_norm or ens.startswith(r_norm + "/"):
                        violations.append(_violation(
                            "M8_ISO_CACHE_KEY_COLLISION",
                            "cache_isolation",
                            f"{ewhere}.namespace",
                            f"cache entry namespace `{ens}` collides with RACE `{r_norm}`",
                        ))
    return violations


def validate_candidate_manifest(data: Any) -> list[dict[str, str]]:
    """Strict validator for `m8.candidate-manifest/1`."""
    violations: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_violation("M8_MANIFEST_TYPE", "manifest", "$", "manifest must be a JSON object")]

    if data.get("schema") != CANDIDATE_MANIFEST_SCHEMA:
        violations.append(_violation(
            "M8_MANIFEST_SCHEMA",
            "manifest",
            "$.schema",
            f"expected `{CANDIDATE_MANIFEST_SCHEMA}`, got {data.get('schema')!r}",
        ))

    if not isinstance(data.get("generated_at_utc"), str) or not data["generated_at_utc"].strip():
        violations.append(_violation(
            "M8_MANIFEST_FIELD", "manifest", "$.generated_at_utc", "missing generated_at_utc"
        ))

    if data.get("target_triple") != TARGET_TRIPLE:
        violations.append(_violation(
            "M8_MANIFEST_TARGET_TRIPLE",
            "manifest",
            "$.target_triple",
            f"expected `{TARGET_TRIPLE}`, got {data.get('target_triple')!r}",
        ))

    cand_digest = data.get("candidate_digest")
    if not isinstance(cand_digest, str) or not HEX64_RE.match(cand_digest):
        violations.append(_violation(
            "M8_MANIFEST_DIGEST", "manifest", "$.candidate_digest",
            "candidate_digest must be a 64-hex SHA-256",
        ))

    if data.get("isolation_passed") is not True:
        violations.append(_violation(
            "M8_MANIFEST_ISOLATION_NOT_PASSED",
            "manifest",
            "$.isolation_passed",
            f"isolation_passed must be true, got {data.get('isolation_passed')!r}",
        ))

    # Policy invariants (RACE default + handwritten sources preserved on disk until M8.5-E)
    policy = data.get("policy")
    if not isinstance(policy, dict):
        violations.append(_violation("M8_MANIFEST_POLICY", "manifest", "$.policy", "missing policy object"))
    else:
        if policy.get("default_product_impl") != "RACE":
            violations.append(_violation(
                "M8_MANIFEST_DEFAULT_IMPL_VIOLATION",
                "policy",
                "$.policy.default_product_impl",
                f"M8 redline requires default_product_impl == 'RACE', got {policy.get('default_product_impl')!r}",
            ))
        if policy.get("aace_activation") != "explicit-opt-in":
            violations.append(_violation(
                "M8_MANIFEST_POLICY",
                "policy",
                "$.policy.aace_activation",
                f"expected 'explicit-opt-in', got {policy.get('aace_activation')!r}",
            ))
        if policy.get("aace_dev_readonly") is not True:
            violations.append(_violation(
                "M8_MANIFEST_POLICY",
                "policy",
                "$.policy.aace_dev_readonly",
                "aace_dev_readonly must be true",
            ))
        if policy.get("handwritten_sources_preserved_on_disk") is not True:
            violations.append(_violation(
                "M8_MANIFEST_HANDWRITTEN_DELETED",
                "policy",
                "$.policy.handwritten_sources_preserved_on_disk",
                "handwritten_sources_preserved_on_disk must be true throughout M8 (deletion belongs to M8.5-E)",
            ))

    # Source baseline
    src = data.get("source_baseline")
    if not isinstance(src, dict):
        violations.append(_violation("M8_MANIFEST_BASELINE", "manifest", "$.source_baseline",
                                     "missing source_baseline object"))
    else:
        for field in ("auto_lang_commit", "auto_parser_commit"):
            val = src.get(field)
            if not isinstance(val, str) or not HEX40_RE.match(val):
                violations.append(_violation("M8_MANIFEST_BASELINE", "manifest", f"$.source_baseline.{field}",
                                             f"{field} must be a 40-hex git commit"))
        for field in ("auto_lang_cargo_lock_sha256", "auto_parser_cargo_lock_sha256"):
            val = src.get(field)
            if not isinstance(val, str) or not HEX64_RE.match(val):
                violations.append(_violation("M8_MANIFEST_BASELINE", "manifest", f"$.source_baseline.{field}",
                                             f"{field} must be a 64-hex SHA-256"))

    # Components (3 pure-Auto core components + generator + generated 5-module frontend)
    comps = data.get("components")
    if not isinstance(comps, dict):
        violations.append(_violation("M8_MANIFEST_COMPONENTS", "manifest", "$.components",
                                     "missing components object"))
    else:
        for cname in ("aac", "aav", "aa2r", "auto_parser_auto", "generated_frontend"):
            cval = comps.get(cname)
            if not isinstance(cval, dict):
                violations.append(_violation("M8_MANIFEST_COMPONENTS", "manifest", f"$.components.{cname}",
                                             f"missing component `{cname}`"))
                continue
            fcount = cval.get("files_count")
            csha = cval.get("sha256")
            if not isinstance(fcount, int) or fcount <= 0:
                violations.append(_violation("M8_MANIFEST_COMPONENTS", "manifest",
                                             f"$.components.{cname}.files_count",
                                             f"files_count must be > 0, got {fcount!r}"))
            if not isinstance(csha, str) or not HEX64_RE.match(csha):
                violations.append(_violation("M8_MANIFEST_COMPONENTS", "manifest",
                                             f"$.components.{cname}.sha256",
                                             "component sha256 must be 64-hex"))

    # Retained native M6 services whitelist check
    services = data.get("retained_native_services")
    if not isinstance(services, list) or not services:
        violations.append(_violation("M8_MANIFEST_SERVICES", "services", "$.retained_native_services",
                                     "retained_native_services must be a non-empty list"))
    else:
        for idx, svc in enumerate(services):
            swhere = f"$.retained_native_services[{idx}]"
            if not isinstance(svc, dict):
                violations.append(_violation("M8_ISO_UNWHITELISTED_SERVICE", "services", swhere,
                                             "service entry must be an object"))
                continue
            sid = svc.get("service_id")
            if sid not in ALLOWED_M6_SERVICE_IDS:
                violations.append(_violation(
                    "M8_ISO_UNWHITELISTED_SERVICE",
                    "services",
                    f"{swhere}.service_id",
                    f"service `{sid}` is not in allowed M6 AACE whitelist ({sorted(ALLOWED_M6_SERVICE_IDS)})",
                ))
            crates = svc.get("crates", [])
            if not isinstance(crates, list):
                violations.append(_violation("M8_ISO_UNWHITELISTED_SERVICE", "services",
                                             f"{swhere}.crates", "crates must be a list"))
                continue
            for crate in crates:
                if crate in FORBIDDEN_BRIDGE_CRATES:
                    violations.append(_violation("M8_ISO_AUTOPARSER_BRIDGE", "autoparser_bridge",
                                                 f"{swhere}.crates", f"forbidden bridge crate `{crate}`"))
                elif crate in FORBIDDEN_RACE_CORE_CRATES:
                    violations.append(_violation("M8_ISO_RACE_CORE_DEPENDENCY", "race_core_stack",
                                                 f"{swhere}.crates", f"forbidden RACE crate `{crate}`"))
                elif crate in FORBIDDEN_RUST_GENERATOR_TOKENS:
                    violations.append(_violation("M8_ISO_RUST_GENERATOR_CLI", "rust_generator_cli",
                                                 f"{swhere}.crates", f"forbidden Rust generator `{crate}`"))
                elif crate not in ALLOWED_NATIVE_CRATE_WHITELIST:
                    violations.append(_violation(
                        "M8_ISO_UNWHITELISTED_SERVICE",
                        "services",
                        f"{swhere}.crates",
                        f"crate `{crate}` is not in ALLOWED_NATIVE_CRATE_WHITELIST",
                    ))

    # Explicit 5-category retirement confirmation
    excluded = data.get("excluded_retirement_targets")
    if not isinstance(excluded, dict):
        violations.append(_violation("M8_MANIFEST_EXCLUSIONS", "manifest",
                                     "$.excluded_retirement_targets",
                                     "missing excluded_retirement_targets object"))
    else:
        for cat in RETIREMENT_CATEGORIES:
            cobj = excluded.get(cat)
            if not isinstance(cobj, dict):
                violations.append(_violation("M8_MANIFEST_EXCLUSIONS", cat,
                                             f"$.excluded_retirement_targets.{cat}",
                                             f"missing retirement category `{cat}`"))
                continue
            if cobj.get("count") != 0 or cobj.get("isolated") is not True:
                violations.append(_violation(
                    "M8_MANIFEST_EXCLUSION_VIOLATION",
                    cat,
                    f"$.excluded_retirement_targets.{cat}",
                    f"category `{cat}` must report count==0 and isolated==true, got {cobj!r}",
                ))

    # Optional explicit dependencies list must also be clean
    deps = data.get("dependencies")
    if deps is not None:
        if not isinstance(deps, list):
            violations.append(_violation("M8_MANIFEST_DEPS", "manifest", "$.dependencies",
                                         "dependencies must be a list when present"))
        else:
            for idx, dep in enumerate(deps):
                dstr = str(dep)
                dwhere = f"$.dependencies[{idx}]"
                if RE_AUTOPARSER_BRIDGE.search(dstr):
                    violations.append(_violation("M8_ISO_AUTOPARSER_BRIDGE", "autoparser_bridge",
                                                 dwhere, f"forbidden dependency `{dstr}`"))
                if RE_RUST_PROJECT_RS.search(dstr):
                    violations.append(_violation("M8_ISO_RUST_PROJECT_RS", "rust_project_rs",
                                                 dwhere, f"forbidden project.rs dependency `{dstr}`"))
                if RE_RACE_CORE_CODE.search(dstr) or dstr in FORBIDDEN_RACE_CORE_CRATES:
                    violations.append(_violation("M8_ISO_RACE_CORE_DEPENDENCY", "race_core_stack",
                                                 dwhere, f"forbidden RACE crate dependency `{dstr}`"))
                if RE_RUST_GENERATOR_CLI.search(dstr):
                    violations.append(_violation("M8_ISO_RUST_GENERATOR_CLI", "rust_generator_cli",
                                                 dwhere, f"forbidden Rust generator dependency `{dstr}`"))

    # Cache isolation
    violations.extend(validate_cache_isolation(data.get("cache_isolation"), "$.cache_isolation"))
    return violations


def validate_three_path_recovery(data: Any) -> list[dict[str, str]]:
    """Strict validator for `m8.three-path-recovery/1`."""
    violations: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_violation("M8_RECOVERY_TYPE", "recovery", "$", "recovery receipt must be a JSON object")]

    if data.get("schema") != THREE_PATH_RECOVERY_SCHEMA:
        violations.append(_violation(
            "M8_RECOVERY_SCHEMA",
            "recovery",
            "$.schema",
            f"expected `{THREE_PATH_RECOVERY_SCHEMA}`, got {data.get('schema')!r}",
        ))

    if not isinstance(data.get("generated_at_utc"), str) or not data["generated_at_utc"].strip():
        violations.append(_violation("M8_RECOVERY_FIELD", "recovery", "$.generated_at_utc",
                                     "missing generated_at_utc"))

    if data.get("target_triple") != TARGET_TRIPLE:
        violations.append(_violation("M8_RECOVERY_TARGET_TRIPLE", "recovery", "$.target_triple",
                                     f"expected `{TARGET_TRIPLE}`, got {data.get('target_triple')!r}"))

    if data.get("default_product_impl") != "RACE":
        violations.append(_violation("M8_RECOVERY_DEFAULT_IMPL", "recovery", "$.default_product_impl",
                                     f"expected 'RACE', got {data.get('default_product_impl')!r}"))

    target_digest = data.get("target_candidate_digest")
    if not isinstance(target_digest, str) or not HEX64_RE.match(target_digest):
        violations.append(_violation("M8_RECOVERY_TARGET_DIGEST", "recovery", "$.target_candidate_digest",
                                     "target_candidate_digest must be a 64-hex SHA-256"))
        target_digest = None

    paths = data.get("paths")
    if not isinstance(paths, dict):
        violations.append(_violation("M8_RECOVERY_MISSING_PATH", "recovery", "$.paths",
                                     "missing paths object"))
        return violations

    seen_seed_kinds: dict[str, str] = {}
    seen_seed_digests: dict[str, str] = {}

    for pid in THREE_RECOVERY_PATH_IDS:
        pwhere = f"$.paths.{pid}"
        pobj = paths.get(pid)
        if not isinstance(pobj, dict):
            violations.append(_violation(
                "M8_RECOVERY_MISSING_PATH",
                "recovery",
                pwhere,
                f"required recovery path `{pid}` is missing",
            ))
            continue

        if pobj.get("isolated_env") is not True:
            violations.append(_violation("M8_RECOVERY_ENV_NOT_ISOLATED", "recovery",
                                         f"{pwhere}.isolated_env", "isolated_env must be true"))
        if pobj.get("cache_cleared") is not True:
            violations.append(_violation("M8_RECOVERY_CACHE_NOT_CLEARED", "recovery",
                                         f"{pwhere}.cache_cleared", "cache_cleared must be true"))

        seed_kind = pobj.get("seed_kind")
        if not isinstance(seed_kind, str) or not seed_kind.strip():
            violations.append(_violation("M8_RECOVERY_SEED_INVALID", "recovery",
                                         f"{pwhere}.seed_kind", "seed_kind must be non-empty"))
        elif seed_kind in seen_seed_kinds:
            violations.append(_violation(
                "M8_RECOVERY_NON_INDEPENDENT_SEED",
                "recovery",
                f"{pwhere}.seed_kind",
                f"seed_kind `{seed_kind}` duplicates path `{seen_seed_kinds[seed_kind]}`",
            ))
        else:
            seen_seed_kinds[seed_kind] = pid

        seed_digest = pobj.get("seed_digest")
        if not isinstance(seed_digest, str) or not HEX64_RE.match(seed_digest):
            violations.append(_violation("M8_RECOVERY_SEED_INVALID", "recovery",
                                         f"{pwhere}.seed_digest", "seed_digest must be 64-hex"))
        elif seed_digest in seen_seed_digests:
            violations.append(_violation(
                "M8_RECOVERY_NON_INDEPENDENT_SEED",
                "recovery",
                f"{pwhere}.seed_digest",
                f"seed_digest duplicates path `{seen_seed_digests[seed_digest]}`",
            ))
        else:
            seen_seed_digests[seed_digest] = pid

        stages = pobj.get("stages")
        if not isinstance(stages, list) or not stages:
            violations.append(_violation("M8_RECOVERY_STAGES_EMPTY", "recovery",
                                         f"{pwhere}.stages", "stages must be a non-empty list"))
        else:
            for sidx, stage in enumerate(stages):
                swhere = f"{pwhere}.stages[{sidx}]"
                if not isinstance(stage, dict) or not str(stage.get("name", "")).strip():
                    violations.append(_violation("M8_RECOVERY_STAGE_INVALID", "recovery",
                                                 swhere, "stage must have a non-empty name"))
                elif stage.get("status") != "pass":
                    violations.append(_violation("M8_RECOVERY_STAGE_FAILED", "recovery",
                                                 f"{swhere}.status",
                                                 f"stage `{stage.get('name')}` status must be 'pass', got {stage.get('status')!r}"))

        produced = pobj.get("produced_candidate_digest")
        if not isinstance(produced, str) or not HEX64_RE.match(produced):
            violations.append(_violation("M8_RECOVERY_DIGEST_INVALID", "recovery",
                                         f"{pwhere}.produced_candidate_digest",
                                         "produced_candidate_digest must be 64-hex"))
        elif target_digest is not None and produced != target_digest:
            violations.append(_violation(
                "M8_RECOVERY_DIGEST_MISMATCH",
                "recovery",
                f"{pwhere}.produced_candidate_digest",
                f"path `{pid}` produced `{produced}` != target_candidate_digest `{target_digest}`",
            ))

        # Path-specific invariants
        if pid == "previous_ace" and pobj.get("gen2_eq_gen3_zero_diff") is not True:
            violations.append(_violation(
                "M8_RECOVERY_FIXED_POINT_VIOLATION",
                "recovery",
                f"{pwhere}.gen2_eq_gen3_zero_diff",
                "previous_ace path must attest gen2_eq_gen3_zero_diff == true",
            ))
        if pid == "aa2r_zero_seed_rust_snapshot":
            if pobj.get("zero_auto_binaries") is not True or pobj.get("zero_handwritten_race") is not True:
                violations.append(_violation(
                    "M8_RECOVERY_ZERO_SEED_VIOLATION",
                    "recovery",
                    pwhere,
                    "aa2r_zero_seed_rust_snapshot must attest zero_auto_binaries==true and zero_handwritten_race==true",
                ))
        if pid == "frozen_compatible_race":
            base_commit = pobj.get("frozen_race_baseline_commit")
            if not isinstance(base_commit, str) or not HEX40_RE.match(base_commit):
                violations.append(_violation(
                    "M8_RECOVERY_FROZEN_RACE_MISSING",
                    "recovery",
                    f"{pwhere}.frozen_race_baseline_commit",
                    "frozen_compatible_race must declare a 40-hex frozen_race_baseline_commit",
                ))

        # Mandatory product + 1338 + AMP replay receipts per path
        receipts = pobj.get("replay_receipts")
        if not isinstance(receipts, dict):
            violations.append(_violation("M8_RECOVERY_MISSING_REPLAY", "recovery",
                                         f"{pwhere}.replay_receipts", "missing replay_receipts object"))
            continue
        for rname in REQUIRED_REPLAY_RECEIPTS:
            rwhere = f"{pwhere}.replay_receipts.{rname}"
            rec = receipts.get(rname)
            if not isinstance(rec, dict):
                violations.append(_violation("M8_RECOVERY_MISSING_REPLAY", "recovery", rwhere,
                                             f"missing required replay receipt `{rname}`"))
                continue
            if rec.get("passed") is not True:
                violations.append(_violation("M8_RECOVERY_REPLAY_FAILED", "recovery", f"{rwhere}.passed",
                                             f"replay receipt `{rname}` did not pass"))
            if not isinstance(rec.get("cases_passed"), int) or rec["cases_passed"] <= 0:
                violations.append(_violation("M8_RECOVERY_REPLAY_FAILED", "recovery",
                                             f"{rwhere}.cases_passed",
                                             f"replay receipt `{rname}` cases_passed must be > 0"))
            rsha = rec.get("sha256")
            if not isinstance(rsha, str) or not HEX64_RE.match(rsha):
                violations.append(_violation("M8_RECOVERY_REPLAY_INVALID", "recovery", f"{rwhere}.sha256",
                                             f"replay receipt `{rname}` sha256 must be 64-hex"))

    return violations


# ---------------------------------------------------------------------------
# Stage 3: Clean Closure Directory Audit (`--audit-closure`)
# ---------------------------------------------------------------------------


def _scan_cargo_metadata_json(path: Path, rel: str) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []
    try:
        meta = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return [_violation("M8_ISO_METADATA_CORRUPT", "metadata", rel, f"invalid JSON: {exc}")]

    for pkg in meta.get("packages", []):
        pname = str(pkg.get("name", ""))
        if pname in FORBIDDEN_BRIDGE_CRATES:
            violations.append(_violation("M8_ISO_AUTOPARSER_BRIDGE", "autoparser_bridge",
                                         rel, f"cargo metadata package `{pname}`"))
        elif pname in FORBIDDEN_RACE_CORE_CRATES:
            violations.append(_violation("M8_ISO_RACE_CORE_DEPENDENCY", "race_core_stack",
                                         rel, f"cargo metadata package `{pname}`"))
        elif pname in FORBIDDEN_RUST_GENERATOR_TOKENS:
            violations.append(_violation("M8_ISO_RUST_GENERATOR_CLI", "rust_generator_cli",
                                         rel, f"cargo metadata package `{pname}`"))
        for dep in pkg.get("dependencies", []):
            dname = str(dep.get("name", ""))
            dpath = str(dep.get("path", "") or "")
            if dname in FORBIDDEN_BRIDGE_CRATES:
                violations.append(_violation("M8_ISO_AUTOPARSER_BRIDGE", "autoparser_bridge",
                                             rel, f"`{pname}` depends on `{dname}`"))
            elif dname in FORBIDDEN_RACE_CORE_CRATES:
                violations.append(_violation("M8_ISO_RACE_CORE_DEPENDENCY", "race_core_stack",
                                             rel, f"`{pname}` depends on `{dname}`"))
            if RE_RUST_PROJECT_RS.search(dpath):
                violations.append(_violation("M8_ISO_RUST_PROJECT_RS", "rust_project_rs",
                                             rel, f"`{pname}` dependency path `{dpath}`"))
            if RE_RUST_GENERATOR_CLI.search(dpath) or dname in FORBIDDEN_RUST_GENERATOR_TOKENS:
                violations.append(_violation("M8_ISO_RUST_GENERATOR_CLI", "rust_generator_cli",
                                             rel, f"`{pname}` depends on Rust generator `{dname or dpath}`"))
    return violations


def audit_clean_closure(
    target_dir: Path,
    manifest_path: Path | None = None,
    out_dir: Path | None = None,
) -> dict[str, Any]:
    """Audit a candidate closure directory (and optional manifest) across all 5 M8 isolation rules."""
    target_dir = target_dir.resolve()
    violations: list[dict[str, str]] = []
    stats = OrderedDict([
        ("files_scanned", 0),
        ("at_files_scanned", 0),
        ("rs_files_scanned", 0),
        ("toml_files_scanned", 0),
        ("symlinks_found", 0),
    ])

    if not target_dir.is_dir():
        violations.append(_violation(
            "M8_ISO_EMPTY_CLOSURE", "closure", str(target_dir), "target closure directory does not exist"
        ))
    else:
        for base, dirs, files in os.walk(target_dir, followlinks=False):
            base_path = Path(base)
            # Check symlinked directories before pruning
            kept_dirs: list[str] = []
            for dname in sorted(dirs):
                dpath = base_path / dname
                if dpath.is_symlink():
                    stats["symlinks_found"] += 1
                    rel = dpath.relative_to(target_dir).as_posix()
                    violations.append(_violation(
                        "M8_ISO_SYMLINK", "hygiene", rel, "symlink directory forbidden inside clean closure"
                    ))
                    continue
                if dname not in SKIP_DIRS:
                    kept_dirs.append(dname)
            dirs[:] = kept_dirs

            for fname in sorted(files):
                fpath = base_path / fname
                rel = fpath.relative_to(target_dir).as_posix()
                if fpath.is_symlink():
                    stats["symlinks_found"] += 1
                    violations.append(_violation(
                        "M8_ISO_SYMLINK", "hygiene", rel, "symlink file forbidden inside clean closure"
                    ))
                    continue

                stats["files_scanned"] += 1

                # Category 5a: forbidden handwritten syntax files by filename
                if fname in HANDWRITTEN_SYNTAX_FILES:
                    violations.append(_violation(
                        "M8_ISO_HANDWRITTEN_SYNTAX_FILE",
                        "handwritten_syntax",
                        rel,
                        f"retired handwritten syntax file `{fname}` entered clean closure",
                    ))
                if rel.endswith("auto-lang-ace-host/src/project.rs") or fname == "project.rs" and "ace-host" in rel:
                    violations.append(_violation(
                        "M8_ISO_RUST_PROJECT_RS",
                        "rust_project_rs",
                        rel,
                        "Rust `auto-lang-ace-host/src/project.rs` entered clean closure",
                    ))

                # Scan by file kind
                if fname.endswith(".at"):
                    stats["at_files_scanned"] += 1
                    raw = fpath.read_text(encoding="utf-8", errors="replace")
                    code = strip_comments_and_strings(raw)
                    for hit in RE_USE_APP_SYNTAX.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_HANDWRITTEN_SYNTAX_IMPORT",
                            "handwritten_syntax",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden handwritten syntax import `{hit.group(0).strip()}`",
                        ))
                    for hit in RE_HANDWRITTEN_SYNTAX_REF.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_HANDWRITTEN_SYNTAX_IMPORT",
                            "handwritten_syntax",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden handwritten syntax symbol `{hit.group(0)}`",
                        ))
                    for hit in RE_AUTOPARSER_BRIDGE.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_AUTOPARSER_BRIDGE",
                            "autoparser_bridge",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden bridge reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RUST_PROJECT_RS.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RUST_PROJECT_RS",
                            "rust_project_rs",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden Rust project.rs reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RACE_CORE_CODE.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RACE_CORE_DEPENDENCY",
                            "race_core_stack",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden RACE crate reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RUST_GENERATOR_CLI.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RUST_GENERATOR_CLI",
                            "rust_generator_cli",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden Rust generator CLI reference `{hit.group(0)}`",
                        ))

                elif fname.endswith(".rs"):
                    stats["rs_files_scanned"] += 1
                    raw = fpath.read_text(encoding="utf-8", errors="replace")
                    code = strip_comments_and_strings(raw)
                    for hit in RE_AUTOPARSER_BRIDGE.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_AUTOPARSER_BRIDGE",
                            "autoparser_bridge",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden bridge reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RUST_PROJECT_RS.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RUST_PROJECT_RS",
                            "rust_project_rs",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden Rust project.rs reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RACE_CORE_CODE.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RACE_CORE_DEPENDENCY",
                            "race_core_stack",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden RACE crate reference `{hit.group(0)}`",
                        ))
                    for hit in RE_RUST_GENERATOR_CLI.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_RUST_GENERATOR_CLI",
                            "rust_generator_cli",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden Rust generator CLI reference `{hit.group(0)}`",
                        ))
                    for hit in RE_HANDWRITTEN_SYNTAX_REF.finditer(code):
                        violations.append(_violation(
                            "M8_ISO_HANDWRITTEN_SYNTAX_IMPORT",
                            "handwritten_syntax",
                            f"{rel}:{line_of(code, hit.start())}",
                            f"forbidden handwritten syntax reference `{hit.group(0)}`",
                        ))

                elif fname == "Cargo.toml" or fname.endswith(".toml"):
                    stats["toml_files_scanned"] += 1
                    raw = fpath.read_text(encoding="utf-8", errors="replace")
                    # Strip TOML `#` line comments so prose comments don't cause false positives
                    cleaned_lines = [line.split("#", 1)[0] for line in raw.splitlines()]
                    cleaned = "\n".join(cleaned_lines)
                    for hit in RE_AUTOPARSER_BRIDGE.finditer(cleaned):
                        violations.append(_violation(
                            "M8_ISO_AUTOPARSER_BRIDGE",
                            "autoparser_bridge",
                            f"{rel}:{line_of(cleaned, hit.start())}",
                            f"Cargo manifest references `{hit.group(0)}`",
                        ))
                    for hit in RE_RUST_PROJECT_RS.finditer(cleaned):
                        violations.append(_violation(
                            "M8_ISO_RUST_PROJECT_RS",
                            "rust_project_rs",
                            f"{rel}:{line_of(cleaned, hit.start())}",
                            f"Cargo manifest references `{hit.group(0)}`",
                        ))
                    for hit in RE_RACE_CORE_CODE.finditer(cleaned):
                        violations.append(_violation(
                            "M8_ISO_RACE_CORE_DEPENDENCY",
                            "race_core_stack",
                            f"{rel}:{line_of(cleaned, hit.start())}",
                            f"Cargo manifest depends on RACE crate `{hit.group(0)}`",
                        ))
                    if re.search(r"\bauto-lang-ace-host\b", cleaned):
                        violations.append(_violation(
                            "M8_ISO_RACE_CORE_DEPENDENCY",
                            "race_core_stack",
                            rel,
                            "Cargo manifest depends on `auto-lang-ace-host` (RACE product host)",
                        ))
                    for hit in RE_RUST_GENERATOR_CLI.finditer(cleaned):
                        violations.append(_violation(
                            "M8_ISO_RUST_GENERATOR_CLI",
                            "rust_generator_cli",
                            f"{rel}:{line_of(cleaned, hit.start())}",
                            f"Cargo manifest references Rust generator `{hit.group(0)}`",
                        ))

                elif fname == "cargo-metadata.json":
                    violations.extend(_scan_cargo_metadata_json(fpath, rel))

                elif fname == "cache-key.json":
                    try:
                        cache_obj = json.loads(fpath.read_text(encoding="utf-8"))
                    except (OSError, ValueError) as exc:
                        violations.append(_violation(
                            "M8_ISO_CACHE_KEY_INVALID", "cache_isolation", rel, f"invalid JSON: {exc}"
                        ))
                    else:
                        violations.extend(validate_cache_isolation(cache_obj, rel))

        if stats["files_scanned"] == 0:
            violations.append(_violation(
                "M8_ISO_EMPTY_CLOSURE", "closure", str(target_dir), "target closure directory has 0 files"
            ))

    # Optional candidate manifest validation
    if manifest_path is not None:
        mpath = manifest_path.resolve()
        try:
            mdata = json.loads(mpath.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            violations.append(_violation(
                "M8_MANIFEST_READ_ERROR", "manifest", str(mpath), f"cannot read manifest: {exc}"
            ))
        else:
            violations.extend(validate_candidate_manifest(mdata))

    report = OrderedDict([
        ("schema", CLOSURE_AUDIT_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target_dir", str(target_dir)),
        ("manifest_path", str(manifest_path.resolve()) if manifest_path is not None else None),
        ("passed", len(violations) == 0),
        ("stats", stats),
        ("violations_count", len(violations)),
        ("violations", violations),
    ])

    if out_dir is not None:
        write_json(out_dir / "closure-audit.json", report)
    return report


# ---------------------------------------------------------------------------
# Stage 4: Inventory Document Consistency Verification
# ---------------------------------------------------------------------------


def validate_inventory_doc(
    inventory_path: Path,
    baseline: dict[str, Any] | None = None,
) -> list[dict[str, str]]:
    """Verify `docs/guides/m8-candidate-inventory.md` carries required tokens and real measured facts."""
    violations: list[dict[str, str]] = []
    if not inventory_path.is_file():
        return [_violation("M8_INVENTORY_MISSING", "inventory", str(inventory_path),
                           "inventory markdown file is missing")]
    text = inventory_path.read_text(encoding="utf-8", errors="replace")
    for token in REQUIRED_INVENTORY_TOKENS:
        if token not in text:
            violations.append(_violation(
                "M8_INVENTORY_MISSING_TOKEN",
                "inventory",
                inventory_path.name,
                f"required token `{token}` missing from inventory guide",
            ))

    if baseline is not None:
        al_repo = baseline.get("repos", {}).get("auto-lang", {})
        al_lock = al_repo.get("cargo_lock_sha256")
        if al_lock and al_lock[:16] not in text:
            violations.append(_violation(
                "M8_INVENTORY_DRIFT",
                "inventory",
                inventory_path.name,
                f"auto-lang Cargo.lock prefix `{al_lock[:16]}` not recorded in inventory",
            ))
        ap_repo = baseline.get("repos", {}).get("auto-parser", {})
        ap_head = ap_repo.get("head_commit")
        if ap_head and ap_head[:10] not in text:
            violations.append(_violation(
                "M8_INVENTORY_DRIFT",
                "inventory",
                inventory_path.name,
                f"auto-parser HEAD prefix `{ap_head[:10]}` not recorded in inventory",
            ))
        for hw in baseline.get("handwritten_syntax_on_disk", {}).get("files", []):
            if hw.get("present") and hw.get("sha256") and hw["sha256"][:12] not in text:
                violations.append(_violation(
                    "M8_INVENTORY_DRIFT",
                    "inventory",
                    inventory_path.name,
                    f"handwritten syntax file `{hw['path']}` hash prefix `{hw['sha256'][:12]}` missing",
                ))
    return violations


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=REPO_ROOT, help="auto-lang repository root")
    parser.add_argument("--out", type=Path, help="output directory for JSON receipts")
    parser.add_argument("--freeze-baseline", action="store_true",
                        help="collect real cross-repo M8 baseline & debt scan into baseline.json")
    parser.add_argument("--audit-closure", type=Path, metavar="DIR",
                        help="audit a candidate closure directory against all 5 M8 isolation rules")
    parser.add_argument("--manifest", type=Path, metavar="FILE",
                        help="optional m8.candidate-manifest/1 JSON paired with --audit-closure")
    parser.add_argument("--validate-manifest", type=Path, metavar="FILE",
                        help="validate a m8.candidate-manifest/1 JSON file")
    parser.add_argument("--validate-recovery", type=Path, metavar="FILE",
                        help="validate a m8.three-path-recovery/1 JSON file")
    parser.add_argument("--verify-inventory", type=Path, metavar="MD",
                        help="verify docs/guides/m8-candidate-inventory.md against required tokens")
    args = parser.parse_args(argv)

    did_action = False
    exit_code = 0
    baseline_data: dict[str, Any] | None = None

    if args.freeze_baseline:
        did_action = True
        baseline_data = freeze_baseline(args.repo, args.out)
        al = baseline_data["repos"]["auto-lang"]
        ap = baseline_data["repos"]["auto-parser"]
        gen1 = baseline_data["starting_gaps"]["gen1_handwritten_refs"]
        bridge = baseline_data["starting_gaps"]["ace_frontend_autoparser_refs"]
        proj = baseline_data["starting_gaps"]["ace_host_project_rs"]
        print(
            f"m8_isolation_audit --freeze-baseline: OK\n"
            f"  auto-lang={str(al.get('head_commit'))[:10]} lock={str(al.get('cargo_lock_sha256'))[:12]} "
            f"auto-parser={str(ap.get('head_commit'))[:10]}\n"
            f"  components: aac={baseline_data['components']['aac']['files_count']} .at "
            f"({baseline_data['components']['aac']['lines_total']} lines), "
            f"aav={baseline_data['components']['aav']['files_count']} .at "
            f"({baseline_data['components']['aav']['lines_total']} lines), "
            f"aa2r={baseline_data['components']['aa2r']['files_count']} .at "
            f"({baseline_data['components']['aa2r']['lines_total']} lines), "
            f"auto-parser-auto(plan022)={baseline_data['components']['auto_parser_auto_plan022']['files_count']} .at "
            f"({baseline_data['components']['auto_parser_auto_plan022']['lines_total']} lines)\n"
            f"  starting_gaps: gen1_modules_handwritten={gen1['gen1_modules']['retired_handwritten_syntax_count']}/5, "
            f"gen1_compile_handwritten={gen1['gen1_compile_modules']['calls_handwritten_semantic_modules']}, "
            f"ace-frontend-autoparser={bridge['files_count']} files ({bridge['matches_total']} matches), "
            f"project.rs={proj['lines']} lines ({proj['workspace_refs']['matches_total']} refs), "
            f"handwritten_on_disk={baseline_data['handwritten_syntax_on_disk']['files_count']}/5"
        )
        if args.out is not None:
            print(f"  wrote: {(args.out / 'baseline.json').resolve()}")

    if args.audit_closure is not None:
        did_action = True
        report = audit_clean_closure(args.audit_closure, args.manifest, args.out)
        if report["passed"]:
            print(
                f"m8_isolation_audit --audit-closure: PASS "
                f"(files={report['stats']['files_scanned']}, symlinks=0, violations=0)"
            )
        else:
            exit_code = 1
            print(
                f"m8_isolation_audit --audit-closure: FAIL "
                f"(violations={report['violations_count']})"
            )
            for v in report["violations"]:
                print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")

    if args.validate_manifest is not None:
        did_action = True
        data = json.loads(args.validate_manifest.read_text(encoding="utf-8"))
        violations = validate_candidate_manifest(data)
        if not violations:
            print(f"m8_isolation_audit --validate-manifest: PASS ({args.validate_manifest})")
        else:
            exit_code = 1
            print(f"m8_isolation_audit --validate-manifest: FAIL ({len(violations)} violations)")
            for v in violations:
                print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")

    if args.validate_recovery is not None:
        did_action = True
        data = json.loads(args.validate_recovery.read_text(encoding="utf-8"))
        violations = validate_three_path_recovery(data)
        if not violations:
            print(f"m8_isolation_audit --validate-recovery: PASS ({args.validate_recovery})")
        else:
            exit_code = 1
            print(f"m8_isolation_audit --validate-recovery: FAIL ({len(violations)} violations)")
            for v in violations:
                print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")

    if args.verify_inventory is not None:
        did_action = True
        violations = validate_inventory_doc(args.verify_inventory, baseline_data)
        if not violations:
            print(f"m8_isolation_audit --verify-inventory: PASS ({args.verify_inventory})")
        else:
            exit_code = 1
            print(f"m8_isolation_audit --verify-inventory: FAIL ({len(violations)} violations)")
            for v in violations:
                print(f"  [{v['code']}] ({v['category']}) {v['where']}: {v['detail']}")

    if not did_action:
        parser.print_help()
        return 2
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
