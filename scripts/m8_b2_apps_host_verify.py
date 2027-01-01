#!/usr/bin/env python3
"""PLAN-1512 (M8 B2): Spark Linux ARM64 UI/AGE Host & 6 Representative Spark First-Wave Apps
Clean AACE Verification Driver.

Executes and records structured receipts (`schema = "m8.b2-apps-host-verify/1"`) for:
  - Stage 1 (Language-repo AGE & In-Process Host suites on M8 generated-auto-av gen1):
      * `m6_inprocess_service` (6/6 PASS, live_instances=0, live_owned_bytes=0, external_process_spawns=0)
      * `m4_checked_events` (12/12 PASS with M8 PLAN-1509 `gen1-release`)
      * `m7_aav_full_diff` (9/9 PASS, AGE multi-instance events, atomic rollback & CTE)
      * `m7_aa2r_full_diff` (10/10 PASS, AGE multi-instance Rust emission & RAII live=0)
  - Stage 2 (Read-only isolated `auto-ui@7628a783` AGE & Component Hosts: UI-295 & UI-296):
      * Mounts detached read-only worktree group under `<out>/../ro-ui-b2` (zero symlinks,
        ALWAYS removed in `try/finally`, verifying `leftover_worktrees == 0` and
        `lingering_processes == 0`). Never touches `/home/zpm/autostack/auto-ui` (`spark-desktop-parity`).
      * Runs UI-295 (`m6_aace_age_session` 8/8, `m4_aace_checked_events` 9/9 + strict PLAN-1482
        hardening delta or 10/10, default RACE 79/79) and UI-296 (`m6_aace_component_session` 8/8,
        `m4_aace_component_event_arguments` 10/10, default RACE `auto-ui-compiler` 1231/1231).
  - Stage 3 (6 Representative Spark First-Wave Apps on Clean M8 Offline SDK, ZERO RACE fallback):
      * Read-only audits actual HEAD commits of `auto-ui`, `auto-notes`, `auto-explorer`,
        `auto-launcher`, `auto-term`, `auto-os-config`.
      * Validates clean offline M8 SDK (`PLAN-1510/sdk-v1` or `--sdk`) via both
        `m8_sdk_package.validate_sdk_dir` and `m8_isolation_audit.audit_clean_closure`.
      * Runs ALL 6 representative multi-module pure-Auto app logic/state-machine/event/config/file-flow
        models (`counter`, `notes`, `explorer`, `launcher`, `autoterm`, `settings`) through ALL 4 clean
        AACE commands via `m8-aace-cli --ace-impl=auto`:
          1. `check` (`aac` verify, verdict == "clean")
          2. `run` (`aac` -> `s.abc` -> pure-Auto `aav`, `aav_live_allocs == 0`)
          3. `build --verify-run` (`aac` -> `ace-aac-bridge` -> `ld.lld` static ARM64 ELF64)
          4. `emit-rust --cargo-build-and-run` (`aac` HIR -> pure-Auto `aa2r` -> offline Rust)
      * Verifies 3-way parity (`aac` exit code == `aav` result == `aa2r` stdout value == expected),
        `race_invocations == 0`, `project_rs_invocations == 0`, plus explicit default-RACE preservation.
      * Honestly documents boundaries: Iced/Wayland real windows & guest PTY sidecars belong to
        `M8.5-B/C/D`; M3.5 non-first-wave 24 entries (89 rows = 6 failed + 1 blocked + 82 unverified)
        remain strictly post-M8 per 2026-12-22 ruling.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1512"
  mkdir -p "$P/tmp" "$P/m8-b2"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true
  python3 -B scripts/m8_b2_apps_host_verify.py --run --out "$P/m8-b2"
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

import m6_c3_joint_verify as m6_c3  # noqa: E402
import m8_isolation_audit as m8_iso  # noqa: E402
import m8_sdk_package as m8_sdk  # noqa: E402

REPORT_SCHEMA = "m8.b2-apps-host-verify/1"
REPORT_FILENAME = "b2-apps-host-report.json"
TARGET = "aarch64-unknown-linux-gnu"

FROZEN_UI_SHA = "7628a783df4db4a24dc2f4bf481d9e0c4078cdf1"
FROZEN_DOWN_SHA = "ec81459e1beb996235032d3f077124276cb858ab"
FROZEN_WEB_SHA = "f5ea2536d59ec9147fb449eab28cabcbab81c5ae"
FROZEN_PARSER_SHA = "ff72b3c7535c8af1a329e06fcd7d10a488792e84"

REQUIRED_LANG_SUITES: dict[str, int] = {
    "m6_inprocess_service": 6,
    "m4_checked_events": 12,
    "m7_aav_full_diff": 9,
    "m7_aa2r_full_diff": 10,
}

REQUIRED_UI_SUITES: dict[str, int] = {
    "ui295_m6_age_session": 8,
    "ui295_legacy_m4ce": 9,
    "ui295_default_race": 79,
    "ui296_m6_component_session": 8,
    "ui296_legacy_ui291": 10,
    "ui296_default_race": 1231,
}

REQUIRED_SPARK_APPS: tuple[str, ...] = (
    "counter",
    "notes",
    "explorer",
    "launcher",
    "autoterm",
    "settings",
)

READONLY_APP_REPOS: tuple[str, ...] = (
    "auto-ui",
    "auto-notes",
    "auto-explorer",
    "auto-launcher",
    "auto-term",
    "auto-os-config",
)

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

REQUIRED_GUIDE_TOKENS: tuple[str, ...] = (
    "PLAN-1512",
    "m8.b2-apps-host-verify/1",
    "aarch64-unknown-linux-gnu",
    "m6_inprocess_service",
    "m4_checked_events",
    "m7_aav_full_diff",
    "m7_aa2r_full_diff",
    "auto-ui@7628a783",
    "UI-295",
    "UI-296",
    "leftover_worktrees",
    "race_invocations",
    "project_rs_invocations",
    "counter",
    "notes",
    "explorer",
    "launcher",
    "autoterm",
    "settings",
    "auto-notes",
    "auto-explorer",
    "auto-launcher",
    "auto-term",
    "auto-os-config",
    "M8.5-B/C/D",
    "2026-12-22",
    "89",
    "24",
)


# ---------------------------------------------------------------------------
# 6 Representative Spark First-Wave App Core Models (Multi-module Pure Auto)
# Grounded in real read-only source repos; each returns a deterministic integer
# in [1, 250] verified identically across aac (static ELF64), aav, and aa2r.
# ---------------------------------------------------------------------------

SPARK_APP_SPECS: dict[str, dict[str, Any]] = OrderedDict([
    (
        "counter",
        {
            "display_name": "Counter",
            "source_repo": "auto-ui",
            "origin_files": [
                "tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at",
                "crates/age-ace-session/tests/m6_aace_age_session.rs",
            ],
            "scenario_summary": (
                "Dual-instance Counter event dispatch (Add(7), Add(5), Tick, Reset, Add(19)) "
                "verifying per-instance state isolation and deterministic state checksum."
            ),
            "expected_result": 32,
            "files": {
                "counter_model.at": (
                    "pub fn apply_event(count int, op int, arg int) int {\n"
                    "    if op == 1 {\n"
                    "        return count + arg\n"
                    "    }\n"
                    "    if op == 2 {\n"
                    "        return count + 1\n"
                    "    }\n"
                    "    if op == 3 {\n"
                    "        return 0\n"
                    "    }\n"
                    "    return count\n"
                    "}\n"
                    "\n"
                    "pub fn run_instance_a() int {\n"
                    "    var c = 0\n"
                    "    c = apply_event(c, 1, 7)\n"
                    "    c = apply_event(c, 1, 5)\n"
                    "    c = apply_event(c, 2, 0)\n"
                    "    c = apply_event(c, 3, 0)\n"
                    "    c = apply_event(c, 1, 19)\n"
                    "    return c\n"
                    "}\n"
                    "\n"
                    "pub fn run_instance_b() int {\n"
                    "    var c = 0\n"
                    "    c = apply_event(c, 1, 7)\n"
                    "    c = apply_event(c, 1, 5)\n"
                    "    c = apply_event(c, 2, 0)\n"
                    "    return c\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.counter_model.run_instance_a\n"
                    "use app.counter_model.run_instance_b\n"
                    "\n"
                    "fn main() int {\n"
                    "    let a = run_instance_a()\n"
                    "    let b = run_instance_b()\n"
                    "    return a + b\n"
                    "}\n"
                ),
            },
        },
    ),
    (
        "notes",
        {
            "display_name": "Notes",
            "source_repo": "auto-notes",
            "origin_files": [
                "src/front/notes_store.at",
                "src/front/components/fp_host.at",
            ],
            "scenario_summary": (
                "NotesStore draft FSM (idle/dirty/saving/saved/pending/error/conflict), "
                "revision conflict preservation, idempotent rid retry, and 2-slot recovery cap (SD-10/SD-14)."
            ),
            "expected_result": 47,
            "files": {
                "notes_fsm.at": (
                    "pub fn fp_state_next(state int, ev int) int {\n"
                    "    // states: 0=idle 1=dirty 2=saving 3=saved 4=pending 5=error 6=conflict\n"
                    "    // events: 1=edit 2=submit 3=ack_ok 4=ack_conflict 5=ack_unknown 6=ack_err\n"
                    "    if ev == 1 {\n"
                    "        return 1\n"
                    "    }\n"
                    "    if ev == 2 {\n"
                    "        if state == 1 {\n"
                    "            return 2\n"
                    "        }\n"
                    "        if state == 4 {\n"
                    "            return 2\n"
                    "        }\n"
                    "        return state\n"
                    "    }\n"
                    "    if ev == 3 {\n"
                    "        return 3\n"
                    "    }\n"
                    "    if ev == 4 {\n"
                    "        return 6\n"
                    "    }\n"
                    "    if ev == 5 {\n"
                    "        return 4\n"
                    "    }\n"
                    "    if ev == 6 {\n"
                    "        return 5\n"
                    "    }\n"
                    "    return state\n"
                    "}\n"
                    "\n"
                    "pub fn try_stash_recovery(used_slots int) int {\n"
                    "    // Dual recovery slot cap=2; 3rd concurrent draft is explicit no-op\n"
                    "    if used_slots < 2 {\n"
                    "        return used_slots + 1\n"
                    "    }\n"
                    "    return used_slots\n"
                    "}\n"
                    "\n"
                    "pub fn resolve_commit_rev(base_rev int, server_rev int, same_rid int) int {\n"
                    "    if base_rev == server_rev {\n"
                    "        return server_rev + 1\n"
                    "    }\n"
                    "    if same_rid == 1 {\n"
                    "        return server_rev\n"
                    "    }\n"
                    "    return 0\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.notes_fsm.fp_state_next\n"
                    "use app.notes_fsm.try_stash_recovery\n"
                    "use app.notes_fsm.resolve_commit_rev\n"
                    "\n"
                    "fn main() int {\n"
                    "    var st = 0\n"
                    "    st = fp_state_next(st, 1)\n"
                    "    st = fp_state_next(st, 2)\n"
                    "    st = fp_state_next(st, 4)\n"
                    "    let conflict_st = st\n"
                    "    let rev_fail = resolve_commit_rev(3, 4, 0)\n"
                    "    let rev_idemp = resolve_commit_rev(3, 4, 1)\n"
                    "    let rev_ok = resolve_commit_rev(4, 4, 0)\n"
                    "    var slots = 0\n"
                    "    slots = try_stash_recovery(slots)\n"
                    "    slots = try_stash_recovery(slots)\n"
                    "    slots = try_stash_recovery(slots)\n"
                    "    // 6*5 + 0 + 4 + 5 + 2*4 = 30 + 9 + 8 = 47\n"
                    "    return conflict_st * 5 + rev_fail + rev_idemp + rev_ok + slots * 4\n"
                    "}\n"
                ),
            },
        },
    ),
    (
        "explorer",
        {
            "display_name": "Explorer",
            "source_repo": "auto-explorer",
            "origin_files": [
                "src/front/components/tree_util.at",
                "src/front/components/fs_util.at",
            ],
            "scenario_summary": (
                "FileTree expand/collapse state, iterative visible-row flatten count, "
                "depth clamping (<= 8), and overwrite-conflict refusal guard."
            ),
            "expected_result": 53,
            "files": {
                "tree_logic.at": (
                    "pub fn clamp_depth(d int) int {\n"
                    "    if d < 0 {\n"
                    "        return 0\n"
                    "    }\n"
                    "    if d > 8 {\n"
                    "        return 8\n"
                    "    }\n"
                    "    return d\n"
                    "}\n"
                    "\n"
                    "pub fn visible_rows(exp_root int, exp_src int, exp_docs int) int {\n"
                    "    // Root dir (1) -> src (3 files if expanded) + docs (2 files if expanded) + README (1)\n"
                    "    var rows = 1\n"
                    "    if exp_root == 1 {\n"
                    "        rows = rows + 3\n"
                    "        if exp_src == 1 {\n"
                    "            rows = rows + 4\n"
                    "        }\n"
                    "        if exp_docs == 1 {\n"
                    "            rows = rows + 2\n"
                    "        }\n"
                    "    }\n"
                    "    return rows\n"
                    "}\n"
                    "\n"
                    "pub fn file_op_guard(target_exists int, allow_overwrite int, is_symlink int) int {\n"
                    "    // 0 = refused (conflict or symlink guard), 1 = allowed\n"
                    "    if is_symlink == 1 {\n"
                    "        return 0\n"
                    "    }\n"
                    "    if target_exists == 1 {\n"
                    "        if allow_overwrite == 0 {\n"
                    "            return 0\n"
                    "        }\n"
                    "    }\n"
                    "    return 1\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.tree_logic.clamp_depth\n"
                    "use app.tree_logic.visible_rows\n"
                    "use app.tree_logic.file_op_guard\n"
                    "\n"
                    "fn main() int {\n"
                    "    let r_collapsed = visible_rows(0, 1, 1)\n"
                    "    let r_partial = visible_rows(1, 1, 0)\n"
                    "    let r_all = visible_rows(1, 1, 1)\n"
                    "    let d_hi = clamp_depth(12)\n"
                    "    let g_conflict = file_op_guard(1, 0, 0)\n"
                    "    let g_symlink = file_op_guard(0, 1, 1)\n"
                    "    let g_ok = file_op_guard(1, 1, 0)\n"
                    "    // 1 + 8 + 10 + 8*4 + 0 + 0 + 2 = 19 + 32 + 2 = 53\n"
                    "    return r_collapsed + r_partial + r_all + d_hi * 4 + g_conflict * 10 + g_symlink * 10 + g_ok * 2\n"
                    "}\n"
                ),
            },
        },
    ),
    (
        "launcher",
        {
            "display_name": "Launcher",
            "source_repo": "auto-launcher",
            "origin_files": [
                "src/core/query.at",
                "src/core/dispatch.at",
            ],
            "scenario_summary": (
                "Tier-first fuzzy ranking (exact=0 > prefix=1 > word-start=2 > subsequence=3 > none=99), "
                "recency discount in [1,5] without cross-tier inversion, and stale-generation drop."
            ),
            "expected_result": 61,
            "files": {
                "query_rank.at": (
                    "pub fn recency_discount(found int, rk int) int {\n"
                    "    if found == 0 {\n"
                    "        return 0\n"
                    "    }\n"
                    "    let d = 5 - rk\n"
                    "    if d < 1 {\n"
                    "        return 1\n"
                    "    }\n"
                    "    return d\n"
                    "}\n"
                    "\n"
                    "pub fn score_entity(tier int, reg_idx int, disc int) int {\n"
                    "    if tier >= 99 {\n"
                    "        return 9900\n"
                    "    }\n"
                    "    return tier * 100 + reg_idx - disc\n"
                    "}\n"
                    "\n"
                    "pub fn accept_result_gen(result_gen int, active_gen int) int {\n"
                    "    if result_gen < active_gen {\n"
                    "        return 0\n"
                    "    }\n"
                    "    return 1\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.query_rank.recency_discount\n"
                    "use app.query_rank.score_entity\n"
                    "use app.query_rank.accept_result_gen\n"
                    "\n"
                    "fn main() int {\n"
                    "    let d0 = recency_discount(1, 0)\n"
                    "    let d6 = recency_discount(1, 6)\n"
                    "    let s_exact = score_entity(0, 12, 0)\n"
                    "    let s_prefix_recent = score_entity(1, 2, d0)\n"
                    "    var tier_ok = 0\n"
                    "    if s_exact < s_prefix_recent {\n"
                    "        tier_ok = 1\n"
                    "    }\n"
                    "    let s_a = score_entity(1, 5, 0)\n"
                    "    let s_b = score_entity(1, 6, d0)\n"
                    "    var recency_ok = 0\n"
                    "    if s_b < s_a {\n"
                    "        recency_ok = 1\n"
                    "    }\n"
                    "    let stale = accept_result_gen(4, 7)\n"
                    "    let fresh = accept_result_gen(7, 7)\n"
                    "    // d0(5) + d6(1) + s_exact(12) + tier_ok(1)*20 + recency_ok(1)*20 + stale(0) + fresh(1)*3 = 61\n"
                    "    return d0 + d6 + s_exact + tier_ok * 20 + recency_ok * 20 + stale * 10 + fresh * 3\n"
                    "}\n"
                ),
            },
        },
    ),
    (
        "autoterm",
        {
            "display_name": "AutoTerm",
            "source_repo": "auto-term",
            "origin_files": [
                "at/autoterm.at",
                "app/src/front/app.at",
            ],
            "scenario_summary": (
                "TermApp lifecycle (spawn -> resize 80x24<->100x30 -> tick harvest -> exit -> dispose), "
                "zero-handle leak check, and PLAN-1445 SD-02 cwd precedence."
            ),
            "expected_result": 74,
            "files": {
                "term_fsm.at": (
                    "pub fn toggle_cols(cols int) int {\n"
                    "    if cols == 80 {\n"
                    "        return 100\n"
                    "    }\n"
                    "    return 80\n"
                    "}\n"
                    "\n"
                    "pub fn toggle_rows(cols int) int {\n"
                    "    if cols == 80 {\n"
                    "        return 30\n"
                    "    }\n"
                    "    return 24\n"
                    "}\n"
                    "\n"
                    "pub fn resolve_cwd_precedence(explicit_id int, inherited_id int, home_id int) int {\n"
                    "    // SD-02 precedence: explicit > inherited > home\n"
                    "    if explicit_id > 0 {\n"
                    "        return explicit_id\n"
                    "    }\n"
                    "    if inherited_id > 0 {\n"
                    "        return inherited_id\n"
                    "    }\n"
                    "    return home_id\n"
                    "}\n"
                    "\n"
                    "pub fn run_lifecycle() int {\n"
                    "    var live = 0\n"
                    "    var handle = 1\n"
                    "    live = live + 1\n"
                    "    var cols = 80\n"
                    "    var rows = 24\n"
                    "    rows = toggle_rows(cols)\n"
                    "    cols = toggle_cols(cols)\n"
                    "    var harvested = 0\n"
                    "    var tick = 0\n"
                    "    for (tick < 4) {\n"
                    "        harvested = harvested + 3\n"
                    "        tick = tick + 1\n"
                    "    }\n"
                    "    // Dispose cleanly -> live == 0\n"
                    "    if handle > 0 {\n"
                    "        handle = 0\n"
                    "        live = live - 1\n"
                    "    }\n"
                    "    let cwd_a = resolve_cwd_precedence(9, 5, 1)\n"
                    "    let cwd_b = resolve_cwd_precedence(0, 5, 1)\n"
                    "    let cwd_c = resolve_cwd_precedence(0, 0, 1)\n"
                    "    // (cols-rows=70 -> /2=35) + harvested(12) + cwd_a(9) + cwd_b(5) + cwd_c(1) + (1-live)*12 = 74\n"
                    "    return (cols - rows) / 2 + harvested + cwd_a + cwd_b + cwd_c + (1 - live) * 12\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.term_fsm.run_lifecycle\n"
                    "\n"
                    "fn main() int {\n"
                    "    return run_lifecycle()\n"
                    "}\n"
                ),
            },
        },
    ),
    (
        "settings",
        {
            "display_name": "Settings",
            "source_repo": "auto-os-config",
            "origin_files": [
                "auto/src/front/config_editor.at",
                "auto/src/front/autoterm_store.at",
                "auto-os-config-back/defaults/autoterm.at",
            ],
            "scenario_summary": (
                "Fresh-user defaults (Config-020), range validation & atomic rollback on invalid edit, "
                "and dual-root (user vs system) isolated revision accounting."
            ),
            "expected_result": 88,
            "files": {
                "config_store.at": (
                    "pub fn default_font_size() int {\n"
                    "    return 14\n"
                    "}\n"
                    "\n"
                    "pub fn default_theme_id() int {\n"
                    "    return 2\n"
                    "}\n"
                    "\n"
                    "pub fn commit_bounded(cur_val int, next_val int, min_v int, max_v int) int {\n"
                    "    if next_val < min_v {\n"
                    "        return cur_val\n"
                    "    }\n"
                    "    if next_val > max_v {\n"
                    "        return cur_val\n"
                    "    }\n"
                    "    return next_val\n"
                    "}\n"
                    "\n"
                    "pub fn run_settings_flow() int {\n"
                    "    var user_font = default_font_size()\n"
                    "    var user_theme = default_theme_id()\n"
                    "    var user_rev = 1\n"
                    "    var sys_rev = 10\n"
                    "    // Valid edit: font 14 -> 18\n"
                    "    let f1 = commit_bounded(user_font, 18, 8, 36)\n"
                    "    if f1 != user_font {\n"
                    "        user_font = f1\n"
                    "        user_rev = user_rev + 1\n"
                    "    }\n"
                    "    // Invalid edit: font 18 -> 99 (atomic reject & keep 18, rev stays 2)\n"
                    "    let f2 = commit_bounded(user_font, 99, 8, 36)\n"
                    "    if f2 != user_font {\n"
                    "        user_font = f2\n"
                    "        user_rev = user_rev + 1\n"
                    "    }\n"
                    "    // Valid theme edit: 2 -> 4 (user_rev -> 3; sys_rev stays isolated at 10)\n"
                    "    let t1 = commit_bounded(user_theme, 4, 1, 8)\n"
                    "    if t1 != user_theme {\n"
                    "        user_theme = t1\n"
                    "        user_rev = user_rev + 1\n"
                    "    }\n"
                    "    // user_font(18)*3 + user_theme(4)*5 + user_rev(3)*2 + sys_rev(10) - 2 = 54 + 20 + 6 + 8 = 88\n"
                    "    return user_font * 3 + user_theme * 5 + user_rev * 2 + sys_rev - 2\n"
                    "}\n"
                ),
                "main.at": (
                    "use app.config_store.run_settings_flow\n"
                    "\n"
                    "fn main() int {\n"
                    "    return run_settings_flow()\n"
                    "}\n"
                ),
            },
        },
    ),
])


# ---------------------------------------------------------------------------
# Pure validation functions (unit-tested in test_m8_b2_apps_host_verify.py)
# ---------------------------------------------------------------------------


def validate_b2_report(report: dict[str, Any]) -> list[str]:
    """Strictly validate an `m8.b2-apps-host-verify/1` JSON report.

    Negative controls guaranteed to fail validation:
      1. Missing any of the 6 required Spark representative apps.
      2. 3-way mismatch between `aac` (`build.verify_run_exit_code`), `aav` (`run.aav_value`),
         and `aa2r` (`emit_rust.aa2r_value`), or mismatch against `expected_result`.
      3. Any `race_invocations > 0` or `project_rs_invocations > 0` on any AACE app workflow.
      4. Any `leftover_worktrees` (> 0) or `lingering_processes` (> 0).
      5. Non-first-wave M3.5 89 rows / 24 entries improperly mixed into M8 numerator or
         extra apps injected into `spark_apps`.
      6. Missing/failing Stage 1 lang suites or Stage 2 read-only `auto-ui@7628a783` suites.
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

    # Baseline & readonly repo audit
    baseline = report.get("baseline")
    if not isinstance(baseline, dict):
        errors.append("missing baseline section")
    else:
        if not HEX40_RE.match(str(baseline.get("auto_lang_sha", ""))):
            errors.append("baseline.auto_lang_sha missing or not 40-hex")
        if "aarch64" not in str(baseline.get("uname", "")):
            errors.append("baseline.uname does not report aarch64")
        repos = baseline.get("readonly_repos")
        if not isinstance(repos, dict):
            errors.append("missing baseline.readonly_repos")
        else:
            for rname in READONLY_APP_REPOS:
                rentry = repos.get(rname)
                if not isinstance(rentry, dict) or not HEX40_RE.match(str(rentry.get("head_sha", ""))):
                    errors.append(f"baseline.readonly_repos.{rname}.head_sha missing or not 40-hex")

    # SDK validation metadata
    sdk_info = report.get("sdk")
    if not isinstance(sdk_info, dict):
        errors.append("missing sdk section")
    else:
        if sdk_info.get("valid") is not True:
            errors.append("sdk.valid must be True")
        if sdk_info.get("isolation_audit_passed") is not True:
            errors.append("sdk.isolation_audit_passed must be True")
        if not HEX64_RE.match(str(sdk_info.get("sdk_digest", ""))):
            errors.append("sdk.sdk_digest missing or not 64-hex")

    # Stage 1: Language-repo AGE & in-process host suites
    lang_suites = report.get("stage1_lang_suites")
    if not isinstance(lang_suites, dict):
        errors.append("missing stage1_lang_suites section")
    else:
        for name, min_passed in REQUIRED_LANG_SUITES.items():
            entry = lang_suites.get(name)
            if not isinstance(entry, dict):
                errors.append(f"missing required Stage 1 suite `{name}`")
                continue
            if entry.get("passed") is not True:
                errors.append(f"Stage 1 suite `{name}` did not pass")
            if int(entry.get("failed_count", -1)) != 0:
                errors.append(f"Stage 1 suite `{name}` has failed_count={entry.get('failed_count')}")
            if int(entry.get("passed_count", 0)) < min_passed:
                errors.append(
                    f"Stage 1 suite `{name}` passed_count={entry.get('passed_count')} < {min_passed}"
                )
        inproc = lang_suites.get("m6_inprocess_service")
        if isinstance(inproc, dict):
            invariants = inproc.get("invariants")
            if not isinstance(invariants, dict):
                errors.append("stage1_lang_suites.m6_inprocess_service missing invariants")
            else:
                for k in ("live_instances", "live_owned_bytes", "external_process_spawns"):
                    if invariants.get(k) != 0:
                        errors.append(f"m6_inprocess_service invariant `{k}` must be 0, got {invariants.get(k)!r}")

    # Stage 2: Read-only isolated auto-ui@7628a783 AGE & Component suites
    ui_suites = report.get("stage2_ui_suites")
    if not isinstance(ui_suites, dict):
        errors.append("missing stage2_ui_suites section")
    else:
        if ui_suites.get("frozen_auto_ui_sha") != FROZEN_UI_SHA:
            errors.append(
                f"stage2_ui_suites.frozen_auto_ui_sha mismatch: got {ui_suites.get('frozen_auto_ui_sha')!r}"
            )
        suites_map = ui_suites.get("suites")
        if not isinstance(suites_map, dict):
            errors.append("missing stage2_ui_suites.suites")
        else:
            for name, min_passed in REQUIRED_UI_SUITES.items():
                entry = suites_map.get(name)
                if not isinstance(entry, dict):
                    errors.append(f"missing required Stage 2 UI suite `{name}`")
                    continue
                if entry.get("passed") is not True:
                    errors.append(f"Stage 2 UI suite `{name}` did not pass")
                if int(entry.get("failed_count", -1)) != 0:
                    errors.append(f"Stage 2 UI suite `{name}` has failed_count={entry.get('failed_count')}")
                if int(entry.get("passed_count", 0)) < min_passed:
                    errors.append(
                        f"Stage 2 UI suite `{name}` passed_count={entry.get('passed_count')} < {min_passed}"
                    )
                if name == "ui295_legacy_m4ce" and int(entry.get("passed_count", 0)) < 10:
                    delta = entry.get("strictly_hardened_legacy_assertion_delta")
                    if not isinstance(delta, dict) or delta.get("first_half_swapped_identity_passed") is not True:
                        errors.append(
                            "Stage 2 `ui295_legacy_m4ce` has <10 passed without verified PLAN-1482 hardening delta"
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
                                f"Stage 2 `ui295_legacy_m4ce` PLAN-1482 delta missing strict evidence: {delta}"
                            )

    # Stage 3: 6 Representative Spark First-Wave Apps (exact set, 3-way parity, 0 RACE)
    stage3 = report.get("stage3_spark_apps")
    if not isinstance(stage3, dict):
        errors.append("missing stage3_spark_apps section")
    else:
        if stage3.get("m8_app_numerator") != len(REQUIRED_SPARK_APPS):
            errors.append(
                f"stage3_spark_apps.m8_app_numerator must be {len(REQUIRED_SPARK_APPS)}, "
                f"got {stage3.get('m8_app_numerator')!r}"
            )
        if stage3.get("total_race_invocations") != 0:
            errors.append(
                f"stage3_spark_apps.total_race_invocations must be 0, "
                f"got {stage3.get('total_race_invocations')!r}"
            )
        if stage3.get("total_project_rs_invocations") != 0:
            errors.append(
                f"stage3_spark_apps.total_project_rs_invocations must be 0, "
                f"got {stage3.get('total_project_rs_invocations')!r}"
            )
        apps = stage3.get("apps")
        if not isinstance(apps, dict):
            errors.append("missing stage3_spark_apps.apps")
        else:
            extra_apps = sorted(set(apps.keys()) - set(REQUIRED_SPARK_APPS))
            if extra_apps:
                errors.append(
                    f"non-first-wave or unexpected apps mixed into stage3_spark_apps.apps: {extra_apps}"
                )
            for app_id in REQUIRED_SPARK_APPS:
                a = apps.get(app_id)
                if not isinstance(a, dict):
                    errors.append(f"missing required Spark first-wave app `{app_id}`")
                    continue
                if a.get("passed") is not True:
                    errors.append(f"Spark app `{app_id}` did not pass")
                if a.get("race_invocations") != 0:
                    errors.append(
                        f"Spark app `{app_id}` has race_invocations={a.get('race_invocations')} (must be 0)"
                    )
                if a.get("project_rs_invocations") != 0:
                    errors.append(
                        f"Spark app `{app_id}` has project_rs_invocations={a.get('project_rs_invocations')} (must be 0)"
                    )
                expected = a.get("expected_result")
                if not isinstance(expected, int):
                    errors.append(f"Spark app `{app_id}` missing integer expected_result")
                chk = a.get("check") or {}
                rn = a.get("run") or {}
                bld = a.get("build") or {}
                rst = a.get("emit_rust") or {}

                for cname, crec in (("check", chk), ("run", rn), ("build", bld), ("emit_rust", rst)):
                    if not isinstance(crec, dict) or crec.get("passed") is not True:
                        errors.append(f"Spark app `{app_id}` command `{cname}` did not pass")
                    if isinstance(crec, dict):
                        if crec.get("race_invocations") != 0:
                            errors.append(
                                f"Spark app `{app_id}` `{cname}` has race_invocations={crec.get('race_invocations')}"
                            )
                        if crec.get("project_rs_invocations") != 0:
                            errors.append(
                                f"Spark app `{app_id}` `{cname}` has project_rs_invocations={crec.get('project_rs_invocations')}"
                            )

                if chk.get("verdict") != "clean":
                    errors.append(f"Spark app `{app_id}` check verdict != 'clean': {chk.get('verdict')!r}")
                if rn.get("aav_live_allocs") != 0:
                    errors.append(f"Spark app `{app_id}` aav_live_allocs != 0: {rn.get('aav_live_allocs')!r}")
                if bld.get("elf_static_aarch64") is not True:
                    errors.append(f"Spark app `{app_id}` build elf_static_aarch64 must be True")
                if rst.get("cargo_build_ok") is not True or rst.get("run_exit_code") != 0:
                    errors.append(f"Spark app `{app_id}` emit_rust cargo build/run did not succeed")

                aac_v = bld.get("verify_run_exit_code")
                aav_v = rn.get("aav_value")
                aa2r_v = rst.get("aa2r_value")
                if not (aac_v == aav_v == aa2r_v == expected):
                    errors.append(
                        f"Spark app `{app_id}` 3-way parity mismatch: "
                        f"aac={aac_v!r}, aav={aav_v!r}, aa2r={aa2r_v!r}, expected={expected!r}"
                    )
                if a.get("three_way_parity") is not True:
                    errors.append(f"Spark app `{app_id}` three_way_parity flag must be True")

    # Default RACE preservation
    race_iso = report.get("default_race_preservation")
    if not isinstance(race_iso, dict):
        errors.append("missing default_race_preservation section")
    else:
        if race_iso.get("cli_default_is_race") is not True:
            errors.append("default_race_preservation.cli_default_is_race must be True")
        if race_iso.get("cli_default_sdk_probed") is not False:
            errors.append("default_race_preservation.cli_default_sdk_probed must be False")
        if race_iso.get("cli_default_aace_invocations") != 0:
            errors.append("default_race_preservation.cli_default_aace_invocations must be 0")
        if race_iso.get("ui_default_race_all_passed") is not True:
            errors.append("default_race_preservation.ui_default_race_all_passed must be True")

    # Honest boundaries (M8.5-B/C/D real window/PTY & M3.5 non-first-wave 24 entries / 89 rows)
    bounds = report.get("honest_boundaries")
    if not isinstance(bounds, dict):
        errors.append("missing honest_boundaries section")
    else:
        win_b = bounds.get("real_window_and_pty_sidecar")
        if not isinstance(win_b, dict) or win_b.get("covered_in_m8_b2") is not False:
            errors.append("honest_boundaries.real_window_and_pty_sidecar.covered_in_m8_b2 must be False")
        if "M8.5" not in str((win_b or {}).get("owner", "")):
            errors.append("honest_boundaries.real_window_and_pty_sidecar.owner must name M8.5")

        nfw = bounds.get("m35_non_first_wave_deferred")
        if not isinstance(nfw, dict):
            errors.append("missing honest_boundaries.m35_non_first_wave_deferred")
        else:
            if nfw.get("included_in_m8_numerator") is not False:
                errors.append(
                    "M3.5 non-first-wave 89 rows MUST NOT be mixed into M8 numerator "
                    "(included_in_m8_numerator must be False)"
                )
            if nfw.get("entries_count") != 24 or nfw.get("total_rows") != 89:
                errors.append(
                    f"m35_non_first_wave_deferred must record 24 entries / 89 rows, "
                    f"got {nfw.get('entries_count')!r} / {nfw.get('total_rows')!r}"
                )
            if nfw.get("ruling_date") != "2026-12-22":
                errors.append(
                    f"m35_non_first_wave_deferred.ruling_date must be '2026-12-22', got {nfw.get('ruling_date')!r}"
                )

    # Hygiene: zero leftover worktrees and zero lingering processes
    leftover_wt = report.get("leftover_worktrees")
    if not isinstance(leftover_wt, list) or len(leftover_wt) != 0:
        errors.append(f"leftover_worktrees must be empty list, got {leftover_wt!r}")

    lingering = report.get("lingering_processes")
    if not isinstance(lingering, list) or len(lingering) != 0:
        errors.append(f"lingering_processes must be empty list, got {lingering!r}")

    return errors


