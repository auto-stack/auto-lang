#!/usr/bin/env python3
"""PLAN-1524 (M8.5-E Rehearsal): Station E Isolated-Sandbox Cutover (`RACE -> AACE`),
Controlled Rollback, Physical Retirement of 5 Handwritten Syntax Files, and
Fail-Closed Verification Driver.

CRITICAL SAFETY INVARIANT:
  - The real workspace (`plan-1524-dev` / `master`) MUST NEVER be mutated!
    `AceImplChoice::default()` MUST stay `AceImplChoice::Rust` (RACE), and
    all 5 handwritten syntax files (`aac/syntax/syntax_*.at`) MUST stay 0-byte
    unchanged in the real workspace.
  - ALL mutations (flipping default to `AceImplChoice::Auto`, physically
    deleting the 5 handwritten syntax files, rebuilding, and running default-AACE
    CLI/SDK/6 apps + negative controls) happen ONLY inside a temporary isolated
    sandbox clone (`$P/tmp/sandbox-e-repo`), which is ALWAYS removed inside
    `try/finally` so `sandbox_cleaned_up == True` and `leftover_worktrees == 0`.

Phases:
  Phase 1 — Pre-Rehearsal Master Safety Check:
    Verify real worktree default is RACE, 5/5 handwritten syntax SHA-256 unchanged,
    PLAN-1515 three-path recovery (`83d2b79ed62e...`) valid, PLAN-1519 Station A
    freeze (`b25adcfb2940...`) valid, and PLAN-1523 Station B KVM (`454c9fd1a24d...`) valid.
  Phase 2 — Create Isolated Throwaway Sandbox:
    `git clone --local --no-hardlinks <REPO_ROOT> <sandbox_dir>` inside `$P/tmp/sandbox-e-repo`.
  Phase 3 — Sandbox Default Switch (`RACE -> AACE`) & Controlled Rollback:
    Patch `crates/auto-host-runtime/src/ace_impl.rs` & `crates/auto-lang-ace-host/examples/m8-aace-cli.rs`
    in the sandbox ONLY; build offline in `$P/tmp/sandbox-e-target`; run `auto-host-runtime`
    unit tests (`ace_impl` + `aace_cli`); run `m8-aace-cli` with omitted `--ace-impl`
    (`check`, `run`, `build --verify-run`, `emit-rust --cargo-build-and-run`, `gen-frontend`)
    proving `origin == "default_omitted"`, `ace_impl == "auto"`, `race_invocations == 0`;
    verify explicit rollback `--ace-impl=rust check` still works; record read-only
    SVC-13 `CS-34..37` & `auto-man` cutover checklist diff plan.
  Phase 4 — Sandbox Physical Retirement of 5 Handwritten Syntax Files & Clean Re-Verification:
    Physically delete all 5 `aac/syntax/syntax_*.at` files in the sandbox ONLY; verify
    `0` remain; verify `aace-module-dependencies.py --check --check-m8-isolation` still passes;
    rebuild & retest in the post-deletion sandbox; run default-omitted AACE CLI across all 6
    Spark first-wave representative apps (`counter=32, notes=47, explorer=53, launcher=61,
    autoterm=74, settings=88`) for `run` (`aav`, `LIVE_ALLOCS=0`) and `build --verify-run`
    (static ARM64 ELF64); run fail-closed negative controls (missing SDK root + 1-byte tampered
    SDK `bin/aav` -> `aace.sdk/digest-mismatch`, ZERO silent fallback to RACE).
  Phase 5 — Sandbox Teardown & Post-Rehearsal Master Integrity Proof:
    Remove sandbox completely in `try/finally`; verify `sandbox_cleaned_up == True`,
    `leftover_worktrees == 0`, `master_still_race_default == True`,
    `master_handwritten_intact == True`, `symlinks_found == 0` in `<out>`; write
    `$P/m85-e/station-e-rehearsal-receipt.json` (`m85.station-e-rehearsal/1`).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1524"
  mkdir -p "$P/tmp" "$P/m85-e"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  python3 -B scripts/m85_e_cutover_rehearsal.py --run --out "$P/m85-e"
  python3 -B scripts/m85_e_cutover_rehearsal.py --validate "$P/m85-e/station-e-rehearsal-receipt.json"
  python3 -B scripts/m85_e_cutover_rehearsal.py --verify-doc docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md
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

import m85_a3_product_parity as a3  # noqa: E402
import m85_b_kvm_guest_verify as station_b  # noqa: E402
import m85_cd_windows_handoff as cd_kit  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402
import m8_b2_apps_host_verify as b2  # noqa: E402
import m8_b3_install_upgrade_verify as b3  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402

STATION_E_REHEARSAL_SCHEMA = "m85.station-e-rehearsal/1"
PLAN_ID = "PLAN-1524"
SPEC_DELTA = "SD-1524-01"
RECEIPT_FILENAME = "station-e-rehearsal-receipt.json"

REQUIRED_APPS: tuple[str, ...] = b2.REQUIRED_SPARK_APPS
EXPECTED_APP_VALUES: dict[str, int] = OrderedDict(
    (app_id, int(b2.SPARK_APP_SPECS[app_id]["expected_result"]))
    for app_id in REQUIRED_APPS
)
HANDWRITTEN_SYNTAX_PATHS: tuple[str, ...] = tuple(gate.EXPECTED_HANDWRITTEN_SHA256.keys())

# Frozen Station E rehearsal validation error codes (SD-1524-01)
ERR_BAD_SCHEMA = "M85_E_BAD_SCHEMA"
ERR_PRECHECK_FAILED = "M85_E_PRECHECK_FAILED"
ERR_SANDBOX_NOT_CLEANED = "M85_E_SANDBOX_NOT_CLEANED"
ERR_LEFTOVER_WORKTREE = "M85_E_LEFTOVER_WORKTREE"
ERR_DEFAULT_NOT_SWITCHED = "M85_E_DEFAULT_NOT_SWITCHED"
ERR_ROLLBACK_FAILED = "M85_E_ROLLBACK_FAILED"
ERR_HANDWRITTEN_NOT_DELETED = "M85_E_HANDWRITTEN_NOT_DELETED"
ERR_ISOLATION_FAILED = "M85_E_ISOLATION_FAILED"
ERR_APP_VERIFY_FAILED = "M85_E_APP_VERIFY_FAILED"
ERR_SILENT_FALLBACK = "M85_E_SILENT_FALLBACK"
ERR_MASTER_MUTATED = "M85_E_MASTER_MUTATED"
ERR_SYMLINK_FOUND = "M85_E_SYMLINK_FOUND"
ERR_NOT_PASSED = "M85_E_NOT_PASSED"
ERR_DOC_MISSING_TOKEN = "M85_E_DOC_MISSING_TOKEN"

REQUIRED_DOC_TOKENS: tuple[str, ...] = (
    PLAN_ID,
    SPEC_DELTA,
    cd_kit.WINDOWS_CD_HANDOFF_SCHEMA,
    cd_kit.STATION_C_RECEIPT_SCHEMA,
    cd_kit.STATION_D_RECEIPT_SCHEMA,
    STATION_E_REHEARSAL_SCHEMA,
    cd_kit.STATION_C_PENDING_STATUS,
    cd_kit.STATION_D_PENDING_STATUS,
    cd_kit.MASTER_CUTOVER_GATE,
    cd_kit.ERR_WRONG_HOST_PLATFORM,
    cd_kit.ERR_WRONG_GUEST_PLATFORM,
    "C-01",
    "C-09",
    "C-12",
    "D-01",
    "D-04",
    "D-09",
    "session_restore.rs:476",
    "AceImplChoice::Rust",
    "AceImplChoice::Auto",
    "default_omitted",
    "aace.sdk/digest-mismatch",
    "Parser-022",
    "CS-34",
    "CS-35",
    "CS-36",
    "CS-37",
    "auto-man",
    "leftover_worktrees",
    "m85_cd_windows_handoff.py",
    "m85_e_cutover_rehearsal.py",
    "test_m85_cde_readiness.py",
    *REQUIRED_APPS,
    *HANDWRITTEN_SYNTAX_PATHS,
)


def _viol(code: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([
        ("code", code),
        ("category", "station-e-rehearsal"),
        ("where", where),
        ("detail", detail),
    ])


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    total = 0
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(65536)
            if not chunk:
                break
            h.update(chunk)
            total += len(chunk)
    return h.hexdigest(), total


def count_symlinks(root: Path) -> list[str]:
    return cd_kit.count_symlinks(root)


def _git_output(repo_dir: Path, args: list[str]) -> str:
    proc = subprocess.run(
        ["git", "-C", str(repo_dir), *args],
        capture_output=True,
        text=True,
        check=True,
    )
    return proc.stdout.strip()


def _list_worktree_paths(repo_root: Path) -> list[str]:
    out = _git_output(repo_root, ["worktree", "list", "--porcelain"])
    paths: list[str] = []
    for line in out.splitlines():
        if line.startswith("worktree "):
            paths.append(line[len("worktree "):].strip())
    return sorted(paths)


def _check_ace_impl_default_is_rust(repo_root: Path) -> bool:
    p = repo_root / "crates/auto-host-runtime/src/ace_impl.rs"
    text = p.read_text(encoding="utf-8")
    default_block = re.search(
        r"impl\s+Default\s+for\s+AceImplChoice\s*\{\s*fn\s+default\s*\(\)\s*->\s*Self\s*\{\s*AceImplChoice::Rust\s*\}\s*\}",
        text,
        re.MULTILINE,
    )
    is_def_block = re.search(
        r"pub\s+const\s+fn\s+is_default\s*\(self\)\s*->\s*bool\s*\{\s*matches!\(self,\s*AceImplChoice::Rust\)\s*\}",
        text,
        re.MULTILINE,
    )
    return bool(default_block and is_def_block)


def _check_ace_impl_default_is_auto(repo_root: Path) -> bool:
    p = repo_root / "crates/auto-host-runtime/src/ace_impl.rs"
    text = p.read_text(encoding="utf-8")
    default_block = re.search(
        r"impl\s+Default\s+for\s+AceImplChoice\s*\{\s*fn\s+default\s*\(\)\s*->\s*Self\s*\{\s*AceImplChoice::Auto\s*\}\s*\}",
        text,
        re.MULTILINE,
    )
    is_def_block = re.search(
        r"pub\s+const\s+fn\s+is_default\s*\(self\)\s*->\s*bool\s*\{\s*matches!\(self,\s*AceImplChoice::Auto\)\s*\}",
        text,
        re.MULTILINE,
    )
    return bool(default_block and is_def_block)


def _replace_exact(text: str, old: str, new: str, label: str) -> str:
    if old not in text:
        raise RuntimeError(f"sandbox patch target not found for `{label}`")
    return text.replace(old, new, 1)


def patch_sandbox_default_race_to_aace(sandbox_dir: Path) -> dict[str, Any]:
    """Mutate ONLY the throwaway sandbox to switch default RACE -> AACE."""
    assert sandbox_dir.resolve() != REPO_ROOT.resolve(), "SAFETY ABORT: refusing to patch real workspace"

    ace_impl_path = sandbox_dir / "crates/auto-host-runtime/src/ace_impl.rs"
    text = ace_impl_path.read_text(encoding="utf-8")

    # 1. Default impl Rust -> Auto
    text = _replace_exact(
        text,
        "impl Default for AceImplChoice {\n    fn default() -> Self {\n        AceImplChoice::Rust\n    }\n}",
        "impl Default for AceImplChoice {\n    fn default() -> Self {\n        AceImplChoice::Auto\n    }\n}",
        "Default::default",
    )
    # 2. is_default() Rust -> Auto
    text = _replace_exact(
        text,
        "    pub const fn is_default(self) -> bool {\n        matches!(self, AceImplChoice::Rust)\n    }",
        "    pub const fn is_default(self) -> bool {\n        matches!(self, AceImplChoice::Auto)\n    }",
        "is_default",
    )
    # 3. Add default_auto() & keep default_rust() for explicit rollback compatibility
    text = _replace_exact(
        text,
        "impl AceImplSelection {\n    /// Product default selection when `--ace-impl` is omitted.\n    pub const fn default_rust() -> Self {\n        AceImplSelection {\n            choice: AceImplChoice::Rust,\n            origin: AceImplOrigin::DefaultOmitted,\n        }\n    }\n}",
        "impl AceImplSelection {\n    /// Station E product default selection when `--ace-impl` is omitted (AACE).\n    pub const fn default_auto() -> Self {\n        AceImplSelection {\n            choice: AceImplChoice::Auto,\n            origin: AceImplOrigin::DefaultOmitted,\n        }\n    }\n\n    /// Legacy RACE selection retained only for explicit rollback.\n    pub const fn default_rust() -> Self {\n        AceImplSelection {\n            choice: AceImplChoice::Rust,\n            origin: AceImplOrigin::DefaultOmitted,\n        }\n    }\n}",
        "AceImplSelection::default_auto",
    )
    # 4. parse_ace_impl_args None arm -> default_auto()
    text = _replace_exact(
        text,
        "        None => AceImplSelection::default_rust(),",
        "        None => AceImplSelection::default_auto(),",
        "parse_ace_impl_args default",
    )
    # 5. Update unit tests in ace_impl.rs to assert Auto default & explicit --ace-impl=rust rollback
    text = _replace_exact(
        text,
        (
            "    #[test]\n"
            "    fn p1460_parse_ace_impl_omitted_defaults_to_rust() {\n"
            "        let (sel, rest) = parse_ace_impl_args([\"check\", \"--sample\", \"valid\"]).expect(\"default\");\n"
            "        assert_eq!(sel.choice, AceImplChoice::Rust);\n"
            "        assert_eq!(sel.origin, AceImplOrigin::DefaultOmitted);\n"
            "        assert!(sel.choice.is_default());\n"
            "        assert_eq!(sel.choice.as_str(), \"rust\");\n"
            "        assert_eq!(sel.choice.label(), \"RACE\");\n"
            "        assert_eq!(sel.choice.cli_arg(), \"--ace-impl=rust\");\n"
            "        assert_eq!(rest, vec![\"check\", \"--sample\", \"valid\"]);\n"
            "    }"
        ),
        (
            "    #[test]\n"
            "    fn p1460_parse_ace_impl_omitted_defaults_to_auto_station_e() {\n"
            "        let (sel, rest) = parse_ace_impl_args([\"check\", \"--sample\", \"valid\"]).expect(\"default\");\n"
            "        assert_eq!(sel.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(sel.origin, AceImplOrigin::DefaultOmitted);\n"
            "        assert!(sel.choice.is_default());\n"
            "        assert_eq!(sel.choice.as_str(), \"auto\");\n"
            "        assert_eq!(sel.choice.label(), \"AACE\");\n"
            "        assert_eq!(sel.choice.cli_arg(), \"--ace-impl=auto\");\n"
            "        assert_eq!(AceImplChoice::default(), AceImplChoice::Auto);\n"
            "        assert_eq!(rest, vec![\"check\", \"--sample\", \"valid\"]);\n"
            "    }"
        ),
        "test omitted default",
    )
    text = _replace_exact(
        text,
        (
            "        let (s1, r1) = parse_ace_impl_args([\"--ace-impl=rust\", \"check\"]).expect(\"=rust\");\n"
            "        assert_eq!(s1.choice, AceImplChoice::Rust);\n"
            "        assert_eq!(s1.origin, AceImplOrigin::CliFlag);\n"
            "        assert_eq!(r1, vec![\"check\"]);\n"
            "\n"
            "        let (s2, r2) = parse_ace_impl_args([\"check\", \"--ace-impl=auto\"]).expect(\"=auto\");\n"
            "        assert_eq!(s2.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(s2.origin, AceImplOrigin::CliFlag);\n"
            "        assert_eq!(s2.choice.label(), \"AACE\");\n"
            "        assert_eq!(s2.choice.cli_arg(), \"--ace-impl=auto\");\n"
            "        assert!(!s2.choice.is_default());\n"
            "        assert_eq!(r2, vec![\"check\"]);\n"
            "\n"
            "        let (s3, r3) = parse_ace_impl_args([\"--ace-impl\", \"auto\", \"check\"]).expect(\"two-token\");\n"
            "        assert_eq!(s3.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(s3.origin, AceImplOrigin::CliFlag);\n"
            "        assert_eq!(r3, vec![\"check\"]);\n"
            "\n"
            "        // `--` ends option parsing so literal `--ace-impl=auto` after `--` stays untouched.\n"
            "        let (s4, r4) =\n"
            "            parse_ace_impl_args([\"check\", \"--\", \"--ace-impl=auto\"]).expect(\"double-dash\");\n"
            "        assert_eq!(s4.choice, AceImplChoice::Rust);\n"
            "        assert_eq!(s4.origin, AceImplOrigin::DefaultOmitted);\n"
            "        assert_eq!(r4, vec![\"check\", \"--\", \"--ace-impl=auto\"]);"
        ),
        (
            "        let (s1, r1) = parse_ace_impl_args([\"--ace-impl=rust\", \"check\"]).expect(\"=rust\");\n"
            "        assert_eq!(s1.choice, AceImplChoice::Rust);\n"
            "        assert_eq!(s1.origin, AceImplOrigin::CliFlag);\n"
            "        assert!(!s1.choice.is_default());\n"
            "        assert_eq!(r1, vec![\"check\"]);\n"
            "\n"
            "        let (s2, r2) = parse_ace_impl_args([\"check\", \"--ace-impl=auto\"]).expect(\"=auto\");\n"
            "        assert_eq!(s2.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(s2.origin, AceImplOrigin::CliFlag);\n"
            "        assert_eq!(s2.choice.label(), \"AACE\");\n"
            "        assert_eq!(s2.choice.cli_arg(), \"--ace-impl=auto\");\n"
            "        assert!(s2.choice.is_default());\n"
            "        assert_eq!(r2, vec![\"check\"]);\n"
            "\n"
            "        let (s3, r3) = parse_ace_impl_args([\"--ace-impl\", \"auto\", \"check\"]).expect(\"two-token\");\n"
            "        assert_eq!(s3.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(s3.origin, AceImplOrigin::CliFlag);\n"
            "        assert_eq!(r3, vec![\"check\"]);\n"
            "\n"
            "        // `--` ends option parsing so literal `--ace-impl=rust` after `--` stays untouched.\n"
            "        let (s4, r4) =\n"
            "            parse_ace_impl_args([\"check\", \"--\", \"--ace-impl=rust\"]).expect(\"double-dash\");\n"
            "        assert_eq!(s4.choice, AceImplChoice::Auto);\n"
            "        assert_eq!(s4.origin, AceImplOrigin::DefaultOmitted);\n"
            "        assert_eq!(r4, vec![\"check\", \"--\", \"--ace-impl=rust\"]);"
        ),
        "test valid forms",
    )
    ace_impl_path.write_text(text, encoding="utf-8")

    # Patch m8-aace-cli.rs diagnostic wording to reflect default AACE + explicit RACE rollback
    cli_path = sandbox_dir / "crates/auto-lang-ace-host/examples/m8-aace-cli.rs"
    cli_text = cli_path.read_text(encoding="utf-8")
    cli_text = _replace_exact(
        cli_text,
        "\"default RACE path in m8-aace-cli serves `check`; pass explicit `--ace-impl=auto` for AACE `{cmd}`\"",
        "\"explicit rollback RACE path in m8-aace-cli serves `check`; omit `--ace-impl` (default AACE) for `{cmd}`\"",
        "m8-aace-cli race message",
    )
    cli_text = _replace_exact(
        cli_text,
        "\"`--ace-impl=auto` requires explicit `--sdk-root <dir>`\".to_string()",
        "\"default AACE (`--ace-impl=auto`) requires explicit `--sdk-root <dir>`\".to_string()",
        "m8-aace-cli missing sdk message",
    )
    cli_path.write_text(cli_text, encoding="utf-8")

    assert _check_ace_impl_default_is_auto(sandbox_dir), "sandbox default switch verification failed"
    ace_sha, _ = sha256_file(ace_impl_path)
    cli_sha, _ = sha256_file(cli_path)
    return OrderedDict([
        ("ace_impl_patched", True),
        ("ace_impl_default_after_patch", "AceImplChoice::Auto"),
        ("ace_impl_sha256", ace_sha),
        ("m8_aace_cli_patched", True),
        ("m8_aace_cli_sha256", cli_sha),
    ])


def _parse_cargo_test_summary(stdout: str) -> tuple[int, int]:
    passed = 0
    failed = 0
    for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed;", stdout):
        passed += int(m.group(1))
        failed += int(m.group(2))
    return passed, failed


def _cargo_env(target_dir: Path, tmp_dir: Path) -> dict[str, str]:
    env = dict(os.environ)
    env["CARGO_TARGET_DIR"] = str(target_dir)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    env["RUSTC_WRAPPER"] = ""
    env["TMPDIR"] = str(tmp_dir)
    env.pop("AUTO_ACE_IMPL", None)
    return env


def _clean_cli_env(tmp_dir: Path) -> dict[str, str]:
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": os.environ.get("HOME", str(Path.home())),
        "TMPDIR": str(tmp_dir),
        "CARGO_NET_OFFLINE": "true",
        "RUSTC_WRAPPER": "",
    }
    if "RUSTUP_HOME" in os.environ:
        env["RUSTUP_HOME"] = os.environ["RUSTUP_HOME"]
    if "CARGO_HOME" in os.environ:
        env["CARGO_HOME"] = os.environ["CARGO_HOME"]
    return env


def _run_cli_json(cli_bin: Path, args: list[str], cwd: Path, tmp_dir: Path) -> tuple[int, dict[str, Any], str]:
    proc = subprocess.run(
        [str(cli_bin), *args],
        cwd=str(cwd),
        env=_clean_cli_env(tmp_dir),
        capture_output=True,
        text=True,
    )
    raw = proc.stdout.strip()
    try:
        parsed = json.loads(raw) if raw else {}
    except ValueError:
        parsed = {"raw_stdout": raw, "raw_stderr": proc.stderr}
    return proc.returncode, parsed, proc.stderr


def _write_project(proj_dir: Path, files: dict[str, str]) -> None:
    if proj_dir.exists():
        shutil.rmtree(proj_dir)
    proj_dir.mkdir(parents=True, exist_ok=True)
    for rel, content in files.items():
        fpath = proj_dir / rel
        fpath.parent.mkdir(parents=True, exist_ok=True)
        fpath.write_text(content, encoding="utf-8")


def _audit_auto_man_cutover_plan(repo_root: Path) -> dict[str, Any]:
    """Read-only audit of SVC-13 CS-34..37 & auto-man Station E cutover checklist."""
    hooks_audit = b3.audit_product_hooks_and_auto_os(repo_root)
    autostack = cd_kit._autostack_root(repo_root)
    auto_man_dir = autostack / "auto-man"
    man_head = _git_output(auto_man_dir, ["rev-parse", "HEAD"]) if (auto_man_dir / ".git").exists() else None

    man_files_plan = []
    targets = [
        ("crates/auto/Cargo.toml", "Switch default feature/path from optional RACE `auto-lang-ace-host` to neutral `auto-host-runtime` + offline AACE SDK"),
        ("crates/auto/src/cli_spec.rs", "Expose `--ace-impl=auto|rust` with `auto` as Station E default and `rust` as controlled rollback flag"),
        ("crates/auto/src/main.rs", "Parse `AceImplChoice` once at CLI entry via `parse_ace_impl_with_env` and propagate explicit identity"),
        ("crates/auto/src/cmd_run.rs", "Route default `auto run` to AACE (`aac` + `aav`) with zero RACE invocation; keep `--ace-impl=rust` rollback only pre-retirement"),
        ("crates/auto/src/ace_candidate.rs", "Retire RACE candidate shim once Station E cutover lands and restore canonical `ACE`/`AC`/`AV`/`A2R` product naming"),
    ]
    for rel, action in targets:
        fp = auto_man_dir / rel
        exists = fp.is_file()
        lines = len(fp.read_text(encoding="utf-8", errors="replace").splitlines()) if exists else 0
        sha = sha256_file(fp)[0] if exists else None
        man_files_plan.append(OrderedDict([
            ("path", rel),
            ("present_readonly", exists),
            ("lines", lines),
            ("sha256", sha),
            ("station_e_action", action),
        ]))

    cs_hooks_summary = OrderedDict()
    for hid in ("CS-34", "CS-35", "CS-36", "CS-37", "CS-43"):
        h = (hooks_audit.get("hooks") or {}).get(hid) or {}
        cs_hooks_summary[hid] = OrderedDict([
            ("hook_id", hid),
            ("symbol", h.get("symbol")),
            ("status_in_m8", h.get("status_in_m8")),
            ("m85_e_cutover_disposition", h.get("m85_e_cutover_disposition")),
        ])

    return OrderedDict([
        ("readonly_audit", True),
        ("auto_man_commit", man_head),
        ("svc13_hooks", cs_hooks_summary),
        ("auto_man_cutover_files", man_files_plan),
    ])


def _copy_tree_no_symlinks(src: Path, dst: Path) -> None:
    if dst.exists() or dst.is_symlink():
        shutil.rmtree(dst)
    for base, dirs, files in os.walk(src, followlinks=False):
        bp = Path(base)
        rel_base = bp.relative_to(src)
        out_base = dst / rel_base
        out_base.mkdir(parents=True, exist_ok=True)
        for dname in sorted(dirs):
            if (bp / dname).is_symlink():
                raise ValueError(f"refusing to copy symlink dir: {bp / dname}")
        for fname in sorted(files):
            fp = bp / fname
            if fp.is_symlink():
                raise ValueError(f"refusing to copy symlink file: {fp}")
            shutil.copy2(fp, out_base / fname, follow_symlinks=False)


def run_station_e_rehearsal(out_dir: Path, repo_root: Path = REPO_ROOT) -> tuple[Path, dict[str, Any]]:
    """Execute the full 5-phase isolated-sandbox Station E rehearsal."""
    t0 = monotonic()
    repo_root = repo_root.resolve()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    autostack = cd_kit._autostack_root(repo_root)
    artifacts_root = Path(os.environ.get("AUTO_PLAN_ARTIFACTS", str(autostack / "plan-artifacts/plan-1524"))).resolve()
    tmp_root = Path(os.environ.get("TMPDIR", str(artifacts_root / "tmp"))).resolve()
    tmp_root.mkdir(parents=True, exist_ok=True)

    sdk_root = autostack / "plan-artifacts/plan-1510/sdk-v1"
    if not (sdk_root / "sdk-manifest.json").is_file():
        raise FileNotFoundError(f"offline M8 SDK missing: {sdk_root}")

    # ------------------------------------------------------------------
    # Phase 1: Pre-Rehearsal Master Safety Check
    # ------------------------------------------------------------------
    pre_race_default = _check_ace_impl_default_is_rust(repo_root)
    if not pre_race_default:
        raise RuntimeError("Phase 1 FAIL: real workspace ace_impl.rs default is not AceImplChoice::Rust")

    pre_hw = cd_kit.check_handwritten_syntax_on_disk(repo_root)
    if not pre_hw["all_unchanged"]:
        raise RuntimeError(f"Phase 1 FAIL: real workspace handwritten syntax files changed: {pre_hw}")

    p1515_path = autostack / "plan-artifacts/plan-1515/m8-c1/three-path-recovery.json"
    p1515_sha, _ = sha256_file(p1515_path)
    p1515_viols = m8iso.validate_three_path_recovery(json.loads(p1515_path.read_text(encoding="utf-8")))
    if p1515_viols:
        raise RuntimeError(f"Phase 1 FAIL: PLAN-1515 recovery invalid: {p1515_viols[:2]}")

    p1519_path = autostack / "plan-artifacts/plan-1519/m85-a3/station-a-freeze-manifest.json"
    p1519_sha, _ = sha256_file(p1519_path)
    p1519_viols = a3.validate_station_a_freeze(json.loads(p1519_path.read_text(encoding="utf-8")))
    if p1519_viols:
        raise RuntimeError(f"Phase 1 FAIL: PLAN-1519 Station A freeze invalid: {p1519_viols[:2]}")

    p1523_path = autostack / "plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json"
    p1523_sha, _ = sha256_file(p1523_path)
    p1523_viols = station_b.validate_station_b_receipt(json.loads(p1523_path.read_text(encoding="utf-8")))
    if p1523_viols:
        raise RuntimeError(f"Phase 1 FAIL: PLAN-1523 Station B KVM receipt invalid: {p1523_viols[:2]}")

    worktrees_before = _list_worktree_paths(repo_root)
    master_head = _git_output(repo_root, ["rev-parse", "HEAD"])
    v06_m8_tag = _git_output(repo_root, ["rev-parse", "--verify", "v0.6-M8^{commit}"])
    v06_m7_tag = _git_output(repo_root, ["rev-parse", "--verify", "v0.6-M7^{commit}"])

    phase1 = OrderedDict([
        ("passed", True),
        ("master_head", master_head),
        ("master_default_is_race", pre_race_default),
        ("master_handwritten_5_of_5_unchanged", pre_hw["all_unchanged"]),
        ("recovery_tags", OrderedDict([("v0.6-M8", v06_m8_tag), ("v0.6-M7", v06_m7_tag)])),
        ("plan_1515_recovery_sha256", p1515_sha),
        ("plan_1515_recovery_valid", True),
        ("plan_1519_station_a_sha256", p1519_sha),
        ("plan_1519_station_a_valid", True),
        ("plan_1523_station_b_sha256", p1523_sha),
        ("plan_1523_station_b_valid", True),
        ("worktrees_before_count", len(worktrees_before)),
    ])

    # ------------------------------------------------------------------
    # Phase 2–4: Isolated Throwaway Sandbox (ALWAYS cleaned up in finally!)
    # ------------------------------------------------------------------
    sandbox_dir = tmp_root / "sandbox-e-repo"
    sandbox_target = tmp_root / "sandbox-e-target"
    sandbox_work = tmp_root / "sandbox-e-work"

    phase2: dict[str, Any] = OrderedDict()
    phase3: dict[str, Any] = OrderedDict()
    phase4: dict[str, Any] = OrderedDict()

    try:
        for d in (sandbox_dir, sandbox_work):
            if d.exists() or d.is_symlink():
                shutil.rmtree(d)
        sandbox_work.mkdir(parents=True, exist_ok=True)
        sandbox_target.mkdir(parents=True, exist_ok=True)

        # Phase 2: Create clean local non-hardlinked clone
        t_clone = monotonic()
        subprocess.run(
            ["git", "clone", "--local", "--no-hardlinks", str(repo_root), str(sandbox_dir)],
            capture_output=True,
            text=True,
            check=True,
        )
        sandbox_head = _git_output(sandbox_dir, ["rev-parse", "HEAD"])
        phase2 = OrderedDict([
            ("passed", True),
            ("clone_mode", "git-clone-local-no-hardlinks"),
            ("sandbox_path", str(sandbox_dir)),
            ("sandbox_target_dir", str(sandbox_target)),
            ("sandbox_initial_head", sandbox_head),
            ("matches_workspace_head", sandbox_head == master_head),
            ("elapsed_s", round(monotonic() - t_clone, 3)),
        ])

        # Phase 3: Switch default RACE -> AACE in sandbox ONLY & verify rollback
        t_p3 = monotonic()
        patch_info = patch_sandbox_default_race_to_aace(sandbox_dir)
        cenv = _cargo_env(sandbox_target, sandbox_work)

        # Run auto-host-runtime unit tests (ace_impl + aace_cli)
        t_ace_impl = subprocess.run(
            ["cargo", "test", "--offline", "--locked", "-p", "auto-host-runtime", "--lib", "ace_impl"],
            cwd=str(sandbox_dir),
            env=cenv,
            capture_output=True,
            text=True,
        )
        if t_ace_impl.returncode != 0:
            raise RuntimeError(f"Phase 3 ace_impl tests failed:\n{t_ace_impl.stdout}\n{t_ace_impl.stderr}")
        ace_impl_passed, ace_impl_failed = _parse_cargo_test_summary(t_ace_impl.stdout)

        t_aace_cli = subprocess.run(
            ["cargo", "test", "--offline", "--locked", "-p", "auto-host-runtime", "--lib", "aace_cli"],
            cwd=str(sandbox_dir),
            env=cenv,
            capture_output=True,
            text=True,
        )
        if t_aace_cli.returncode != 0:
            raise RuntimeError(f"Phase 3 aace_cli tests failed:\n{t_aace_cli.stdout}\n{t_aace_cli.stderr}")
        aace_cli_passed, aace_cli_failed = _parse_cargo_test_summary(t_aace_cli.stdout)

        # Build m8-aace-cli from switched sandbox
        b_cli = subprocess.run(
            ["cargo", "build", "--offline", "--locked", "-p", "auto-lang-ace-host", "--example", "m8-aace-cli"],
            cwd=str(sandbox_dir),
            env=cenv,
            capture_output=True,
            text=True,
        )
        if b_cli.returncode != 0:
            raise RuntimeError(f"Phase 3 m8-aace-cli build failed:\n{b_cli.stdout}\n{b_cli.stderr}")
        cli_bin = sandbox_target / "debug/examples/m8-aace-cli"
        if not cli_bin.is_file():
            raise FileNotFoundError(f"built sandbox m8-aace-cli missing at {cli_bin}")

        # Prepare 2-module test project (answer() == 42)
        sample_proj = sandbox_work / "sample42"
        _write_project(sample_proj, {
            "util.at": "pub fn answer() int {\n    return 42\n}\n",
            "main.at": "use app.util.answer\n\nfn main() int {\n    return answer()\n}\n",
        })
        p3_cache = sandbox_work / "p3-cache"
        p3_elf = sandbox_work / "p3-out/sample42.elf"
        p3_rust_dir = sandbox_work / "p3-out/rust-proj"
        p3_fe_dir = sandbox_work / "p3-out/gen-fe"

        def _assert_default_aace(cmd_name: str, rc: int, rec: dict[str, Any]) -> None:
            if rc != 0 or rec.get("ok") is not True:
                raise RuntimeError(f"Phase 3 default-AACE `{cmd_name}` failed rc={rc}: {rec}")
            if rec.get("ace_impl") != "auto" or rec.get("origin") != "default_omitted":
                raise RuntimeError(f"Phase 3 `{cmd_name}` did not default to AACE: {rec}")
            if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
                raise RuntimeError(f"Phase 3 `{cmd_name}` invoked RACE/project.rs: {rec}")

        rc_chk, rec_chk, _ = _run_cli_json(
            cli_bin,
            ["check", "--sdk-root", str(sdk_root), "--cache-dir", str(p3_cache), "--project", str(sample_proj)],
            sandbox_work,
            sandbox_work,
        )
        _assert_default_aace("check", rc_chk, rec_chk)

        rc_run, rec_run, _ = _run_cli_json(
            cli_bin,
            ["run", "--sdk-root", str(sdk_root), "--cache-dir", str(p3_cache), "--project", str(sample_proj)],
            sandbox_work,
            sandbox_work,
        )
        _assert_default_aace("run", rc_run, rec_run)
        if rec_run.get("aav_result") != "i32:42" or rec_run.get("aav_live_allocs") != 0:
            raise RuntimeError(f"Phase 3 default-AACE `run` bad result: {rec_run}")

        rc_bld, rec_bld, _ = _run_cli_json(
            cli_bin,
            [
                "build",
                "--sdk-root", str(sdk_root),
                "--cache-dir", str(p3_cache),
                "--project", str(sample_proj),
                "--out", str(p3_elf),
                "--verify-run",
            ],
            sandbox_work,
            sandbox_work,
        )
        _assert_default_aace("build", rc_bld, rec_bld)
        if rec_bld.get("elf_static_aarch64") is not True or rec_bld.get("verify_run_exit_code") != 42:
            raise RuntimeError(f"Phase 3 default-AACE `build` bad ELF/exit: {rec_bld}")

        rc_er, rec_er, _ = _run_cli_json(
            cli_bin,
            [
                "emit-rust",
                "--sdk-root", str(sdk_root),
                "--cache-dir", str(p3_cache),
                "--project", str(sample_proj),
                "--out-dir", str(p3_rust_dir),
                "--cargo-build-and-run",
            ],
            sandbox_work,
            sandbox_work,
        )
        _assert_default_aace("emit-rust", rc_er, rec_er)
        if rec_er.get("cargo_build_ok") is not True or rec_er.get("run_stdout") != "value:42":
            raise RuntimeError(f"Phase 3 default-AACE `emit-rust` bad output: {rec_er}")

        rc_gf, rec_gf, _ = _run_cli_json(
            cli_bin,
            [
                "gen-frontend",
                "--sdk-root", str(sdk_root),
                "--cache-dir", str(p3_cache),
                "--profile", "aac",
                "--out-dir", str(p3_fe_dir),
            ],
            sandbox_work,
            sandbox_work,
        )
        _assert_default_aace("gen-frontend", rc_gf, rec_gf)
        if len(rec_gf.get("modules") or {}) != 5:
            raise RuntimeError(f"Phase 3 default-AACE `gen-frontend` bad modules: {rec_gf}")

        # Explicit rollback to RACE (`--ace-impl=rust check`)
        rc_rb, rec_rb, _ = _run_cli_json(
            cli_bin,
            ["--ace-impl=rust", "check", "--project", str(sample_proj)],
            sandbox_work,
            sandbox_work,
        )
        if (
            rc_rb != 0
            or rec_rb.get("ok") is not True
            or rec_rb.get("ace_impl") != "rust"
            or rec_rb.get("origin") != "cli_flag"
            or rec_rb.get("sdk_probed") is not False
            or rec_rb.get("aace_invocations") != 0
            or rec_rb.get("race_invocations") != 1
        ):
            raise RuntimeError(f"Phase 3 explicit rollback `--ace-impl=rust` failed: rc={rc_rb} {rec_rb}")

        cutover_plan = _audit_auto_man_cutover_plan(repo_root)

        phase3 = OrderedDict([
            ("passed", True),
            ("sandbox_patch", patch_info),
            ("unit_tests", OrderedDict([
                ("ace_impl_passed", ace_impl_passed),
                ("ace_impl_failed", ace_impl_failed),
                ("aace_cli_passed", aace_cli_passed),
                ("aace_cli_failed", aace_cli_failed),
            ])),
            ("default_omitted_aace_5_commands", OrderedDict([
                ("check", OrderedDict([
                    ("ok", rec_chk["ok"]),
                    ("ace_impl", rec_chk["ace_impl"]),
                    ("origin", rec_chk["origin"]),
                    ("verdict", rec_chk["verdict"]),
                    ("race_invocations", rec_chk["race_invocations"]),
                    ("project_rs_invocations", rec_chk["project_rs_invocations"]),
                    ("aace_invocations", rec_chk["aace_invocations"]),
                ])),
                ("run", OrderedDict([
                    ("ok", rec_run["ok"]),
                    ("ace_impl", rec_run["ace_impl"]),
                    ("origin", rec_run["origin"]),
                    ("aav_result", rec_run["aav_result"]),
                    ("aav_live_allocs", rec_run["aav_live_allocs"]),
                    ("race_invocations", rec_run["race_invocations"]),
                    ("project_rs_invocations", rec_run["project_rs_invocations"]),
                ])),
                ("build", OrderedDict([
                    ("ok", rec_bld["ok"]),
                    ("ace_impl", rec_bld["ace_impl"]),
                    ("origin", rec_bld["origin"]),
                    ("elf_static_aarch64", rec_bld["elf_static_aarch64"]),
                    ("elf_bytes", rec_bld["elf_bytes"]),
                    ("verify_run_exit_code", rec_bld["verify_run_exit_code"]),
                    ("race_invocations", rec_bld["race_invocations"]),
                    ("project_rs_invocations", rec_bld["project_rs_invocations"]),
                ])),
                ("emit_rust", OrderedDict([
                    ("ok", rec_er["ok"]),
                    ("ace_impl", rec_er["ace_impl"]),
                    ("origin", rec_er["origin"]),
                    ("cargo_build_ok", rec_er["cargo_build_ok"]),
                    ("run_exit_code", rec_er["run_exit_code"]),
                    ("run_stdout", rec_er["run_stdout"]),
                    ("race_invocations", rec_er["race_invocations"]),
                    ("project_rs_invocations", rec_er["project_rs_invocations"]),
                ])),
                ("gen_frontend", OrderedDict([
                    ("ok", rec_gf["ok"]),
                    ("ace_impl", rec_gf["ace_impl"]),
                    ("origin", rec_gf["origin"]),
                    ("modules_count", len(rec_gf["modules"])),
                    ("combined_sha256", rec_gf["combined_sha256"]),
                    ("race_invocations", rec_gf["race_invocations"]),
                    ("project_rs_invocations", rec_gf["project_rs_invocations"]),
                ])),
            ])),
            ("explicit_rollback_to_race", OrderedDict([
                ("ok", rec_rb["ok"]),
                ("ace_impl", rec_rb["ace_impl"]),
                ("origin", rec_rb["origin"]),
                ("sdk_probed", rec_rb["sdk_probed"]),
                ("race_invocations", rec_rb["race_invocations"]),
                ("aace_invocations", rec_rb["aace_invocations"]),
            ])),
            ("svc13_and_auto_man_cutover_plan", cutover_plan),
            ("elapsed_s", round(monotonic() - t_p3, 3)),
        ])

        # --------------------------------------------------------------
        # Phase 4: Physically Delete 5 Handwritten Syntax Files in Sandbox
        #          & Clean Re-Verification (6 Apps + Fail-Closed Negatives)
        # --------------------------------------------------------------
        t_p4 = monotonic()
        deleted_files: list[str] = []
        for rel in HANDWRITTEN_SYNTAX_PATHS:
            target = sandbox_dir / rel
            if not target.is_file():
                raise FileNotFoundError(f"expected handwritten syntax file missing in sandbox: {target}")
            target.unlink()
            deleted_files.append(rel)

        remaining_in_sandbox = [rel for rel in HANDWRITTEN_SYNTAX_PATHS if (sandbox_dir / rel).exists()]
        if remaining_in_sandbox:
            raise RuntimeError(f"Phase 4 FAIL: handwritten files still remain in sandbox: {remaining_in_sandbox}")

        # Run aace-module-dependencies.py --check --check-m8-isolation inside sandbox AFTER deletion
        dep_proc = subprocess.run(
            [sys.executable, "-B", "scripts/aace-module-dependencies.py", "--check", "--check-m8-isolation"],
            cwd=str(sandbox_dir),
            env=cenv,
            capture_output=True,
            text=True,
        )
        if dep_proc.returncode != 0:
            raise RuntimeError(
                f"Phase 4 aace-module-dependencies failed after deletion:\n{dep_proc.stdout}\n{dep_proc.stderr}"
            )

        # Re-verify unit tests & rebuild CLI after physical deletion
        t_post_del = subprocess.run(
            ["cargo", "test", "--offline", "--locked", "-p", "auto-host-runtime", "--lib", "ace_impl"],
            cwd=str(sandbox_dir),
            env=cenv,
            capture_output=True,
            text=True,
        )
        if t_post_del.returncode != 0:
            raise RuntimeError(f"Phase 4 post-deletion ace_impl tests failed:\n{t_post_del.stdout}\n{t_post_del.stderr}")
        post_del_passed, post_del_failed = _parse_cargo_test_summary(t_post_del.stdout)

        # Run ALL 6 Spark first-wave apps with omitted `--ace-impl` (default AACE)
        p4_cache = sandbox_work / "p4-cache"
        apps_results: dict[str, Any] = OrderedDict()
        for app_id in REQUIRED_APPS:
            spec = b2.SPARK_APP_SPECS[app_id]
            expected_val = int(spec["expected_result"])
            app_dir = sandbox_work / f"app-{app_id}"
            _write_project(app_dir, spec["files"])
            app_elf = sandbox_work / f"p4-elf/{app_id}.aac.elf"

            rc_r, rec_r, _ = _run_cli_json(
                cli_bin,
                ["run", "--sdk-root", str(sdk_root), "--cache-dir", str(p4_cache), "--project", str(app_dir)],
                sandbox_work,
                sandbox_work,
            )
            _assert_default_aace(f"{app_id}:run", rc_r, rec_r)
            if rec_r.get("aav_result") != f"i32:{expected_val}" or rec_r.get("aav_live_allocs") != 0:
                raise RuntimeError(f"Phase 4 app `{app_id}` AAV mismatch: {rec_r}")

            rc_b, rec_b, _ = _run_cli_json(
                cli_bin,
                [
                    "build",
                    "--sdk-root", str(sdk_root),
                    "--cache-dir", str(p4_cache),
                    "--project", str(app_dir),
                    "--out", str(app_elf),
                    "--verify-run",
                ],
                sandbox_work,
                sandbox_work,
            )
            _assert_default_aace(f"{app_id}:build", rc_b, rec_b)
            if rec_b.get("elf_static_aarch64") is not True or rec_b.get("verify_run_exit_code") != expected_val:
                raise RuntimeError(f"Phase 4 app `{app_id}` AAC ELF mismatch: {rec_b}")

            apps_results[app_id] = OrderedDict([
                ("expected", expected_val),
                ("run_origin", rec_r["origin"]),
                ("run_ace_impl", rec_r["ace_impl"]),
                ("aav_result", rec_r["aav_result"]),
                ("aav_steps", rec_r.get("aav_steps")),
                ("aav_live_allocs", rec_r["aav_live_allocs"]),
                ("build_origin", rec_b["origin"]),
                ("build_ace_impl", rec_b["ace_impl"]),
                ("elf_static_aarch64", rec_b["elf_static_aarch64"]),
                ("elf_bytes", rec_b["elf_bytes"]),
                ("elf_sha256", rec_b["elf_sha256"]),
                ("verify_run_exit_code", rec_b["verify_run_exit_code"]),
                ("race_invocations", rec_r["race_invocations"] + rec_b["race_invocations"]),
                ("project_rs_invocations", rec_r["project_rs_invocations"] + rec_b["project_rs_invocations"]),
                ("passed", True),
            ])

        # Fail-closed negative controls after physical deletion (omitted --ace-impl!)
        missing_sdk_path = sandbox_work / "nonexistent-sdk-root-m85e"
        rc_miss, rec_miss, _ = _run_cli_json(
            cli_bin,
            ["check", "--sdk-root", str(missing_sdk_path), "--project", str(sample_proj)],
            sandbox_work,
            sandbox_work,
        )
        miss_code = (rec_miss.get("error") or {}).get("code")
        if (
            rc_miss == 0
            or rec_miss.get("ok") is not False
            or rec_miss.get("ace_impl") != "auto"
            or rec_miss.get("origin") != "default_omitted"
            or rec_miss.get("race_invocations") != 0
            or rec_miss.get("project_rs_invocations") != 0
            or rec_miss.get("aace_invocations") != 0
        ):
            raise RuntimeError(f"Phase 4 missing-SDK negative control failed closed check: rc={rc_miss} {rec_miss}")

        tampered_sdk = sandbox_work / "tampered-sdk-v1"
        _copy_tree_no_symlinks(sdk_root, tampered_sdk)
        aav_bin = tampered_sdk / "bin/aav"
        raw_aav = bytearray(aav_bin.read_bytes())
        raw_aav[-1] ^= 0xFF
        aav_bin.write_bytes(bytes(raw_aav))

        rc_tamp, rec_tamp, _ = _run_cli_json(
            cli_bin,
            ["run", "--sdk-root", str(tampered_sdk), "--cache-dir", str(p4_cache), "--project", str(sample_proj)],
            sandbox_work,
            sandbox_work,
        )
        tamp_code = (rec_tamp.get("error") or {}).get("code")
        if (
            rc_tamp == 0
            or rec_tamp.get("ok") is not False
            or tamp_code != "aace.sdk/digest-mismatch"
            or rec_tamp.get("ace_impl") != "auto"
            or rec_tamp.get("origin") != "default_omitted"
            or rec_tamp.get("race_invocations") != 0
            or rec_tamp.get("project_rs_invocations") != 0
            or rec_tamp.get("aace_invocations") != 0
        ):
            raise RuntimeError(f"Phase 4 tampered-SDK negative control failed: rc={rc_tamp} {rec_tamp}")

        phase4 = OrderedDict([
            ("passed", True),
            ("deleted_handwritten_files", deleted_files),
            ("sandbox_handwritten_deleted_count", len(deleted_files)),
            ("sandbox_handwritten_remaining", len(remaining_in_sandbox)),
            ("aace_module_dependencies_check_passed", True),
            ("post_deletion_ace_impl_tests", OrderedDict([
                ("passed", post_del_passed),
                ("failed", post_del_failed),
            ])),
            ("six_apps_default_aace", apps_results),
            ("negative_controls", OrderedDict([
                ("missing_sdk_root", OrderedDict([
                    ("returncode", rc_miss),
                    ("ok", rec_miss["ok"]),
                    ("ace_impl", rec_miss["ace_impl"]),
                    ("origin", rec_miss["origin"]),
                    ("error_code", miss_code),
                    ("race_invocations", rec_miss["race_invocations"]),
                    ("project_rs_invocations", rec_miss["project_rs_invocations"]),
                    ("aace_invocations", rec_miss["aace_invocations"]),
                    ("silent_fallback", rec_miss["race_invocations"] != 0),
                    ("passed", True),
                ])),
                ("tampered_sdk_1byte_aav", OrderedDict([
                    ("returncode", rc_tamp),
                    ("ok", rec_tamp["ok"]),
                    ("ace_impl", rec_tamp["ace_impl"]),
                    ("origin", rec_tamp["origin"]),
                    ("error_code", tamp_code),
                    ("race_invocations", rec_tamp["race_invocations"]),
                    ("project_rs_invocations", rec_tamp["project_rs_invocations"]),
                    ("aace_invocations", rec_tamp["aace_invocations"]),
                    ("silent_fallback", rec_tamp["race_invocations"] != 0),
                    ("passed", True),
                ])),
            ])),
            ("elapsed_s", round(monotonic() - t_p4, 3)),
        ])
    finally:
        # ALWAYS clean up the throwaway sandbox and scratch working dirs!
        for d in (sandbox_dir, sandbox_work):
            if d.exists() or d.is_symlink():
                shutil.rmtree(d, ignore_errors=False)

    # ------------------------------------------------------------------
    # Phase 5: Sandbox Teardown & Post-Rehearsal Master Integrity Proof
    # ------------------------------------------------------------------
    sandbox_cleaned_up = (not sandbox_dir.exists()) and (not sandbox_work.exists())
    worktrees_after = _list_worktree_paths(repo_root)
    added_worktrees = sorted(set(worktrees_after) - set(worktrees_before))
    leftover_worktrees = len(added_worktrees)

    post_race_default = _check_ace_impl_default_is_rust(repo_root)
    post_hw = cd_kit.check_handwritten_syntax_on_disk(repo_root)
    protected_diff = _git_output(repo_root, ["diff", "--name-only", "--", "aac/syntax/", "crates/auto-host-runtime/"])
    symlinks = count_symlinks(out_dir)

    phase5 = OrderedDict([
        ("passed", bool(
            sandbox_cleaned_up
            and leftover_worktrees == 0
            and post_race_default
            and post_hw["all_unchanged"]
            and protected_diff == ""
            and len(symlinks) == 0
        )),
        ("sandbox_cleaned_up", sandbox_cleaned_up),
        ("leftover_worktrees", leftover_worktrees),
        ("added_worktrees", added_worktrees),
        ("master_still_race_default", post_race_default),
        ("master_handwritten_intact", post_hw["all_unchanged"]),
        ("master_handwritten_files_count", post_hw["files_count"]),
        ("protected_paths_git_diff_empty", protected_diff == ""),
        ("symlinks_found", len(symlinks)),
    ])

    receipt: dict[str, Any] = OrderedDict([
        ("schema", STATION_E_REHEARSAL_SCHEMA),
        ("generated_at_utc", datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine().lower()),
            ("target_triple", gate.TARGET_TRIPLE),
        ])),
        ("rehearsal_only", True),
        ("master_cutover_gate", cd_kit.MASTER_CUTOVER_GATE),
        ("default_product_impl_on_master", "RACE"),
        ("sandbox_cleaned_up", sandbox_cleaned_up),
        ("leftover_worktrees", leftover_worktrees),
        ("master_still_race_default", post_race_default),
        ("master_handwritten_intact", post_hw["all_unchanged"]),
        ("symlinks_found", len(symlinks)),
        ("phase1_pre_rehearsal_safety", phase1),
        ("phase2_sandbox_creation", phase2),
        ("phase3_sandbox_cutover_and_rollback", phase3),
        ("phase4_sandbox_physical_retirement", phase4),
        ("phase5_teardown_and_master_integrity", phase5),
        ("total_wall_seconds", round(monotonic() - t0, 3)),
        ("passed", bool(
            phase1["passed"]
            and phase2["passed"]
            and phase3["passed"]
            and phase4["passed"]
            and phase5["passed"]
        )),
    ])

    viols = validate_rehearsal_receipt(receipt)
    if viols:
        raise RuntimeError(f"generated Station E rehearsal receipt failed self-validation: {viols}")

    out_path = out_dir / RECEIPT_FILENAME
    out_path.write_text(json.dumps(receipt, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return out_path, receipt


def validate_rehearsal_receipt(data: Any) -> list[dict[str, str]]:
    """Fail-closed validation of `m85.station-e-rehearsal/1`."""
    viols: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_viol(ERR_BAD_SCHEMA, "$", "Station E rehearsal receipt must be a JSON object")]

    if data.get("schema") != STATION_E_REHEARSAL_SCHEMA:
        viols.append(_viol(
            ERR_BAD_SCHEMA,
            "$.schema",
            f"expected `{STATION_E_REHEARSAL_SCHEMA}`, got {data.get('schema')!r}",
        ))

    if data.get("rehearsal_only") is not True:
        viols.append(_viol(ERR_MASTER_MUTATED, "$.rehearsal_only", "rehearsal_only must be true"))
    if data.get("default_product_impl_on_master") != "RACE":
        viols.append(_viol(ERR_MASTER_MUTATED, "$.default_product_impl_on_master", "must remain RACE"))
    if data.get("master_still_race_default") is not True:
        viols.append(_viol(ERR_MASTER_MUTATED, "$.master_still_race_default", "master default must remain RACE"))
    if data.get("master_handwritten_intact") is not True:
        viols.append(_viol(ERR_MASTER_MUTATED, "$.master_handwritten_intact", "master 5 handwritten syntax files must remain intact"))
    if data.get("sandbox_cleaned_up") is not True:
        viols.append(_viol(ERR_SANDBOX_NOT_CLEANED, "$.sandbox_cleaned_up", "sandbox_cleaned_up must be true"))
    if data.get("leftover_worktrees") != 0:
        viols.append(_viol(ERR_LEFTOVER_WORKTREE, "$.leftover_worktrees", f"expected 0, got {data.get('leftover_worktrees')!r}"))
    if data.get("symlinks_found") != 0:
        viols.append(_viol(ERR_SYMLINK_FOUND, "$.symlinks_found", f"expected 0, got {data.get('symlinks_found')!r}"))

    # Phase 1
    p1 = data.get("phase1_pre_rehearsal_safety")
    if not isinstance(p1, dict) or p1.get("passed") is not True:
        viols.append(_viol(ERR_PRECHECK_FAILED, "$.phase1_pre_rehearsal_safety", "phase 1 precheck must pass"))
    else:
        for flag in ("master_default_is_race", "master_handwritten_5_of_5_unchanged", "plan_1515_recovery_valid", "plan_1519_station_a_valid", "plan_1523_station_b_valid"):
            if p1.get(flag) is not True:
                viols.append(_viol(ERR_PRECHECK_FAILED, f"$.phase1_pre_rehearsal_safety.{flag}", f"{flag} must be true"))

    # Phase 3
    p3 = data.get("phase3_sandbox_cutover_and_rollback")
    if not isinstance(p3, dict) or p3.get("passed") is not True:
        viols.append(_viol(ERR_DEFAULT_NOT_SWITCHED, "$.phase3_sandbox_cutover_and_rollback", "phase 3 must pass"))
    else:
        sp = p3.get("sandbox_patch") or {}
        if sp.get("ace_impl_default_after_patch") != "AceImplChoice::Auto":
            viols.append(_viol(ERR_DEFAULT_NOT_SWITCHED, "$.phase3.sandbox_patch.ace_impl_default_after_patch", "sandbox default must be AceImplChoice::Auto"))
        ut = p3.get("unit_tests") or {}
        if (ut.get("ace_impl_passed", 0) or 0) <= 0 or ut.get("ace_impl_failed") != 0:
            viols.append(_viol(ERR_DEFAULT_NOT_SWITCHED, "$.phase3.unit_tests.ace_impl", "ace_impl unit tests must pass"))
        if (ut.get("aace_cli_passed", 0) or 0) <= 0 or ut.get("aace_cli_failed") != 0:
            viols.append(_viol(ERR_DEFAULT_NOT_SWITCHED, "$.phase3.unit_tests.aace_cli", "aace_cli unit tests must pass"))
        cmds = p3.get("default_omitted_aace_5_commands") or {}
        for cname in ("check", "run", "build", "emit_rust", "gen_frontend"):
            c = cmds.get(cname)
            if not isinstance(c, dict) or c.get("ok") is not True or c.get("ace_impl") != "auto" or c.get("origin") != "default_omitted":
                viols.append(_viol(ERR_DEFAULT_NOT_SWITCHED, f"$.phase3.default_omitted_aace_5_commands.{cname}", f"{cname} must execute default-omitted AACE"))
            elif c.get("race_invocations") != 0 or c.get("project_rs_invocations") != 0:
                viols.append(_viol(ERR_SILENT_FALLBACK, f"$.phase3.default_omitted_aace_5_commands.{cname}", "race/project_rs invocations must be 0"))
        rb = p3.get("explicit_rollback_to_race") or {}
        if rb.get("ok") is not True or rb.get("ace_impl") != "rust" or rb.get("origin") != "cli_flag" or rb.get("sdk_probed") is not False or rb.get("aace_invocations") != 0:
            viols.append(_viol(ERR_ROLLBACK_FAILED, "$.phase3.explicit_rollback_to_race", "explicit --ace-impl=rust rollback must pass cleanly"))

    # Phase 4
    p4 = data.get("phase4_sandbox_physical_retirement")
    if not isinstance(p4, dict) or p4.get("passed") is not True:
        viols.append(_viol(ERR_HANDWRITTEN_NOT_DELETED, "$.phase4_sandbox_physical_retirement", "phase 4 must pass"))
    else:
        if p4.get("sandbox_handwritten_deleted_count") != 5 or p4.get("sandbox_handwritten_remaining") != 0:
            viols.append(_viol(
                ERR_HANDWRITTEN_NOT_DELETED,
                "$.phase4.sandbox_handwritten_deleted_count",
                "all 5 handwritten syntax files must be physically deleted in sandbox (remaining == 0)",
            ))
        if p4.get("aace_module_dependencies_check_passed") is not True:
            viols.append(_viol(ERR_ISOLATION_FAILED, "$.phase4.aace_module_dependencies_check_passed", "must pass after deletion"))

        apps = p4.get("six_apps_default_aace") or {}
        for app_id, expected_val in EXPECTED_APP_VALUES.items():
            ar = apps.get(app_id)
            if not isinstance(ar, dict) or ar.get("passed") is not True:
                viols.append(_viol(ERR_APP_VERIFY_FAILED, f"$.phase4.six_apps_default_aace.{app_id}", f"app `{app_id}` failed"))
                continue
            if (
                ar.get("run_origin") != "default_omitted"
                or ar.get("run_ace_impl") != "auto"
                or ar.get("aav_result") != f"i32:{expected_val}"
                or ar.get("aav_live_allocs") != 0
                or ar.get("build_origin") != "default_omitted"
                or ar.get("build_ace_impl") != "auto"
                or ar.get("elf_static_aarch64") is not True
                or ar.get("verify_run_exit_code") != expected_val
                or ar.get("race_invocations") != 0
                or ar.get("project_rs_invocations") != 0
            ):
                viols.append(_viol(ERR_APP_VERIFY_FAILED, f"$.phase4.six_apps_default_aace.{app_id}", f"app `{app_id}` invariant violation"))

        negs = p4.get("negative_controls") or {}
        miss = negs.get("missing_sdk_root") or {}
        if (
            miss.get("passed") is not True
            or miss.get("ok") is not False
            or miss.get("origin") != "default_omitted"
            or miss.get("race_invocations") != 0
            or miss.get("silent_fallback") is not False
        ):
            viols.append(_viol(ERR_SILENT_FALLBACK, "$.phase4.negative_controls.missing_sdk_root", "missing SDK must fail closed without RACE fallback"))
        tamp = negs.get("tampered_sdk_1byte_aav") or {}
        if (
            tamp.get("passed") is not True
            or tamp.get("ok") is not False
            or tamp.get("error_code") != "aace.sdk/digest-mismatch"
            or tamp.get("origin") != "default_omitted"
            or tamp.get("race_invocations") != 0
            or tamp.get("silent_fallback") is not False
        ):
            viols.append(_viol(ERR_SILENT_FALLBACK, "$.phase4.negative_controls.tampered_sdk_1byte_aav", "tampered SDK must fail closed with aace.sdk/digest-mismatch and 0 RACE fallback"))

    # Phase 5
    p5 = data.get("phase5_teardown_and_master_integrity")
    if not isinstance(p5, dict) or p5.get("passed") is not True:
        viols.append(_viol(ERR_MASTER_MUTATED, "$.phase5_teardown_and_master_integrity", "phase 5 integrity proof must pass"))
    else:
        if p5.get("sandbox_cleaned_up") is not True:
            viols.append(_viol(ERR_SANDBOX_NOT_CLEANED, "$.phase5.sandbox_cleaned_up", "sandbox must be cleaned up"))
        if p5.get("leftover_worktrees") != 0:
            viols.append(_viol(ERR_LEFTOVER_WORKTREE, "$.phase5.leftover_worktrees", "leftover_worktrees must be 0"))
        if p5.get("master_still_race_default") is not True or p5.get("master_handwritten_intact") is not True or p5.get("protected_paths_git_diff_empty") is not True:
            viols.append(_viol(ERR_MASTER_MUTATED, "$.phase5", "master integrity proof failed"))

    if data.get("passed") is not True:
        viols.append(_viol(ERR_NOT_PASSED, "$.passed", "rehearsal receipt `passed` must be true"))

    return viols


def verify_guide_doc(
    doc_path: Path,
    handoff_path: Path | None = None,
    rehearsal_path: Path | None = None,
) -> list[dict[str, str]]:
    """Verify docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md against tokens & live receipts."""
    viols: list[dict[str, str]] = []
    if not doc_path.is_file():
        return [_viol(ERR_DOC_MISSING_TOKEN, str(doc_path), "guide document does not exist")]
    text = doc_path.read_text(encoding="utf-8")

    for tok in REQUIRED_DOC_TOKENS:
        if tok not in text:
            viols.append(_viol(ERR_DOC_MISSING_TOKEN, str(doc_path), f"missing required token `{tok}`"))

    autostack = cd_kit._autostack_root(REPO_ROOT)
    h_path = handoff_path or (autostack / "plan-artifacts/plan-1524/m85-cd/windows-cd-handoff-manifest.json")
    r_path = rehearsal_path or (autostack / "plan-artifacts/plan-1524/m85-e/station-e-rehearsal-receipt.json")

    if h_path.is_file():
        h_sha, _ = sha256_file(h_path)
        if h_sha[:12] not in text:
            viols.append(_viol(ERR_DOC_MISSING_TOKEN, str(doc_path), f"missing handoff manifest SHA-256 prefix `{h_sha[:12]}`"))
    if r_path.is_file():
        r_sha, _ = sha256_file(r_path)
        if r_sha[:12] not in text:
            viols.append(_viol(ERR_DOC_MISSING_TOKEN, str(doc_path), f"missing Station E rehearsal receipt SHA-256 prefix `{r_sha[:12]}`"))

    return viols


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1524 (M8.5-E): Station E isolated-sandbox cutover & physical retirement rehearsal",
    )
    parser.add_argument("--run", action="store_true", help="Execute live isolated-sandbox Station E rehearsal")
    parser.add_argument("--out", type=Path, help="Output directory for --run")
    parser.add_argument("--validate", type=Path, metavar="FILE", help="Validate m85.station-e-rehearsal/1 receipt")
    parser.add_argument("--verify-doc", type=Path, metavar="FILE", help="Verify guide document against contract & live receipts")
    parser.add_argument("--handoff", type=Path, default=None, help="Optional handoff manifest path for --verify-doc")
    parser.add_argument("--receipt", type=Path, default=None, help="Optional Station E receipt path for --verify-doc")
    args = parser.parse_args(argv)

    if args.run:
        if args.out is None:
            print("ERROR: --run requires --out <dir>", file=sys.stderr)
            return 2
        out_path, receipt = run_station_e_rehearsal(args.out, REPO_ROOT)
        digest, nbytes = sha256_file(out_path)
        print(
            f"m85_e_cutover_rehearsal --run: PASS ({out_path}, {nbytes} B, sha256={digest}, "
            f"sandbox_cleaned_up={receipt['sandbox_cleaned_up']}, "
            f"leftover_worktrees={receipt['leftover_worktrees']}, "
            f"master_still_race_default={receipt['master_still_race_default']}, "
            f"master_handwritten_intact={receipt['master_handwritten_intact']}, "
            f"wall={receipt['total_wall_seconds']}s)"
        )
        return 0

    if args.validate is not None:
        data = json.loads(args.validate.read_text(encoding="utf-8"))
        viols = validate_rehearsal_receipt(data)
        if not viols:
            print(f"m85_e_cutover_rehearsal --validate: PASS ({args.validate}, 0 violations)")
            return 0
        print(f"m85_e_cutover_rehearsal --validate: FAIL ({len(viols)} violations)", file=sys.stderr)
        for v in viols:
            print(f"  - [{v['code']}] {v['where']}: {v['detail']}", file=sys.stderr)
        return 1

    if args.verify_doc is not None:
        viols = verify_guide_doc(args.verify_doc, handoff_path=args.handoff, rehearsal_path=args.receipt)
        if not viols:
            print(f"m85_e_cutover_rehearsal --verify-doc: PASS ({args.verify_doc}, 0 violations)")
            return 0
        print(f"m85_e_cutover_rehearsal --verify-doc: FAIL ({len(viols)} violations)", file=sys.stderr)
        for v in viols:
            print(f"  - [{v['code']}] {v['where']}: {v['detail']}", file=sys.stderr)
        return 1

    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
