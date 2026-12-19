#!/usr/bin/env python3
"""Read-only M3.5 D1 fixed-group platform dependency & migration audit (PLAN-1393).

Reads `scripts/test-groups.toml`, `scripts/test-governance/toolchains.json`,
workspace Cargo manifests, Rust/Python test sources, and `.suite.ad`/`.case.ad`
files statically. NEVER invokes cargo, cargo-nextest, rustc, auto-case, or any
build/test binary.

Modes:
  Audit (default):
    python3 -B scripts/m35_group_audit.py --out PATH [--config PATH]
      [--toolchains PATH] [--repo-root PATH] [--receipt PATH ...]
      [--slices-dir DIR] [--no-git]

  Diff:
    python3 -B scripts/m35_group_audit.py --diff OLD.json NEW.json --out PATH

Both modes refuse to overwrite an existing `--out` (or slice) file and write
atomically via a sibling temporary file.
"""
from __future__ import annotations

import argparse
import ast
from collections import Counter
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tomllib
from typing import Any
import uuid

AUDIT_SCHEMA = "m35-group-audit/1"
DIFF_SCHEMA = "m35-group-audit-diff/1"
WRAPPER_RECEIPT_SCHEMA = "m35-audit-receipt/1"
D0_WIN_RESULT_SCHEMA = "m35-win-result/1"
FIXED_RUN_SCHEMA = "fixed-test-run/1"

OWNER_REPO = "auto-lang"
QUICK_GROUPS = {"smoke", "daily-core"}
DEFAULT_TIMEOUT_SECONDS = 1800

VALID_RUNNERS = ("nextest", "python", "case")
VALID_DOMAINS = ("legacy", "ace")
VALID_CLASSIFICATIONS = (
    "candidate_runnable",
    "live_verified_same_rev",
    "mixed_split_required",
    "platform_exclusive",
    "unknown",
)

D2_SLICE_GROUPS = (
    "ace-syntax",
    "ace-semantics",
    "ace-lowering",
    "ace-source",
    "ace-av",
    "ace-spark-av",
    "ace-spark-a2r",
    "ace-spark-stdlib",
    "ace-spark-platform-io",
)

D3_SLICE_GROUPS = (
    "ace-aac",
    "ace-aac-host",
    "ace-aac-bridge",
    "ace-aac-syntax",
    "ace-aac-incremental",
    "ace-aac-gen1",
    "case-aac-gen1-language-parity",
)

D6_MINIMAL_CANDIDATES = ("ace-syntax",)

# Windows-exclusive markers for static source scanning.
WIN_FILE_CFG_RE = re.compile(
    r"#!\[cfg\([^\]]*\b(?:windows|target_env\s*=\s*\"msvc\")\b[^\]]*\)\]"
)
WIN_ITEM_CFG_RE = re.compile(
    r"#\[cfg\([^\]]*\b(?:windows|target_env\s*=\s*\"msvc\")\b[^\]]*\)\]"
)
WIN_CFG_MACRO_RE = re.compile(
    r"cfg!\([^)]*\b(?:windows|target_env\s*=\s*\"msvc\")\b[^)]*\)"
)
WIN_TOOLCHAIN_MARKER_RE = re.compile(
    r"\b(?:AAC1046_NATIVE_DIR|AAC1053_GEN1_DIR|ACE_AAC_COLLECTIONS_LIB|"
    r"ACE_AAC_TEXT_LIB|A2C_VCVARS64|AUTOABI_MSVC_CL|VSCMD_VER|"
    r"vcvars64\.bat|vswhere\.exe|kernel32\.lib|rust-lld\.exe|"
    r"x86_64-pc-windows-msvc)\b"
)
LINUX_AARCH64_CFG_RE = re.compile(
    r"#!\[cfg\([^\]]*target_os\s*=\s*\"linux\"[^\]]*target_arch\s*=\s*\"aarch64\"[^\]]*\)\]"
)
LINUX_FILE_CFG_RE = re.compile(r"#!\[cfg\([^\]]*target_os\s*=\s*\"linux\"[^\]]*\)\]")
RUST_IGNORE_RE = re.compile(r"^\s*#\[ignore(?:\s*[=\(][^]]*\))?\]")
RUST_TEST_FN_RE = re.compile(r"^\s*#\[test\]")
PY_WIN_SKIP_RE = re.compile(
    r"@unittest\.skipUnless\([^)]*(?:os\.name\s*==\s*['\"]nt['\"]|"
    r"sys\.platform\s*==\s*['\"]win32['\"])"
)
PY_SKIP_RE = re.compile(r"@unittest\.(?:skip|skipIf|skipUnless)\(")
PY_PS_OR_CMD_RE = re.compile(
    r"\b(?:pwsh|powershell|cmd\.exe|vcvars64\.bat|vswhere\.exe)\b", re.IGNORECASE
)
PY_EXE_RE = re.compile(r"[A-Za-z0-9_./-]+\.exe\b")
PY_OS_BRANCH_RE = re.compile(
    r"(?:os\.name\s*(?:==|!=)\s*['\"]nt['\"]|sys\.platform\s*(?:==|!=)\s*['\"]win32['\"]|"
    r"platform\.system\(\))"
)
CASE_RECIPE_RE = re.compile(r'recipe\s*:\s*"([^"]+)"')
CASE_IGNORE_RE = re.compile(r"^\s*#ignore\b", re.MULTILINE)
CASE_INCLUDE_RE = re.compile(r'"([^"]+\.case\.ad)"')

# Mirrors scripts/test-governance/prepare_tools.py::case_tools prefix table.
CASE_RECIPE_TOOL_PREFIXES: tuple[tuple[str, str], ...] = (
    ("ac-a2r/", "a2x"),
    ("ac-a2c/", "a2x"),
    ("ac-a2py/", "a2x-python-debug"),
    ("ac-av/", "av"),
    ("ac/mir-native-collections-", "mn-collections"),
    ("ac/mir-native-", "mn"),
    ("cte/", "cte"),
    ("sema/", "sema"),
    ("abi/", "abi"),
)
CASE_AV_PROVIDER_RECIPES = {
    "ac-a2r/hir-language-run-v1",
    "ac-a2py/hir-language-run-v1",
    "ac/mir-native-language-v1",
}

# Tools that build Windows-specific .lib/.dll artifacts or invoke MSVC tooling.
WINDOWS_BOUND_TOOLS = {
    "av-providers": (
        "crates/abi/src/bin/prepare-av-providers.rs",
        18,
        "provider_packaging",
        "prepare-av-providers uses #[cfg(windows)] and stages .dll/.lib artifacts",
    ),
    "mn": (
        "scripts/test-governance/toolchains.json",
        55,
        "pe_msvc_worker",
        "mn-worker compiles/links native AC outputs targeting host MSVC/PE on Windows",
    ),
    "mn-collections": (
        "scripts/test-governance/toolchains.json",
        65,
        "pe_msvc_worker",
        "mn-collections-worker compiles/links native collections outputs targeting host MSVC/PE on Windows",
    ),
    "abi": (
        "scripts/test-governance/toolchains.json",
        85,
        "abi_windows_provider",
        "abi-worker verifies C/Rust ABI providers with Windows .dll/.lib tool expectations",
    ),
    "native-runtimes": (
        "scripts/test-governance/toolchains.json",
        200,
        "static_lib_runtime",
        "runtime-warm prebuilds static runtime libraries configured for Windows MSVC (.lib)",
    ),
}

# Historical references strictly separated from same-revision live receipts.
HISTORICAL_NOTES: dict[str, dict[str, Any]] = {
    "ace-syntax": {
        "spark": {
            "source": "docs/reports/plan-1380.md",
            "note": "Historical Spark ARM64 run (plan-1380/1381): 175/175 PASS (3 performance:: excluded).",
        },
        "windows": {
            "source": "docs/plans/1392-m35-spark-first-development-handoff.md",
            "note": "Historical Windows reference noted in planning; same-revision D0/D6 Windows receipt still required.",
        },
    },
    "ace-spark-av": {
        "spark": {
            "source": "docs/reports/plan-1383.md",
            "note": "Historical Spark ARM64 run (plan-1383): 4/4 PASS.",
        },
    },
    "ace-spark-a2r": {
        "spark": {
            "source": "docs/reports/plan-1383.md",
            "note": "Historical Spark ARM64 run (plan-1383): 19/19 PASS.",
        },
    },
    "ace-spark-stdlib": {
        "spark": {
            "source": "docs/reports/plan-1384.md",
            "note": "Historical Spark ARM64 run (plan-1384): 13/13 PASS.",
        },
    },
    "ace-spark-platform-io": {
        "spark": {
            "source": "docs/reports/plan-1382.md",
            "note": "Historical Spark ARM64 run (plan-1382): 12/12 PASS.",
        },
    },
    "infra-fixed": {
        "spark": {
            "source": "docs/plans/archive/1386-m35-spark-cross-toolchain.md",
            "note": "Historical Spark run (plan-1386): 134/135 PASS; PLAN-1377 Linux-prepare test requires Windows.",
        },
    },
}

DOWNSTREAM_OWNERS: dict[str, list[str]] = {
    **{name: ["M3.5-D2 (PLAN-1394)"] for name in D2_SLICE_GROUPS},
    **{name: ["M3.5-D3 (PLAN-1395)", "M3.5-D4"] for name in D3_SLICE_GROUPS},
}
DOWNSTREAM_OWNERS["ace-syntax"] = [
    "M3.5-D2 (PLAN-1394)",
    "M3.5-D6 (PLAN-1396)",
    "M3.5-D0 (PLAN-1392)",
]

# Known explicit group-level platform classifications backed by real repo sources.
EXPLICIT_GROUP_SOURCES: dict[str, dict[str, Any]] = {
    "ace-linux": {
        "exclusive_platform": "linux-x86_64-aunix",
        "host": "linux-x86_64",
        "target": "x86_64-unknown-linux-musl",
        "execution_machine": "aunix-x86_64",
        "citations": [
            ("scripts/ace_linux_suite.py", 21, "target_triple", "TARGET = 'x86_64-unknown-linux-musl'"),
            ("scripts/ace_linux_suite.py", 49, "platform_guard", "check_platform() requires native Linux x86_64 and rejects WSL/ARM64"),
            ("scripts/fixed-tests.py", 986, "bundle_guard", "ace-linux consumes a Windows-prepared bundle, not local prepare-only"),
        ],
    },
    "ace-spark-av": {
        "exclusive_platform": "linux-aarch64-spark",
        "host": "linux-aarch64",
        "target": "aarch64-unknown-linux-gnu",
        "execution_machine": "dgx-spark-arm64",
        "citations": [
            ("crates/av/tests/spark_parity_1383.rs", 2, "cfg_gate", "#![cfg(all(target_os = \"linux\", target_arch = \"aarch64\"))]"),
        ],
    },
    "ace-spark-a2r": {
        "exclusive_platform": "linux-aarch64-spark",
        "host": "linux-aarch64",
        "target": "aarch64-unknown-linux-gnu",
        "execution_machine": "dgx-spark-arm64",
        "citations": [
            ("crates/a2x-worker/tests/spark_parity_1383.rs", 3, "cfg_gate", "#![cfg(all(target_os = \"linux\", target_arch = \"aarch64\"))]"),
        ],
    },
    "ace-spark-stdlib": {
        "exclusive_platform": "linux-aarch64-spark",
        "host": "linux-aarch64",
        "target": "aarch64-unknown-linux-gnu",
        "execution_machine": "dgx-spark-arm64",
        "citations": [
            ("crates/av/tests/spark_stdlib_1384.rs", 1, "cfg_gate", "Spark ARM64 Linux stdlib/file/loopback HTTP tests"),
        ],
    },
    "ace-spark-platform-io": {
        "exclusive_platform": "linux-aarch64-spark",
        "host": "linux-aarch64",
        "target": "aarch64-unknown-linux-gnu",
        "execution_machine": "dgx-spark-arm64",
        "citations": [
            ("crates/av/tests/spark_platform_io_1382.rs", 1, "cfg_gate", "#![cfg(all(target_os = \"linux\", target_arch = \"aarch64\"))]"),
            ("crates/av-core/tests/linux_platform_io_native.rs", 1, "cfg_gate", "#![cfg(all(target_os = \"linux\", any(target_arch = \"x86_64\", target_arch = \"aarch64\")))]"),
        ],
    },
}