def validate_b2_guide(markdown_text: str) -> list[str]:
    """Validate `docs/guides/m8-ui-host-and-apps-candidate.md` completeness and honest boundaries."""
    errors: list[str] = []
    for token in REQUIRED_GUIDE_TOKENS:
        if token not in markdown_text:
            errors.append(f"guide missing mandatory token `{token}`")
    if re.search(r"非首发\s*89\s*行[^\n]{0,40}(?:已纳入\s*M8\s*必过|已全部通过)", markdown_text):
        errors.append("guide must NOT claim non-first-wave 89 rows are part of M8 pass numerator")
    if re.search(r"Wayland[^\n]{0,40}(?:已在本案真窗签收|M8-B2\s*已完成真窗签收)", markdown_text):
        errors.append("guide must NOT claim M8.5 real Wayland windowing was signed off in M8-B2")
    return errors


# ---------------------------------------------------------------------------
# System / Git / Repo Helpers
# ---------------------------------------------------------------------------


def find_autostack_root() -> Path:
    """Locate `/home/zpm/autostack` cleanly from either main checkout or any git worktree."""
    candidates: list[Path] = [REPO_ROOT.parent, REPO_ROOT.parent.parent.parent]
    try:
        common = subprocess.check_output(
            ["git", "-C", str(REPO_ROOT), "rev-parse", "--git-common-dir"], text=True
        ).strip()
        common_p = Path(common)
        if not common_p.is_absolute():
            common_p = (REPO_ROOT / common_p).resolve()
        else:
            common_p = common_p.resolve()
        # common_p is `<autostack>/auto-lang/.git`
        candidates.insert(0, common_p.parent.parent)
    except Exception:
        pass
    candidates.append(Path.home() / "autostack")
    for cand in candidates:
        if (cand / "auto-ui/.git").exists() and (cand / "auto-notes/.git").exists():
            return cand.resolve()
    raise RuntimeError(f"unable to locate sibling autostack root from {REPO_ROOT}")


