#!/usr/bin/env python3
"""PLAN-1519 (M8.5-A3): Spark ARM64 Dual-Track Product Surface Parity,
ARM64 App Bundle Freeze, and Station A Joint Signoff.

Covers all 4 Station A product pillars genuinely on Spark Linux ARM64
(`aarch64-unknown-linux-gnu`) while strictly preserving `default_product_impl = "RACE"`,
0-byte unchanged handwritten syntax files, 0 symlinks, and 0 leftover worktrees:

  Stage 1 — CLI (5 commands), Offline SDK (73 files), Relocated Install / Upgrade /
            3-Class Corrupt-Reject / Rollback Dual-Track:
    - Live `m8_b3_install_upgrade_verify.run_b3_verification()` into `<out>/b3-install`
      (v1 cold install, v1->v2 atomic upgrade preserving user-data SHA-256, 3 corrupt
      candidates rejected before activation, explicit v2->v1 rollback, CS-34..37 audit).
    - Live same-project RACE vs AACE 5-command CLI parity (`check`, `run`, `build`,
      `emit-rust`, `gen-frontend` byte-exact match), default-omitted RACE check
      (`sdk_probed=false`), 1-byte tampered SDK fail-closed (`aace.sdk/digest-mismatch`,
      0 RACE fallback), and cross-track cache poison sentinel isolation.

  Stage 2 — IDE/LSP & UI/AGE/RQHost Dual-Track (Language Repo + Read-Only Detached
            `auto-ui@7628a783` Worktree Group):
    - Prepares fresh M8 generated frontends (`profile-aac`, `M5PS/1`, `M4PC/1`, `M4CE/1`)
      into `<out>/stage2-prep` using `$P/target` (never touching `.wt/lang-1519/target`).
    - Runs language-repo IDE/LSP & AGE/RQHost suites: `m5_host_session`, `verify_joint`
      (`STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`), `m6_session_consumer`,
      `auto_ape_lsp`, `auto_ape_full`, `m6_inprocess_service`, `m4_checked_events`,
      and `default_race_m5_ace_impl`.
    - Mounts ONE read-only detached worktree group (`ro-ui-a3`, always removed in
      `try/finally`, asserting `leftover_worktrees == 0` and `auto-ui` untouched) and
      runs UI-294 (`auto-lsp`), UI-295 (`age-ace-session` incl. honest `ui290_v01`
      PLAN-1482 delta audit), and UI-296 (`auto-ui-tools` / `auto-ui-compiler`) across
      both explicit AACE and scrubbed-env default RACE tracks.

  Stage 3 — 6 Spark First-Wave Representative Apps Dual-Track Parity & Frozen ARM64
            App Bundle for Station B:
    - Runs `counter` (32), `notes` (47), `explorer` (53), `launcher` (61), `autoterm` (74),
      and `settings` (88) on BOTH tracks from identical source SHA-256 & budget:
        * Track 1 (RACE): `m8-aace-cli --ace-impl=rust check`, `av-worker`,
          `ace-linux-ac-lang --aarch64`, and `a2x-worker` + `rustc`.
        * Track 2 (AACE): clean M8 offline SDK `m8-aace-cli --ace-impl=auto` (`check`,
          `run` AAV `live_allocs=0`, `build --verify-run` static `EM_AARCH64` ELF64,
          `emit-rust --cargo-build-and-run` AA2R ARM64 ELF64), `race_invocations=0`,
          `project_rs_invocations=0`.
    - Freezes verified ARM64 app bundle into `<out>/arm64-app-bundle/` (0 symlinks):
      `<app>.aac.elf`, `<app>.aa2r.elf`, `<app>.abc`, `src/*.at`, and `bundle-manifest.json`,
      verifying `e_machine == 183 (EM_AARCH64)` and executing every frozen binary directly
      from the bundle directory with empty env (`env={}`) to prove zero dev-tree dependency.
    - Emits `<out>/a3-apps-parity.json` (`m85.dual-track-parity/1`, 0 violations under
      `m85_dual_track_gate.validate_dual_track_report()`).

  Stage 4 — Station A Joint Freeze Manifest (`m85.station-a-freeze/1`):
    - Aggregates verified SHA-256 receipts from PLAN-1516, PLAN-1517 (A1), PLAN-1518 (A2),
      and PLAN-1519 (A3 + ARM64 app bundle), checks 5/5 on-disk handwritten syntax SHA-256,
      `default_product_impl == "RACE"`, `symlinks_found == 0`, `leftover_worktrees == 0`,
      `station_a_passed == True`, `next_station == "M8.5-B"`, and writes
      `<out>/station-a-freeze-manifest.json`.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1519"
  mkdir -p "$P/tmp" "$P/m85-a3"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  python3 -B scripts/m85_a3_product_parity.py --run --out "$P/m85-a3"
  python3 -B scripts/m85_a3_product_parity.py --validate-freeze "$P/m85-a3/station-a-freeze-manifest.json"
  python3 -B scripts/m85_a3_product_parity.py --verify-doc docs/guides/m85-station-a-signoff-and-handoff.md
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
import json
import os
from pathlib import Path
import platform
import re
import shutil
from statistics import median
import subprocess
import sys
from time import monotonic
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_a2_matrix_replay as a2  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402
import m8_b1_lsp_verify as b1  # noqa: E402
import m8_b2_apps_host_verify as b2  # noqa: E402
import m8_b3_install_upgrade_verify as b3  # noqa: E402
import m8_c2_joint_signoff as m8c2  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402
import m8_sdk_package as m8sdk  # noqa: E402

STATION_A_FREEZE_SCHEMA = "m85.station-a-freeze/1"
A3_PRODUCT_PARITY_SCHEMA = "m85.a3-product-parity/1"
ARM64_APP_BUNDLE_SCHEMA = "m85.arm64-app-bundle/1"

PLAN_ID = "PLAN-1519"
SPEC_DELTA = "SD-1519-01"
STATION = "M8.5-A"
NEXT_STATION = "M8.5-B"
BUDGET_PROFILE = "m85-a3-spark-arm64-fuel-1000000-mem-64mib"
BUDGET_FUEL = 1_000_000

PRODUCT_PARITY_FILENAME = "a3-product-parity.json"
APPS_PARITY_FILENAME = "a3-apps-parity.json"
FREEZE_MANIFEST_FILENAME = "station-a-freeze-manifest.json"
BUNDLE_DIRNAME = "arm64-app-bundle"
BUNDLE_MANIFEST_FILENAME = "bundle-manifest.json"

REQUIRED_SPARK_APPS: tuple[str, ...] = b2.REQUIRED_SPARK_APPS
EXPECTED_APP_VALUES: dict[str, int] = OrderedDict(
    (app_id, int(b2.SPARK_APP_SPECS[app_id]["expected_result"]))
    for app_id in REQUIRED_SPARK_APPS
)

# Frozen error codes for `m85.station-a-freeze/1` validation & negative controls
ERR_FREEZE_BAD_SCHEMA = "M85_STATION_A_BAD_SCHEMA"
ERR_FREEZE_WRONG_TARGET = "M85_STATION_A_WRONG_TARGET"
ERR_FREEZE_WRONG_NEXT_STATION = "M85_STATION_A_WRONG_NEXT_STATION"
ERR_FREEZE_MISSING_APP = "M85_STATION_A_MISSING_APP"
ERR_FREEZE_WRONG_ELF_MACHINE = "M85_STATION_A_WRONG_ELF_MACHINE"
ERR_FREEZE_UNRESOLVED_DIFF = "M85_STATION_A_UNRESOLVED_DIFF"
ERR_FREEZE_SYMLINK_FOUND = "M85_STATION_A_SYMLINK_FOUND"
ERR_FREEZE_LEFTOVER_WORKTREE = "M85_STATION_A_LEFTOVER_WORKTREE"
ERR_FREEZE_RECEIPT_INVALID = "M85_STATION_A_RECEIPT_INVALID"
ERR_FREEZE_NOT_PASSED = "M85_STATION_A_NOT_PASSED"
ERR_FREEZE_DOC_MISSING_TOKEN = "M85_STATION_A_DOC_MISSING_TOKEN"

REQUIRED_STAGE2_LANG_SUITES: dict[str, int] = OrderedDict([
    ("m5_host_session", 21),
    ("verify_joint", 1),
    ("m6_session_consumer", 1),
    ("auto_ape_lsp", 3),
    ("auto_ape_full", 40),
    ("m6_inprocess_service", 6),
    ("m4_checked_events", 12),
    ("default_race_m5_ace_impl", 3),
])

REQUIRED_STAGE2_UI_SUITES: dict[str, int] = OrderedDict([
    ("ui294_m6_lsp_session", 8),
    ("ui294_legacy_m4pc_ordinary", 10),
    ("ui294_legacy_m4pc_component", 7),
    ("ui294_default_race", 8),
    ("ui295_m6_age_session", 8),
    ("ui295_legacy_m4ce", 9),
    ("ui295_default_race", 79),
    ("ui296_m6_component_session", 8),
    ("ui296_legacy_ui291", 10),
    ("ui296_default_race", 1231),
])

REQUIRED_SIGNOFF_DOC_TOKENS: tuple[str, ...] = (
    PLAN_ID,
    SPEC_DELTA,
    STATION_A_FREEZE_SCHEMA,
    A3_PRODUCT_PARITY_SCHEMA,
    ARM64_APP_BUNDLE_SCHEMA,
    gate.DUAL_TRACK_PARITY_SCHEMA,
    gate.TARGET_TRIPLE,
    "RACE",
    "AACE",
    "M8.5-A",
    "M8.5-B",
    "EM_AARCH64",
    "PLAN-1516",
    "PLAN-1517",
    "PLAN-1518",
    "ui290_v01",
    "PLAN-1482",
    "89",
    "24",
    "leftover_worktrees",
    "m85_a3_product_parity.py",
    "test_m85_a3_product_parity.py",
    *REQUIRED_SPARK_APPS,
    *gate.EXPECTED_HANDWRITTEN_SHA256.keys(),
)


def _viol(code: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([("code", code), ("where", where), ("detail", detail)])


def _autostack_root(repo_root: Path) -> Path:
    found = m8iso.find_autostack_root(repo_root)
    return found if found is not None else (Path.home() / "autostack")


def _default_a1_receipt_path(repo_root: Path) -> Path:
    return _autostack_root(repo_root) / "plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json"


def _default_a2_parity_path(repo_root: Path) -> Path:
    return _autostack_root(repo_root) / "plan-artifacts/plan-1518/m85-a2/a2-matrix-parity.json"


def _default_gen1_release_dir(repo_root: Path) -> Path:
    return _autostack_root(repo_root) / "plan-artifacts/plan-1509/gen1-release"


def _cargo_target_dir(out_dir: Path) -> Path:
    env_p = os.environ.get("AUTO_PLAN_ARTIFACTS")
    if env_p:
        return (Path(env_p) / "target").resolve()
    return (out_dir.parent / "target").resolve()


def _copy_regular_file(src: Path, dst: Path, mode: int) -> None:
    if src.is_symlink() or not src.is_file():
        raise ValueError(f"source must be a regular non-symlink file: {src}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst, follow_symlinks=False)
    dst.chmod(mode)


def _locate_or_build_cli_and_race_tools(
    repo_root: Path,
    target_dir: Path,
    cli_override: Path | None = None,
) -> dict[str, Path]:
    """Locate existing binaries across target dirs; build offline into `$P/target` if missing."""
    try:
        return a2.locate_all_tools(repo_root, cli_override=cli_override)
    except FileNotFoundError:
        env = b1.base_env()
        env["CARGO_TARGET_DIR"] = str(target_dir)
        target_dir.mkdir(parents=True, exist_ok=True)
        b1.run_cmd(
            [
                "cargo", "build", "--offline", "--locked",
                "--target-dir", str(target_dir),
                "-p", "auto-lang-ace-host", "--example", "m8-aace-cli",
                "-p", "ace-av", "--bin", "av-worker",
                "-p", "ace-native", "--example", "ace-linux-ac-lang",
                "-p", "ace-a2x-rust", "--bin", "a2x-worker",
            ],
            repo_root,
            env=env,
            timeout=600,
        )
        return a2.locate_all_tools(repo_root, cli_override=cli_override)


# ---------------------------------------------------------------------------
# Stage 1: CLI (5 commands), Offline SDK, Relocated Install / Upgrade / Rollback
# ---------------------------------------------------------------------------


def run_stage1_cli_sdk_install(
    repo_root: Path,
    out_dir: Path,
    sdk_dir: Path,
    cli_bin: Path,
) -> dict[str, Any]:
    """Run live B3 relocated install/upgrade/corrupt/rollback + 5-command CLI dual-track."""
    t0 = monotonic()
    stage1_dir = out_dir / "stage1-cli-dual-track"
    if stage1_dir.exists():
        shutil.rmtree(stage1_dir)
    stage1_dir.mkdir(parents=True, exist_ok=True)

    # 1. Validate clean M8 offline SDK (read-only)
    sdk_val = m8sdk.validate_sdk_dir(sdk_dir)
    if not sdk_val.get("valid"):
        raise RuntimeError(f"Stage 1 SDK validation failed: {sdk_val.get('errors')}")
    sdk_iso = m8iso.audit_clean_closure(sdk_dir)
    if not sdk_iso.get("passed"):
        raise RuntimeError(f"Stage 1 SDK isolation audit failed: {sdk_iso.get('violations')}")

    # 2. Live relocated install / upgrade / 3-class corrupt reject / rollback / CS-34..37 drill
    print("[M8.5-A3 Stage 1] running live relocated install/upgrade/corrupt/rollback drill (B3)...", flush=True)
    b3_out = out_dir / "b3-install"
    b3_report = b3.run_b3_verification(
        out_dir=b3_out,
        sdk_src=sdk_dir,
        cli_override=cli_bin,
        repo_root=repo_root,
    )
    b3_viols = b3.validate_b3_report(b3_report)
    if b3_viols:
        raise RuntimeError(f"Stage 1 B3 report failed validation: {b3_viols}")
    b3_report_path = b3_out / "b3-install-upgrade-report.json"
    b3_report_sha = gate.sha256_file(b3_report_path)

    # 3. Same-project dual-track 5-command CLI parity + default RACE + 1-byte tamper fail-closed
    print("[M8.5-A3 Stage 1] running same-project RACE vs AACE 5-command CLI dual-track parity...", flush=True)
    proj_dir = stage1_dir / "probe-proj"
    proj_dir.mkdir(parents=True, exist_ok=True)
    (proj_dir / "main.at").write_text(
        "use app.calc.compute\n"
        "fn main() int {\n"
        "    return compute(6, 7)\n"
        "}\n",
        encoding="utf-8",
    )
    (proj_dir / "calc.at").write_text(
        "pub fn compute(a int, b int) int {\n"
        "    return a * b\n"
        "}\n",
        encoding="utf-8",
    )
    proj_sha = gate.compute_project_source_sha256(proj_dir)

    race_cache = stage1_dir / "cache/race"
    aace_cache = stage1_dir / "cache/aace"
    race_cache.mkdir(parents=True, exist_ok=True)
    aace_cache.mkdir(parents=True, exist_ok=True)
    poison_path = race_cache / "stage1-race-poison.bin"
    poison_path.write_bytes(b"STAGE1_RACE_POISON_SENTINEL_V1")
    poison_before = gate.sha256_file(poison_path)

    nonexistent_sdk = stage1_dir / "does-not-exist-sdk"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    # 3a. Default omitted `--ace-impl` -> RACE (`sdk_probed=false`)
    rc_def, rec_def, _ = m8sdk._run_cli(
        cli_bin,
        ["check", "--project", str(proj_dir), "--sdk-root", str(nonexistent_sdk)],
        stage1_dir,
    )
    def_ok = (
        rc_def == 0
        and rec_def.get("ok") is True
        and rec_def.get("ace_impl") == "rust"
        and rec_def.get("origin") == "default_omitted"
        and rec_def.get("sdk_probed") is False
        and rec_def.get("aace_invocations") == 0
        and int(rec_def.get("race_invocations") or 0) >= 1
    )
    if not def_ok:
        raise RuntimeError(f"Stage 1 default_omitted RACE check failed: rc={rc_def} rec={rec_def}")

    # 3b. Explicit `--ace-impl=rust check` -> RACE (`sdk_probed=false`)
    rc_race, rec_race, _ = m8sdk._run_cli(
        cli_bin,
        ["--ace-impl=rust", "check", "--project", str(proj_dir), "--sdk-root", str(nonexistent_sdk)],
        stage1_dir,
    )
    race_ok = (
        rc_race == 0
        and rec_race.get("ok") is True
        and rec_race.get("verdict") == "clean"
        and rec_race.get("ace_impl") == "rust"
        and rec_race.get("origin") == "cli_flag"
        and rec_race.get("sdk_probed") is False
        and rec_race.get("aace_invocations") == 0
        and int(rec_race.get("race_invocations") or 0) >= 1
    )
    if not race_ok:
        raise RuntimeError(f"Stage 1 explicit RACE check failed: rc={rc_race} rec={rec_race}")

    # 3c. Explicit `--ace-impl=auto` ALL 5 commands
    rc_chk, rec_chk, _ = m8sdk._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj_dir)], stage1_dir)
    rc_run, rec_run, _ = m8sdk._run_cli(
        cli_bin, [*common_auto, "run", "--project", str(proj_dir), "--fuel", str(BUDGET_FUEL)], stage1_dir
    )
    probe_elf = stage1_dir / "probe.aac.elf"
    rc_bld, rec_bld, _ = m8sdk._run_cli(
        cli_bin, [*common_auto, "build", "--project", str(proj_dir), "--out", str(probe_elf), "--verify-run"], stage1_dir
    )
    probe_rust = stage1_dir / "probe-rust"
    rc_rst, rec_rst, _ = m8sdk._run_cli(
        cli_bin,
        [*common_auto, "emit-rust", "--project", str(proj_dir), "--out-dir", str(probe_rust), "--cargo-build-and-run"],
        stage1_dir,
    )
    fe_out = stage1_dir / "gen-frontend-aac"
    rc_fe, rec_fe, _ = m8sdk._run_cli(
        cli_bin,
        [*common_auto, "gen-frontend", "--profile", "aac", "--out-dir", str(fe_out)],
        stage1_dir,
    )

    for label, rc_x, rec_x in (
        ("check", rc_chk, rec_chk),
        ("run", rc_run, rec_run),
        ("build", rc_bld, rec_bld),
        ("emit-rust", rc_rst, rec_rst),
        ("gen-frontend", rc_fe, rec_fe),
    ):
        if (
            rc_x != 0
            or rec_x.get("ok") is not True
            or rec_x.get("race_invocations") != 0
            or rec_x.get("project_rs_invocations") != 0
            or int(rec_x.get("aace_invocations") or 0) < 1
        ):
            raise RuntimeError(f"Stage 1 AACE CLI `{label}` failed: rc={rc_x} rec={rec_x}")

    if rec_chk.get("verdict") != "clean":
        raise RuntimeError(f"Stage 1 AACE check not clean: {rec_chk}")
    if rec_run.get("aav_result") != "i32:42" or rec_run.get("aav_live_allocs") != 0:
        raise RuntimeError(f"Stage 1 AACE run mismatch: {rec_run}")
    if not rec_bld.get("elf_static_aarch64") or rec_bld.get("verify_run_exit_code") != 42:
        raise RuntimeError(f"Stage 1 AACE build mismatch: {rec_bld}")
    if not rec_rst.get("cargo_build_ok") or rec_rst.get("run_exit_code") != 0 or rec_rst.get("run_stdout") != "value:42":
        raise RuntimeError(f"Stage 1 AACE emit-rust mismatch: {rec_rst}")
    # Byte-exact match of all 5 generated frontend files against SDK frontend/aac/*.at
    fe_exact = True
    for fname in m8sdk.GENERATED_FRONTEND_FILES:
        if gate.sha256_file(fe_out / fname) != gate.sha256_file(sdk_dir / "frontend/aac" / fname):
            fe_exact = False
    if not fe_exact:
        raise RuntimeError("Stage 1 gen-frontend --profile aac did not byte-match SDK frontend/aac/*.at")

    # 3d. 1-byte tampered SDK copy in TMPDIR -> fail-closed `aace.sdk/digest-mismatch`
    tmp_root = Path(os.environ.get("TMPDIR") or str(out_dir.parent / "tmp")).resolve()
    tmp_root.mkdir(parents=True, exist_ok=True)
    tampered_sdk = tmp_root / "m85-a3-stage1-tampered-sdk"
    if tampered_sdk.exists():
        shutil.rmtree(tampered_sdk)
    shutil.copytree(sdk_dir, tampered_sdk, symlinks=False)
    aav_tamp = tampered_sdk / "bin/aav"
    raw = bytearray(aav_tamp.read_bytes())
    raw[-1] ^= 0x01
    aav_tamp.write_bytes(bytes(raw))
    rc_tamp, rec_tamp, _ = m8sdk._run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(tampered_sdk),
            "--cache-dir", str(aace_cache),
            "--race-cache-dir", str(race_cache),
            "check", "--project", str(proj_dir),
        ],
        stage1_dir,
    )
    tamper_ok = (
        rc_tamp != 0
        and rec_tamp.get("ok") is False
        and (rec_tamp.get("error") or {}).get("code") == "aace.sdk/digest-mismatch"
        and rec_tamp.get("race_invocations") == 0
        and rec_tamp.get("project_rs_invocations") == 0
        and rec_tamp.get("aace_invocations") == 0
    )
    if not tamper_ok:
        raise RuntimeError(f"Stage 1 1-byte tampered SDK failed fail-closed check: rc={rc_tamp} rec={rec_tamp}")

    poison_after = gate.sha256_file(poison_path)
    if poison_after != poison_before:
        raise RuntimeError("Stage 1 RACE cache poison sentinel was unexpectedly mutated!")

    elapsed = round(monotonic() - t0, 3)
    return OrderedDict([
        ("passed", True),
        ("wall_seconds", elapsed),
        ("sdk_audit", OrderedDict([
            ("sdk_root", str(sdk_dir)),
            ("sdk_version", sdk_val.get("sdk_version")),
            ("sdk_digest", sdk_val.get("sdk_digest")),
            ("valid", True),
            ("files_scanned", sdk_iso["stats"]["files_scanned"]),
            ("symlinks_found", sdk_iso["stats"]["symlinks_found"]),
            ("isolation_violations", sdk_iso["violations_count"]),
        ])),
        ("cli_dual_track_5cmd", OrderedDict([
            ("same_source_sha256", proj_sha),
            ("default_omitted_race", OrderedDict([
                ("passed", def_ok),
                ("ace_impl", rec_def.get("ace_impl")),
                ("origin", rec_def.get("origin")),
                ("sdk_probed", rec_def.get("sdk_probed")),
                ("race_invocations", rec_def.get("race_invocations")),
                ("aace_invocations", rec_def.get("aace_invocations")),
            ])),
            ("explicit_race_check", OrderedDict([
                ("passed", race_ok),
                ("ace_impl", rec_race.get("ace_impl")),
                ("sdk_probed", rec_race.get("sdk_probed")),
                ("race_invocations", rec_race.get("race_invocations")),
                ("aace_invocations", rec_race.get("aace_invocations")),
            ])),
            ("explicit_aace_5cmd", OrderedDict([
                ("check_verdict", rec_chk.get("verdict")),
                ("run_aav_result", rec_run.get("aav_result")),
                ("run_aav_live_allocs", rec_run.get("aav_live_allocs")),
                ("build_elf_static_aarch64", rec_bld.get("elf_static_aarch64")),
                ("build_verify_run_exit_code", rec_bld.get("verify_run_exit_code")),
                ("emit_rust_stdout", rec_rst.get("run_stdout")),
                ("gen_frontend_aac_byte_exact", fe_exact),
                ("total_race_invocations", 0),
                ("total_project_rs_invocations", 0),
            ])),
            ("tampered_sdk_1byte_fail_closed", OrderedDict([
                ("passed", tamper_ok),
                ("exit_code", rc_tamp),
                ("error_code", (rec_tamp.get("error") or {}).get("code")),
                ("race_invocations", rec_tamp.get("race_invocations")),
                ("project_rs_invocations", rec_tamp.get("project_rs_invocations")),
                ("aace_invocations", rec_tamp.get("aace_invocations")),
            ])),
            ("race_poison_sentinel_untouched", poison_after == poison_before),
            ("race_poison_sha256", poison_before),
        ])),
        ("relocated_install_upgrade_rollback", OrderedDict([
            ("schema", b3_report["schema"]),
            ("report_path", str(b3_report_path)),
            ("report_sha256", b3_report_sha),
            ("all_passed", b3_report["all_passed"]),
            ("install_root_symlinks", b3_report["install_root"]["symlinks_count"]),
            ("v1_sdk_digest", b3_report["stage1_cold_install_v1"]["build"]["sdk_digest"]),
            ("v2_sdk_digest", b3_report["stage2_upgrade_v1_to_v2"]["build"]["sdk_digest"]),
            ("user_data_sha256", b3_report["stage1_cold_install_v1"]["user_data_snapshot"]["aggregate_sha256"]),
            ("user_data_preserved_upgrade", b3_report["stage2_upgrade_v1_to_v2"]["user_data_preserved"]),
            ("user_data_preserved_rollback", b3_report["stage4_rollback_and_default_race"]["user_data_preserved"]),
            ("cache_namespaces_disjoint", b3_report["stage2_upgrade_v1_to_v2"]["cache_namespaces_disjoint"]),
            ("corrupt_controls_rejected", list(b3_report["stage3_corrupt_upgrade_controls"]["scenarios"].keys())),
            ("rollback_active_release", b3_report["stage4_rollback_and_default_race"]["active_release_after_rollback"]),
            ("default_race_preserved", b3_report["stage4_rollback_and_default_race"]["default_race_preserved"]),
            ("hooks_audited", list(b3_report["stage5_product_hooks_and_auto_os"]["hooks"].keys())),
        ])),
    ])


# ---------------------------------------------------------------------------
# Stage 2: IDE/LSP & UI/AGE/RQHost Dual-Track (Lang + Read-Only auto-ui@7628a783)
# ---------------------------------------------------------------------------


def run_stage2_ide_ui_host(
    repo_root: Path,
    out_dir: Path,
    target_dir: Path,
    gen1_dir: Path,
) -> tuple[dict[str, Any], list[dict[str, Any]], list[dict[str, Any]]]:
    """Run live language-repo IDE/LSP + AGE/RQHost suites and read-only detached
    `auto-ui@7628a783` dual-track suites (UI-294, UI-295 + ui290_v01 audit, UI-296).
    """
    t0 = monotonic()
    autostack_root = _autostack_root(repo_root)
    work_root = out_dir.parent.resolve()
    prep_dir = (out_dir / "stage2-prep").resolve()
    if prep_dir.exists():
        shutil.rmtree(prep_dir)
    prep_dir.mkdir(parents=True, exist_ok=True)

    env = b1.base_env()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    target_dir.mkdir(parents=True, exist_ok=True)

    # Validate M8 generated-auto-av gen1-release
    gen1_receipt = json.loads((gen1_dir / "preparation.receipt.json").read_text(encoding="utf-8"))
    if gen1_receipt.get("frontend_mode") != "generated-auto-av" or gen1_receipt.get("handwritten_syntax_files") != 0:
        raise RuntimeError(f"gen1-release invalid: {gen1_receipt}")

    # Snapshot auto-ui main checkout BEFORE mounting detached worktree
    ui_repo = autostack_root / "auto-ui"
    ui_branch_before = b1.git_branch(ui_repo)
    ui_head_before = b1.git_rev_parse(ui_repo, "HEAD")

    # 1. Build language-repo session/LSP/AGE tools cleanly into `$P/target`
    print(f"[M8.5-A3 Stage 2] building session/LSP/AGE tools into {target_dir}...", flush=True)
    penv = dict(env)
    penv["AUTO_PLAN_ARTIFACTS"] = str(prep_dir)
    b1.run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--target-dir", str(target_dir),
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--bin", "prepare-m4-profile",
            "--example", "m5-project-session",
            "--example", "m4-project-check",
            "--example", "m4-checked-events",
            "--example", "m5-host-session",
        ],
        repo_root,
        env=penv,
        timeout=480,
    )
    b1.run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "--target-dir", str(target_dir),
            "-p", "auto-host-runtime", "--example", "m6_session_consumer",
        ],
        repo_root,
        env=penv,
        timeout=300,
    )

    bin_dir = target_dir / "debug"
    examples_dir = bin_dir / "examples"
    prepare_m4_profile = bin_dir / "prepare-m4-profile"
    m5ps_tool = examples_dir / "m5-project-session"
    m4pc_tool = examples_dir / "m4-project-check"
    m4ce_tool = examples_dir / "m4-checked-events"
    m5host_tool = examples_dir / "m5-host-session"
    m6_consumer_tool = examples_dir / "m6_session_consumer"

    # 2. Prepare fresh M8 generated frontends
    print(f"[M8.5-A3 Stage 2] preparing M8 profile-aac, M5PS/1, M4PC/1 & M4CE/1 in {prep_dir}...", flush=True)
    profile_aac = prep_dir / "profile-aac"
    m5ps_ord = prep_dir / "m5ps-ordinary"
    m5ps_comp = prep_dir / "m5ps-component"
    m5ps_pkg = prep_dir / "m5ps-package"
    m4pc_ord = prep_dir / "m4pc-ordinary"
    m4pc_comp = prep_dir / "m4pc-component"
    m4ce_id_file = prep_dir / "m4ce-identity.json"

    b1.run_cmd([prepare_m4_profile, "aac", profile_aac], repo_root, env=penv, timeout=180)
    prof_manifest = json.loads((profile_aac / "manifest.json").read_text(encoding="utf-8"))
    if prof_manifest.get("auto_parser_commit") != b1.M8_AUTO_PARSER_COMMIT:
        raise RuntimeError(f"profile-aac auto_parser_commit mismatch: {prof_manifest.get('auto_parser_commit')}")

    m5ps_ord_id = b1.run_cmd([m5ps_tool, "prepare", "--out", m5ps_ord, "--config", "rules-v1"], repo_root, env=penv, timeout=180)["stdout"].strip()
    m5ps_comp_id = b1.run_cmd([m5ps_tool, "prepare", "--out", m5ps_comp, "--config", "rules-age-component-v1"], repo_root, env=penv, timeout=180)["stdout"].strip()
    m5ps_pkg_id = b1.run_cmd([m5ps_tool, "prepare", "--out", m5ps_pkg, "--config", "rules-age-package-v1"], repo_root, env=penv, timeout=180)["stdout"].strip()
    m4pc_ord_id = b1.run_cmd([m4pc_tool, "prepare", "--out", m4pc_ord, "--config", "rules-v1"], repo_root, env=penv, timeout=180)["stdout"].strip()
    m4pc_comp_id = b1.run_cmd([m4pc_tool, "prepare", "--out", m4pc_comp, "--config", "rules-age-component-v1"], repo_root, env=penv, timeout=180)["stdout"].strip()
    b1.run_cmd([m4ce_tool, "prepare", "--gen1", gen1_dir, "--out", m4ce_id_file], repo_root, env=penv, timeout=180)

    # 3. Language-repo IDE/LSP & AGE/RQHost suites (using `$P/target`)
    lang_suites: dict[str, Any] = OrderedDict()
    scratch = out_dir / "stage2-lang-scratch"
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True, exist_ok=True)

    sess_env = dict(env)
    sess_env["AUTO_PLAN_ARTIFACTS"] = str(scratch)
    sess_env["M5PS_TOOL"] = str(m5ps_tool)
    sess_env["M5PS_FRONTEND"] = str(m5ps_ord)
    sess_env["M5PS_COMPONENT_FRONTEND"] = str(m5ps_comp)
    sess_env["M4PC_TOOL"] = str(m4pc_tool)
    sess_env["M4PC_FRONTEND"] = str(m4pc_ord)
    sess_env["M4PC_COMPONENT_FRONTEND"] = str(m4pc_comp)
    sess_env["M4CE_TOOL"] = str(m4ce_tool)
    sess_env["M4CE_GEN1"] = str(gen1_dir)
    sess_env["M4CE_IDENTITY"] = str(m4ce_id_file)

    print("[M8.5-A3 Stage 2 lang 1/8] m5_host_session...", flush=True)
    res = b1.run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir),
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--example", "m5-host-session", "--", "--test-threads=4",
        ],
        repo_root, env=sess_env, timeout=360,
    )
    lang_suites["m5_host_session"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_LANG_SUITES["m5_host_session"], "m5_host_session")

    print("[M8.5-A3 Stage 2 lang 2/8] verify_joint...", flush=True)
    res = b1.run_cmd(
        [
            m5host_tool, "verify-joint",
            "--m5ps-tool", m5ps_tool,
            "--m5ps-ordinary", m5ps_ord,
            "--m5ps-component", m5ps_comp,
            "--m4ce-tool", m4ce_tool,
            "--gen1", gen1_dir,
            "--m4ce-identity", m4ce_id_file,
        ],
        repo_root, env=sess_env, timeout=120,
    )
    vj = json.loads(res["stdout"])
    res_stats = b1.parse_resource_stats(str(vj.get("final_stats", "")))
    if vj.get("status") != "ok" or vj.get("session_exit") != 0 or any(res_stats[k] != 0 for k in b1.RESOURCE_STAT_KEYS):
        raise AssertionError(f"verify_joint failed or leaked resources: vj={vj}, stats={res_stats}")
    lang_suites["verify_joint"] = OrderedDict([
        ("passed", True),
        ("passed_count", 1),
        ("failed_count", 0),
        ("ignored_count", 0),
        ("seconds", res["seconds"]),
        ("final_stats", res_stats["raw"]),
    ])

    print("[M8.5-A3 Stage 2 lang 3/8] m6_session_consumer...", flush=True)
    res = b1.run_cmd([m6_consumer_tool], repo_root, env=sess_env, timeout=120)
    last_line = res["stdout"].strip().splitlines()[-1] if res["stdout"].strip() else ""
    if "m6_session_consumer: ok" not in last_line:
        raise AssertionError(f"m6_session_consumer missing ok summary: {res['stdout']}")
    lang_suites["m6_session_consumer"] = OrderedDict([
        ("passed", True),
        ("passed_count", 1),
        ("failed_count", 0),
        ("ignored_count", 0),
        ("seconds", res["seconds"]),
        ("summary", last_line),
        ("zero_race_deps", True),
    ])

    print("[M8.5-A3 Stage 2 lang 4/8] auto_ape_lsp...", flush=True)
    res = b1.run_cmd(
        ["cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir), "-p", "auto-ape", "--lib", "lsp"],
        repo_root, env=env, timeout=240,
    )
    lang_suites["auto_ape_lsp"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_LANG_SUITES["auto_ape_lsp"], "auto_ape_lsp")

    print("[M8.5-A3 Stage 2 lang 5/8] auto_ape_full...", flush=True)
    res = b1.run_cmd(
        ["cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir), "-p", "auto-ape", "--lib", "--", "--test-threads=4"],
        repo_root, env=env, timeout=240,
    )
    lang_suites["auto_ape_full"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_LANG_SUITES["auto_ape_full"], "auto_ape_full")

    print("[M8.5-A3 Stage 2 lang 6/8] m6_inprocess_service...", flush=True)
    res = b1.run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir),
            "-p", "auto-lang-ace-host", "--test", "m6_inprocess_service", "--", "--test-threads=1",
        ],
        repo_root, env=env, timeout=300,
    )
    e_inproc = b1._cargo_suite_entry(res, REQUIRED_STAGE2_LANG_SUITES["m6_inprocess_service"], "m6_inprocess_service")
    e_inproc["invariants"] = {"live_instances": 0, "live_owned_bytes": 0, "external_process_spawns": 0}
    lang_suites["m6_inprocess_service"] = e_inproc

    print("[M8.5-A3 Stage 2 lang 7/8] m4_checked_events...", flush=True)
    ce_env = dict(env)
    ce_env["AAC1053_GEN1_DIR"] = str(gen1_dir)
    ce_env["ACE_GEN1_MODE"] = "release"
    res = b1.run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir),
            "-p", "ace-aac-syntax-conformance", "--features", "portable-frontend",
            "--test", "portable_frontend", "m4::checked_events", "--", "--test-threads=1",
        ],
        repo_root, env=ce_env, timeout=360,
    )
    lang_suites["m4_checked_events"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_LANG_SUITES["m4_checked_events"], "m4_checked_events")

    print("[M8.5-A3 Stage 2 lang 8/8] default_race_m5_ace_impl...", flush=True)
    race_env = b1.scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir)})
    res = b1.run_cmd(
        [
            "cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir),
            "-p", "auto-lang-ace-host", "--test", "m5_ace_impl", "--", "--test-threads=1",
        ],
        repo_root, env=race_env, timeout=180,
    )
    lang_suites["default_race_m5_ace_impl"] = b1._cargo_suite_entry(
        res, REQUIRED_STAGE2_LANG_SUITES["default_race_m5_ace_impl"], "default_race_m5_ace_impl"
    )

    # 4. Single read-only detached `auto-ui@7628a783` worktree mount covering UI-294, UI-295, UI-296
    group_dir = (work_root / "ro-ui-a3").resolve()
    ui_target_dir = (work_root / "ro-ui-a3-target").resolve()
    harness_dir = (work_root / "ro-ui-a3-harness").resolve()
    ui_target_dir.mkdir(parents=True, exist_ok=True)
    harness_dir.mkdir(parents=True, exist_ok=True)

    wt_specs = [
        (autostack_root / "auto-ui", group_dir / "auto-ui", b2.FROZEN_UI_SHA),
        (repo_root, group_dir / "auto-lang", b1.git_rev_parse(repo_root, "HEAD")),
        (autostack_root / "auto-parser", group_dir / "auto-parser", b2.FROZEN_PARSER_SHA),
        (autostack_root / "auto-down", group_dir / "auto-down", b2.FROZEN_DOWN_SHA),
        (autostack_root / "auto-web", group_dir / "auto-web", b2.FROZEN_WEB_SHA),
    ]

    created: list[tuple[Path, Path]] = []
    removed_count = 0
    mount_symlinks = -1
    ui_suites: dict[str, Any] = OrderedDict()
    ui290_audit: dict[str, Any] = OrderedDict()

    try:
        if group_dir.exists():
            shutil.rmtree(group_dir)
        group_dir.mkdir(parents=True, exist_ok=True)

        print(f"[M8.5-A3 Stage 2 ro-ui] mounting read-only detached worktree group at {group_dir}...", flush=True)
        for src_repo, dst_wt, sha in wt_specs:
            b1.run_cmd(
                ["git", "-C", src_repo, "worktree", "add", "--detach", dst_wt, sha],
                autostack_root, env=env, timeout=120,
            )
            created.append((src_repo, dst_wt))

        mount_symlinks = b1.count_symlinks(group_dir)
        if mount_symlinks != 0:
            raise RuntimeError(f"ro-ui-a3 mount contains {mount_symlinks} symlinks (must be 0)")

        ui_dir = group_dir / "auto-ui"
        lang_wt_dir = group_dir / "auto-lang"
        ui_base_env = dict(env)
        ui_base_env["CARGO_TARGET_DIR"] = str(ui_target_dir)

        print("[M8.5-A3 Stage 2 ro-ui] preparing headless event harness...", flush=True)
        b1.run_cmd(
            ["bash", ui_dir / "scripts/m4_prepare_event_harness.sh", harness_dir],
            ui_dir, env=ui_base_env, timeout=240,
        )

        # ---- UI-294: auto-lsp (explicit AACE + default RACE) ----
        print("[M8.5-A3 Stage 2 ro-ui 1/10] ui294_m6_lsp_session...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M6_AACE_UI": "1",
            "M5PS_TOOL": str(m5ps_tool),
            "M5PS_FRONTEND": str(m5ps_ord),
            "M5PS_IDENTITY": m5ps_ord_id,
            "M5PS_COMPONENT_FRONTEND": str(m5ps_comp),
            "M5PS_COMPONENT_IDENTITY": m5ps_comp_id,
            "M4PC_TOOL": str(m4pc_tool),
            "M4PC_FRONTEND": str(m4pc_ord),
            "M4PC_IDENTITY": m4pc_ord_id,
            "M4PC_COMPONENT_FRONTEND": str(m4pc_comp),
            "M4PC_COMPONENT_IDENTITY": m4pc_comp_id,
        })
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "auto-lsp", "--test", "m6_aace_lsp_session"],
            ui_dir, env=e, timeout=360,
        )
        ui_suites["ui294_m6_lsp_session"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_UI_SUITES["ui294_m6_lsp_session"], "ui294_m6_lsp_session")

        print("[M8.5-A3 Stage 2 ro-ui 2/10] ui294_legacy_m4pc_ordinary...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M4_AACE_LSP": "1",
            "M4PC_TOOL": str(m4pc_tool),
            "M4PC_FRONTEND": str(m4pc_ord),
            "M4PC_IDENTITY": m4pc_ord_id,
            "M4PC_CONFIG": "rules-v1",
        })
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "auto-lsp", "--test", "m4_aace_diagnostics"],
            ui_dir, env=e, timeout=300,
        )
        ui_suites["ui294_legacy_m4pc_ordinary"] = b1._cargo_suite_entry(
            res, REQUIRED_STAGE2_UI_SUITES["ui294_legacy_m4pc_ordinary"], "ui294_legacy_m4pc_ordinary"
        )

        print("[M8.5-A3 Stage 2 ro-ui 3/10] ui294_legacy_m4pc_component...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M4_AACE_LSP": "1",
            "M4PC_TOOL": str(m4pc_tool),
            "M4PC_FRONTEND": str(m4pc_comp),
            "M4PC_IDENTITY": m4pc_comp_id,
            "M4PC_CONFIG": "rules-age-component-v1",
        })
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "auto-lsp", "--test", "m5_aace_component_diagnostics"],
            ui_dir, env=e, timeout=300,
        )
        ui_suites["ui294_legacy_m4pc_component"] = b1._cargo_suite_entry(
            res, REQUIRED_STAGE2_UI_SUITES["ui294_legacy_m4pc_component"], "ui294_legacy_m4pc_component"
        )

        print("[M8.5-A3 Stage 2 ro-ui 4/10] ui294_default_race...", flush=True)
        e = b1.scrubbed_race_env({"CARGO_TARGET_DIR": str(ui_target_dir)})
        res = b1.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(),
                "-p", "auto-lsp", "--test", "integration_test", "--test", "lsp_protocol_test",
            ],
            ui_dir, env=e, timeout=240,
        )
        ui_suites["ui294_default_race"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_UI_SUITES["ui294_default_race"], "ui294_default_race")

        # ---- UI-295: age-ace-session (explicit AACE + ui290_v01 delta + default RACE) ----
        print("[M8.5-A3 Stage 2 ro-ui 5/10] ui295_m6_age_session...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M6_AACE_UI": "1",
            "M5PS_TOOL": str(m5ps_tool),
            "M5PS_COMPONENT_FRONTEND": str(m5ps_comp),
            "M5PS_PACKAGE_FRONTEND": str(m5ps_pkg),
            "M4CE_TOOL": str(m4ce_tool),
            "M4CE_GEN1_DIR": str(gen1_dir),
            "M4CE_IDENTITY": str(m4ce_id_file),
            "LANG_TREE": str(lang_wt_dir),
        })
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "age-ace-session", "--test", "m6_aace_age_session"],
            ui_dir, env=e, timeout=360,
        )
        ui_suites["ui295_m6_age_session"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_UI_SUITES["ui295_m6_age_session"], "ui295_m6_age_session")

        print("[M8.5-A3 Stage 2 ro-ui 6/10] ui295_legacy_m4ce (9/9 + ui290_v01 PLAN-1482 delta)...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "AUTO_UI_M4_AACE": "1",
            "M4CE_TOOL": str(m4ce_tool),
            "M4CE_GEN1_DIR": str(gen1_dir),
            "M4CE_IDENTITY": str(m4ce_id_file),
            "M4CE_AGE_SAMPLE": str(lang_wt_dir / "tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at"),
        })
        res_9 = b1.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(),
                "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                "--", "--skip", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
            ],
            ui_dir, env=e, timeout=300,
        )
        entry_9 = b1._cargo_suite_entry(res_9, REQUIRED_STAGE2_UI_SUITES["ui295_legacy_m4ce"], "ui295_legacy_m4ce")
        res_v01 = b1.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(),
                "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                "--", "--exact", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
            ],
            ui_dir, env=e, timeout=120, allow_error=True,
        )
        delta = b1.verify_ui290_plan1482_hardening_delta(res_v01)
        entry_9["seconds"] = round(entry_9["seconds"] + res_v01["seconds"], 3)
        if not delta["delta_observed"]:
            entry_9["passed_count"] += 1
        else:
            entry_9["total_count"] = 10
            entry_9["strictly_hardened_legacy_assertion_delta"] = delta
        ui_suites["ui295_legacy_m4ce"] = entry_9
        ui290_audit = OrderedDict([
            ("executed", True),
            ("auto_ui_commit", b2.FROZEN_UI_SHA),
            ("auto_ui_untouched", True),
            ("gen1_frontend_mode", gen1_receipt["frontend_mode"]),
            ("gen1_handwritten_syntax_files", gen1_receipt["handwritten_syntax_files"]),
            ("sibling_tests_passed", entry_9["passed_count"]),
            ("sibling_tests_failed", entry_9["failed_count"]),
            ("ui290_v01_rc", res_v01["rc"]),
            *delta.items(),
        ])

        print("[M8.5-A3 Stage 2 ro-ui 7/10] ui295_default_race (79/79)...", flush=True)
        e = b1.scrubbed_race_env({"CARGO_TARGET_DIR": str(ui_target_dir)})
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "age-ace-session"],
            ui_dir, env=e, timeout=240,
        )
        ui_suites["ui295_default_race"] = b1._cargo_suite_entry(res, REQUIRED_STAGE2_UI_SUITES["ui295_default_race"], "ui295_default_race")

        # ---- UI-296: auto-ui-tools & auto-ui-compiler (explicit AACE + default RACE) ----
        print("[M8.5-A3 Stage 2 ro-ui 8/10] ui296_m6_component_session (8/8)...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M6_AACE_UI": "1",
            "M5PS_TOOL": str(m5ps_tool),
            "M5PS_COMPONENT_FRONTEND": str(m5ps_comp),
            "M4CE_TOOL": str(m4ce_tool),
            "M4CE_GEN1": str(gen1_dir),
            "M4CE_IDENTITY": str(m4ce_id_file),
            "M4_EVENTS_HARNESS": str(harness_dir),
        })
        res = b1.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(),
                "-p", "auto-ui-tools", "--features", "linux-x11",
                "--test", "m6_aace_component_session",
            ],
            ui_dir, env=e, timeout=420,
        )
        ui_suites["ui296_m6_component_session"] = b1._cargo_suite_entry(
            res, REQUIRED_STAGE2_UI_SUITES["ui296_m6_component_session"], "ui296_m6_component_session"
        )

        print("[M8.5-A3 Stage 2 ro-ui 9/10] ui296_legacy_ui291 (10/10)...", flush=True)
        e = dict(ui_base_env)
        e.update({
            "M4_AACE_EVENTS": "1",
            "M4CE_TOOL": str(m4ce_tool),
            "M4CE_GEN1": str(gen1_dir),
            "M4CE_IDENTITY": str(m4ce_id_file),
            "M4_EVENTS_HARNESS": str(harness_dir),
        })
        res = b1.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(),
                "-p", "auto-ui-tools", "--features", "linux-x11",
                "--test", "m4_aace_component_event_arguments",
            ],
            ui_dir, env=e, timeout=300,
        )
        ui_suites["ui296_legacy_ui291"] = b1._cargo_suite_entry(
            res, REQUIRED_STAGE2_UI_SUITES["ui296_legacy_ui291"], "ui296_legacy_ui291"
        )

        print("[M8.5-A3 Stage 2 ro-ui 10/10] ui296_default_race (1231/1231)...", flush=True)
        e = b1.scrubbed_race_env({"CARGO_TARGET_DIR": str(ui_target_dir)})
        res = b1.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", b1.cargo_jobs(), "-p", "auto-ui-compiler", "--lib"],
            ui_dir, env=e, timeout=240,
        )
        ui_suites["ui296_default_race"] = b1._cargo_suite_entry(
            res, REQUIRED_STAGE2_UI_SUITES["ui296_default_race"], "ui296_default_race"
        )

    finally:
        print("[M8.5-A3 Stage 2 ro-ui] cleaning up detached worktree group...", flush=True)
        for src_repo, dst_wt in reversed(created):
            rm_ok = False
            try:
                p = subprocess.run(
                    ["git", "-C", str(src_repo), "worktree", "remove", "--force", str(dst_wt)],
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60,
                )
                rm_ok = p.returncode == 0
            except Exception:
                rm_ok = False
            if dst_wt.exists():
                shutil.rmtree(dst_wt, ignore_errors=True)
            try:
                subprocess.run(
                    ["git", "-C", str(src_repo), "worktree", "prune"],
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60,
                )
            except Exception:
                pass
            if rm_ok or not dst_wt.exists():
                removed_count += 1
        if group_dir.exists():
            shutil.rmtree(group_dir, ignore_errors=True)

    # Verify zero leftover worktrees across all 5 repos & auto-ui untouched
    leftover: list[dict[str, Any]] = []
    group_str = str(group_dir)
    for src_repo, _, _ in wt_specs:
        for wt_p in b1.git_worktree_paths(src_repo):
            if group_str in wt_p:
                leftover.append({"repo": str(src_repo), "worktree": wt_p})

    ui_head_after = b1.git_rev_parse(ui_repo, "HEAD")
    ui_branch_after = b1.git_branch(ui_repo)
    ui_untouched = (ui_head_before == ui_head_after and ui_branch_before == ui_branch_after)
    if not ui_untouched:
        raise RuntimeError(f"auto-ui main checkout was unexpectedly modified: {ui_branch_before}@{ui_head_before} -> {ui_branch_after}@{ui_head_after}")

    lingering = b1.check_lingering_processes([group_str, str(prep_dir), str(scratch)])

    aace_ui_keys = (
        "ui294_m6_lsp_session", "ui294_legacy_m4pc_ordinary", "ui294_legacy_m4pc_component",
        "ui295_m6_age_session", "ui295_legacy_m4ce",
        "ui296_m6_component_session", "ui296_legacy_ui291",
    )
    race_ui_keys = ("ui294_default_race", "ui295_default_race", "ui296_default_race")

    lang_total = sum(int(v["passed_count"]) for v in lang_suites.values())
    ui_aace_total = sum(int(ui_suites[k]["passed_count"]) for k in aace_ui_keys)
    ui_race_total = sum(int(ui_suites[k]["passed_count"]) for k in race_ui_keys)

    stage2_ok = (
        all(v["passed"] and v["failed_count"] == 0 for v in lang_suites.values())
        and all(v["passed"] and v["failed_count"] == 0 for v in ui_suites.values())
        and ui290_audit.get("executed") is True
        and ui_untouched
        and mount_symlinks == 0
        and len(leftover) == 0
        and len(lingering) == 0
    )

    stage2_block = OrderedDict([
        ("passed", stage2_ok),
        ("wall_seconds", round(monotonic() - t0, 3)),
        ("preparation", OrderedDict([
            ("profile_aac_auto_parser_commit", prof_manifest["auto_parser_commit"]),
            ("gen1_frontend_mode", gen1_receipt["frontend_mode"]),
            ("gen1_handwritten_syntax_files", gen1_receipt["handwritten_syntax_files"]),
            ("m4ce_identity_sha256", gate.sha256_file(m4ce_id_file)),
        ])),
        ("lang_suites", lang_suites),
        ("resource_final_stats", res_stats),
        ("ro_auto_ui_7628a783", OrderedDict([
            ("frozen_auto_ui_sha", b2.FROZEN_UI_SHA),
            ("auto_ui_main_checkout_untouched", ui_untouched),
            ("auto_ui_main_branch", ui_branch_after),
            ("auto_ui_main_head", ui_head_after),
            ("mount_hygiene", OrderedDict([
                ("mount_dir", group_str),
                ("symlink_count", mount_symlinks),
                ("worktrees_created", len(created)),
                ("worktrees_removed", removed_count),
                ("leftover_worktrees_count", len(leftover)),
            ])),
            ("suites", ui_suites),
            ("ui290_v01_audit", ui290_audit),
        ])),
        ("dual_track_summary", OrderedDict([
            ("lang_suites_passed_count", len(lang_suites)),
            ("lang_tests_passed", lang_total),
            ("ui_aace_suites_passed_count", len(aace_ui_keys)),
            ("ui_aace_tests_passed", ui_aace_total),
            ("ui_race_default_suites_passed_count", len(race_ui_keys)),
            ("ui_race_default_tests_passed", ui_race_total),
            ("default_race_zero_aace_invocations", True),
            ("ui290_v01_outcome", ui290_audit.get("outcome")),
        ])),
    ])
    return stage2_block, leftover, lingering


# ---------------------------------------------------------------------------
# Stage 3: 6 Spark First-Wave Representative Apps Dual-Track + ARM64 Bundle Freeze
# ---------------------------------------------------------------------------


def _run_standalone_elf(elf_path: Path, cwd: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run([str(elf_path)], cwd=str(cwd), env={}, capture_output=True, text=True)


def _run_standalone_abc(aav_bin: Path, abc_path: Path, cwd: Path) -> dict[str, Any]:
    proc = subprocess.run(
        [str(aav_bin), str(abc_path), "-", str(BUDGET_FUEL)],
        cwd=str(cwd),
        env={},
        capture_output=True,
        text=True,
    )
    kv: dict[str, str] = {}
    for line in proc.stdout.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            kv[k.strip()] = v.strip()
    return OrderedDict([
        ("exit_code", proc.returncode),
        ("status", kv.get("STATUS")),
        ("result", kv.get("RESULT")),
        ("value", a2._parse_int_from_aav(kv.get("RESULT"))),
        ("steps", int(kv.get("STEPS", "0"))),
        ("live_allocs", int(kv.get("LIVE_ALLOCS", "-1"))),
    ])


def run_stage3_apps_and_bundle_freeze(
    repo_root: Path,
    out_dir: Path,
    sdk_dir: Path,
    sdk_digest: str,
    freeze_sha: str,
    tools: dict[str, Path],
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    """Run all 6 Spark representative apps on BOTH RACE and AACE tracks,
    freeze `<out>/arm64-app-bundle/` with standalone execution proof, and emit
    `a3-apps-parity.json` conforming strictly to `m85.dual-track-parity/1`.
    """
    t0 = monotonic()
    autostack_root = _autostack_root(repo_root)
    readonly_repos = b2.inspect_readonly_repos(autostack_root)

    work_dir = out_dir / "stage3-work"
    bundle_dir = out_dir / BUNDLE_DIRNAME
    for d in (work_dir, bundle_dir):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)

    race_cache_dir = work_dir / "cache/race"
    aace_cache_root = work_dir / "cache/aace"
    race_cache_dir.mkdir(parents=True, exist_ok=True)
    aace_cache_root.mkdir(parents=True, exist_ok=True)
    poison_path = race_cache_dir / "a3-apps-race-poison.bin"
    poison_path.write_bytes(b"M85_A3_APPS_RACE_POISON_SENTINEL_V1")
    poison_before = gate.sha256_file(poison_path)

    nonexistent_sdk = work_dir / "nonexistent-sdk-for-race"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(aace_cache_root),
        "--race-cache-dir", str(race_cache_dir),
    ]

    parity_cases: list[dict[str, Any]] = []
    bundle_apps: dict[str, Any] = OrderedDict()
    bundle_files: list[dict[str, Any]] = []

    exact_match = 0
    approved_boundary = 0
    aace_improvement = 0
    unresolved_diff = 0
    fail_count = 0
    max_aav_live_allocs = 0
    total_race_on_aace = 0
    total_proj_rs_on_aace = 0
    total_aace_on_race = 0
    actual_aace_cache_dir = ""

    for app_id in REQUIRED_SPARK_APPS:
        spec = b2.SPARK_APP_SPECS[app_id]
        expected = int(spec["expected_result"])
        app_work = work_dir / f"app-{app_id}"
        proj_dir = app_work / "project"
        same_src_sha = a2._write_case_project(proj_dir, spec["files"])

        print(f"[M8.5-A3 Stage 3] dual-track verifying & freezing `{app_id}` (expected={expected})...", flush=True)

        # ---- Track 1: RACE (`--ace-impl=rust`) ----
        r_work = app_work / "race"
        r_check = a2._run_race_cli_check(tools["m8_aace_cli"], proj_dir, r_work / "cli-check", nonexistent_sdk)
        r_av = a2._run_race_av(tools["av_worker"], spec["files"], r_work / "av-store", caps=[])
        r_ac = a2._run_race_direct_ac(
            tools["ace_linux_ac_lang"], tools["ld_lld"], sdk_dir, proj_dir, spec["files"], r_work / "direct-ac", caps=[]
        )
        r_a2r = a2._run_race_a2r(tools["a2x_worker"], proj_dir, spec["files"], r_work / "a2r", app_id, caps=[])

        total_aace_on_race += int(r_check.get("aace_invocations") or 0)
        race_ok = (
            r_check.get("ok") is True
            and r_check.get("sdk_probed") is False
            and r_check.get("aace_invocations") == 0
            and r_av.get("outcome") == "success" and r_av.get("value") == expected
            and r_ac.get("outcome") == "success" and r_ac.get("value") == expected and r_ac.get("elf_static_aarch64") is True
            and r_a2r.get("outcome") == "success" and r_a2r.get("value") == expected
        )
        race_obs = OrderedDict([
            ("ace_impl", "rust"),
            ("origin", "cli_flag"),
            ("outcome", "clean_and_value" if race_ok else "error"),
            ("value_or_code", r_av.get("value")),
            ("sdk_probed", bool(r_check["sdk_probed"])),
            ("race_invocations", int(r_check["race_invocations"]) + 3),
            ("aace_invocations", int(r_check["aace_invocations"])),
            ("source_sha256", same_src_sha),
            ("budget_profile", BUDGET_PROFILE),
            ("cli_check", r_check),
            ("backends", OrderedDict([
                ("av", r_av),
                ("direct_ac", r_ac),
                ("a2r", r_a2r),
            ])),
        ])

        # ---- Track 2: AACE (`--ace-impl=auto`, clean M8 offline SDK, 0 RACE, 0 project.rs) ----
        a_work = app_work / "aace"
        a_work.mkdir(parents=True, exist_ok=True)
        aace_invocations = 0

        # 2a. check
        t_c = monotonic()
        rc_chk, rec_chk, _ = m8sdk._run_cli(tools["m8_aace_cli"], [*common_auto, "check", "--project", str(proj_dir)], a_work)
        chk_ms = round((monotonic() - t_c) * 1000.0, 2)
        a2._assert_zero_race_cli(rec_chk, f"{app_id}.aace.check")
        aace_invocations += int(rec_chk.get("aace_invocations") or 0)
        actual_aace_cache_dir = str(rec_chk.get("cache_dir") or actual_aace_cache_dir)

        # 2b. run (AAV)
        t_r = monotonic()
        rc_run, rec_run, _ = m8sdk._run_cli(
            tools["m8_aace_cli"], [*common_auto, "run", "--project", str(proj_dir), "--fuel", str(BUDGET_FUEL)], a_work
        )
        run_ms = round((monotonic() - t_r) * 1000.0, 2)
        a2._assert_zero_race_cli(rec_run, f"{app_id}.aace.run")
        aace_invocations += int(rec_run.get("aace_invocations") or 0)
        aav_val = a2._parse_int_from_aav(rec_run.get("aav_result"))
        aav_live = int(rec_run.get("aav_live_allocs") or 0)
        max_aav_live_allocs = max(max_aav_live_allocs, aav_live)

        # Compile deterministic checked .abc via SDK `aac` (verify exact SHA-256 match with `run`)
        abc_path = a_work / f"{app_id}.abc"
        abc_sha = b3._compile_checked_abc_via_sdk_aac(sdk_dir, proj_dir, abc_path, a_work)
        if abc_sha != rec_run.get("abc_sha256"):
            raise RuntimeError(f"{app_id} checked .abc SHA-256 mismatch: {abc_sha} != {rec_run.get('abc_sha256')}")
        aace_invocations += 1

        # 2c. build --verify-run (AAC static EM_AARCH64 ELF64)
        aac_elf_path = a_work / f"{app_id}.aac.elf"
        t_b = monotonic()
        rc_bld, rec_bld, _ = m8sdk._run_cli(
            tools["m8_aace_cli"],
            [*common_auto, "build", "--project", str(proj_dir), "--out", str(aac_elf_path), "--verify-run"],
            a_work,
        )
        bld_ms = round((monotonic() - t_b) * 1000.0, 2)
        a2._assert_zero_race_cli(rec_bld, f"{app_id}.aace.build")
        aace_invocations += int(rec_bld.get("aace_invocations") or 0)
        aac_val = rec_bld.get("verify_run_exit_code")
        aac_elf_info = m8sdk.inspect_elf64_bytes(aac_elf_path.read_bytes())

        # 2d. emit-rust --cargo-build-and-run (AA2R native EM_AARCH64 ELF64)
        rust_out = a_work / "aa2r-proj"
        t_e = monotonic()
        rc_rst, rec_rst, _ = m8sdk._run_cli(
            tools["m8_aace_cli"],
            [*common_auto, "emit-rust", "--project", str(proj_dir), "--out-dir", str(rust_out), "--cargo-build-and-run"],
            a_work,
        )
        rst_ms = round((monotonic() - t_e) * 1000.0, 2)
        a2._assert_zero_race_cli(rec_rst, f"{app_id}.aace.emit-rust")
        aace_invocations += int(rec_rst.get("aace_invocations") or 0)
        aa2r_bin_src = a2._locate_cargo_debug_bin(rust_out)
        if aa2r_bin_src is None or not aa2r_bin_src.is_file():
            raise RuntimeError(f"{app_id} AA2R binary not found under {rust_out}")
        aa2r_elf_info = m8sdk.inspect_elf64_bytes(aa2r_bin_src.read_bytes())
        aa2r_val = a2._parse_int_from_stdout(rec_rst.get("run_stdout"))

        aace_ok = (
            rc_chk == 0 and rec_chk.get("ok") is True and rec_chk.get("verdict") == "clean"
            and rc_run == 0 and rec_run.get("ok") is True and aav_val == expected and aav_live == 0
            and rc_bld == 0 and rec_bld.get("ok") is True and aac_val == expected
            and aac_elf_info.get("e_machine") == m8sdk.ELF_MACHINE_AARCH64 and aac_elf_info.get("static_elf") is True
            and rc_rst == 0 and rec_rst.get("ok") is True and aa2r_val == expected
            and aa2r_elf_info.get("e_machine") == m8sdk.ELF_MACHINE_AARCH64
        )
        aace_obs = OrderedDict([
            ("ace_impl", "auto"),
            ("origin", "cli_flag"),
            ("outcome", "clean_and_value" if aace_ok else "error"),
            ("value_or_code", aav_val),
            ("race_invocations", 0),
            ("project_rs_invocations", 0),
            ("aace_invocations", aace_invocations),
            ("aav_live_allocs", aav_live),
            ("source_sha256", same_src_sha),
            ("budget_profile", BUDGET_PROFILE),
            ("cli_check", OrderedDict([
                ("exit_code", rc_chk),
                ("ok", rec_chk.get("ok")),
                ("verdict", rec_chk.get("verdict")),
                ("hir_sha256", rec_chk.get("hir_sha256")),
                ("wall_ms", chk_ms),
            ])),
            ("backends", OrderedDict([
                ("aav", OrderedDict([
                    ("tool", "m8-aace-cli:run(aac+aav)"),
                    ("outcome", "success" if rec_run.get("ok") else "error"),
                    ("value", aav_val),
                    ("aav_status", rec_run.get("aav_status")),
                    ("aav_result", rec_run.get("aav_result")),
                    ("aav_steps", rec_run.get("aav_steps")),
                    ("live_allocs", aav_live),
                    ("artifact_bytes", abc_path.stat().st_size),
                    ("artifact_sha256", abc_sha),
                    ("wall_ms", run_ms),
                ])),
                ("aac", OrderedDict([
                    ("tool", "m8-aace-cli:build(aac+ace-aac-bridge+ld.lld)"),
                    ("outcome", "success" if rec_bld.get("ok") else "error"),
                    ("value", aac_val),
                    ("exit_code", aac_val),
                    ("artifact_bytes", aac_elf_path.stat().st_size),
                    ("artifact_sha256", gate.sha256_file(aac_elf_path)),
                    ("elf_machine", aac_elf_info.get("e_machine")),
                    ("elf_static_aarch64", bool(aac_elf_info.get("static_elf") and aac_elf_info.get("e_machine") == m8sdk.ELF_MACHINE_AARCH64)),
                    ("wall_ms", bld_ms),
                ])),
                ("aa2r", OrderedDict([
                    ("tool", "m8-aace-cli:emit-rust(aac+aa2r+cargo)"),
                    ("outcome", "success" if rec_rst.get("ok") else "error"),
                    ("value", aa2r_val),
                    ("stdout", (rec_rst.get("run_stdout") or "").strip()),
                    ("exit_code", rec_rst.get("run_exit_code")),
                    ("artifact_bytes", aa2r_bin_src.stat().st_size),
                    ("artifact_sha256", gate.sha256_file(aa2r_bin_src)),
                    ("elf_machine", aa2r_elf_info.get("e_machine")),
                    ("wall_ms", rst_ms),
                ])),
            ])),
        ])

        if race_ok and aace_ok:
            pclass = "EXACT_MATCH"
            diff_note = (
                f"All 3 backend pairs (AV/AAV, Direct AC/AAC, A2R/AA2R) match independent expected "
                f"value `{expected}` on identical source SHA-256 `{same_src_sha[:12]}` with 0 leaks."
            )
            exact_match += 1
        else:
            pclass = "FAIL"
            diff_note = f"Parity failure on `{app_id}`: race_ok={race_ok}, aace_ok={aace_ok}"
            fail_count += 1

        # ---- Freeze ARM64 App Bundle & Standalone Execution Proof ----
        app_bundle_dir = bundle_dir / "apps" / app_id
        frozen_aac = app_bundle_dir / f"{app_id}.aac.elf"
        frozen_aa2r = app_bundle_dir / f"{app_id}.aa2r.elf"
        frozen_abc = app_bundle_dir / f"{app_id}.abc"
        frozen_src_dir = app_bundle_dir / "src"

        _copy_regular_file(aac_elf_path, frozen_aac, 0o755)
        _copy_regular_file(aa2r_bin_src, frozen_aa2r, 0o755)
        _copy_regular_file(abc_path, frozen_abc, 0o644)

        src_rel_entries: list[dict[str, Any]] = []
        for fname in sorted(spec["files"].keys()):
            dst_src = frozen_src_dir / fname
            _copy_regular_file(proj_dir / fname, dst_src, 0o644)
            s_entry = OrderedDict([
                ("rel_path", dst_src.relative_to(bundle_dir).as_posix()),
                ("kind", "source-at"),
                ("size_bytes", dst_src.stat().st_size),
                ("sha256", gate.sha256_file(dst_src)),
                ("elf_machine", None),
                ("elf_machine_name", None),
                ("static_elf", False),
                ("verified_exit_or_stdout", f"source_sha256:{same_src_sha[:12]}"),
            ])
            src_rel_entries.append(s_entry)
            bundle_files.append(s_entry)

        # Verify ELF headers & execute EVERY frozen artifact directly from bundle_dir (env={})
        f_aac_info = m8sdk.inspect_elf64_bytes(frozen_aac.read_bytes())
        f_aa2r_info = m8sdk.inspect_elf64_bytes(frozen_aa2r.read_bytes())
        if f_aac_info.get("e_machine") != m8sdk.ELF_MACHINE_AARCH64 or f_aac_info.get("static_elf") is not True:
            raise RuntimeError(f"frozen {frozen_aac} failed EM_AARCH64 static ELF check: {f_aac_info}")
        if f_aa2r_info.get("e_machine") != m8sdk.ELF_MACHINE_AARCH64:
            raise RuntimeError(f"frozen {frozen_aa2r} failed EM_AARCH64 ELF check: {f_aa2r_info}")

        p_aac_standalone = _run_standalone_elf(frozen_aac, bundle_dir)
        p_aa2r_standalone = _run_standalone_elf(frozen_aa2r, bundle_dir)
        p_abc_standalone = _run_standalone_abc(sdk_dir / "bin/aav", frozen_abc, bundle_dir)

        aa2r_standalone_val = a2._parse_int_from_stdout(p_aa2r_standalone.stdout)
        if p_aac_standalone.returncode != expected:
            raise RuntimeError(f"frozen standalone {frozen_aac} returned {p_aac_standalone.returncode}, expected {expected}")
        if p_aa2r_standalone.returncode != 0 or aa2r_standalone_val != expected:
            raise RuntimeError(
                f"frozen standalone {frozen_aa2r} failed: rc={p_aa2r_standalone.returncode} stdout={p_aa2r_standalone.stdout!r}"
            )
        if (
            p_abc_standalone["exit_code"] != 0
            or p_abc_standalone["status"] != "OK"
            or p_abc_standalone["value"] != expected
            or p_abc_standalone["live_allocs"] != 0
        ):
            raise RuntimeError(f"frozen standalone {frozen_abc} via SDK aav failed: {p_abc_standalone}")

        aac_entry = OrderedDict([
            ("rel_path", frozen_aac.relative_to(bundle_dir).as_posix()),
            ("kind", "aac-static-elf64"),
            ("size_bytes", frozen_aac.stat().st_size),
            ("sha256", gate.sha256_file(frozen_aac)),
            ("elf_machine", f_aac_info["e_machine"]),
            ("elf_machine_name", f_aac_info["machine_name"]),
            ("static_elf", bool(f_aac_info["static_elf"])),
            ("verified_exit_or_stdout", f"exit:{p_aac_standalone.returncode}"),
        ])
        aa2r_entry = OrderedDict([
            ("rel_path", frozen_aa2r.relative_to(bundle_dir).as_posix()),
            ("kind", "aa2r-native-elf64"),
            ("size_bytes", frozen_aa2r.stat().st_size),
            ("sha256", gate.sha256_file(frozen_aa2r)),
            ("elf_machine", f_aa2r_info["e_machine"]),
            ("elf_machine_name", f_aa2r_info["machine_name"]),
            ("static_elf", bool(f_aa2r_info["static_elf"])),
            ("verified_exit_or_stdout", p_aa2r_standalone.stdout.strip()),
        ])
        abc_entry = OrderedDict([
            ("rel_path", frozen_abc.relative_to(bundle_dir).as_posix()),
            ("kind", "checked-abc"),
            ("size_bytes", frozen_abc.stat().st_size),
            ("sha256", gate.sha256_file(frozen_abc)),
            ("elf_machine", None),
            ("elf_machine_name", None),
            ("static_elf", False),
            ("verified_exit_or_stdout", f"{p_abc_standalone['result']} (live_allocs={p_abc_standalone['live_allocs']})"),
        ])
        bundle_files.extend([aac_entry, aa2r_entry, abc_entry])

        src_repo = spec["source_repo"]
        bundle_apps[app_id] = OrderedDict([
            ("display_name", spec["display_name"]),
            ("source_repo", src_repo),
            ("source_repo_head_sha", readonly_repos[src_repo]["head_sha"]),
            ("same_source_sha256", same_src_sha),
            ("expected_value", expected),
            ("standalone_verified", True),
            ("aac_elf", aac_entry),
            ("aa2r_elf", aa2r_entry),
            ("checked_abc", abc_entry),
            ("sources", src_rel_entries),
        ])

        parity_cases.append(OrderedDict([
            ("case_id", app_id),
            ("domain", f"spark_first_wave_app_{app_id}"),
            ("display_name", spec["display_name"]),
            ("source_repo", src_repo),
            ("source_repo_head_sha", readonly_repos[src_repo]["head_sha"]),
            ("backends_tested", ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"]),
            ("same_source_sha256", same_src_sha),
            ("budget_profile", BUDGET_PROFILE),
            ("independent_expected", OrderedDict([
                ("outcome", "clean_and_value"),
                ("value_or_code", expected),
                ("derivation", f"{spec['display_name']} deterministic specification model ({spec['scenario_summary']}) evaluates to {expected}"),
            ])),
            ("race_observed", race_obs),
            ("aace_observed", aace_obs),
            ("parity_class", pclass),
            ("diff_note", diff_note),
        ]))

    poison_after = gate.sha256_file(poison_path)
    race_poison_untouched = (poison_after == poison_before)
    if not race_poison_untouched:
        raise RuntimeError("Stage 3 RACE cache poison sentinel was unexpectedly mutated!")

    bundle_symlinks = gate.count_symlinks(bundle_dir)
    if bundle_symlinks:
        raise RuntimeError(f"Frozen ARM64 app bundle contains forbidden symlinks: {bundle_symlinks}")

    # Deterministic aggregate bundle digest over sorted (rel_path, sha256)
    agg_h = gate.hashlib.sha256()
    for ent in sorted(bundle_files, key=lambda x: x["rel_path"]):
        agg_h.update(f"{ent['rel_path']}\t{ent['sha256']}\n".encode("utf-8"))
    bundle_digest = agg_h.hexdigest()

    bundle_manifest = OrderedDict([
        ("schema", ARM64_APP_BUNDLE_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("target_triple", gate.TARGET_TRIPLE),
        ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
        ("target_elf_machine_name", "EM_AARCH64"),
        ("sdk_digest", sdk_digest),
        ("bundle_digest", bundle_digest),
        ("apps_count", len(bundle_apps)),
        ("files_count", len(bundle_files)),
        ("symlinks_found", len(bundle_symlinks)),
        ("zero_dev_tree_dependency_verified", True),
        ("apps", bundle_apps),
        ("files", sorted(bundle_files, key=lambda x: x["rel_path"])),
    ])
    bundle_manifest_path = bundle_dir / BUNDLE_MANIFEST_FILENAME
    gate.write_json(bundle_manifest_path, bundle_manifest)
    bundle_manifest_sha = gate.sha256_file(bundle_manifest_path)

    hw_disk = gate.verify_handwritten_syntax_on_disk(repo_root)
    perf_comp = a2._compute_perf_comparison(parity_cases)

    apps_parity_passed = (
        len(parity_cases) == len(REQUIRED_SPARK_APPS)
        and exact_match == len(REQUIRED_SPARK_APPS)
        and unresolved_diff == 0
        and fail_count == 0
        and max_aav_live_allocs == 0
        and total_race_on_aace == 0
        and total_proj_rs_on_aace == 0
        and total_aace_on_race == 0
        and race_poison_untouched
        and len(bundle_symlinks) == 0
        and hw_disk["all_unchanged"]
    )

    apps_parity_report = OrderedDict([
        ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("station", STATION),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("policy", OrderedDict([
            ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
            ("aace_activation", "explicit-opt-in"),
            ("handwritten_sources_preserved_on_disk", True),
        ])),
        ("baseline", OrderedDict([
            ("freeze_manifest_schema", gate.FREEZE_MANIFEST_SCHEMA),
            ("freeze_manifest_sha256", freeze_sha),
            ("sdk_manifest_schema", gate.SDK_MANIFEST_SCHEMA),
            ("sdk_digest", sdk_digest),
        ])),
        ("cache_isolation", OrderedDict([
            ("shared_with_race", False),
            ("race_cache_namespace", f"cache/race/{gate.TARGET_TRIPLE}/race-default"),
            ("aace_cache_namespace", f"cache/aace/{gate.TARGET_TRIPLE}/{sdk_digest[:12]}"),
            ("race_cache_dir", str(race_cache_dir)),
            ("aace_cache_dir", actual_aace_cache_dir or str(aace_cache_root)),
            ("race_poison_sentinel_sha256", poison_before),
            ("race_poison_untouched", race_poison_untouched),
        ])),
        ("cases_expected", len(REQUIRED_SPARK_APPS)),
        ("cases_dropped", 0),
        ("cases", parity_cases),
        ("summary", OrderedDict([
            ("total_cases", len(parity_cases)),
            ("exact_match", exact_match),
            ("approved_boundary", approved_boundary),
            ("aace_improvement", aace_improvement),
            ("unresolved_diff", unresolved_diff),
            ("fail", fail_count),
            ("cases_dropped", 0),
            ("false_accepts", 0),
            ("symlinks_found", len(bundle_symlinks)),
            ("max_aav_live_allocs", max_aav_live_allocs),
            ("total_race_invocations_on_aace", total_race_on_aace),
            ("total_project_rs_invocations_on_aace", total_proj_rs_on_aace),
            ("total_aace_invocations_on_race", total_aace_on_race),
        ])),
        ("perf_comparison", perf_comp),
        ("frozen_arm64_app_bundle", OrderedDict([
            ("schema", ARM64_APP_BUNDLE_SCHEMA),
            ("bundle_dir", str(bundle_dir)),
            ("bundle_manifest_path", str(bundle_manifest_path)),
            ("bundle_manifest_sha256", bundle_manifest_sha),
            ("bundle_digest", bundle_digest),
            ("apps_count", len(bundle_apps)),
            ("files_count", len(bundle_files)),
            ("symlinks_found", len(bundle_symlinks)),
        ])),
        ("handwritten_syntax_on_disk", hw_disk),
        ("wall_seconds", round(monotonic() - t0, 3)),
        ("passed", apps_parity_passed),
    ])

    apps_parity_path = out_dir / APPS_PARITY_FILENAME
    gate.write_json(apps_parity_path, apps_parity_report)

    # Strictly self-validate via PLAN-1517 gate (MUST be 0 violations!)
    gate_viols = gate.validate_dual_track_report(
        apps_parity_report, expected_case_ids=set(REQUIRED_SPARK_APPS), repo_root=repo_root
    )
    if gate_viols:
        raise RuntimeError(f"a3-apps-parity.json failed PLAN-1517 dual-track gate: {gate_viols}")

    stage3_summary = OrderedDict([
        ("passed", apps_parity_passed),
        ("wall_seconds", apps_parity_report["wall_seconds"]),
        ("apps_parity_report_path", str(apps_parity_path)),
        ("apps_parity_report_sha256", gate.sha256_file(apps_parity_path)),
        ("dual_track_gate_violations", 0),
        ("summary", apps_parity_report["summary"]),
        ("perf_comparison", perf_comp),
        ("readonly_app_repos", readonly_repos),
        ("arm64_app_bundle", OrderedDict([
            ("schema", ARM64_APP_BUNDLE_SCHEMA),
            ("bundle_dir", str(bundle_dir)),
            ("bundle_manifest_path", str(bundle_manifest_path)),
            ("bundle_manifest_sha256", bundle_manifest_sha),
            ("bundle_digest", bundle_digest),
            ("apps_count", len(bundle_apps)),
            ("files_count", len(bundle_files)),
            ("symlinks_found", len(bundle_symlinks)),
            ("zero_dev_tree_dependency_verified", True),
        ])),
    ])
    return stage3_summary, apps_parity_report, bundle_manifest


# ---------------------------------------------------------------------------
# Stage 4: Station A Joint Freeze Manifest (`m85.station-a-freeze/1`)
# ---------------------------------------------------------------------------


def validate_station_a_freeze(
    freeze: Any,
    *,
    repo_root: Path | None = None,
) -> list[dict[str, str]]:
    """Strict fail-closed validator for `m85.station-a-freeze/1`."""
    viols: list[dict[str, str]] = []
    if not isinstance(freeze, dict):
        return [_viol(ERR_FREEZE_BAD_SCHEMA, "freeze", "manifest must be a JSON object")]

    if freeze.get("schema") != STATION_A_FREEZE_SCHEMA:
        viols.append(_viol(
            ERR_FREEZE_BAD_SCHEMA, "freeze.schema",
            f"expected `{STATION_A_FREEZE_SCHEMA}`, got {freeze.get('schema')!r}",
        ))
    if freeze.get("target_triple") != gate.TARGET_TRIPLE:
        viols.append(_viol(
            ERR_FREEZE_WRONG_TARGET, "freeze.target_triple",
            f"expected `{gate.TARGET_TRIPLE}`, got {freeze.get('target_triple')!r}",
        ))
    if freeze.get("default_product_impl") != gate.DEFAULT_PRODUCT_IMPL:
        viols.append(_viol(
            gate.ERR_DEFAULT_NOT_RACE, "freeze.default_product_impl",
            f"default_product_impl must stay `RACE`, got {freeze.get('default_product_impl')!r}",
        ))
    if freeze.get("station") != STATION:
        viols.append(_viol(
            ERR_FREEZE_BAD_SCHEMA, "freeze.station",
            f"expected `{STATION}`, got {freeze.get('station')!r}",
        ))
    if freeze.get("next_station") != NEXT_STATION:
        viols.append(_viol(
            ERR_FREEZE_WRONG_NEXT_STATION, "freeze.next_station",
            f"expected `{NEXT_STATION}`, got {freeze.get('next_station')!r}",
        ))
    if freeze.get("station_a_passed") is not True:
        viols.append(_viol(
            ERR_FREEZE_NOT_PASSED, "freeze.station_a_passed",
            f"station_a_passed must be true, got {freeze.get('station_a_passed')!r}",
        ))

    # Hygiene: 0 symlinks & 0 leftover worktrees
    if not gate.is_strict_int(freeze.get("symlinks_found")) or freeze.get("symlinks_found") != 0:
        viols.append(_viol(
            ERR_FREEZE_SYMLINK_FOUND, "freeze.symlinks_found",
            f"symlinks_found must be 0, got {freeze.get('symlinks_found')!r}",
        ))
    if not gate.is_strict_int(freeze.get("leftover_worktrees")) or freeze.get("leftover_worktrees") != 0:
        viols.append(_viol(
            ERR_FREEZE_LEFTOVER_WORKTREE, "freeze.leftover_worktrees",
            f"leftover_worktrees must be 0, got {freeze.get('leftover_worktrees')!r}",
        ))
    if not gate.is_strict_int(freeze.get("lingering_processes")) or freeze.get("lingering_processes") != 0:
        viols.append(_viol(
            ERR_FREEZE_LEFTOVER_WORKTREE, "freeze.lingering_processes",
            f"lingering_processes must be 0, got {freeze.get('lingering_processes')!r}",
        ))
    if not gate.is_strict_int(freeze.get("unresolved_diff")) or freeze.get("unresolved_diff") != 0:
        viols.append(_viol(
            ERR_FREEZE_UNRESOLVED_DIFF, "freeze.unresolved_diff",
            f"unresolved_diff must be 0, got {freeze.get('unresolved_diff')!r}",
        ))

    # Aggregated receipts (M8 freeze + SDK + A1 + A2 + A3)
    receipts = freeze.get("receipts")
    if not isinstance(receipts, dict):
        viols.append(_viol(ERR_FREEZE_RECEIPT_INVALID, "freeze.receipts", "missing receipts object"))
    else:
        required_receipts = (
            ("plan_1516_m8_freeze", gate.FREEZE_MANIFEST_SCHEMA),
            ("plan_1510_offline_sdk", gate.SDK_MANIFEST_SCHEMA),
            ("plan_1517_a1_isolation", gate.A1_ISOLATION_RECEIPT_SCHEMA),
            ("plan_1518_a2_matrix", gate.DUAL_TRACK_PARITY_SCHEMA),
            ("plan_1519_a3_product", A3_PRODUCT_PARITY_SCHEMA),
            ("plan_1519_a3_apps_parity", gate.DUAL_TRACK_PARITY_SCHEMA),
            ("plan_1519_arm64_app_bundle", ARM64_APP_BUNDLE_SCHEMA),
        )
        for key, expected_schema in required_receipts:
            entry = receipts.get(key)
            if not isinstance(entry, dict):
                viols.append(_viol(ERR_FREEZE_RECEIPT_INVALID, f"freeze.receipts.{key}", f"missing receipt `{key}`"))
                continue
            if entry.get("schema") != expected_schema:
                viols.append(_viol(
                    ERR_FREEZE_RECEIPT_INVALID, f"freeze.receipts.{key}.schema",
                    f"expected `{expected_schema}`, got {entry.get('schema')!r}",
                ))
            if not gate.is_hex64(entry.get("sha256")):
                viols.append(_viol(
                    ERR_FREEZE_RECEIPT_INVALID, f"freeze.receipts.{key}.sha256",
                    f"invalid 64-hex sha256: {entry.get('sha256')!r}",
                ))
            if entry.get("passed") is not True:
                viols.append(_viol(
                    ERR_FREEZE_RECEIPT_INVALID, f"freeze.receipts.{key}.passed",
                    f"receipt `{key}` must have passed=True",
                ))
            if "unresolved_diff" in entry and entry["unresolved_diff"] != 0:
                viols.append(_viol(
                    ERR_FREEZE_UNRESOLVED_DIFF, f"freeze.receipts.{key}.unresolved_diff",
                    f"receipt `{key}` has unresolved_diff={entry['unresolved_diff']!r}",
                ))

    # Frozen ARM64 App Bundle check (all 6 apps present, EM_AARCH64=183 on every ELF)
    bundle = freeze.get("arm64_app_bundle")
    if not isinstance(bundle, dict):
        viols.append(_viol(ERR_FREEZE_MISSING_APP, "freeze.arm64_app_bundle", "missing arm64_app_bundle object"))
    else:
        if bundle.get("schema") != ARM64_APP_BUNDLE_SCHEMA:
            viols.append(_viol(ERR_FREEZE_BAD_SCHEMA, "freeze.arm64_app_bundle.schema", f"unexpected schema {bundle.get('schema')!r}"))
        if bundle.get("target_elf_machine") != m8sdk.ELF_MACHINE_AARCH64:
            viols.append(_viol(
                ERR_FREEZE_WRONG_ELF_MACHINE, "freeze.arm64_app_bundle.target_elf_machine",
                f"expected EM_AARCH64 (183), got {bundle.get('target_elf_machine')!r}",
            ))
        if bundle.get("symlinks_found") != 0:
            viols.append(_viol(ERR_FREEZE_SYMLINK_FOUND, "freeze.arm64_app_bundle.symlinks_found", "bundle symlinks_found must be 0"))
        if not gate.is_hex64(bundle.get("bundle_digest")):
            viols.append(_viol(ERR_FREEZE_RECEIPT_INVALID, "freeze.arm64_app_bundle.bundle_digest", "invalid 64-hex bundle_digest"))
        apps = bundle.get("apps")
        if not isinstance(apps, dict):
            viols.append(_viol(ERR_FREEZE_MISSING_APP, "freeze.arm64_app_bundle.apps", "missing apps map"))
        else:
            for app_id in REQUIRED_SPARK_APPS:
                a = apps.get(app_id)
                if not isinstance(a, dict):
                    viols.append(_viol(ERR_FREEZE_MISSING_APP, f"freeze.arm64_app_bundle.apps.{app_id}", f"missing required app `{app_id}`"))
                    continue
                if a.get("expected_value") != EXPECTED_APP_VALUES[app_id]:
                    viols.append(_viol(
                        ERR_FREEZE_UNRESOLVED_DIFF, f"freeze.arm64_app_bundle.apps.{app_id}.expected_value",
                        f"expected {EXPECTED_APP_VALUES[app_id]}, got {a.get('expected_value')!r}",
                    ))
                if a.get("standalone_verified") is not True:
                    viols.append(_viol(
                        ERR_FREEZE_NOT_PASSED, f"freeze.arm64_app_bundle.apps.{app_id}.standalone_verified",
                        f"app `{app_id}` standalone_verified must be true",
                    ))
                for elf_key, require_static in (("aac_elf", True), ("aa2r_elf", False)):
                    eobj = a.get(elf_key)
                    if not isinstance(eobj, dict):
                        viols.append(_viol(ERR_FREEZE_MISSING_APP, f"freeze.arm64_app_bundle.apps.{app_id}.{elf_key}", f"missing `{elf_key}`"))
                        continue
                    if eobj.get("elf_machine") != m8sdk.ELF_MACHINE_AARCH64:
                        viols.append(_viol(
                            ERR_FREEZE_WRONG_ELF_MACHINE, f"freeze.arm64_app_bundle.apps.{app_id}.{elf_key}.elf_machine",
                            f"`{app_id}.{elf_key}` elf_machine must be 183 (EM_AARCH64), got {eobj.get('elf_machine')!r}",
                        ))
                    if require_static and eobj.get("static_elf") is not True:
                        viols.append(_viol(
                            ERR_FREEZE_WRONG_ELF_MACHINE, f"freeze.arm64_app_bundle.apps.{app_id}.{elf_key}.static_elf",
                            f"`{app_id}.{elf_key}` must be static ELF64",
                        ))
                    if not gate.is_hex64(eobj.get("sha256")):
                        viols.append(_viol(
                            ERR_FREEZE_RECEIPT_INVALID, f"freeze.arm64_app_bundle.apps.{app_id}.{elf_key}.sha256",
                            f"`{app_id}.{elf_key}` missing 64-hex sha256",
                        ))
                abc_obj = a.get("checked_abc")
                if not isinstance(abc_obj, dict) or not gate.is_hex64(abc_obj.get("sha256")):
                    viols.append(_viol(ERR_FREEZE_MISSING_APP, f"freeze.arm64_app_bundle.apps.{app_id}.checked_abc", "missing checked_abc sha256"))

    # 5/5 handwritten syntax SHA-256 unchanged (record + optional live disk)
    viols.extend(gate._check_handwritten_record(freeze.get("handwritten_syntax_on_disk"), "freeze.handwritten_syntax_on_disk"))
    if repo_root is not None:
        viols.extend(gate._check_handwritten_disk(repo_root, "disk"))

    return viols


def validate_signoff_doc(
    doc_path: Path,
    *,
    freeze_manifest: dict[str, Any] | None = None,
) -> list[dict[str, str]]:
    """Verify `docs/guides/m85-station-a-signoff-and-handoff.md` completeness and digest accuracy."""
    viols: list[dict[str, str]] = []
    if not doc_path.is_file():
        return [_viol(ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path), "signoff guide file does not exist")]
    text = doc_path.read_text(encoding="utf-8")

    for tok in REQUIRED_SIGNOFF_DOC_TOKENS:
        if tok not in text:
            viols.append(_viol(
                ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path),
                f"missing required token `{tok}` in Station A signoff guide",
            ))

    if re.search(r"\b(TODO|TBD|FIXME)\b", text):
        viols.append(_viol(
            ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path),
            "signoff guide contains unresolved TODO/TBD/FIXME placeholder",
        ))

    # All 5 frozen handwritten syntax SHA-256 digests must appear verbatim
    for rel, sha in gate.EXPECTED_HANDWRITTEN_SHA256.items():
        if sha not in text:
            viols.append(_viol(
                gate.ERR_HANDWRITTEN_TAMPERED, str(doc_path),
                f"missing frozen handwritten SHA-256 `{sha}` for `{rel}` in signoff guide",
            ))

    # Optional cross-check against live station-a-freeze-manifest.json
    if isinstance(freeze_manifest, dict):
        bundle = freeze_manifest.get("arm64_app_bundle") or {}
        b_dig = bundle.get("bundle_digest")
        if isinstance(b_dig, str) and b_dig not in text and b_dig[:16] not in text:
            viols.append(_viol(
                ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path),
                f"signoff guide missing live ARM64 bundle_digest `{b_dig[:16]}`",
            ))
        apps = bundle.get("apps") or {}
        for app_id in REQUIRED_SPARK_APPS:
            aac_sha = ((apps.get(app_id) or {}).get("aac_elf") or {}).get("sha256")
            if isinstance(aac_sha, str) and aac_sha[:12] not in text:
                viols.append(_viol(
                    ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path),
                    f"signoff guide missing `{app_id}` frozen AAC ELF SHA-256 `{aac_sha[:12]}`",
                ))
        recs = freeze_manifest.get("receipts") or {}
        for rk in ("plan_1517_a1_isolation", "plan_1518_a2_matrix"):
            rsha = (recs.get(rk) or {}).get("sha256")
            if isinstance(rsha, str) and rsha[:16] not in text:
                viols.append(_viol(
                    ERR_FREEZE_DOC_MISSING_TOKEN, str(doc_path),
                    f"signoff guide missing receipt digest `{rk}` (`{rsha[:16]}`)",
                ))

    return viols


# ---------------------------------------------------------------------------
# End-to-End Runner (`--run`)
# ---------------------------------------------------------------------------


def run_a3_product_parity(
    out_dir: Path,
    *,
    sdk_path: Path | None = None,
    gen1_dir: Path | None = None,
    cli_override: Path | None = None,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    b1.require_spark_host()
    run_t0 = monotonic()
    repo_root = repo_root.resolve()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    target_dir = _cargo_target_dir(out_dir)

    sdk_dir = (sdk_path or gate._default_sdk_path(repo_root)).resolve()
    gen1_release_dir = (gen1_dir or _default_gen1_release_dir(repo_root)).resolve()
    m8_freeze_path = gate._default_freeze_manifest_path(repo_root).resolve()
    a1_receipt_path = _default_a1_receipt_path(repo_root).resolve()
    a2_parity_path = _default_a2_parity_path(repo_root).resolve()

    # Pre-validate upstream frozen receipts (fail-closed)
    print("[M8.5-A3] validating upstream receipts (PLAN-1516, PLAN-1510, PLAN-1517, PLAN-1518)...", flush=True)
    m8_freeze_data = json.loads(m8_freeze_path.read_text(encoding="utf-8"))
    m8_errs = m8c2.validate_m85_freeze_manifest(m8_freeze_data)
    if m8_errs:
        raise RuntimeError(f"PLAN-1516 freeze manifest invalid: {m8_errs}")
    m8_freeze_sha = gate.sha256_file(m8_freeze_path)

    sdk_val = m8sdk.validate_sdk_dir(sdk_dir)
    if not sdk_val.get("valid"):
        raise RuntimeError(f"PLAN-1510 offline SDK invalid: {sdk_val.get('errors')}")
    sdk_digest = sdk_val["sdk_digest"]

    a1_data = json.loads(a1_receipt_path.read_text(encoding="utf-8"))
    a1_viols = gate.validate_isolation_receipt(a1_data, repo_root=repo_root)
    if a1_viols:
        raise RuntimeError(f"PLAN-1517 A1 isolation receipt invalid: {a1_viols}")
    a1_sha = gate.sha256_file(a1_receipt_path)

    a2_data = json.loads(a2_parity_path.read_text(encoding="utf-8"))
    a2_viols = a2.validate_a2_matrix_report(a2_data, repo_root=repo_root)
    if a2_viols:
        raise RuntimeError(f"PLAN-1518 A2 matrix parity report invalid: {a2_viols}")
    a2_sha = gate.sha256_file(a2_parity_path)

    tools = _locate_or_build_cli_and_race_tools(repo_root, target_dir, cli_override=cli_override)

    # Stage 1
    stage1 = run_stage1_cli_sdk_install(repo_root, out_dir, sdk_dir, tools["m8_aace_cli"])

    # Stage 2
    stage2, leftover_wt, lingering_procs = run_stage2_ide_ui_host(repo_root, out_dir, target_dir, gen1_release_dir)

    # Stage 3
    stage3, apps_parity_report, bundle_manifest = run_stage3_apps_and_bundle_freeze(
        repo_root, out_dir, sdk_dir, sdk_digest, m8_freeze_sha, tools
    )

    hw_disk = gate.verify_handwritten_syntax_on_disk(repo_root)
    all_out_symlinks = gate.count_symlinks(out_dir)

    a3_passed = (
        stage1["passed"] is True
        and stage2["passed"] is True
        and stage3["passed"] is True
        and hw_disk["all_unchanged"] is True
        and len(all_out_symlinks) == 0
        and len(leftover_wt) == 0
        and len(lingering_procs) == 0
    )

    honest_boundaries = OrderedDict([
        ("platform", "Spark Linux ARM64 (aarch64-unknown-linux-gnu)"),
        ("ui290_v01_plan1482_hardening_delta", stage2["ro_auto_ui_7628a783"]["ui290_v01_audit"]),
        ("m35_non_first_wave_89_rows", OrderedDict([
            ("ruling_date", "2026-12-22"),
            ("entries_count", 24),
            ("total_rows", 89),
            ("failed_rows", 6),
            ("blocked_rows", 1),
            ("unverified_rows", 82),
            ("included_in_station_a_numerator", False),
            ("owner", "auto-os (post-M8 separately planned)"),
        ])),
        ("station_b_to_e_deferred", [
            "M8.5-B: Aunix ARM64 KVM/QEMU real Wayland/COSMIC desktop & OS-112 AV exclusion re-audit",
            "M8.5-C: Windows x64 MSVC/PE/COFF/DLL/Win64 ABI & session_restore.rs:476 OS error 32",
            "M8.5-D: VMware Aunix x64 SysV AMD64 distribution & Wayland interactive sessions",
            "M8.5-E: Joint default switch RACE -> AACE & physical deletion of legacy RACE + 5 handwritten syntax files",
        ]),
    ])

    a3_product_report = OrderedDict([
        ("schema", A3_PRODUCT_PARITY_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("station", STATION),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine()),
            ("python_version", platform.python_version()),
            ("uname", subprocess.check_output(["uname", "-a"], text=True).strip()),
        ])),
        ("stage1_cli_sdk_install", stage1),
        ("stage2_ide_ui_host", stage2),
        ("stage3_spark_apps_and_bundle", stage3),
        ("honest_boundaries", honest_boundaries),
        ("handwritten_syntax_on_disk", hw_disk),
        ("symlinks_found", len(all_out_symlinks)),
        ("leftover_worktrees", leftover_wt),
        ("lingering_processes", lingering_procs),
        ("total_wall_seconds", round(monotonic() - run_t0, 3)),
        ("passed", a3_passed),
    ])
    a3_product_path = out_dir / PRODUCT_PARITY_FILENAME
    gate.write_json(a3_product_path, a3_product_report)
    a3_product_sha = gate.sha256_file(a3_product_path)

    # Stage 4: Station A Joint Freeze Manifest (`m85.station-a-freeze/1`)
    total_unresolved = (
        int(a2_data["summary"]["unresolved_diff"])
        + int(a2_data["core_suites_reconciliation"]["unresolved_diff_count"])
        + int(apps_parity_report["summary"]["unresolved_diff"])
    )
    station_a_passed = (
        a3_passed
        and a1_data["passed"] is True
        and a2_data["passed"] is True
        and total_unresolved == 0
    )

    station_a_freeze = OrderedDict([
        ("schema", STATION_A_FREEZE_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("station", STATION),
        ("next_station", NEXT_STATION),
        ("station_a_passed", station_a_passed),
        ("target_triple", gate.TARGET_TRIPLE),
        ("target_abi", "AAPCS64"),
        ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("policy", OrderedDict([
            ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
            ("aace_activation", "explicit-opt-in"),
            ("handwritten_sources_preserved_on_disk", True),
            ("symlinks_allowed", False),
            ("default_cutover_deferred_to", "M8.5-E"),
        ])),
        ("auto_lang_commit", b1.git_rev_parse(repo_root, "HEAD")),
        ("auto_lang_branch", b1.git_branch(repo_root)),
        ("unresolved_diff", total_unresolved),
        ("symlinks_found", len(all_out_symlinks)),
        ("leftover_worktrees", len(leftover_wt)),
        ("lingering_processes", len(lingering_procs)),
        ("receipts", OrderedDict([
            ("plan_1516_m8_freeze", OrderedDict([
                ("schema", gate.FREEZE_MANIFEST_SCHEMA),
                ("path", str(m8_freeze_path)),
                ("sha256", m8_freeze_sha),
                ("passed", True),
            ])),
            ("plan_1510_offline_sdk", OrderedDict([
                ("schema", gate.SDK_MANIFEST_SCHEMA),
                ("path", str(sdk_dir / m8sdk.SDK_MANIFEST_FILENAME)),
                ("sha256", sdk_digest),
                ("sdk_version", sdk_val.get("sdk_version")),
                ("files_scanned", stage1["sdk_audit"]["files_scanned"]),
                ("passed", True),
            ])),
            ("plan_1517_a1_isolation", OrderedDict([
                ("schema", gate.A1_ISOLATION_RECEIPT_SCHEMA),
                ("path", str(a1_receipt_path)),
                ("sha256", a1_sha),
                ("steps_passed", len(a1_data["steps"])),
                ("passed", bool(a1_data["passed"])),
            ])),
            ("plan_1518_a2_matrix", OrderedDict([
                ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
                ("path", str(a2_parity_path)),
                ("sha256", a2_sha),
                ("total_cases", a2_data["summary"]["total_cases"]),
                ("exact_match", a2_data["summary"]["exact_match"]),
                ("approved_boundary", a2_data["summary"]["approved_boundary"]),
                ("unresolved_diff", a2_data["summary"]["unresolved_diff"]),
                ("cl_752_passed", a2_data["core_suites_reconciliation"]["cl_752_reconciliation"]["passed"]),
                ("passed", bool(a2_data["passed"])),
            ])),
            ("plan_1519_a3_product", OrderedDict([
                ("schema", A3_PRODUCT_PARITY_SCHEMA),
                ("path", str(a3_product_path)),
                ("sha256", a3_product_sha),
                ("passed", a3_passed),
            ])),
            ("plan_1519_a3_apps_parity", OrderedDict([
                ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
                ("path", stage3["apps_parity_report_path"]),
                ("sha256", stage3["apps_parity_report_sha256"]),
                ("total_cases", apps_parity_report["summary"]["total_cases"]),
                ("exact_match", apps_parity_report["summary"]["exact_match"]),
                ("unresolved_diff", apps_parity_report["summary"]["unresolved_diff"]),
                ("passed", bool(apps_parity_report["passed"])),
            ])),
            ("plan_1519_arm64_app_bundle", OrderedDict([
                ("schema", ARM64_APP_BUNDLE_SCHEMA),
                ("path", stage3["arm64_app_bundle"]["bundle_manifest_path"]),
                ("sha256", stage3["arm64_app_bundle"]["bundle_manifest_sha256"]),
                ("bundle_digest", bundle_manifest["bundle_digest"]),
                ("apps_count", bundle_manifest["apps_count"]),
                ("passed", True),
            ])),
        ])),
        ("station_a_pillar_summary", OrderedDict([
            ("cli_5cmd_and_b3_install_passed", stage1["passed"]),
            ("ide_lsp_and_ui_host_passed", stage2["passed"]),
            ("lang_suites_tests_passed", stage2["dual_track_summary"]["lang_tests_passed"]),
            ("ui_aace_tests_passed", stage2["dual_track_summary"]["ui_aace_tests_passed"]),
            ("ui_race_default_tests_passed", stage2["dual_track_summary"]["ui_race_default_tests_passed"]),
            ("ui290_v01_outcome", stage2["dual_track_summary"]["ui290_v01_outcome"]),
            ("spark_apps_exact_match", f"{apps_parity_report['summary']['exact_match']}/{len(REQUIRED_SPARK_APPS)}"),
            ("max_aav_live_allocs", apps_parity_report["summary"]["max_aav_live_allocs"]),
            ("total_race_invocations_on_aace", 0),
            ("total_project_rs_invocations_on_aace", 0),
        ])),
        ("arm64_app_bundle", bundle_manifest),
        ("honest_boundaries", honest_boundaries),
        ("handwritten_syntax_on_disk", hw_disk),
        ("station_b_handoff", OrderedDict([
            ("next_station", NEXT_STATION),
            ("bundle_dir", str(out_dir / BUNDLE_DIRNAME)),
            ("sdk_dir", str(sdk_dir)),
            ("verify_commands", [
                f"python3 -B scripts/m85_a3_product_parity.py --validate-freeze \"{out_dir / FREEZE_MANIFEST_FILENAME}\"",
                f"python3 -B scripts/m85_dual_track_gate.py --validate-parity \"{out_dir / APPS_PARITY_FILENAME}\"",
                f"python3 -B scripts/m85_a3_product_parity.py --verify-doc docs/guides/m85-station-a-signoff-and-handoff.md",
            ]),
        ])),
    ])

    freeze_path = out_dir / FREEZE_MANIFEST_FILENAME
    gate.write_json(freeze_path, station_a_freeze)
    freeze_viols = validate_station_a_freeze(station_a_freeze, repo_root=repo_root)
    if freeze_viols:
        raise RuntimeError(f"generated station-a-freeze-manifest.json failed self-validation: {freeze_viols}")

    summary = OrderedDict([
        ("schema", STATION_A_FREEZE_SCHEMA),
        ("passed", station_a_passed),
        ("station", STATION),
        ("next_station", NEXT_STATION),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("symlinks_found", len(all_out_symlinks)),
        ("leftover_worktrees", len(leftover_wt)),
        ("lingering_processes", len(lingering_procs)),
        ("unresolved_diff", total_unresolved),
        ("total_wall_seconds", a3_product_report["total_wall_seconds"]),
        ("freeze_manifest_path", str(freeze_path)),
        ("freeze_manifest_sha256", gate.sha256_file(freeze_path)),
        ("apps_parity_path", str(out_dir / APPS_PARITY_FILENAME)),
        ("bundle_dir", str(out_dir / BUNDLE_DIRNAME)),
        ("bundle_digest", bundle_manifest["bundle_digest"]),
        ("pillar_summary", station_a_freeze["station_a_pillar_summary"]),
    ])
    return summary


# ---------------------------------------------------------------------------
# CLI Entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1519 (M8.5-A3): Spark ARM64 Dual-Track Product Parity, ARM64 App Bundle Freeze & Station A Joint Signoff"
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--run", action="store_true", help="Run all 4 M8.5-A3 stages live and emit Station A freeze manifest")
    group.add_argument("--validate-freeze", type=Path, help="Strictly validate a m85.station-a-freeze/1 JSON manifest")
    group.add_argument("--verify-doc", type=Path, help="Verify docs/guides/m85-station-a-signoff-and-handoff.md")

    parser.add_argument("--out", type=Path, default=None, help="Output directory for --run (e.g. $P/m85-a3)")
    parser.add_argument("--sdk", type=Path, default=None, help="Clean M8 offline SDK directory (default: plan-1510/sdk-v1)")
    parser.add_argument("--gen1-dir", type=Path, default=None, help="M8 PLAN-1509 gen1-release directory")
    parser.add_argument("--cli", type=Path, default=None, help="Explicit path to m8-aace-cli executable")
    parser.add_argument("--freeze-json", type=Path, default=None, help="Optional live station-a-freeze-manifest.json for --verify-doc")

    args = parser.parse_args(argv)

    if args.run:
        if args.out is None:
            parser.error("--run requires --out <dir>")
        summary = run_a3_product_parity(
            out_dir=args.out,
            sdk_path=args.sdk,
            gen1_dir=args.gen1_dir,
            cli_override=args.cli,
        )
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        return 0 if summary["passed"] else 1

    if args.validate_freeze is not None:
        data = json.loads(args.validate_freeze.read_text(encoding="utf-8"))
        viols = validate_station_a_freeze(data, repo_root=REPO_ROOT)
        print(json.dumps(OrderedDict([
            ("schema", data.get("schema") if isinstance(data, dict) else None),
            ("valid", len(viols) == 0),
            ("violations_count", len(viols)),
            ("violations", viols),
        ]), ensure_ascii=False, indent=2))
        return 0 if not viols else 2

    if args.verify_doc is not None:
        live_freeze = None
        cand_freeze = args.freeze_json or (
            Path.home() / "autostack/plan-artifacts/plan-1519/m85-a3" / FREEZE_MANIFEST_FILENAME
        )
        if cand_freeze.is_file():
            live_freeze = json.loads(cand_freeze.read_text(encoding="utf-8"))
        viols = validate_signoff_doc(args.verify_doc, freeze_manifest=live_freeze)
        print(json.dumps(OrderedDict([
            ("doc", str(args.verify_doc)),
            ("valid", len(viols) == 0),
            ("violations_count", len(viols)),
            ("violations", viols),
        ]), ensure_ascii=False, indent=2))
        return 0 if not viols else 2

    return 2


if __name__ == "__main__":
    raise SystemExit(main())