DEFAULT_PY_CLASSIFICATION_NOTES: dict[str, str] = {
    "infra-meter": "Windows process-tree Job accounting test skipped on non-Windows",
    "infra-pilot-ace": "Requires Windows host and prebuilt .exe pilot/worker binaries",
    "plan1066-s-doc-controls": "Hardcodes Windows .exe worker/CLI paths and nt gate",
    "infra-ace-m1": "Invokes pwsh/powershell for M1 acceptance controls",
    "infra-ace-m1-arch": "Invokes pwsh/powershell for M1 architecture evidence controls",
    "infra-fixed": "Contains Windows-only skipUnless/win32 tests and PLAN-1377 Windows-prepare guard alongside Linux-runnable controls",
}


class AuditError(ValueError):
    """Fail-closed validation or I/O error (exits with code 2)."""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def canonical_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def rel_posix(path: Path, root: Path) -> str:
    return path.resolve().relative_to(root.resolve()).as_posix()


def write_new_json_atomic(path: Path, value: Any) -> None:
    """Write JSON atomically to a NEW file; refuse to overwrite existing paths."""
    if path.exists() or path.is_symlink():
        raise AuditError(f"refusing to overwrite existing output: {path}")
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f".{path.name}.tmp-{uuid.uuid4().hex}")
    payload = json.dumps(value, ensure_ascii=False, indent=2) + "\n"
    try:
        with tmp.open("x", encoding="utf-8", newline="\n") as stream:
            stream.write(payload)
            stream.flush()
            os.fsync(stream.fileno())
        if path.exists() or path.is_symlink():
            raise AuditError(f"refusing to overwrite existing output: {path}")
        try:
            os.link(tmp, path)
            tmp.unlink()
        except OSError:
            if path.exists() or path.is_symlink():
                raise AuditError(f"refusing to overwrite existing output: {path}")
            os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)


def write_new_text_atomic(path: Path, text: str) -> None:
    """Write UTF-8 text atomically to a NEW file; refuse to overwrite."""
    if path.exists() or path.is_symlink():
        raise AuditError(f"refusing to overwrite existing output: {path}")
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f".{path.name}.tmp-{uuid.uuid4().hex}")
    try:
        with tmp.open("x", encoding="utf-8", newline="\n") as stream:
            stream.write(text)
            stream.flush()
            os.fsync(stream.fileno())
        if path.exists() or path.is_symlink():
            raise AuditError(f"refusing to overwrite existing output: {path}")
        try:
            os.link(tmp, path)
            tmp.unlink()
        except OSError:
            if path.exists() or path.is_symlink():
                raise AuditError(f"refusing to overwrite existing output: {path}")
            os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)


def parse_group_source_lines(raw_text: str) -> list[int]:
    """Return 1-based line numbers of every `[[group]]` header in declaration order."""
    lines: list[int] = []
    for idx, line in enumerate(raw_text.splitlines(), 1):
        if re.match(r"^\s*\[\[group\]\]\s*(?:#.*)?$", line):
            lines.append(idx)
    return lines


def validate_denominator_completeness(expected_names: list[str], actual_names: list[str]) -> None:
    """Fail closed if any TOML group was dropped, duplicated, or invented."""
    if len(expected_names) != len(set(expected_names)):
        dups = sorted(n for n, c in Counter(expected_names).items() if c > 1)
        raise AuditError(f"duplicate expected group names: {dups}")
    if len(actual_names) != len(set(actual_names)):
        dups = sorted(n for n, c in Counter(actual_names).items() if c > 1)
        raise AuditError(f"duplicate audited group names: {dups}")
    missing = sorted(set(expected_names) - set(actual_names))
    extra = sorted(set(actual_names) - set(expected_names))
    if missing or extra:
        raise AuditError(f"denominator mismatch: missing={missing} extra={extra}")


def load_and_validate_config(
    config_path: Path, repo_root: Path
) -> tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, int], str, str]:
    """Parse and strictly validate `test-groups.toml` without executing builds."""
    try:
        raw = config_path.read_bytes()
    except OSError as error:
        raise AuditError(f"cannot read config {config_path}: {error}") from error
    cfg_sha256 = sha256_bytes(raw)
    try:
        raw_text = raw.decode("utf-8")
        value = tomllib.loads(raw_text)
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise AuditError(f"invalid TOML config {config_path}: {error}") from error

    if value.get("schema") != 1:
        raise AuditError(f"unsupported config schema: {value.get('schema')!r}")
    groups = value.get("group")
    if not isinstance(groups, list) or not groups:
        raise AuditError("invalid or empty [[group]] list")

    source_lines_list = parse_group_source_lines(raw_text)
    names: list[str] = []
    source_line_by_name: dict[str, int] = {}
    root_resolved = repo_root.resolve()

    for idx, g in enumerate(groups):
        if not isinstance(g, dict):
            raise AuditError(f"group entry #{idx} is not a table")
        name = g.get("name")
        if not isinstance(name, str) or not name:
            raise AuditError(f"group entry #{idx} missing valid name")
        if name in source_line_by_name:
            raise AuditError(f"duplicate fixed group name: {name}")
        names.append(name)
        source_line_by_name[name] = source_lines_list[idx] if idx < len(source_lines_list) else 0

        runner = g.get("runner")
        domain = g.get("domain")
        if runner not in VALID_RUNNERS:
            raise AuditError(f"invalid runner for group {name}: {runner!r}")
        if domain not in VALID_DOMAINS:
            raise AuditError(f"invalid domain for group {name}: {domain!r}")

        if "timeout_seconds" in g:
            timeout = g["timeout_seconds"]
            if type(timeout) is not int or timeout <= 0:
                raise AuditError(f"invalid timeout_seconds for group {name}: {timeout!r}")

        ws = g.get("workspace")
        if not isinstance(ws, str) or not ws:
            raise AuditError(f"invalid workspace for group {name}: {ws!r}")
        if Path(ws).is_absolute():
            raise AuditError(f"workspace escapes repository (absolute path) for {name}: {ws}")
        resolved_ws = (root_resolved / ws).resolve()
        if not resolved_ws.is_relative_to(root_resolved):
            raise AuditError(f"workspace escapes repository for {name}: {ws}")

        tools = g.get("tools", [])
        if not isinstance(tools, list) or any(not isinstance(t, str) for t in tools):
            raise AuditError(f"invalid tools list for group {name}")
        args = g.get("args", [])
        if not isinstance(args, list) or any(not isinstance(a, str) for a in args):
            raise AuditError(f"invalid args list for group {name}")

        if domain == "legacy":
            allowed = {"case-parent"} if runner == "nextest" else set()
            if ws.startswith("experimental/") or (set(tools) - allowed):
                raise AuditError(f"ACE tools/workspace in legacy group {name}")

        if runner == "python" and not isinstance(g.get("file"), str):
            raise AuditError(f"python group {name} missing file")
        if runner == "case" and not isinstance(g.get("suite"), str):
            raise AuditError(f"case group {name} missing suite")

    if len(names) != len(set(names)):
        raise AuditError("duplicate fixed group names")

    quick = value.get("quick") or {}
    group_map: dict[str, dict[str, Any]] = {}
    for g in groups:
        gc = dict(g)
        if gc["name"] in QUICK_GROUPS:
            q_names = list(quick.get("smoke", []))
            if gc["name"] == "daily-core":
                q_names += list(quick.get("daily", []))
            if not q_names or len(q_names) != len(set(q_names)):
                raise AuditError(f"missing or duplicate quick test for {gc['name']}")
            gc["required_tests"] = q_names
            witnesses = " or ".join(f"test(={t})" for t in q_names)
            gc["expression"] = f"({witnesses}) and not test(/(^|::)performance::/)"
        group_map[gc["name"]] = gc

    default_list = value.get("default")
    if not isinstance(default_list, list) or not default_list:
        raise AuditError("invalid or empty default group list")
    for member in default_list:
        if member not in group_map:
            raise AuditError(f"unknown group in default: {member}")

    sets = value.get("sets") or {}
    if not isinstance(sets, dict):
        raise AuditError("invalid [sets] table")
    for set_name, members in sets.items():
        if not isinstance(members, list) or any(m not in group_map for m in members):
            raise AuditError(f"invalid or unknown member in set {set_name}: {members!r}")

    linux = group_map.get("ace-linux")
    if linux is not None and (
        linux["domain"] != "ace"
        or linux["runner"] != "nextest"
        or linux.get("all") is not False
        or linux.get("tools")
        or "ace-linux" in default_list
        or any("ace-linux" in members for members in sets.values())
    ):
        raise AuditError("ace-linux must be an explicit-only ACE nextest group without local tools")

    return value, group_map, source_line_by_name, cfg_sha256, raw_text


def expand_select(
    names: list[str], value: dict[str, Any], groups: dict[str, dict[str, Any]], *, is_windows: bool
) -> list[str]:
    """Static replica of `scripts/fixed-tests.py::select()` for a given OS flag."""
    if not names:
        names = list(value["default"])
    if "all" in names:
        if names != ["all"]:
            raise AuditError("all cannot be mixed with another group")
        names = [name for name, g in groups.items() if g.get("all", name != "daily")]
    sets = value.get("sets", {})
    expanded = [member for name in names for member in sets.get(name, [name])]
    if is_windows and "daily" in expanded and "daily-core" in groups:
        expanded.append("daily-core")
    unknown = set(expanded) - groups.keys()
    if unknown:
        raise AuditError("unknown fixed group: " + ", ".join(sorted(unknown)))
    return list(dict.fromkeys(expanded))


def crosscheck_driver(
    repo_root: Path, value: dict[str, Any], groups: dict[str, dict[str, Any]], cfg_sha256: str
) -> dict[str, Any]:
    """Safely import `scripts/fixed-tests.py` (no builds/tests) to verify parity."""
    driver_path = repo_root / "scripts/fixed-tests.py"
    if not driver_path.is_file():
        return {"checked": False, "reason": "scripts/fixed-tests.py not found in repo_root"}
    spec = importlib.util.spec_from_file_location("fixed_tests_audit_crosscheck", driver_path)
    if spec is None or spec.loader is None:
        return {"checked": False, "reason": "unable to load scripts/fixed-tests.py spec"}
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    drv_value, drv_groups = module.configuration()
    if drv_value["_sha256"] != cfg_sha256:
        raise AuditError("driver configuration SHA-256 mismatch")
    validate_denominator_completeness(list(drv_groups.keys()), list(groups.keys()))

    is_win = os.name == "nt"
    checks = {
        "default": (
            [g["name"] for g in module.select([], drv_value, drv_groups)],
            expand_select([], value, groups, is_windows=is_win),
        ),
        "all": (
            [g["name"] for g in module.select(["all"], drv_value, drv_groups)],
            expand_select(["all"], value, groups, is_windows=is_win),
        ),
    }
    for set_name in sorted(value.get("sets", {})):
        checks[f"set:{set_name}"] = (
            [g["name"] for g in module.select([set_name], drv_value, drv_groups)],
            expand_select([set_name], value, groups, is_windows=is_win),
        )
    for label, (drv_sel, aud_sel) in checks.items():
        if drv_sel != aud_sel:
            raise AuditError(f"driver select mismatch for {label}: driver={drv_sel} audit={aud_sel}")
    return {
        "checked": True,
        "driver_sha256": sha256_file(driver_path),
        "config_sha256_match": True,
        "denominator_match": True,
        "select_checks_passed": sorted(checks.keys()),
    }