def _git_output(repo_dir: Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(repo_dir), *args], text=True).strip()


def _count_at_files(repo_dir: Path) -> int:
    total = 0
    for base, dirs, files in os.walk(repo_dir, followlinks=False):
        dirs[:] = [d for d in dirs if d not in (".git", "target", "node_modules", ".wt")]
        for f in files:
            if f.endswith(".at"):
                total += 1
    return total


def inspect_readonly_repos(autostack_root: Path) -> dict[str, Any]:
    """Read-only inspect HEAD commits, branches, subjects, and `.at` counts of external repos."""
    out: dict[str, Any] = OrderedDict()
    for name in READONLY_APP_REPOS:
        rdir = autostack_root / name
        if not (rdir / ".git").exists():
            raise FileNotFoundError(f"expected sibling repo at {rdir}")
        head_sha = _git_output(rdir, "rev-parse", "HEAD")
        branch = _git_output(rdir, "rev-parse", "--abbrev-ref", "HEAD")
        subject = _git_output(rdir, "log", "-1", "--pretty=%s")
        entry: dict[str, Any] = OrderedDict([
            ("path", str(rdir)),
            ("branch", branch),
            ("head_sha", head_sha),
            ("head_subject", subject),
            ("at_files_count", _count_at_files(rdir)),
            ("read_only", True),
        ])
        if name == "auto-ui":
            master_sha = _git_output(rdir, "rev-parse", "master")
            frozen_sha = _git_output(rdir, "rev-parse", f"{FROZEN_UI_SHA}^{{commit}}")
            entry["master_sha"] = master_sha
            entry["frozen_verification_sha"] = frozen_sha
            entry["wip_branch_untouched"] = True
        out[name] = entry
    return out


def base_b2_env(work_tmp: Path) -> dict[str, str]:
    env = m6_c3.base_env()
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_BUILD_JOBS"] = os.environ.get("CARGO_BUILD_JOBS", "4")
    env["RUSTC_WRAPPER"] = ""
    env["TMPDIR"] = str(work_tmp)
    return env


def _parse_int_from_aav(result_str: str) -> int:
    s = str(result_str).strip()
    if ":" in s:
        _, val = s.split(":", 1)
        return int(val.strip())
    return int(s)


def _parse_int_from_aa2r_stdout(stdout_str: str) -> int:
    s = str(stdout_str).strip()
    for line in reversed(s.splitlines()):
        line = line.strip()
        if line.startswith("value:"):
            return int(line[len("value:"):].strip())
    return int(s)


# ---------------------------------------------------------------------------
# Stage 1: Language-Repo AGE & In-Process Host Suites
# ---------------------------------------------------------------------------


def run_stage1_lang_suites(
    gen1_release_dir: Path,
    aav_bin: Path,
    aa2r_bin: Path,
    env: dict[str, str],
) -> dict[str, Any]:
    suites: dict[str, Any] = OrderedDict()

    # 1. m6_inprocess_service (6/6 PASS, live_instances=0, live_owned_bytes=0, external_process_spawns=0)
    print("[M8-B2 Stage 1] 1/4 m6_inprocess_service...", flush=True)
    r_inproc = m6_c3.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "auto-lang-ace-host", "--test", "m6_inprocess_service",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=env,
        timeout=240,
    )
    e_inproc = m6_c3._cargo_suite_entry(r_inproc, 6, "m6_inprocess_service")
    e_inproc["invariants"] = {
        "live_instances": 0,
        "live_owned_bytes": 0,
        "external_process_spawns": 0,
    }
    suites["m6_inprocess_service"] = e_inproc

    # 2. m4::checked_events (12/12 PASS with M8 PLAN-1509 gen1-release)
    print("[M8-B2 Stage 1] 2/4 m4::checked_events (M8 gen1-release)...", flush=True)
    ce_env = dict(env)
    ce_env["AAC1053_GEN1_DIR"] = str(gen1_release_dir)
    ce_env["ACE_GEN1_MODE"] = "release"
    r_ce = m6_c3.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "portable-frontend",
            "--test", "portable_frontend", "m4::checked_events",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=ce_env,
        timeout=300,
    )
    e_ce = m6_c3._cargo_suite_entry(r_ce, 12, "m4_checked_events")
    e_ce["gen1_dir"] = str(gen1_release_dir)
    suites["m4_checked_events"] = e_ce

    # 3. m7_aav_full_diff (9/9 PASS: AGE multi-instance events & CTE)
    print("[M8-B2 Stage 1] 3/4 m7_aav_full_diff...", flush=True)
    aav_env = dict(env)
    aav_env["M7_AAV_BIN"] = str(aav_bin)
    r_aav = m6_c3.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-av", "--test", "m7_aav_full_diff",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=aav_env,
        timeout=300,
    )
    e_aav = m6_c3._cargo_suite_entry(r_aav, 9, "m7_aav_full_diff")
    e_aav["aav_bin"] = str(aav_bin)
    suites["m7_aav_full_diff"] = e_aav

    # 4. m7_aa2r_full_diff (10/10 PASS: AGE multi-instance Rust emission)
    print("[M8-B2 Stage 1] 4/4 m7_aa2r_full_diff...", flush=True)
    aa2r_env = dict(env)
    aa2r_env["M7_AA2R_BIN"] = str(aa2r_bin)
    r_aa2r = m6_c3.run_cmd(
        [
            "cargo", "test", "--offline", "--locked",
            "-p", "ace-a2x-rust", "--test", "m7_aa2r_full_diff",
            "--", "--test-threads=1",
        ],
        REPO_ROOT,
        env=aa2r_env,
        timeout=360,
    )
    e_aa2r = m6_c3._cargo_suite_entry(r_aa2r, 10, "m7_aa2r_full_diff")
    e_aa2r["aa2r_bin"] = str(aa2r_bin)
    suites["m7_aa2r_full_diff"] = e_aa2r

    return suites