def load_toolchains(toolchains_path: Path) -> tuple[dict[str, dict[str, Any]] | None, str | None, str | None]:
    """Load `toolchains.json`; return (tools_map, sha256, error_reason)."""
    if not toolchains_path.is_file():
        return None, None, f"toolchains file missing: {toolchains_path.name}"
    try:
        raw = toolchains_path.read_bytes()
        doc = json.loads(raw.decode("utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        return None, None, f"toolchains parse error: {error}"
    if doc.get("schema") != "test-module-tools/1" or not isinstance(doc.get("tools"), dict):
        return None, None, f"unsupported toolchains schema: {doc.get('schema')!r}"
    return doc["tools"], sha256_bytes(raw), None


def build_package_dir_map(repo_root: Path, workspace: str) -> dict[str, str]:
    """Map Cargo package names to repo-relative crate directories statically."""
    ws_root = (repo_root / workspace).resolve()
    manifest_path = ws_root / "Cargo.toml"
    pkg_map: dict[str, str] = {}
    if not manifest_path.is_file():
        return pkg_map
    try:
        root_cargo = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError):
        return pkg_map
    if "package" in root_cargo and "name" in root_cargo["package"]:
        pkg_map[root_cargo["package"]["name"]] = rel_posix(ws_root, repo_root)
    members = (root_cargo.get("workspace") or {}).get("members") or []
    for member in members:
        if any(ch in member for ch in "*?["):
            candidate_dirs = sorted(ws_root.glob(member))
        else:
            candidate_dirs = [ws_root / member]
        for cdir in candidate_dirs:
            cm = cdir / "Cargo.toml"
            if not cm.is_file():
                continue
            try:
                cargo_doc = tomllib.loads(cm.read_text(encoding="utf-8"))
            except (OSError, tomllib.TOMLDecodeError):
                continue
            pkg = cargo_doc.get("package") or {}
            if "name" in pkg:
                pkg_map[pkg["name"]] = rel_posix(cdir, repo_root)
    return pkg_map


def parse_nextest_args(args: list[str]) -> tuple[list[str], list[str], bool, bool, str | None]:
    """Extract (packages, test_targets, has_lib, has_all_tests, config_file)."""
    packages: list[str] = []
    test_targets: list[str] = []
    has_lib = False
    has_all_tests = False
    cfg_file: str | None = None
    i = 0
    while i < len(args):
        tok = args[i]
        if tok in ("-p", "--package") and i + 1 < len(args):
            packages.append(args[i + 1])
            i += 2
        elif tok == "--test" and i + 1 < len(args):
            test_targets.append(args[i + 1])
            i += 2
        elif tok == "--config-file" and i + 1 < len(args):
            cfg_file = args[i + 1]
            i += 2
        elif tok == "--lib":
            has_lib = True
            i += 1
        elif tok == "--tests":
            has_all_tests = True
            i += 1
        else:
            i += 1
    return packages, test_targets, has_lib, has_all_tests, cfg_file


def read_crate_test_layout(crate_dir: Path) -> dict[str, Any]:
    """Read autotests and explicit [[test]] entries from a crate Cargo.toml."""
    cm = crate_dir / "Cargo.toml"
    layout: dict[str, Any] = {"autotests": True, "tests": [], "test_paths": {}}
    if not cm.is_file():
        return layout
    try:
        doc = tomllib.loads(cm.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError):
        return layout
    pkg = doc.get("package") or {}
    layout["autotests"] = pkg.get("autotests", True)
    for t in doc.get("test") or []:
        if isinstance(t, dict) and t.get("name"):
            tname = t["name"]
            tpath = t.get("path") or f"tests/{tname}.rs"
            layout["tests"].append(tname)
            layout["test_paths"][tname] = tpath
    return layout


RUST_PATH_ATTR_RE = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')


def _expand_rust_module_paths(entry: Path, crate_dir: Path, visited: set[Path], out: list[Path]) -> None:
    """Follow `#[path = "..."]` attributes inside test entries, staying inside crate_dir."""
    crate_resolved = crate_dir.resolve()
    stack = [entry]
    while stack:
        cur = stack.pop()
        if cur in visited or not cur.is_file():
            continue
        cur_resolved = cur.resolve()
        if not cur_resolved.is_relative_to(crate_resolved):
            continue
        visited.add(cur)
        out.append(cur)
        try:
            text = cur.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for rel in RUST_PATH_ATTR_RE.findall(text):
            child = (cur.parent / rel)
            if child.is_file() and child not in visited:
                stack.append(child)


def select_rust_files_for_package(
    crate_dir: Path, test_targets: list[str], has_lib: bool, has_all_tests: bool
) -> tuple[list[Path], list[Path], dict[str, Any]]:
    """Return (in_scope_files, test_entry_files, layout)."""
    layout = read_crate_test_layout(crate_dir)
    in_scope: list[Path] = []
    test_entries: list[Path] = []
    visited: set[Path] = set()
    if has_lib and (crate_dir / "src").is_dir():
        in_scope.extend(sorted((crate_dir / "src").rglob("*.rs")))
    if test_targets:
        for tname in test_targets:
            trel = layout["test_paths"].get(tname)
            if trel:
                tp = crate_dir / trel
                if tp.is_file():
                    test_entries.append(tp)
                    _expand_rust_module_paths(tp, crate_dir, visited, in_scope)
            else:
                tp = crate_dir / "tests" / f"{tname}.rs"
                if tp.is_file():
                    test_entries.append(tp)
                    _expand_rust_module_paths(tp, crate_dir, visited, in_scope)
                elif (crate_dir / "tests" / tname / "main.rs").is_file():
                    tp_dir = crate_dir / "tests" / tname
                    test_entries.append(tp_dir / "main.rs")
                    for rf in sorted(tp_dir.rglob("*.rs")):
                        _expand_rust_module_paths(rf, crate_dir, visited, in_scope)
    elif has_all_tests:
        if layout["autotests"] is False:
            for tname in layout["tests"]:
                tp = crate_dir / layout["test_paths"][tname]
                if tp.is_file():
                    test_entries.append(tp)
                    _expand_rust_module_paths(tp, crate_dir, visited, in_scope)
                    # Include local sibling modules under tests/ subdirs referenced from entry.
                    parent = tp.parent
                    if parent.is_dir() and parent != crate_dir / "tests":
                        for rf in sorted(parent.rglob("*.rs")):
                            _expand_rust_module_paths(rf, crate_dir, visited, in_scope)
        elif (crate_dir / "tests").is_dir():
            for tp in sorted((crate_dir / "tests").rglob("*.rs")):
                _expand_rust_module_paths(tp, crate_dir, visited, in_scope)
                if tp.parent == crate_dir / "tests" or tp.name == "main.rs":
                    test_entries.append(tp)
    if not in_scope and not test_targets and not has_lib and not has_all_tests:
        if (crate_dir / "src").is_dir():
            in_scope.extend(sorted((crate_dir / "src").rglob("*.rs")))
        if (crate_dir / "tests").is_dir():
            in_scope.extend(sorted((crate_dir / "tests").rglob("*.rs")))
    # Deduplicate preserving order
    seen_in: set[Path] = set()
    in_scope_dedup = [p for p in in_scope if not (p in seen_in or seen_in.add(p))]
    seen_te: set[Path] = set()
    test_entries_dedup = [p for p in test_entries if not (p in seen_te or seen_te.add(p))]
    return in_scope_dedup, test_entries_dedup, layout


def scan_rust_file(path: Path, repo_root: Path, excludes_perf: bool) -> dict[str, Any]:
    """Scan a single Rust file for platform cfgs, prebuilt/MSVC markers, and #[ignore]."""
    rel = rel_posix(path, repo_root)
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()
    win_file_cfgs: list[dict[str, Any]] = []
    win_item_cfgs: list[dict[str, Any]] = []
    win_perf_only: list[dict[str, Any]] = []
    win_markers: list[dict[str, Any]] = []
    linux_file_cfgs: list[dict[str, Any]] = []
    ignore_count = 0
    test_fn_count = 0
    in_perf_mod = False
    perf_brace_depth = 0
    seen_perf_brace = False

    for lineno, line in enumerate(lines, 1):
        stripped = line.strip()
        if not in_perf_mod and re.match(r"^(?:pub\s+)?mod\s+performance\b", stripped):
            in_perf_mod = True
            perf_brace_depth = line.count("{") - line.count("}")
            seen_perf_brace = "{" in line
        elif in_perf_mod:
            if "{" in line:
                seen_perf_brace = True
            perf_brace_depth += line.count("{") - line.count("}")
            if seen_perf_brace and perf_brace_depth <= 0:
                in_perf_mod = False
                seen_perf_brace = False

        if RUST_IGNORE_RE.match(line):
            ignore_count += 1
        if RUST_TEST_FN_RE.match(line):
            test_fn_count += 1
        if WIN_FILE_CFG_RE.search(line):
            win_file_cfgs.append({
                "source_relpath": rel, "line": lineno,
                "category": "cfg_windows_file",
                "reason": "file-level Windows cfg excludes entire compilation unit on Linux",
                "snippet": stripped[:140],
            })
        elif WIN_ITEM_CFG_RE.search(line) or WIN_CFG_MACRO_RE.search(line):
            rec = {
                "source_relpath": rel, "line": lineno,
                "category": "cfg_windows_item",
                "reason": "Windows cfg/cfg! marker in source",
                "snippet": stripped[:140],
            }
            if excludes_perf and in_perf_mod:
                rec["category"] = "cfg_windows_excluded_perf"
                rec["reason"] = "inside mod performance (excluded by not test(/(^|::)performance::/))"
                win_perf_only.append(rec)
            else:
                win_item_cfgs.append(rec)
        if WIN_TOOLCHAIN_MARKER_RE.search(line):
            if excludes_perf and in_perf_mod:
                win_perf_only.append({
                    "source_relpath": rel, "line": lineno,
                    "category": "windows_marker_excluded_perf",
                    "reason": "Windows marker inside excluded mod performance",
                    "snippet": stripped[:140],
                })
            elif not stripped.startswith("//"):
                win_markers.append({
                    "source_relpath": rel, "line": lineno,
                    "category": "windows_toolchain_or_env",
                    "reason": "references Windows prebuilt env var, MSVC tool, or triple",
                    "snippet": stripped[:140],
                })
        if LINUX_FILE_CFG_RE.search(line):
            linux_file_cfgs.append({
                "source_relpath": rel, "line": lineno,
                "category": "cfg_linux_file",
                "reason": "file-level Linux cfg gate",
                "snippet": stripped[:140],
            })
    return {
        "relpath": rel,
        "test_fn_count": test_fn_count,
        "ignore_count": ignore_count,
        "win_file_cfgs": win_file_cfgs,
        "win_item_cfgs": win_item_cfgs,
        "win_perf_only": win_perf_only,
        "win_markers": win_markers,
        "linux_file_cfgs": linux_file_cfgs,
    }


def scan_python_file(path: Path, repo_root: Path) -> dict[str, Any]:
    """Statically inspect a Python test file for platform gates and Windows dependencies."""
    rel = rel_posix(path, repo_root)
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()
    win_skips: list[dict[str, Any]] = []
    other_skips: list[dict[str, Any]] = []
    win_tools: list[dict[str, Any]] = []
    os_branches: list[dict[str, Any]] = []
    test_count = 0
    for lineno, line in enumerate(lines, 1):
        stripped = line.strip()
        if re.match(r"^\s*def\s+test_", line):
            test_count += 1
        if PY_WIN_SKIP_RE.search(line):
            win_skips.append({
                "source_relpath": rel, "line": lineno,
                "category": "python_skip_unless_windows",
                "reason": "unittest skipUnless requires Windows (os.name == 'nt' / win32)",
                "snippet": stripped[:140],
            })
        elif PY_SKIP_RE.search(line):
            other_skips.append({
                "source_relpath": rel, "line": lineno,
                "category": "python_skip_decorator",
                "reason": "conditional unittest skip decorator",
                "snippet": stripped[:140],
            })
        if PY_PS_OR_CMD_RE.search(line) and not stripped.startswith("#"):
            win_tools.append({
                "source_relpath": rel, "line": lineno,
                "category": "windows_shell_or_tool",
                "reason": "references PowerShell/cmd.exe/MSVC tool",
                "snippet": stripped[:140],
            })
        elif PY_EXE_RE.search(line) and not stripped.startswith("#"):
            # Only treat real Path/.exe expectations (skip pure dict fixture strings in test_case_pilot_cli.py).
            if any(k in line for k in ("ROOT /", "Path(", "target/", "is_file", "EXE =", "CLI =", "WORKER =")):
                win_tools.append({
                    "source_relpath": rel, "line": lineno,
                    "category": "windows_exe_path",
                    "reason": "references hardcoded Windows .exe artifact path",
                    "snippet": stripped[:140],
                })
        if PY_OS_BRANCH_RE.search(line) and not stripped.startswith("#"):
            os_branches.append({
                "source_relpath": rel, "line": lineno,
                "category": "python_os_branch",
                "reason": "runtime OS conditional branch",
                "snippet": stripped[:140],
            })
    return {
        "relpath": rel,
        "test_count": test_count,
        "win_skips": win_skips,
        "other_skips": other_skips,
        "win_tools": win_tools,
        "os_branches": os_branches,
    }


def infer_case_tools(recipes: set[str]) -> tuple[list[str], list[str]]:
    """Mirror `scripts/test-governance/prepare_tools.py::case_tools()` statically."""
    names = {"case-parent"}
    unmapped: list[str] = []
    for recipe in sorted(recipes):
        if recipe == "ac-aac-gen1/native-run-v1":
            continue
        matched = False
        for prefix, tool in CASE_RECIPE_TOOL_PREFIXES:
            if recipe.startswith(prefix):
                names.add(tool)
                matched = True
                break
        if not matched:
            unmapped.append(recipe)
        if recipe in CASE_AV_PROVIDER_RECIPES:
            names.add("av-providers")
    if "av" in names:
        names.add("av-providers")
    return sorted(names), sorted(unmapped)


def scan_case_suite(
    suite_path: Path, repo_root: Path, check_filter: str | None, target_filter: str | None
) -> dict[str, Any]:
    """Statically parse `.suite.ad` and included `.case.ad` files for recipes & ignores."""
    rel = rel_posix(suite_path, repo_root)
    if not suite_path.is_file():
        return {"exists": False, "relpath": rel, "missing_files": [rel], "recipes": [], "ignore_count": 0}
    text = suite_path.read_text(encoding="utf-8", errors="replace")
    includes = CASE_INCLUDE_RE.findall(text)
    missing_files: list[str] = []
    all_recipes: set[str] = set()
    active_recipes: set[str] = set()
    ignore_count = 0
    case_files_scanned = 0
    recipe_citations: list[dict[str, Any]] = []

    for inc in includes:
        cp = suite_path.parent / inc
        if not cp.is_file():
            missing_files.append(f"{suite_path.parent.relative_to(repo_root).as_posix()}/{inc}")
            continue
        case_files_scanned += 1
        ct = cp.read_text(encoding="utf-8", errors="replace")
        ignore_count += len(CASE_IGNORE_RE.findall(ct))
        c_rel = rel_posix(cp, repo_root)
        for lineno, line in enumerate(ct.splitlines(), 1):
            m = CASE_RECIPE_RE.search(line)
            if not m:
                continue
            recipe = m.group(1)
            all_recipes.add(recipe)
            include_it = True
            if target_filter == "av":
                include_it = recipe.startswith("ac-av/")
            elif target_filter == "a2r":
                include_it = recipe == "ac-a2r/hir-language-run-v1"
            elif target_filter == "gen1":
                include_it = recipe == "ac-aac-gen1/native-run-v1"
            elif target_filter == "ac":
                include_it = recipe in ("ac/mir-native-scalar-v1", "ac/mir-native-language-v1")
            elif check_filter == "a2py":
                include_it = recipe.startswith("ac-a2py/")
            if include_it:
                active_recipes.add(recipe)
                if len(recipe_citations) < 20:
                    recipe_citations.append({
                        "source_relpath": c_rel, "line": lineno,
                        "recipe": recipe,
                    })
    inferred_tools, unmapped = infer_case_tools(active_recipes)
    return {
        "exists": True,
        "relpath": rel,
        "include_count": len(includes),
        "case_files_scanned": case_files_scanned,
        "missing_files": sorted(missing_files),
        "all_recipes": sorted(all_recipes),
        "active_recipes": sorted(active_recipes),
        "ignore_count": ignore_count,
        "inferred_tools": inferred_tools,
        "unmapped_recipes": unmapped,
        "recipe_citations": recipe_citations,
    }


def tool_restrictions(
    tool_names: list[str], toolchains: dict[str, dict[str, Any]] | None, tc_err: str | None
) -> tuple[list[dict[str, Any]], list[dict[str, str]], bool, bool]:
    """Check resolved tool names against `toolchains.json`.

    Returns (restrictions, unknown_gaps, missing_tool_source, has_windows_bound_tool).
    """
    restrictions: list[dict[str, Any]] = []
    unknown_gaps: list[dict[str, str]] = []
    missing_source = False
    has_win_tool = False

    if tool_names and toolchains is None:
        missing_source = True
        restrictions.append({
            "source_relpath": "scripts/test-governance/toolchains.json",
            "line": 1,
            "category": "missing_tool_source",
            "reason": tc_err or "toolchains.json unavailable",
            "snippet": "",
        })
        unknown_gaps.append({
            "gap": f"cannot verify tool definitions ({tc_err or 'missing toolchains.json'})",
            "next_step": "restore scripts/test-governance/toolchains.json and re-run audit",
            "owner": "M3.5-D1 / test-governance",
        })
        return restrictions, unknown_gaps, missing_source, has_win_tool

    for name in sorted(set(tool_names)):
        if toolchains is None or name not in toolchains:
            missing_source = True
            restrictions.append({
                "source_relpath": "scripts/test-governance/toolchains.json",
                "line": 1,
                "category": "missing_tool_source",
                "reason": f"declared/inferred tool {name!r} missing from toolchains.json",
                "snippet": name,
            })
            unknown_gaps.append({
                "gap": f"tool {name!r} has no definition in toolchains.json",
                "next_step": f"add or restore tool {name!r} in scripts/test-governance/toolchains.json before recommending group",
                "owner": "M3.5-D1 / test-governance",
            })
            continue
        spec = toolchains[name]
        artifacts = spec.get("artifacts") or []
        lib_arts = [a for a in artifacts if a.endswith(".lib")]
        if lib_arts:
            has_win_tool = True
            restrictions.append({
                "source_relpath": "scripts/test-governance/prepare_tools.py",
                "line": 163,
                "category": "windows_static_lib_artifact",
                "reason": f"tool {name} expects Windows static library artifact(s) {lib_arts}; prepare_tools.py only rewrites .dll -> lib*.so",
                "snippet": f"artifacts={lib_arts}",
            })
        if name in WINDOWS_BOUND_TOOLS:
            has_win_tool = True
            srel, sline, cat, reason = WINDOWS_BOUND_TOOLS[name]
            restrictions.append({
                "source_relpath": srel,
                "line": sline,
                "category": cat,
                "reason": reason,
                "snippet": name,
            })
    return restrictions, unknown_gaps, missing_source, has_win_tool


def build_group_record(
    g: dict[str, Any],
    source_line: int,
    config_rel: str,
    repo_root: Path,
    value: dict[str, Any],
    default_linux: set[str],
    default_windows: set[str],
    sets_by_group: dict[str, list[str]],
    toolchains: dict[str, dict[str, Any]] | None,
    tc_err: str | None,
    pkg_map_cache: dict[str, dict[str, str]],
) -> dict[str, Any]:
    name = g["name"]
    runner = g["runner"]
    domain = g["domain"]
    workspace = g["workspace"]
    expr = g["expression"]
    args = list(g.get("args", []))
    declared_tools = list(g.get("tools", []))
    inferred_case_tools: list[str] = []
    timeout_sec = g.get("timeout_seconds")
    effective_timeout = timeout_sec if timeout_sec is not None else DEFAULT_TIMEOUT_SECONDS
    excludes_perf = "performance::" in expr
    linux_ns_excluded = (
        domain == "ace" and runner == "nextest" and name != "ace-linux"
    )
    respect_default_filter = bool(g.get("respect_default_filter")) or name == "daily"

    packages: list[str] = []
    package_dirs: list[str] = []
    config_file: str | None = None
    restrictions: list[dict[str, Any]] = []
    unknown_gaps: list[dict[str, str]] = []
    conditions: list[str] = []
    ignore_info: dict[str, Any] = {
        "excludes_performance_namespace": excludes_perf,
        "excludes_linux_namespace": linux_ns_excluded,
        "t3_milestone_excluded_unless_env": True,
        "respect_default_filter": respect_default_filter,
        "rust_ignore_attr_count": 0,
        "case_ignore_marker_count": 0,
        "python_skip_decorators": 0,
        "excluded_perf_markers": [],
    }
    extra_meta: dict[str, Any] = {}

    if excludes_perf:
        conditions.append("excludes ::performance:: (run via ace-perf)")
    if linux_ns_excluded:
        conditions.append("excludes linux:: namespace via fixed-tests.py:119-120")
    if respect_default_filter:
        conditions.append("retains nextest default-filter from .config/nextest.toml")

    static_cls = "candidate_runnable"
    exclusive_platform: str | None = None
    host = "linux-aarch64 / windows-x64"
    target = "native-host"
    exec_machine = "dgx-spark-arm64 / windows-x64"
    missing_tool_source = False

    if runner == "nextest":
        packages, test_targets, has_lib, has_all_tests, config_file = parse_nextest_args(args)
        if workspace not in pkg_map_cache:
            pkg_map_cache[workspace] = build_package_dir_map(repo_root, workspace)
        pkg_map = pkg_map_cache[workspace]
        if not packages and workspace.startswith("experimental/"):
            packages = list(pkg_map.keys())

        missing_pkgs: list[str] = []
        win_file_cfgs: list[dict[str, Any]] = []
        win_item_cfgs: list[dict[str, Any]] = []
        win_markers: list[dict[str, Any]] = []
        perf_only_markers: list[dict[str, Any]] = []
        linux_file_cfgs: list[dict[str, Any]] = []
        total_test_fns = 0
        non_win_test_entries = 0
        win_test_entries = 0
        autotests_flags: dict[str, bool] = {}

        for pkg in packages:
            pdir_rel = pkg_map.get(pkg)
            if pdir_rel is None:
                missing_pkgs.append(pkg)
                continue
            package_dirs.append(pdir_rel)
            cdir = repo_root / pdir_rel
            in_scope, test_entries, layout = select_rust_files_for_package(
                cdir, test_targets, has_lib, has_all_tests
            )
            autotests_flags[pkg] = bool(layout["autotests"])
            entry_set = set(test_entries)
            for rf in in_scope:
                scan = scan_rust_file(rf, repo_root, excludes_perf)
                ignore_info["rust_ignore_attr_count"] += scan["ignore_count"]
                total_test_fns += scan["test_fn_count"]
                if rf in entry_set:
                    if scan["win_file_cfgs"]:
                        win_test_entries += 1
                    else:
                        non_win_test_entries += 1
                win_file_cfgs.extend(scan["win_file_cfgs"])
                win_item_cfgs.extend(scan["win_item_cfgs"])
                win_markers.extend(scan["win_markers"])
                perf_only_markers.extend(scan["win_perf_only"])
                linux_file_cfgs.extend(scan["linux_file_cfgs"])

        ignore_info["excluded_perf_markers"] = perf_only_markers[:10]
        extra_meta["rust_test_fn_count"] = total_test_fns
        extra_meta["win_cfg_test_entries"] = win_test_entries
        extra_meta["non_win_cfg_test_entries"] = non_win_test_entries
        extra_meta["autotests"] = autotests_flags

        if missing_pkgs:
            static_cls = "unknown"
            unknown_gaps.append({
                "gap": f"unresolved Cargo package(s): {missing_pkgs}",
                "next_step": "verify package name against workspace Cargo.toml",
                "owner": "M3.5-D1 / package-owner",
            })

        t_restr, t_gaps, missing_tool_source, has_win_tool = tool_restrictions(
            declared_tools, toolchains, tc_err
        )
        restrictions.extend(t_restr)
        unknown_gaps.extend(t_gaps)
        restrictions.extend(win_file_cfgs[:24])
        restrictions.extend(win_item_cfgs[:16])
        restrictions.extend(win_markers[:16])

        if name in EXPLICIT_GROUP_SOURCES:
            spec = EXPLICIT_GROUP_SOURCES[name]
            static_cls = "platform_exclusive"
            exclusive_platform = spec["exclusive_platform"]
            host = spec["host"]
            target = spec["target"]
            exec_machine = spec["execution_machine"]
            for srel, sline, cat, reason in spec["citations"]:
                restrictions.append({
                    "source_relpath": srel, "line": sline,
                    "category": cat, "reason": reason, "snippet": "",
                })
        elif missing_tool_source or missing_pkgs:
            static_cls = "unknown"
            host = "unknown"
            target = "unknown"
            exec_machine = "unknown"
        elif name in ("ace-aac-syntax", "ace-aac-gen1"):
            static_cls = "platform_exclusive"
            exclusive_platform = "windows-x64-msvc"
            host = "windows-x64-msvc"
            target = "x86_64-pc-windows-msvc"
            exec_machine = "windows-x64-msvc"
            if name == "ace-aac-syntax":
                conditions.append("requires AAC1046_NATIVE_DIR prepared Windows driver")
            else:
                conditions.append("requires AAC1053_GEN1_DIR and ACE_AAC_COLLECTIONS_LIB on Windows")
        elif name == "ace-aac-bridge":
            static_cls = "platform_exclusive"
            exclusive_platform = "windows-x64-msvc"
            host = "windows-x64-msvc"
            target = "x86_64-pc-windows-msvc"
            exec_machine = "windows-x64-msvc"
            conditions.append("conformance/hosted/worker tests require windows x86_64 msvc; protocol.rs:469 has 1 portable unit test")
        elif name == "ace-aac-host":
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full) / linux-aarch64 (partial)"
            target = "x86_64-pc-windows-msvc / aarch64-unknown-linux-gnu"
            exec_machine = "split: windows-x64-msvc + dgx-spark-arm64"
            conditions.append("host_diag/host_files/host_sdk carry #![cfg(all(windows, target_arch = \"x86_64\"))]")
        elif name == "ace-toolchain":
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full) / linux-aarch64 (unverified subset)"
            target = "multi-end (rustc/cl/python)"
            exec_machine = "split: windows-x64-msvc + linux"
            conditions.append("test-toolchain feature invokes real rustc/cl/python compilers")
        elif win_file_cfgs and (non_win_test_entries > 0 or has_lib):
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full) / linux-aarch64 (partial)"
            target = "x86_64-pc-windows-msvc / aarch64-unknown-linux-gnu"
            exec_machine = "split: windows-x64-msvc + dgx-spark-arm64"
        elif win_file_cfgs and non_win_test_entries == 0:
            static_cls = "platform_exclusive"
            exclusive_platform = "windows-x64-msvc"
            host = "windows-x64-msvc"
            target = "x86_64-pc-windows-msvc"
            exec_machine = "windows-x64-msvc"
        elif has_win_tool:
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full)"
            target = "windows-x64-msvc / native-host"
            exec_machine = "split: windows-x64-msvc required for declared Windows-bound tools"
        elif name == "daily-core":
            # Windows daily appends daily-core; Linux daily does not.
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc / linux-aarch64 (unverified)"
            target = "native-host"
            exec_machine = "windows-x64-msvc (default) / explicit elsewhere"
            conditions.append("declares text-runtime (.lib); auto-appended to daily only when os.name == 'nt'")
        elif name in ("ace-syntax", "ace-lowering", "ace-aac", "ace-aac-incremental"):
            static_cls = "candidate_runnable"
            host = "linux-aarch64 / windows-x64-msvc"
            target = "native-host"
            exec_machine = "dgx-spark-arm64 / windows-x64-msvc"
        elif win_item_cfgs or win_markers:
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full) / linux-aarch64 (partial)"
            target = "native-host"
            exec_machine = "split: review platform cfg/markers before Spark adoption"
        else:
            static_cls = "candidate_runnable"

        if "ace-source" == name:
            conditions.append("pulls 13 tools incl. .lib runtimes and mn/abi/native-runtimes")
        if "ace-av" == name:
            conditions.append("pulls 17 tools incl. av-providers (.dll/.lib) and .lib runtimes")
        if "ace-perf" == name:
            conditions.append("serial performance/stress campaign (timeout=14400s); excluded from routine daily/Plan gates")
            if static_cls == "candidate_runnable":
                static_cls = "mixed_split_required"

    elif runner == "python":
        py_rel = g["file"]
        py_path = repo_root / py_rel
        t_restr, t_gaps, missing_tool_source, has_win_tool = tool_restrictions(
            declared_tools, toolchains, tc_err
        )
        restrictions.extend(t_restr)
        unknown_gaps.extend(t_gaps)
        if not py_path.is_file():
            static_cls = "unknown"
            host = "unknown"
            target = "unknown"
            exec_machine = "unknown"
            unknown_gaps.append({
                "gap": f"python test file missing: {py_rel}",
                "next_step": "restore test file or retire group registration",
                "owner": "M3.5-D1 / test-governance",
            })
        else:
            pscan = scan_python_file(py_path, repo_root)
            ignore_info["python_skip_decorators"] = len(pscan["win_skips"]) + len(pscan["other_skips"])
            extra_meta["python_test_count"] = pscan["test_count"]
            restrictions.extend(pscan["win_skips"][:16])
            restrictions.extend(pscan["win_tools"][:16])
            if name in DEFAULT_PY_CLASSIFICATION_NOTES:
                conditions.append(DEFAULT_PY_CLASSIFICATION_NOTES[name])
            if missing_tool_source:
                static_cls = "unknown"
                host = target = exec_machine = "unknown"
            elif name == "infra-fixed":
                static_cls = "mixed_split_required"
                host = "windows-x64-msvc (full) / linux-aarch64 (partial)"
                target = "python-stdlib"
                exec_machine = "split: windows-x64-msvc + dgx-spark-arm64"
            elif pscan["win_skips"] or pscan["win_tools"] or has_win_tool:
                static_cls = "platform_exclusive"
                exclusive_platform = "windows-x64-msvc"
                host = "windows-x64-msvc"
                target = "windows-x64-msvc"
                exec_machine = "windows-x64-msvc"
            elif pscan["os_branches"]:
                static_cls = "mixed_split_required"
                host = "windows-x64-msvc / linux-aarch64"
                target = "python-stdlib"
                exec_machine = "split: review runtime OS branches"
            else:
                static_cls = "candidate_runnable"
                host = "linux-aarch64 / windows-x64-msvc"
                target = "python-stdlib"
                exec_machine = "dgx-spark-arm64 / windows-x64-msvc"

    else:  # runner == "case"
        suite_rel = g["suite"]
        suite_path = repo_root / suite_rel
        cscan = scan_case_suite(suite_path, repo_root, g.get("check"), g.get("target"))
        ignore_info["case_ignore_marker_count"] = cscan["ignore_count"]
        extra_meta["case_suite_scan"] = cscan
        inferred_case_tools = list(cscan.get("inferred_tools", []))
        resolved_all_tools = sorted(set(declared_tools) | set(inferred_case_tools))
        t_restr, t_gaps, missing_tool_source, has_win_tool = tool_restrictions(
            resolved_all_tools, toolchains, tc_err
        )
        restrictions.extend(t_restr)
        unknown_gaps.extend(t_gaps)
        if not cscan["exists"] or cscan["missing_files"]:
            static_cls = "unknown"
            host = target = exec_machine = "unknown"
            unknown_gaps.append({
                "gap": f"missing suite/case file(s): {cscan['missing_files']}",
                "next_step": "restore missing .suite.ad/.case.ad inputs",
                "owner": "M3.5-D1 / auto-test-case",
            })
        elif cscan.get("unmapped_recipes"):
            static_cls = "unknown"
            host = target = exec_machine = "unknown"
            unknown_gaps.append({
                "gap": f"unmapped case recipe(s): {cscan['unmapped_recipes']}",
                "next_step": "register recipe->tool mapping in prepare_tools.py and audit script",
                "owner": "M3.5-D1 / auto-test-case",
            })
        elif missing_tool_source:
            static_cls = "unknown"
            host = target = exec_machine = "unknown"
        elif g.get("target") == "gen1" or "ac-aac-gen1/native-run-v1" in cscan["active_recipes"]:
            static_cls = "platform_exclusive"
            exclusive_platform = "windows-x64-msvc"
            host = "windows-x64-msvc"
            target = "x86_64-pc-windows-msvc"
            exec_machine = "windows-x64-msvc"
            conditions.append("requires AAC1053_GEN1_DIR and Gen1 Windows PE worker")
            restrictions.append({
                "source_relpath": "scripts/test-governance/prepare_tools.py",
                "line": 218,
                "category": "prebuilt_gen1_env",
                "reason": "ac-aac-gen1/native-run-v1 requires externally supplied AAC1053_GEN1_DIR",
                "snippet": 'if recipe == "ac-aac-gen1/native-run-v1":',
            })
        elif has_win_tool:
            static_cls = "mixed_split_required"
            host = "windows-x64-msvc (full)"
            target = "windows-x64-msvc / native-host"
            exec_machine = "split: windows-x64-msvc required for inferred Windows-bound tools"
            conditions.append(f"active recipes pull tool(s): {resolved_all_tools}")
        elif not cscan["active_recipes"]:
            static_cls = "unknown"
            host = target = exec_machine = "unknown"
            unknown_gaps.append({
                "gap": "zero active recipes matched target/check filter statically",
                "next_step": "verify check/target selector against suite contents using auto-case inventory",
                "owner": "M3.5-D1 / auto-test-case",
            })
        else:
            static_cls = "candidate_runnable"
            host = "linux-aarch64 / windows-x64-msvc"
            target = "native-host"
            exec_machine = "dgx-spark-arm64 / windows-x64-msvc"

    resolved_tools = sorted(set(declared_tools) | set(inferred_case_tools))
    if static_cls == "unknown" and not unknown_gaps:
        unknown_gaps.append({
            "gap": "classification could not be resolved statically",
            "next_step": "inspect source and tool definitions manually",
            "owner": "M3.5-D1",
        })

    hist = HISTORICAL_NOTES.get(name, {})
    evidence_level = (
        "unknown_gap"
        if static_cls == "unknown"
        else ("static_plus_historical" if hist else "static_only")
    )

    in_sets = sorted(sets_by_group.get(name, []))
    record: dict[str, Any] = {
        "name": name,
        "title": g.get("title", ""),
        "source_relpath": config_rel,
        "source_line": source_line,
        "owner_repo": OWNER_REPO,
        "downstream_owners": list(DOWNSTREAM_OWNERS.get(name, ["auto-test-case"])),
        "runner": runner,
        "domain": domain,
        "workspace": workspace,
        "packages": packages,
        "package_dirs": package_dirs,
        "file": g.get("file"),
        "suite": g.get("suite"),
        "check": g.get("check"),
        "target_selector": g.get("target"),
        "args": args,
        "config_file": config_file,
        "expression": expr,
        "required_tests": g.get("required_tests"),
        "declared_tools": declared_tools,
        "inferred_case_tools": inferred_case_tools,
        "resolved_tools": resolved_tools,
        "missing_tool_source": missing_tool_source,
        "timeout_seconds": timeout_sec,
        "effective_timeout_seconds": effective_timeout,
        "all_member": bool(g.get("all", name != "daily")),
        "in_default_linux": name in default_linux,
        "in_default_windows": name in default_windows,
        "in_sets": in_sets,
        "ignore_and_filter_conditions": ignore_info,
        "static_meta": extra_meta,
        "platform": {
            "host": host,
            "target": target,
            "execution_machine": exec_machine,
            "classification": static_cls,
            "static_classification": static_cls,
            "exclusive_platform": exclusive_platform,
            "evidence_level": evidence_level,
            "conditions": sorted(set(conditions)),
            "restrictions": restrictions,
            "unknown_gaps": unknown_gaps,
        },
        "live_verification": {
            "spark": {
                "status": "not_run",
                "revision": None,
                "executed": 0,
                "historical_reference": hist.get("spark"),
            },
            "windows": {
                "status": "not_run",
                "revision": None,
                "executed": 0,
                "historical_reference": hist.get("windows"),
            },
        },
    }
    fp_basis = {
        "name": record["name"],
        "runner": record["runner"],
        "domain": record["domain"],
        "workspace": record["workspace"],
        "args": record["args"],
        "expression": record["expression"],
        "file": record["file"],
        "suite": record["suite"],
        "check": record["check"],
        "target_selector": record["target_selector"],
        "resolved_tools": record["resolved_tools"],
        "timeout_seconds": record["timeout_seconds"],
        "all_member": record["all_member"],
        "static_classification": static_cls,
        "exclusive_platform": exclusive_platform,
        "missing_tool_source": missing_tool_source,
    }
    record["group_fingerprint"] = sha256_bytes(canonical_json(fp_basis).encode("utf-8"))
    return record