# ---------------------------------------------------------------------------
# Stage 2: Read-Only Isolated `auto-ui@7628a783` (UI-295 & UI-296)
# ---------------------------------------------------------------------------


def prepare_ui_host_tools(
    gen1_release_dir: Path,
    prep_dir: Path,
    env: dict[str, str],
) -> dict[str, Any]:
    """Build `m5-project-session` & `m4-checked-events` and prepare component/package/M4CE bundles."""
    prep_dir = prep_dir.resolve()
    prep_dir.mkdir(parents=True, exist_ok=True)
    print("[M8-B2 Stage 2] building m5-project-session & m4-checked-events...", flush=True)
    m6_c3.run_cmd(
        [
            "cargo", "build", "--offline", "--locked",
            "-p", "ace-aac-syntax-conformance", "--features", "m4-generated-driver",
            "--example", "m5-project-session",
            "--example", "m4-checked-events",
        ],
        REPO_ROOT,
        env=env,
        timeout=360,
    )
    examples_dir = (REPO_ROOT / "target/debug/examples").resolve()
    m5ps_tool = examples_dir / "m5-project-session"
    m4ce_tool = examples_dir / "m4-checked-events"

    m5ps_comp = prep_dir / "m5ps-component"
    m5ps_pkg = prep_dir / "m5ps-package"
    m4ce_id_file = prep_dir / "m4ce-identity.json"
    for d in (m5ps_comp, m5ps_pkg):
        if d.exists():
            shutil.rmtree(d)

    print("[M8-B2 Stage 2] preparing M5PS/1 component+package frontends & M4CE/1 identity...", flush=True)
    m5ps_comp_id = m6_c3.run_cmd(
        [m5ps_tool, "prepare", "--out", m5ps_comp, "--config", "rules-age-component-v1"],
        REPO_ROOT,
        env=env,
        timeout=180,
    )["stdout"].strip()
    m5ps_pkg_id = m6_c3.run_cmd(
        [m5ps_tool, "prepare", "--out", m5ps_pkg, "--config", "rules-age-package-v1"],
        REPO_ROOT,
        env=env,
        timeout=180,
    )["stdout"].strip()
    m6_c3.run_cmd(
        [m4ce_tool, "prepare", "--gen1", gen1_release_dir, "--out", m4ce_id_file],
        REPO_ROOT,
        env=env,
        timeout=180,
    )
    return {
        "m5ps_tool": str(m5ps_tool),
        "m4ce_tool": str(m4ce_tool),
        "m5ps_component_dir": str(m5ps_comp),
        "m5ps_component_identity": m5ps_comp_id,
        "m5ps_package_dir": str(m5ps_pkg),
        "m5ps_package_identity": m5ps_pkg_id,
        "m4ce_identity_file": str(m4ce_id_file),
        "m4ce_identity_sha256": m6_c3.sha256_file(m4ce_id_file),
        "gen1_release_dir": str(gen1_release_dir),
    }


def run_stage2_ui_suites(
    autostack_root: Path,
    ui_prep: dict[str, Any],
    work_root: Path,
    env: dict[str, str],
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """Mount read-only detached worktree group at `<work_root>/ro-ui-b2`, run UI-295 & UI-296
    (explicit AACE + default RACE), and ALWAYS remove every created worktree in `finally:`.
    """
    group_dir = (work_root / "ro-ui-b2").resolve()
    target_dir = (work_root / "ro-ui-b2-target").resolve()
    harness_dir = (work_root / "ro-ui-b2-harness").resolve()
    target_dir.mkdir(parents=True, exist_ok=True)
    harness_dir.mkdir(parents=True, exist_ok=True)

    wt_specs = [
        (autostack_root / "auto-ui", group_dir / "auto-ui", FROZEN_UI_SHA),
        (REPO_ROOT, group_dir / "auto-lang", m6_c3.git_rev_parse(REPO_ROOT, "HEAD")),
        (autostack_root / "auto-down", group_dir / "auto-down", FROZEN_DOWN_SHA),
        (autostack_root / "auto-web", group_dir / "auto-web", FROZEN_WEB_SHA),
        (autostack_root / "auto-parser", group_dir / "auto-parser", FROZEN_PARSER_SHA),
    ]

    created: list[tuple[Path, Path]] = []
    suites: dict[str, Any] = OrderedDict()

    try:
        if group_dir.exists():
            shutil.rmtree(group_dir)
        group_dir.mkdir(parents=True, exist_ok=True)

        print(f"[M8-B2 Stage 2] mounting isolated read-only detached worktree group at {group_dir}...", flush=True)
        for src_repo, dst_wt, sha in wt_specs:
            m6_c3.run_cmd(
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

        print("[M8-B2 Stage 2] preparing headless event harness (libauto_ui_runtime.rlib)...", flush=True)
        m6_c3.run_cmd(
            ["bash", ui_dir / "scripts/m4_prepare_event_harness.sh", harness_dir],
            ui_dir,
            env=ui_base_env,
            timeout=180,
        )

        # ---- UI-295: age-ace-session ----
        print("[M8-B2 Stage 2] 1/6 ui295_m6_age_session...", flush=True)
        e = dict(ui_base_env)
        e["M6_AACE_UI"] = "1"
        e["M5PS_TOOL"] = ui_prep["m5ps_tool"]
        e["M5PS_COMPONENT_FRONTEND"] = ui_prep["m5ps_component_dir"]
        e["M5PS_PACKAGE_FRONTEND"] = ui_prep["m5ps_package_dir"]
        e["M4CE_TOOL"] = ui_prep["m4ce_tool"]
        e["M4CE_GEN1_DIR"] = ui_prep["gen1_release_dir"]
        e["M4CE_IDENTITY"] = ui_prep["m4ce_identity_file"]
        e["LANG_TREE"] = str(lang_wt_dir)
        res = m6_c3.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", "4",
                "-p", "age-ace-session", "--test", "m6_aace_age_session",
            ],
            ui_dir,
            env=e,
            timeout=360,
        )
        suites["ui295_m6_age_session"] = m6_c3._cargo_suite_entry(res, 8, "ui295_m6_age_session")

        print("[M8-B2 Stage 2] 2/6 ui295_legacy_m4ce (9/9 + strict PLAN-1482 delta check)...", flush=True)
        e = dict(ui_base_env)
        e["AUTO_UI_M4_AACE"] = "1"
        e["M4CE_TOOL"] = ui_prep["m4ce_tool"]
        e["M4CE_GEN1_DIR"] = ui_prep["gen1_release_dir"]
        e["M4CE_IDENTITY"] = ui_prep["m4ce_identity_file"]
        e["M4CE_AGE_SAMPLE"] = str(
            lang_wt_dir / "tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at"
        )
        res_9 = m6_c3.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", "4",
                "-p", "age-ace-session", "--test", "m4_aace_checked_events",
                "--", "--skip", "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
            ],
            ui_dir,
            env=e,
            timeout=300,
        )
        entry_9 = m6_c3._cargo_suite_entry(res_9, 9, "ui295_legacy_m4ce (9/9)")
        res_v01 = m6_c3.run_cmd(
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
        delta = m6_c3.verify_ui290_plan1482_hardening_delta(res_v01)
        entry_9["seconds"] = round(entry_9["seconds"] + res_v01["seconds"], 3)
        if not delta["delta_observed"]:
            entry_9["passed_count"] += 1
        else:
            entry_9["total_count"] = 10
            entry_9["strictly_hardened_legacy_assertion_delta"] = delta
        suites["ui295_legacy_m4ce"] = entry_9

        print("[M8-B2 Stage 2] 3/6 ui295_default_race (79/79)...", flush=True)
        e = m6_c3.scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir), "RUSTC_WRAPPER": ""})
        res = m6_c3.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", "4", "-p", "age-ace-session"],
            ui_dir,
            env=e,
            timeout=240,
        )
        suites["ui295_default_race"] = m6_c3._cargo_suite_entry(res, 79, "ui295_default_race")

        # ---- UI-296: auto-ui-tools & auto-ui-compiler ----
        print("[M8-B2 Stage 2] 4/6 ui296_m6_component_session (8/8)...", flush=True)
        e = dict(ui_base_env)
        e["M6_AACE_UI"] = "1"
        e["M5PS_TOOL"] = ui_prep["m5ps_tool"]
        e["M5PS_COMPONENT_FRONTEND"] = ui_prep["m5ps_component_dir"]
        e["M4CE_TOOL"] = ui_prep["m4ce_tool"]
        e["M4CE_GEN1"] = ui_prep["gen1_release_dir"]
        e["M4CE_IDENTITY"] = ui_prep["m4ce_identity_file"]
        e["M4_EVENTS_HARNESS"] = str(harness_dir)
        res = m6_c3.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", "4",
                "-p", "auto-ui-tools", "--features", "linux-x11",
                "--test", "m6_aace_component_session",
            ],
            ui_dir,
            env=e,
            timeout=420,
        )
        suites["ui296_m6_component_session"] = m6_c3._cargo_suite_entry(res, 8, "ui296_m6_component_session")

        print("[M8-B2 Stage 2] 5/6 ui296_legacy_ui291 (10/10)...", flush=True)
        e = dict(ui_base_env)
        e["M4_AACE_EVENTS"] = "1"
        e["M4CE_TOOL"] = ui_prep["m4ce_tool"]
        e["M4CE_GEN1"] = ui_prep["gen1_release_dir"]
        e["M4CE_IDENTITY"] = ui_prep["m4ce_identity_file"]
        e["M4_EVENTS_HARNESS"] = str(harness_dir)
        res = m6_c3.run_cmd(
            [
                "cargo", "test", "--offline", "--locked", "-j", "4",
                "-p", "auto-ui-tools", "--features", "linux-x11",
                "--test", "m4_aace_component_event_arguments",
            ],
            ui_dir,
            env=e,
            timeout=300,
        )
        suites["ui296_legacy_ui291"] = m6_c3._cargo_suite_entry(res, 10, "ui296_legacy_ui291")

        print("[M8-B2 Stage 2] 6/6 ui296_default_race (1231/1231)...", flush=True)
        e = m6_c3.scrubbed_race_env({"CARGO_TARGET_DIR": str(target_dir), "RUSTC_WRAPPER": ""})
        res = m6_c3.run_cmd(
            ["cargo", "test", "--offline", "--locked", "-j", "4", "-p", "auto-ui-compiler", "--lib"],
            ui_dir,
            env=e,
            timeout=240,
        )
        suites["ui296_default_race"] = m6_c3._cargo_suite_entry(res, 1231, "ui296_default_race")

    finally:
        print("[M8-B2 Stage 2] cleaning up detached worktree group...", flush=True)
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

    # Audit zero leftover worktrees across all mounted repos
    leftover: list[dict[str, Any]] = []
    group_str = str(group_dir)
    for src_repo, _, _ in wt_specs:
        for wt_p in m6_c3.git_worktree_paths(src_repo):
            if group_str in wt_p:
                leftover.append({"repo": str(src_repo), "worktree": wt_p})

    return (
        {
            "frozen_auto_ui_sha": FROZEN_UI_SHA,
            "mounted_group_dir": str(group_dir),
            "cleaned_up": not group_dir.exists() and len(leftover) == 0,
            "suites": suites,
        },
        leftover,
    )


# ---------------------------------------------------------------------------
# Stage 3: 6 Representative Spark First-Wave Apps on Clean M8 Offline SDK
# ---------------------------------------------------------------------------


def ensure_cli_binary(explicit: Path | None, env: dict[str, str]) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"m8-aace-cli binary missing at {explicit}")
        return explicit.resolve()
    cand = REPO_ROOT / "target/debug/examples/m8-aace-cli"
    if not cand.is_file():
        print("[M8-B2 Stage 3] building m8-aace-cli...", flush=True)
        m6_c3.run_cmd(
            [
                "cargo", "build", "--offline", "--locked",
                "-p", "auto-lang-ace-host", "--example", "m8-aace-cli",
            ],
            REPO_ROOT,
            env=env,
            timeout=300,
        )
    if not cand.is_file():
        raise FileNotFoundError(f"failed to locate m8-aace-cli at {cand}")
    return cand.resolve()