def _normalize_platform_side(host_info: Any) -> str | None:
    if isinstance(host_info, dict):
        parts = [str(host_info.get(k, "")).lower() for k in ("system", "os", "machine", "arch", "rustc_host")]
        joined = " ".join(parts)
    elif isinstance(host_info, str):
        joined = host_info.lower()
    else:
        return None
    if "windows" in joined or "win32" in joined or "msvc" in joined or "nt" == joined.strip():
        return "windows"
    if "linux" in joined and ("aarch64" in joined or "arm64" in joined):
        return "spark"
    return None


def _reject_receipt(rejected: list[dict[str, Any]], label: str, reason: str) -> None:
    rejected.append({"receipt": label, "reason": reason})


def ingest_receipts(
    receipt_paths: list[Path],
    records_by_name: dict[str, dict[str, Any]],
    cfg_sha256: str,
    current_revision: str | None,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Validate and apply same-revision live receipts; reject false-greens strictly."""
    accepted: list[dict[str, Any]] = []
    rejected: list[dict[str, Any]] = []

    for rpath in receipt_paths:
        label = rpath.name
        if not rpath.is_file():
            _reject_receipt(rejected, label, "receipt file does not exist")
            continue
        try:
            doc = json.loads(rpath.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, ValueError) as error:
            _reject_receipt(rejected, label, f"invalid JSON: {error}")
            continue
        if not isinstance(doc, dict):
            _reject_receipt(rejected, label, "receipt root must be JSON object")
            continue

        schema = doc.get("schema")
        # 1. D0 Windows receipt (`m35-win-result/1`)
        if schema == D0_WIN_RESULT_SCHEMA:
            req_fields = (
                "request_id", "request_sha256", "revision", "host", "target",
                "groups", "counts", "status", "exit_code", "evidence_sha256",
            )
            missing = [f for f in req_fields if f not in doc]
            if missing:
                _reject_receipt(rejected, label, f"m35-win-result/1 missing fields: {missing}")
                continue
            if doc.get("status") != "PASS" or doc.get("exit_code") != 0:
                _reject_receipt(rejected, label, f"non-PASS Windows result: status={doc.get('status')!r} exit_code={doc.get('exit_code')!r}")
                continue
            side = _normalize_platform_side(doc.get("host"))
            if side != "windows":
                _reject_receipt(rejected, label, f"m35-win-result/1 host is not Windows: {doc.get('host')!r}")
                continue
            rev = doc.get("revision")
            if not isinstance(rev, str) or len(rev) != 40:
                _reject_receipt(rejected, label, f"invalid revision in receipt: {rev!r}")
                continue
            if current_revision and rev != current_revision:
                _reject_receipt(rejected, label, f"revision mismatch: receipt={rev} expected={current_revision}")
                continue
            groups = doc.get("groups")
            counts = doc.get("counts")
            if not isinstance(groups, list) or not groups or not isinstance(counts, dict):
                _reject_receipt(rejected, label, "invalid groups/counts in m35-win-result/1")
                continue
            bad = False
            per_group_exec: dict[str, int] = {}
            for gname in groups:
                if gname not in records_by_name:
                    _reject_receipt(rejected, label, f"unknown group in receipt: {gname!r}")
                    bad = True
                    break
                gc = counts.get(gname)
                if not isinstance(gc, dict):
                    _reject_receipt(rejected, label, f"missing counts entry for group {gname}")
                    bad = True
                    break
                executed = gc.get("executed", gc.get("run", 0))
                failed = gc.get("failed", 0)
                if type(executed) is not int or executed <= 0 or failed != 0:
                    _reject_receipt(rejected, label, f"zero/failed execution for {gname}: {gc}")
                    bad = True
                    break
                per_group_exec[gname] = executed
            if bad:
                continue
            if "config_sha256" in doc and doc["config_sha256"] != cfg_sha256:
                _reject_receipt(rejected, label, "config_sha256 mismatch in m35-win-result/1")
                continue
            for gname, executed in per_group_exec.items():
                _apply_live_upgrade(records_by_name[gname], "windows", rev, executed)
            accepted.append({
                "receipt": label, "schema": schema, "side": "windows",
                "revision": rev, "groups": per_group_exec,
            })
            continue

        # 2. Wrapper (`m35-audit-receipt/1`) or raw `fixed-test-run/1`
        if schema == WRAPPER_RECEIPT_SCHEMA:
            rev = doc.get("revision")
            host_info = doc.get("host")
            run_doc = doc.get("run_result")
            if run_doc is None and doc.get("run_result_path"):
                rrp = Path(doc["run_result_path"])
                if not rrp.is_absolute():
                    rrp = rpath.parent / rrp
                if not rrp.is_file():
                    _reject_receipt(rejected, label, f"referenced run_result_path missing: {rrp.name}")
                    continue
                try:
                    run_doc = json.loads(rrp.read_text(encoding="utf-8"))
                except (OSError, ValueError) as error:
                    _reject_receipt(rejected, label, f"invalid referenced run_result JSON: {error}")
                    continue
        elif schema == FIXED_RUN_SCHEMA:
            run_doc = doc
            rev = doc.get("revision")
            te = doc.get("timing_environment") or {}
            host_info = {
                "os": te.get("platform", ""),
                "machine": te.get("machine", ""),
            }
            prep_from = doc.get("prepared_from")
            if isinstance(prep_from, str) and Path(prep_from).is_file():
                try:
                    prep_doc = json.loads(Path(prep_from).read_text(encoding="utf-8"))
                    if isinstance(prep_doc.get("host"), dict):
                        host_info = prep_doc["host"]
                except (OSError, ValueError):
                    pass
        else:
            _reject_receipt(rejected, label, f"unsupported receipt schema: {schema!r}")
            continue

        if not isinstance(run_doc, dict) or run_doc.get("schema") != FIXED_RUN_SCHEMA:
            _reject_receipt(rejected, label, "inner run_result is not fixed-test-run/1")
            continue
        if run_doc.get("config_sha256") != cfg_sha256:
            _reject_receipt(
                rejected, label,
                f"config_sha256 mismatch: receipt={run_doc.get('config_sha256')!r} expected={cfg_sha256}",
            )
            continue
        results = run_doc.get("results")
        if not isinstance(results, list) or not results:
            _reject_receipt(rejected, label, "empty results (--select-only or unexecuted run)")
            continue
        if run_doc.get("gate_passed") is not True:
            _reject_receipt(rejected, label, f"gate_passed is not True: {run_doc.get('gate_passed')!r}")
            continue
        if not isinstance(rev, str) or len(rev) != 40:
            _reject_receipt(rejected, label, f"missing or non-40-hex revision: {rev!r}")
            continue
        if current_revision and rev != current_revision:
            _reject_receipt(rejected, label, f"revision mismatch: receipt={rev} expected={current_revision}")
            continue
        side = _normalize_platform_side(host_info)
        if side not in ("spark", "windows"):
            _reject_receipt(rejected, label, f"unrecognized/ambiguous receipt host: {host_info!r}")
            continue

        per_group_exec = {}
        bad = False
        for row in results:
            if not isinstance(row, dict):
                _reject_receipt(rejected, label, "non-object result entry")
                bad = True
                break
            outcome = row.get("outcome")
            executed = row.get("executed", 0)
            rgroups = row.get("groups") or []
            if outcome != "PASS" or type(executed) is not int or executed <= 0:
                _reject_receipt(rejected, label, f"result entry not real PASS execution: outcome={outcome!r} executed={executed!r} groups={rgroups}")
                bad = True
                break
            if not rgroups:
                _reject_receipt(rejected, label, "result entry missing groups")
                bad = True
                break
            for gname in rgroups:
                if gname not in records_by_name:
                    _reject_receipt(rejected, label, f"unknown group in receipt: {gname!r}")
                    bad = True
                    break
                per_group_exec[gname] = per_group_exec.get(gname, 0) + executed
            if bad:
                break
        if bad or not per_group_exec:
            continue

        # Refuse platform-impossible upgrades (e.g. Windows receipt claiming ace-spark-av).
        mismatch = False
        for gname in per_group_exec:
            excl = records_by_name[gname]["platform"]["exclusive_platform"]
            if side == "windows" and excl in ("linux-aarch64-spark", "linux-x86_64-aunix"):
                _reject_receipt(rejected, label, f"Windows receipt cannot verify Linux-exclusive group {gname}")
                mismatch = True
                break
            if side == "spark" and excl in ("windows-x64-msvc", "linux-x86_64-aunix"):
                _reject_receipt(rejected, label, f"Spark receipt cannot verify non-Spark exclusive group {gname}")
                mismatch = True
                break
        if mismatch:
            continue

        for gname, executed in per_group_exec.items():
            _apply_live_upgrade(records_by_name[gname], side, rev, executed)
        accepted.append({
            "receipt": label, "schema": schema, "side": side,
            "revision": rev, "groups": per_group_exec,
        })

    return accepted, rejected


def _apply_live_upgrade(record: dict[str, Any], side: str, revision: str, executed: int) -> None:
    record["live_verification"][side]["status"] = "verified_pass"
    record["live_verification"][side]["revision"] = revision
    record["live_verification"][side]["executed"] = executed
    spark_ok = record["live_verification"]["spark"]["status"] == "verified_pass"
    win_ok = record["live_verification"]["windows"]["status"] == "verified_pass"
    if spark_ok and win_ok:
        record["platform"]["evidence_level"] = "live_verified_both"
    elif spark_ok:
        record["platform"]["evidence_level"] = "live_verified_spark"
    elif win_ok:
        record["platform"]["evidence_level"] = "live_verified_windows"
    # Never hide a mixed/exclusive/unknown static boundary behind a single-side pass.
    if record["platform"]["static_classification"] == "candidate_runnable":
        record["platform"]["classification"] = "live_verified_same_rev"


def build_slices(records_by_name: dict[str, dict[str, Any]], cfg_sha256: str) -> dict[str, Any]:
    # D2 slice: 9 groups comparing frontend/lowering/consumers vs Spark native subset.
    d2_rows = []
    for gname in D2_SLICE_GROUPS:
        r = records_by_name[gname]
        d2_rows.append({
            "name": gname,
            "packages": r["packages"],
            "resolved_tools": r["resolved_tools"],
            "static_classification": r["platform"]["static_classification"],
            "classification": r["platform"]["classification"],
            "exclusive_platform": r["platform"]["exclusive_platform"],
            "evidence_level": r["platform"]["evidence_level"],
            "restrictions_count": len(r["platform"]["restrictions"]),
            "key_restrictions": [
                f"{x['source_relpath']}:{x['line']} ({x['category']})"
                for x in r["platform"]["restrictions"][:6]
            ],
            "spark_live_status": r["live_verification"]["spark"]["status"],
            "windows_live_status": r["live_verification"]["windows"]["status"],
            "historical_spark": r["live_verification"]["spark"]["historical_reference"],
            "historical_windows": r["live_verification"]["windows"]["historical_reference"],
        })
    d2_slice = {
        "slice": "D2",
        "consumer_plan": "PLAN-1394",
        "config_sha256": cfg_sha256,
        "group_count": len(d2_rows),
        "groups": d2_rows,
        "spark_native_subset": [
            "ace-spark-av", "ace-spark-a2r", "ace-spark-stdlib", "ace-spark-platform-io"
        ],
        "uncovered_general_consumers": ["ace-source", "ace-av"],
        "mixed_general_groups": [
            r["name"]
            for r in d2_rows
            if r["name"] in ("ace-syntax", "ace-semantics", "ace-lowering")
            and r["static_classification"] == "mixed_split_required"
        ],
        "tool_diff_summary": {
            "zero_tool_frontend_groups": ["ace-syntax", "ace-semantics", "ace-lowering"],
            "spark_subset_tools": sorted({
                t for n in ("ace-spark-av", "ace-spark-a2r", "ace-spark-stdlib", "ace-spark-platform-io")
                for t in records_by_name[n]["resolved_tools"]
            }),
            "general_consumer_only_tools": sorted(
                (set(records_by_name["ace-source"]["resolved_tools"]) | set(records_by_name["ace-av"]["resolved_tools"]))
                - {
                    t for n in ("ace-spark-av", "ace-spark-a2r", "ace-spark-stdlib", "ace-spark-platform-io")
                    for t in records_by_name[n]["resolved_tools"]
                }
            ),
        },
    }

    # D3 slice: 7 AAC groups distinguishing compile / tests-present / Windows-prebuilt.
    d3_flags = {
        "ace-aac": (True, True, False),
        "ace-aac-host": (True, True, False),
        "ace-aac-bridge": (True, True, True),
        "ace-aac-syntax": (True, True, True),
        "ace-aac-incremental": (True, True, False),
        "ace-aac-gen1": (True, True, True),
        "case-aac-gen1-language-parity": (False, False, True),
    }
    d3_rows = []
    for gname in D3_SLICE_GROUPS:
        r = records_by_name[gname]
        compiles, tests_present, win_prebuilt = d3_flags[gname]
        meta = r.get("static_meta") or {}
        d3_rows.append({
            "name": gname,
            "runner": r["runner"],
            "packages": r["packages"],
            "suite": r["suite"],
            "target_selector": r["target_selector"],
            "static_classification": r["platform"]["static_classification"],
            "exclusive_platform": r["platform"]["exclusive_platform"],
            "compiles_on_spark_linux": compiles,
            "actual_tests_present_on_spark_linux": tests_present,
            "requires_windows_prebuilt_artifacts": win_prebuilt,
            "autotests_disabled": any(v is False for v in (meta.get("autotests") or {}).values()),
            "rust_test_fn_count": meta.get("rust_test_fn_count"),
            "win_cfg_test_entries": meta.get("win_cfg_test_entries"),
            "non_win_cfg_test_entries": meta.get("non_win_cfg_test_entries"),
            "conditions": r["platform"]["conditions"],
            "key_restrictions": [
                f"{x['source_relpath']}:{x['line']} ({x['category']})"
                for x in r["platform"]["restrictions"][:6]
            ],
        })
    d3_slice = {
        "slice": "D3",
        "consumer_plan": "PLAN-1395",
        "config_sha256": cfg_sha256,
        "group_count": len(d3_rows),
        "groups": d3_rows,
        "note": (
            "Static source audit distinguishes compile availability, non-cfg tests present "
            "(e.g. aac-syntax/tests/aac1050_mir.rs has 103 non-cfg #[test] fns, aac-bridge "
            "protocol.rs has 1), and Windows prebuilt requirements (AAC1046_NATIVE_DIR / "
            "AAC1053_GEN1_DIR / ACE_AAC_COLLECTIONS_LIB / ace-aac-bridge.exe)."
        ),
    }

    # D6 slice: minimal Windows targeted-regression candidate set (advisory only).
    d6_candidates = []
    for gname in D6_MINIMAL_CANDIDATES:
        r = records_by_name[gname]
        d6_candidates.append({
            "name": gname,
            "is_raw_group": True,
            "is_aggregate_alias": False,
            "runner": r["runner"],
            "domain": r["domain"],
            "workspace": r["workspace"],
            "args": r["args"],
            "expression": r["expression"],
            "tools": r["resolved_tools"],
            "config_sha256": cfg_sha256,
            "windows_invocation_identity": {
                "group": gname,
                "runner": r["runner"],
                "domain": r["domain"],
                "args": r["args"],
                "expression": r["expression"],
                "tools": r["resolved_tools"],
            },
            "static_classification": r["platform"]["static_classification"],
            "spark_live_status": r["live_verification"]["spark"]["status"],
            "windows_live_status": r["live_verification"]["windows"]["status"],
            "historical_windows": r["live_verification"]["windows"]["historical_reference"],
        })
    d6_slice = {
        "slice": "D6",
        "consumer_plan": "PLAN-1396",
        "config_sha256": cfg_sha256,
        "advisory_only_not_execution_permit": True,
        "permit_note": "D6 自行审定允许项，报告不能直接变成运行许可。",
        "recommended_minimal_groups": list(D6_MINIMAL_CANDIDATES),
        "candidates": d6_candidates,
        "aggregate_aliases_excluded": ["all", "ace", "default"],
        "excluded_categories": [
            "ace-spark-* (Linux ARM64 exclusive)",
            "ace-linux (Linux x86-64 Aunix exclusive)",
            "ace-perf (serial stress campaign)",
            "aavm ignored-only replays",
            "external repositories (auto-ui / auto-man / auto-web)",
            "unverified case suites and Windows prebuilt AAC lanes",
        ],
    }

    return {"d2": d2_slice, "d3": d3_slice, "d6": d6_slice}


def render_slices_summary_md(slices: dict[str, Any], cfg_sha256: str) -> str:
    lines = [
        "# M3.5 D1 · 优先交付切片摘要（D2 / D3 / D6）",
        "",
        f"- `config_sha256`: `{cfg_sha256}`",
        "",
        "## D2 切片（PLAN-1394，9 组）",
        "",
        "| 组 | 工具数 | 分类 | 专属平台 | Spark 实跑 | Windows 实跑 |",
        "|---|---:|---|---|---|---|",
    ]
    for row in slices["d2"]["groups"]:
        lines.append(
            f"| `{row['name']}` | {len(row['resolved_tools'])} | `{row['classification']}` | "
            f"`{row['exclusive_platform'] or '-'}` | `{row['spark_live_status']}` | `{row['windows_live_status']}` |"
        )
    lines.extend([
        "",
        "## D3 切片（PLAN-1395，7 组）",
        "",
        "| 组 | runner | 静态分类 | Spark 可编译 | 非 cfg 用例存在 | 需 Windows 预制件 |",
        "|---|---|---|---|---|---|",
    ])
    for row in slices["d3"]["groups"]:
        lines.append(
            f"| `{row['name']}` | `{row['runner']}` | `{row['static_classification']}` | "
            f"{row['compiles_on_spark_linux']} | {row['actual_tests_present_on_spark_linux']} | "
            f"{row['requires_windows_prebuilt_artifacts']} |"
        )
    lines.extend([
        "",
        "## D6 切片（PLAN-1396，最小 Windows 候选）",
        "",
        f"- `advisory_only_not_execution_permit`: `{slices['d6']['advisory_only_not_execution_permit']}`",
        f"- {slices['d6']['permit_note']}",
        f"- 原始推荐组：`{', '.join(slices['d6']['recommended_minimal_groups'])}`",
        f"- 排除的集合别名：`{', '.join(slices['d6']['aggregate_aliases_excluded'])}`",
        "",
    ])
    return "\n".join(lines)


def git_observation(repo_root: Path, no_git: bool) -> tuple[str | None, bool | None]:
    if no_git:
        return None, None
    try:
        rev = subprocess.check_output(
            ["git", "-C", str(repo_root), "rev-parse", "HEAD"],
            text=True, stderr=subprocess.DEVNULL, timeout=15,
        ).strip()
        status = subprocess.check_output(
            ["git", "-C", str(repo_root), "status", "--porcelain"],
            text=True, stderr=subprocess.DEVNULL, timeout=15,
        )
        return rev if len(rev) == 40 else None, bool(status.strip())
    except (OSError, subprocess.SubprocessError):
        return None, None


def audit_repository(
    *,
    repo_root: Path,
    config_path: Path,
    toolchains_path: Path,
    receipt_paths: list[Path] = (),
    no_git: bool = False,
    run_driver_crosscheck: bool = True,
) -> dict[str, Any]:
    """Run full read-only static audit and return `m35-group-audit/1` document."""
    repo_root = repo_root.resolve()
    config_path = config_path.resolve()
    toolchains_path = toolchains_path.resolve()

    value, group_map, source_lines, cfg_sha256, _raw_text = load_and_validate_config(
        config_path, repo_root
    )
    if run_driver_crosscheck:
        drv_check = crosscheck_driver(repo_root, value, group_map, cfg_sha256)
    else:
        drv_check = {"checked": False, "reason": "skipped for custom config/repo fixture"}

    toolchains, tc_sha256, tc_err = load_toolchains(toolchains_path)

    default_linux_list = expand_select([], value, group_map, is_windows=False)
    default_windows_list = expand_select([], value, group_map, is_windows=True)
    all_list = expand_select(["all"], value, group_map, is_windows=False)
    sets_expanded = {
        sname: expand_select([sname], value, group_map, is_windows=False)
        for sname in sorted(value.get("sets", {}))
    }
    sets_by_group: dict[str, list[str]] = {}
    for sname, members in sets_expanded.items():
        for m in members:
            sets_by_group.setdefault(m, []).append(sname)

    config_rel = (
        rel_posix(config_path, repo_root)
        if config_path.is_relative_to(repo_root)
        else config_path.name
    )
    toolchains_rel = (
        rel_posix(toolchains_path, repo_root)
        if toolchains_path.is_relative_to(repo_root)
        else toolchains_path.name
    )
    script_path = Path(__file__).resolve()
    script_rel = (
        rel_posix(script_path, repo_root)
        if script_path.is_relative_to(repo_root)
        else "scripts/m35_group_audit.py"
    )

    pkg_map_cache: dict[str, dict[str, str]] = {}
    records: list[dict[str, Any]] = []
    for name in sorted(group_map.keys()):
        records.append(
            build_group_record(
                group_map[name],
                source_lines[name],
                config_rel,
                repo_root,
                value,
                set(default_linux_list),
                set(default_windows_list),
                sets_by_group,
                toolchains,
                tc_err,
                pkg_map_cache,
            )
        )
    validate_denominator_completeness(list(group_map.keys()), [r["name"] for r in records])
    records_by_name = {r["name"]: r for r in records}

    current_rev, git_dirty = git_observation(repo_root, no_git)
    accepted_receipts, rejected_receipts = ingest_receipts(
        list(receipt_paths), records_by_name, cfg_sha256, current_rev
    )

    by_runner = dict(sorted(Counter(r["runner"] for r in records).items()))
    by_domain = dict(sorted(Counter(r["domain"] for r in records).items()))
    by_cls = dict(sorted(Counter(r["platform"]["classification"] for r in records).items()))
    all_true_count = sum(1 for r in records if r["all_member"])
    all_false_count = len(records) - all_true_count

    slices = build_slices(records_by_name, cfg_sha256) if all(
        g in records_by_name for g in (*D2_SLICE_GROUPS, *D3_SLICE_GROUPS, *D6_MINIMAL_CANDIDATES)
    ) else {}

    stable: dict[str, Any] = {
        "script_relpath": script_rel,
        "script_sha256": sha256_file(script_path),
        "config_relpath": config_rel,
        "config_sha256": cfg_sha256,
        "toolchains_relpath": toolchains_rel,
        "toolchains_sha256": tc_sha256,
        "owner_repo": OWNER_REPO,
        "denominator": {
            "group_count": len(records),
            "by_runner": by_runner,
            "by_domain": by_domain,
            "by_classification": by_cls,
            "all_true_count": all_true_count,
            "all_false_count": all_false_count,
        },
        "entries": {
            "default_linux": default_linux_list,
            "default_windows": default_windows_list,
            "driver_select_diff": {
                "windows_only_appended_to_default": sorted(set(default_windows_list) - set(default_linux_list)),
                "reason": "scripts/fixed-tests.py:97-98 appends daily-core when os.name == 'nt' and 'daily' is selected",
            },
            "sets": sets_expanded,
            "all_expanded": all_list,
            "all_expanded_count": len(all_list),
            "quick": value.get("quick") or {},
            "aliases_excluded_from_denominator": sorted(["all", "default", *sets_expanded.keys()]),
        },
        "groups": records,
        "slices": slices,
    }
    stable["stable_sha256"] = sha256_bytes(canonical_json(stable).encode("utf-8"))

    observation: dict[str, Any] = {
        "git_revision": current_rev,
        "git_dirty": git_dirty,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "audit_host": {
            "system": platform.system(),
            "machine": platform.machine(),
            "python": sys.version.split()[0],
        },
        "repo_root_abs": str(repo_root),
        "driver_crosscheck": drv_check,
        "accepted_receipts": accepted_receipts,
        "rejected_receipts": rejected_receipts,
    }
    return {"schema": AUDIT_SCHEMA, "stable": stable, "observation": observation}


def diff_audits(old_doc: dict[str, Any], new_doc: dict[str, Any]) -> dict[str, Any]:
    """Compare two `m35-group-audit/1` documents and revoke changed recommendations."""
    if old_doc.get("schema") != AUDIT_SCHEMA or new_doc.get("schema") != AUDIT_SCHEMA:
        raise AuditError("diff requires two m35-group-audit/1 JSON documents")
    old_map = {g["name"]: g for g in old_doc["stable"]["groups"]}
    new_map = {g["name"]: g for g in new_doc["stable"]["groups"]}

    old_names = set(old_map)
    new_names = set(new_map)
    added = sorted(new_names - old_names)
    removed = sorted(old_names - new_names)
    common = sorted(old_names & new_names)

    tools_changed: list[dict[str, Any]] = []
    platform_changed: list[dict[str, Any]] = []
    definition_changed: list[dict[str, Any]] = []
    unchanged: list[str] = []
    revoked: list[dict[str, Any]] = []

    for name in added:
        revoked.append({
            "name": name,
            "reason": "group_added",
            "prior_recommendation_revoked": True,
            "reusable_prior_evidence": False,
        })
    for name in removed:
        revoked.append({
            "name": name,
            "reason": "group_removed",
            "prior_recommendation_revoked": True,
            "reusable_prior_evidence": False,
        })

    for name in common:
        og = old_map[name]
        ng = new_map[name]
        reasons: list[str] = []
        if og.get("resolved_tools") != ng.get("resolved_tools"):
            tools_changed.append({
                "name": name,
                "before": og.get("resolved_tools"),
                "after": ng.get("resolved_tools"),
            })
            reasons.append("tools_changed")
        op = og.get("platform") or {}
        np = ng.get("platform") or {}
        if (
            op.get("static_classification") != np.get("static_classification")
            or op.get("exclusive_platform") != np.get("exclusive_platform")
        ):
            platform_changed.append({
                "name": name,
                "before": {
                    "static_classification": op.get("static_classification"),
                    "exclusive_platform": op.get("exclusive_platform"),
                },
                "after": {
                    "static_classification": np.get("static_classification"),
                    "exclusive_platform": np.get("exclusive_platform"),
                },
            })
            reasons.append("platform_changed")
        if og.get("group_fingerprint") != ng.get("group_fingerprint") and not reasons:
            definition_changed.append({
                "name": name,
                "before_fingerprint": og.get("group_fingerprint"),
                "after_fingerprint": ng.get("group_fingerprint"),
            })
            reasons.append("definition_changed")
        if reasons:
            revoked.append({
                "name": name,
                "reason": ",".join(reasons),
                "prior_recommendation_revoked": True,
                "reusable_prior_evidence": False,
            })
        else:
            unchanged.append(name)

    return {
        "schema": DIFF_SCHEMA,
        "old_config_sha256": old_doc["stable"]["config_sha256"],
        "new_config_sha256": new_doc["stable"]["config_sha256"],
        "old_stable_sha256": old_doc["stable"]["stable_sha256"],
        "new_stable_sha256": new_doc["stable"]["stable_sha256"],
        "old_group_count": len(old_map),
        "new_group_count": len(new_map),
        "added_groups": added,
        "removed_groups": removed,
        "tools_changed_groups": tools_changed,
        "platform_changed_groups": platform_changed,
        "definition_changed_groups": definition_changed,
        "unchanged_groups": unchanged,
        "unchanged_count": len(unchanged),
        "revoked_recommendations": sorted(revoked, key=lambda r: r["name"]),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="new JSON output path (refuses overwrite)")
    parser.add_argument("--config", type=Path, help="override scripts/test-groups.toml")
    parser.add_argument("--toolchains", type=Path, help="override scripts/test-governance/toolchains.json")
    parser.add_argument("--repo-root", type=Path, help="override repository root")
    parser.add_argument("--receipt", type=Path, action="append", default=[], help="live receipt JSON to verify/ingest")
    parser.add_argument("--slices-dir", type=Path, help="optional directory for D2/D3/D6 slice JSON & markdown")
    parser.add_argument("--no-git", action="store_true", help="skip read-only git revision lookup")
    parser.add_argument("--diff", nargs=2, type=Path, metavar=("OLD_JSON", "NEW_JSON"), help="diff two audit JSONs")
    args = parser.parse_args(argv)

    if args.diff:
        old_path, new_path = args.diff
        try:
            old_doc = json.loads(old_path.read_text(encoding="utf-8"))
            new_doc = json.loads(new_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            raise AuditError(f"cannot read diff inputs: {error}") from error
        result = diff_audits(old_doc, new_doc)
        write_new_json_atomic(args.out, result)
        return 0

    default_root = Path(__file__).resolve().parent.parent
    repo_root = (args.repo_root or default_root).resolve()
    custom_config = args.config is not None or args.repo_root is not None
    config_path = (args.config or (repo_root / "scripts/test-groups.toml")).resolve()
    toolchains_path = (args.toolchains or (repo_root / "scripts/test-governance/toolchains.json")).resolve()

    doc = audit_repository(
        repo_root=repo_root,
        config_path=config_path,
        toolchains_path=toolchains_path,
        receipt_paths=args.receipt,
        no_git=args.no_git,
        run_driver_crosscheck=not custom_config,
    )
    write_new_json_atomic(args.out, doc)

    if args.slices_dir is not None:
        slices = doc["stable"].get("slices") or {}
        if not slices:
            raise AuditError("--slices-dir requested, but D2/D3/D6 slice groups are incomplete")
        sdir = args.slices_dir
        write_new_json_atomic(sdir / "d2-slice.json", slices["d2"])
        write_new_json_atomic(sdir / "d3-slice.json", slices["d3"])
        write_new_json_atomic(sdir / "d6-slice.json", slices["d6"])
        write_new_text_atomic(
            sdir / "slices-summary.md",
            render_slices_summary_md(slices, doc["stable"]["config_sha256"]),
        )
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except AuditError as error:
        print(f"m35_group_audit: ERROR: {error}", file=sys.stderr)
        sys.exit(2)