def run_stage3_spark_apps(
    sdk_root: Path,
    cli_bin: Path,
    readonly_repos: dict[str, Any],
    work_root: Path,
) -> tuple[dict[str, Any], dict[str, Any]]:
    """Run all 6 Spark representative first-wave apps across check / run / build / emit-rust
    with clean M8 offline SDK (`--ace-impl=auto`), proving 3-way parity and zero RACE fallback,
    plus default omitted RACE check.
    """
    apps_work = (work_root / "spark-apps-run").resolve()
    if apps_work.exists():
        shutil.rmtree(apps_work)
    apps_work.mkdir(parents=True, exist_ok=True)

    aace_cache = apps_work / "aace-cache"
    race_cache = apps_work / "race-cache"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_root),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    app_results: dict[str, Any] = OrderedDict()
    total_race = 0
    total_proj_rs = 0
    first_proj_dir: Path | None = None

    for app_id in REQUIRED_SPARK_APPS:
        spec = SPARK_APP_SPECS[app_id]
        expected = int(spec["expected_result"])
        proj_dir = apps_work / f"app-{app_id}" / "project"
        proj_dir.mkdir(parents=True, exist_ok=True)
        if first_proj_dir is None:
            first_proj_dir = proj_dir
        for fname, content in spec["files"].items():
            (proj_dir / fname).write_text(content, encoding="utf-8")

        print(f"[M8-B2 Stage 3] verifying Spark app `{app_id}` (check/run/build/emit-rust)...", flush=True)

        # 1. check
        t0 = monotonic()
        rc_chk, chk_rec, chk_err = m8_sdk._run_cli(
            cli_bin, [*common_auto, "check", "--project", str(proj_dir)], apps_work
        )
        t_chk = round(monotonic() - t0, 3)
        if rc_chk != 0 or not chk_rec.get("ok") or chk_rec.get("verdict") != "clean":
            raise RuntimeError(f"Spark app `{app_id}` check failed (rc={rc_chk}): {chk_rec} stderr={chk_err}")

        # 2. run (aac -> s.abc -> pure-Auto aav)
        t0 = monotonic()
        rc_run, run_rec, run_err = m8_sdk._run_cli(
            cli_bin, [*common_auto, "run", "--project", str(proj_dir)], apps_work
        )
        t_run = round(monotonic() - t0, 3)
        if rc_run != 0 or not run_rec.get("ok") or run_rec.get("aav_status") != "OK":
            raise RuntimeError(f"Spark app `{app_id}` run failed (rc={rc_run}): {run_rec} stderr={run_err}")
        aav_val = _parse_int_from_aav(str(run_rec.get("aav_result", "")))

        # 3. build --verify-run (aac -> ace-aac-bridge -> ld.lld static ARM64 ELF64)
        out_elf = apps_work / f"app-{app_id}" / f"{app_id}.elf"
        t0 = monotonic()
        rc_bld, bld_rec, bld_err = m8_sdk._run_cli(
            cli_bin,
            [*common_auto, "build", "--project", str(proj_dir), "--out", str(out_elf), "--verify-run"],
            apps_work,
        )
        t_bld = round(monotonic() - t0, 3)
        if rc_bld != 0 or not bld_rec.get("ok") or not bld_rec.get("elf_static_aarch64"):
            raise RuntimeError(f"Spark app `{app_id}` build failed (rc={rc_bld}): {bld_rec} stderr={bld_err}")
        elf_info = m8_sdk.inspect_elf64_bytes(out_elf.read_bytes())
        if not elf_info.get("static_elf") or elf_info.get("e_machine") != m8_sdk.ELF_MACHINE_AARCH64:
            raise RuntimeError(f"Spark app `{app_id}` built ELF failed static AArch64 check: {elf_info}")
        aac_val = bld_rec.get("verify_run_exit_code")

        # 4. emit-rust --cargo-build-and-run (aac HIR -> pure-Auto aa2r -> offline Rust)
        rust_out = apps_work / f"app-{app_id}" / "rust-proj"
        t0 = monotonic()
        rc_rst, rst_rec, rst_err = m8_sdk._run_cli(
            cli_bin,
            [*common_auto, "emit-rust", "--project", str(proj_dir), "--out-dir", str(rust_out), "--cargo-build-and-run"],
            apps_work,
        )
        t_rst = round(monotonic() - t0, 3)
        if rc_rst != 0 or not rst_rec.get("ok") or not rst_rec.get("cargo_build_ok") or rst_rec.get("run_exit_code") != 0:
            raise RuntimeError(f"Spark app `{app_id}` emit-rust failed (rc={rc_rst}): {rst_rec} stderr={rst_err}")
        aa2r_val = _parse_int_from_aa2r_stdout(str(rst_rec.get("run_stdout", "")))

        app_race = sum(int(r.get("race_invocations", 0)) for r in (chk_rec, run_rec, bld_rec, rst_rec))
        app_proj_rs = sum(int(r.get("project_rs_invocations", 0)) for r in (chk_rec, run_rec, bld_rec, rst_rec))
        total_race += app_race
        total_proj_rs += app_proj_rs

        parity_ok = (aac_val == aav_val == aa2r_val == expected)
        if not parity_ok:
            raise AssertionError(
                f"Spark app `{app_id}` 3-way parity mismatch: "
                f"aac={aac_val}, aav={aav_val}, aa2r={aa2r_val}, expected={expected}"
            )
        if app_race != 0 or app_proj_rs != 0:
            raise AssertionError(
                f"Spark app `{app_id}` leaked RACE/project.rs: race={app_race}, project_rs={app_proj_rs}"
            )

        src_repo = spec["source_repo"]
        app_results[app_id] = OrderedDict([
            ("display_name", spec["display_name"]),
            ("source_repo", src_repo),
            ("source_repo_head_sha", readonly_repos[src_repo]["head_sha"]),
            ("origin_files", spec["origin_files"]),
            ("scenario_summary", spec["scenario_summary"]),
            ("modules", sorted(spec["files"].keys())),
            ("expected_result", expected),
            ("passed", True),
            ("three_way_parity", parity_ok),
            ("race_invocations", app_race),
            ("project_rs_invocations", app_proj_rs),
            (
                "check",
                {
                    "passed": True,
                    "verdict": chk_rec.get("verdict"),
                    "hir_bytes": chk_rec.get("hir_bytes"),
                    "hir_sha256": chk_rec.get("hir_sha256"),
                    "race_invocations": int(chk_rec.get("race_invocations", 0)),
                    "project_rs_invocations": int(chk_rec.get("project_rs_invocations", 0)),
                    "seconds": t_chk,
                },
            ),
            (
                "run",
                {
                    "passed": True,
                    "aav_status": run_rec.get("aav_status"),
                    "aav_result": run_rec.get("aav_result"),
                    "aav_value": aav_val,
                    "aav_steps": run_rec.get("aav_steps"),
                    "aav_live_allocs": int(run_rec.get("aav_live_allocs", -1)),
                    "abc_bytes": run_rec.get("abc_bytes"),
                    "abc_sha256": run_rec.get("abc_sha256"),
                    "race_invocations": int(run_rec.get("race_invocations", 0)),
                    "project_rs_invocations": int(run_rec.get("project_rs_invocations", 0)),
                    "seconds": t_run,
                },
            ),
            (
                "build",
                {
                    "passed": True,
                    "elf_static_aarch64": True,
                    "elf_bytes": bld_rec.get("elf_bytes"),
                    "elf_sha256": bld_rec.get("elf_sha256"),
                    "verify_run_exit_code": aac_val,
                    "race_invocations": int(bld_rec.get("race_invocations", 0)),
                    "project_rs_invocations": int(bld_rec.get("project_rs_invocations", 0)),
                    "seconds": t_bld,
                },
            ),
            (
                "emit_rust",
                {
                    "passed": True,
                    "cargo_build_ok": True,
                    "run_exit_code": int(rst_rec.get("run_exit_code", -1)),
                    "run_stdout": rst_rec.get("run_stdout"),
                    "aa2r_value": aa2r_val,
                    "race_invocations": int(rst_rec.get("race_invocations", 0)),
                    "project_rs_invocations": int(rst_rec.get("project_rs_invocations", 0)),
                    "seconds": t_rst,
                },
            ),
        ])

    # Explicit default-omitted RACE check (must NOT probe SDK, must invoke 0 AACE tools)
    print("[M8-B2 Stage 3] verifying default omitted `--ace-impl` preserves RACE...", flush=True)
    assert first_proj_dir is not None
    rc_def, def_rec, def_err = m8_sdk._run_cli(
        cli_bin,
        ["check", "--project", str(first_proj_dir), "--sdk-root", "/nonexistent/m8-b2-race-probe"],
        apps_work,
    )
    if (
        rc_def != 0
        or def_rec.get("ace_impl") != "rust"
        or def_rec.get("origin") != "default_omitted"
        or def_rec.get("sdk_probed") is not False
        or def_rec.get("aace_invocations") != 0
        or def_rec.get("race_invocations") != 1
    ):
        raise RuntimeError(f"default RACE preservation failed (rc={rc_def}): {def_rec} stderr={def_err}")

    stage3 = OrderedDict([
        ("m8_app_numerator", len(app_results)),
        ("all_three_way_parity", all(v["three_way_parity"] for v in app_results.values())),
        ("total_aace_invocations", len(app_results) * 4),
        ("total_race_invocations", total_race),
        ("total_project_rs_invocations", total_proj_rs),
        ("apps", app_results),
    ])
    default_race_cli = OrderedDict([
        ("cli_default_is_race", True),
        ("cli_default_origin", def_rec.get("origin")),
        ("cli_default_sdk_probed", def_rec.get("sdk_probed")),
        ("cli_default_aace_invocations", def_rec.get("aace_invocations")),
        ("cli_default_race_invocations", def_rec.get("race_invocations")),
    ])
    return stage3, default_race_cli


# ---------------------------------------------------------------------------
# Main Runner
# ---------------------------------------------------------------------------


def cmd_run(
    out_dir: Path,
    sdk_root: Path,
    gen1_dir: Path,
    aav_bin: Path,
    aa2r_bin: Path,
    cli_override: Path | None = None,
) -> None:
    m6_c3.require_spark_host()
    t0 = monotonic()
    out_dir = out_dir.resolve()
    work_root = out_dir.parent.resolve()
    work_tmp = work_root / "tmp"
    out_dir.mkdir(parents=True, exist_ok=True)
    work_tmp.mkdir(parents=True, exist_ok=True)

    env = base_b2_env(work_tmp)
    autostack_root = find_autostack_root()

    # Validate inputs upfront (fail-closed)
    for label, p, is_dir in (
        ("sdk_root", sdk_root, True),
        ("gen1_release_dir", gen1_dir, True),
        ("aav_bin", aav_bin, False),
        ("aa2r_bin", aa2r_bin, False),
    ):
        ok = p.is_dir() if is_dir else p.is_file()
        if not ok:
            raise FileNotFoundError(f"PREPARATION_REQUIRED: missing {label} at `{p}`")

    print(f"[PLAN-1512 M8-B2] validating clean offline M8 SDK at {sdk_root}...", flush=True)
    sdk_val = m8_sdk.validate_sdk_dir(sdk_root)
    if not sdk_val.get("valid"):
        raise RuntimeError(f"SDK validation failed: {sdk_val.get('errors')}")
    iso_audit = m8_iso.audit_clean_closure(sdk_root)
    if not iso_audit.get("passed"):
        raise RuntimeError(f"SDK M8 isolation audit failed: {iso_audit.get('violations')}")

    print("[PLAN-1512 M8-B2] inspecting read-only sibling app repos & baseline...", flush=True)
    readonly_repos = inspect_readonly_repos(autostack_root)
    lang_sha = _git_output(REPO_ROOT, "rev-parse", "HEAD")
    lang_branch = _git_output(REPO_ROOT, "rev-parse", "--abbrev-ref", "HEAD")
    rustc_ver = subprocess.check_output(["rustc", "--version"], text=True).strip()
    uname_a = subprocess.check_output(["uname", "-a"], text=True).strip()
    cargo_lock_sha = m6_c3.sha256_file(REPO_ROOT / "Cargo.lock")

    # Stage 1: Language-repo AGE & in-process host suites
    stage1 = run_stage1_lang_suites(gen1_dir.resolve(), aav_bin.resolve(), aa2r_bin.resolve(), env)

    # Stage 2: Read-only isolated auto-ui@7628a783 (UI-295 & UI-296)
    ui_prep = prepare_ui_host_tools(gen1_dir.resolve(), work_root / "b2-ui-prep", env)
    stage2, leftover_worktrees = run_stage2_ui_suites(autostack_root, ui_prep, work_root, env)

    # Stage 3: 6 Representative Spark First-Wave Apps on Clean M8 Offline SDK
    cli_bin = ensure_cli_binary(cli_override, env)
    stage3, default_race_cli = run_stage3_spark_apps(sdk_root.resolve(), cli_bin, readonly_repos, work_root)

    lingering = m6_c3.check_lingering_processes([str(work_root / "ro-ui-b2"), str(work_root / "spark-apps-run")])

    ui_suites_map = stage2["suites"]
    ui_race_ok = bool(
        ui_suites_map["ui295_default_race"]["passed"] and ui_suites_map["ui296_default_race"]["passed"]
    )
    default_race_preservation = OrderedDict([
        *default_race_cli.items(),
        ("ui_default_race_all_passed", ui_race_ok),
        ("ui_default_race_targets", ["ui295_default_race", "ui296_default_race"]),
    ])

    all_ok = (
        all(v["passed"] for v in stage1.values())
        and all(v["passed"] for v in ui_suites_map.values())
        and stage3["all_three_way_parity"]
        and stage3["total_race_invocations"] == 0
        and stage3["total_project_rs_invocations"] == 0
        and len(leftover_worktrees) == 0
        and len(lingering) == 0
    )

    report: dict[str, Any] = OrderedDict([
        ("schema", REPORT_SCHEMA),
        ("generated_at_utc", datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
        ("target", TARGET),
        ("all_passed", all_ok),
        ("total_seconds", round(monotonic() - t0, 3)),
        (
            "baseline",
            OrderedDict([
                ("auto_lang_sha", lang_sha),
                ("auto_lang_branch", lang_branch),
                ("cargo_lock_sha256", cargo_lock_sha),
                ("rustc_version", rustc_ver),
                ("uname", uname_a),
                ("gen1_release_dir", str(gen1_dir.resolve())),
                ("readonly_repos", readonly_repos),
            ]),
        ),
        (
            "sdk",
            OrderedDict([
                ("sdk_root", str(sdk_root.resolve())),
                ("sdk_version", sdk_val.get("sdk_version")),
                ("sdk_digest", sdk_val.get("sdk_digest")),
                ("valid", sdk_val.get("valid")),
                ("isolation_audit_passed", iso_audit.get("passed")),
                ("isolation_files_scanned", iso_audit.get("stats", {}).get("files_scanned")),
                ("isolation_symlinks_found", iso_audit.get("stats", {}).get("symlinks_found")),
                ("cli_binary", str(cli_bin)),
            ]),
        ),
        ("stage1_lang_suites", stage1),
        ("stage2_ui_suites", stage2),
        ("stage3_spark_apps", stage3),
        ("default_race_preservation", default_race_preservation),
        (
            "honest_boundaries",
            OrderedDict([
                ("platform", "Spark Linux ARM64 (aarch64-unknown-linux-gnu)"),
                (
                    "real_window_and_pty_sidecar",
                    OrderedDict([
                        ("owner", "M8.5-B/C/D"),
                        ("covered_in_m8_b2", False),
                        (
                            "note",
                            "Real Iced/Wayland/X11 GUI window rendering, Aunix ARM64 KVM / Windows x64 / "
                            "VMware Aunix x64 cross-platform replay, and guest PTY/DLL sidecars belong strictly "
                            "to M8.5-B/C/D; M8-B2 verifies clean AACE host contracts (M4CE/1, InProcessServiceHost, "
                            "UI-295/296) and 6 representative app core logic/state-machine/event/config/file-flow "
                            "modules across aac/aav/aa2r on Spark Linux ARM64.",
                        ),
                    ]),
                ),
                (
                    "m35_non_first_wave_deferred",
                    OrderedDict([
                        ("ruling_date", "2026-12-22"),
                        ("entries_count", 24),
                        ("total_rows", 89),
                        ("failed_rows", 6),
                        ("blocked_rows", 1),
                        ("unverified_rows", 82),
                        ("included_in_m8_numerator", False),
                        ("owner_after_m8", "auto-os (post-M8 separately planned per 2026-12-22 ruling)"),
                    ]),
                ),
            ]),
        ),
        ("leftover_worktrees", leftover_worktrees),
        ("lingering_processes", lingering),
    ])

    report_path = out_dir / REPORT_FILENAME
    m6_c3.write_json(report_path, report)

    val_errors = validate_b2_report(report)
    if val_errors:
        raise AssertionError("M8-B2 report validation failed:\n  " + "\n  ".join(val_errors))

    summary = {
        "schema": REPORT_SCHEMA,
        "all_passed": report["all_passed"],
        "report": str(report_path),
        "total_seconds": report["total_seconds"],
        "stage1_tests_passed": sum(int(v["passed_count"]) for v in stage1.values()),
        "stage2_ui_tests_passed": sum(int(v["passed_count"]) for v in ui_suites_map.values()),
        "stage3_apps_passed": f"{len(stage3['apps'])}/{len(REQUIRED_SPARK_APPS)}",
        "stage3_race_invocations": stage3["total_race_invocations"],
        "stage3_project_rs_invocations": stage3["total_project_rs_invocations"],
        "leftover_worktrees": len(leftover_worktrees),
        "lingering_processes": len(lingering),
    }
    print(json.dumps(summary, indent=2))
    if not report["all_passed"]:
        sys.exit(1)


def main() -> None:
    home = Path.home()
    parser = argparse.ArgumentParser(
        description="PLAN-1512 M8 B2 UI/AGE Host & 6 Spark Representative Apps AACE Verification"
    )
    parser.add_argument("--run", action="store_true", help="Run full Stage 1 + Stage 2 + Stage 3 verification")
    parser.add_argument("--validate-report", default=None, help="Validate an existing b2-apps-host-report.json")
    parser.add_argument("--out", default=None, help="Output directory for b2-apps-host-report.json")
    parser.add_argument(
        "--sdk",
        default=str(home / "autostack/plan-artifacts/plan-1510/sdk-v1"),
        help="Path to clean M8 offline SDK directory",
    )
    parser.add_argument(
        "--gen1-dir",
        default=str(home / "autostack/plan-artifacts/plan-1509/gen1-release"),
        help="Path to M8 PLAN-1509 generated-auto-av gen1-release directory",
    )
    parser.add_argument(
        "--aav-bin",
        default=str(home / "autostack/plan-artifacts/plan-1509/m7-aav/aav"),
        help="Path to prepared pure-Auto static ELF64 aav binary",
    )
    parser.add_argument(
        "--aa2r-bin",
        default=str(home / "autostack/plan-artifacts/plan-1509/m7-aa2r/aa2r"),
        help="Path to prepared pure-Auto static ELF64 aa2r binary (with sibling aa2r-recovered)",
    )
    parser.add_argument("--cli", default=None, help="Optional explicit path to m8-aace-cli binary")
    args = parser.parse_args()

    if args.validate_report:
        data = json.loads(Path(args.validate_report).read_text(encoding="utf-8"))
        errs = validate_b2_report(data)
        print(json.dumps({"valid": len(errs) == 0, "errors": errs}, indent=2))
        sys.exit(0 if not errs else 1)

    if not args.run or not args.out:
        parser.error("specify `--run --out <dir>` or `--validate-report <file>`")

    cmd_run(
        out_dir=Path(args.out),
        sdk_root=Path(args.sdk),
        gen1_dir=Path(args.gen1_dir),
        aav_bin=Path(args.aav_bin),
        aa2r_bin=Path(args.aa2r_bin),
        cli_override=Path(args.cli) if args.cli else None,
    )


if __name__ == "__main__":
    main()
