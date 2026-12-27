#!/usr/bin/env python3
"""PLAN-1512 (M8 B2): Fast unit & negative-control tests (<= 10.000s, zero implicit builds).

Covers:
  - Schema validation of `m8.b2-apps-host-verify/1`
  - Negative controls:
      * missing any of the 6 required Spark first-wave apps
      * 3-way parity mismatch between aac / aav / aa2r
      * race_invocations > 0 or project_rs_invocations > 0
      * leftover_worktrees > 0 or lingering_processes > 0
      * M3.5 non-first-wave 89 rows / 24 entries improperly mixed into M8 numerator
      * Stage 1 in-process invariants (live_instances/live_owned_bytes/external_process_spawns)
      * Stage 2 UI-295 PLAN-1482 delta strictness
      * default RACE preservation check
  - Live validation of `docs/guides/m8-ui-host-and-apps-candidate.md`
"""

from __future__ import annotations

import copy
from pathlib import Path
import sys
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_b2_apps_host_verify as b2  # noqa: E402


def _make_valid_report() -> dict:
    sha40 = "a" * 40
    sha64 = "b" * 64
    apps = {}
    for app_id in b2.REQUIRED_SPARK_APPS:
        spec = b2.SPARK_APP_SPECS[app_id]
        exp = int(spec["expected_result"])
        apps[app_id] = {
            "display_name": spec["display_name"],
            "source_repo": spec["source_repo"],
            "source_repo_head_sha": sha40,
            "origin_files": list(spec["origin_files"]),
            "scenario_summary": spec["scenario_summary"],
            "modules": sorted(spec["files"].keys()),
            "expected_result": exp,
            "passed": True,
            "three_way_parity": True,
            "race_invocations": 0,
            "project_rs_invocations": 0,
            "check": {
                "passed": True,
                "verdict": "clean",
                "hir_bytes": 1024,
                "hir_sha256": sha64,
                "race_invocations": 0,
                "project_rs_invocations": 0,
                "seconds": 0.1,
            },
            "run": {
                "passed": True,
                "aav_status": "OK",
                "aav_result": f"i32:{exp}",
                "aav_value": exp,
                "aav_steps": 42,
                "aav_live_allocs": 0,
                "abc_bytes": 512,
                "abc_sha256": sha64,
                "race_invocations": 0,
                "project_rs_invocations": 0,
                "seconds": 0.1,
            },
            "build": {
                "passed": True,
                "elf_static_aarch64": True,
                "elf_bytes": 65536,
                "elf_sha256": sha64,
                "verify_run_exit_code": exp,
                "race_invocations": 0,
                "project_rs_invocations": 0,
                "seconds": 0.2,
            },
            "emit_rust": {
                "passed": True,
                "cargo_build_ok": True,
                "run_exit_code": 0,
                "run_stdout": f"value:{exp}",
                "aa2r_value": exp,
                "race_invocations": 0,
                "project_rs_invocations": 0,
                "seconds": 0.5,
            },
        }

    return {
        "schema": b2.REPORT_SCHEMA,
        "generated_at_utc": "2026-12-27T13:00:00Z",
        "target": b2.TARGET,
        "all_passed": True,
        "total_seconds": 12.345,
        "baseline": {
            "auto_lang_sha": sha40,
            "auto_lang_branch": "plan-1512-dev",
            "cargo_lock_sha256": sha64,
            "rustc_version": "rustc 1.100.1",
            "uname": "Linux spark 6.8.0 aarch64 GNU/Linux",
            "gen1_release_dir": "/tmp/gen1-release",
            "readonly_repos": {
                r: {"head_sha": sha40, "branch": "main", "at_files_count": 10, "read_only": True}
                for r in b2.READONLY_APP_REPOS
            },
        },
        "sdk": {
            "sdk_root": "/tmp/sdk-v1",
            "sdk_version": "0.6.0-m8.1",
            "sdk_digest": sha64,
            "valid": True,
            "isolation_audit_passed": True,
            "isolation_files_scanned": 73,
            "isolation_symlinks_found": 0,
            "cli_binary": "/tmp/m8-aace-cli",
        },
        "stage1_lang_suites": {
            "m6_inprocess_service": {
                "passed": True,
                "passed_count": 6,
                "failed_count": 0,
                "ignored_count": 0,
                "seconds": 0.4,
                "invariants": {
                    "live_instances": 0,
                    "live_owned_bytes": 0,
                    "external_process_spawns": 0,
                },
            },
            "m4_checked_events": {"passed": True, "passed_count": 12, "failed_count": 0, "ignored_count": 0, "seconds": 1.2},
            "m7_aav_full_diff": {"passed": True, "passed_count": 9, "failed_count": 0, "ignored_count": 0, "seconds": 2.1},
            "m7_aa2r_full_diff": {"passed": True, "passed_count": 10, "failed_count": 0, "ignored_count": 0, "seconds": 3.4},
        },
        "stage2_ui_suites": {
            "frozen_auto_ui_sha": b2.FROZEN_UI_SHA,
            "mounted_group_dir": "/tmp/ro-ui-b2",
            "cleaned_up": True,
            "suites": {
                "ui295_m6_age_session": {"passed": True, "passed_count": 8, "failed_count": 0, "ignored_count": 0, "seconds": 1.0},
                "ui295_legacy_m4ce": {
                    "passed": True,
                    "passed_count": 9,
                    "failed_count": 0,
                    "ignored_count": 0,
                    "total_count": 10,
                    "seconds": 1.0,
                    "strictly_hardened_legacy_assertion_delta": {
                        "delta_observed": True,
                        "first_half_swapped_identity_passed": True,
                        "second_half_panic_location": "crates/age-ace-session/tests/m4_aace_checked_events.rs:206",
                        "observed_refusal": (
                            "source.session.checked-failed: producer-manifest-refused producer (unlocated): "
                            "stripped or conflicting event preparation identity"
                        ),
                    },
                },
                "ui295_default_race": {"passed": True, "passed_count": 79, "failed_count": 0, "ignored_count": 0, "seconds": 1.0},
                "ui296_m6_component_session": {"passed": True, "passed_count": 8, "failed_count": 0, "ignored_count": 0, "seconds": 1.0},
                "ui296_legacy_ui291": {"passed": True, "passed_count": 10, "failed_count": 0, "ignored_count": 0, "seconds": 1.0},
                "ui296_default_race": {"passed": True, "passed_count": 1231, "failed_count": 0, "ignored_count": 0, "seconds": 1.0},
            },
        },
        "stage3_spark_apps": {
            "m8_app_numerator": 6,
            "all_three_way_parity": True,
            "total_aace_invocations": 24,
            "total_race_invocations": 0,
            "total_project_rs_invocations": 0,
            "apps": apps,
        },
        "default_race_preservation": {
            "cli_default_is_race": True,
            "cli_default_origin": "default_omitted",
            "cli_default_sdk_probed": False,
            "cli_default_aace_invocations": 0,
            "cli_default_race_invocations": 1,
            "ui_default_race_all_passed": True,
            "ui_default_race_targets": ["ui295_default_race", "ui296_default_race"],
        },
        "honest_boundaries": {
            "platform": "Spark Linux ARM64 (aarch64-unknown-linux-gnu)",
            "real_window_and_pty_sidecar": {
                "owner": "M8.5-B/C/D",
                "covered_in_m8_b2": False,
                "note": "Real Iced/Wayland GUI & guest PTY belong to M8.5-B/C/D.",
            },
            "m35_non_first_wave_deferred": {
                "ruling_date": "2026-12-22",
                "entries_count": 24,
                "total_rows": 89,
                "failed_rows": 6,
                "blocked_rows": 1,
                "unverified_rows": 82,
                "included_in_m8_numerator": False,
                "owner_after_m8": "auto-os",
            },
        },
        "leftover_worktrees": [],
        "lingering_processes": [],
    }


class TestM8B2AppsHostVerify(unittest.TestCase):
    def test_01_valid_report_passes(self) -> None:
        rep = _make_valid_report()
        self.assertEqual(b2.validate_b2_report(rep), [])

    def test_02_neg_missing_any_of_six_spark_apps_rejected(self) -> None:
        for missing_app in b2.REQUIRED_SPARK_APPS:
            rep = _make_valid_report()
            del rep["stage3_spark_apps"]["apps"][missing_app]
            errs = b2.validate_b2_report(rep)
            self.assertTrue(
                any(missing_app in e for e in errs),
                f"expected error for missing app `{missing_app}`, got {errs}",
            )

    def test_03_neg_three_way_parity_mismatch_rejected(self) -> None:
        # aac != aav
        rep1 = _make_valid_report()
        rep1["stage3_spark_apps"]["apps"]["notes"]["build"]["verify_run_exit_code"] = 99
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("3-way parity mismatch" in e and "notes" in e for e in errs1), errs1)

        # aav != aa2r
        rep2 = _make_valid_report()
        rep2["stage3_spark_apps"]["apps"]["launcher"]["emit_rust"]["aa2r_value"] = 123
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("3-way parity mismatch" in e and "launcher" in e for e in errs2), errs2)

        # aav_value mutated
        rep3 = _make_valid_report()
        rep3["stage3_spark_apps"]["apps"]["settings"]["run"]["aav_value"] = 1
        errs3 = b2.validate_b2_report(rep3)
        self.assertTrue(any("3-way parity mismatch" in e and "settings" in e for e in errs3), errs3)

    def test_04_neg_race_or_project_rs_invocation_rejected(self) -> None:
        rep1 = _make_valid_report()
        rep1["stage3_spark_apps"]["total_race_invocations"] = 1
        rep1["stage3_spark_apps"]["apps"]["explorer"]["race_invocations"] = 1
        rep1["stage3_spark_apps"]["apps"]["explorer"]["check"]["race_invocations"] = 1
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("race_invocations" in e for e in errs1), errs1)

        rep2 = _make_valid_report()
        rep2["stage3_spark_apps"]["total_project_rs_invocations"] = 1
        rep2["stage3_spark_apps"]["apps"]["autoterm"]["project_rs_invocations"] = 1
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("project_rs_invocations" in e for e in errs2), errs2)

    def test_05_neg_leftover_worktrees_and_lingering_processes_rejected(self) -> None:
        rep1 = _make_valid_report()
        rep1["leftover_worktrees"] = [{"repo": "/home/zpm/autostack/auto-ui", "worktree": "/tmp/ro-ui-b2/auto-ui"}]
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("leftover_worktrees" in e for e in errs1), errs1)

        rep2 = _make_valid_report()
        rep2["lingering_processes"] = [{"pid": 12345, "cmdline": "stale-worker", "marker": "ro-ui-b2"}]
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("lingering_processes" in e for e in errs2), errs2)

    def test_06_neg_non_first_wave_89_rows_mixed_into_m8_numerator_rejected(self) -> None:
        # Case A: marking included_in_m8_numerator = True
        rep1 = _make_valid_report()
        rep1["honest_boundaries"]["m35_non_first_wave_deferred"]["included_in_m8_numerator"] = True
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("89 rows" in e for e in errs1), errs1)

        # Case B: inflating m8_app_numerator or injecting a non-first-wave entry into spark_apps
        rep2 = _make_valid_report()
        rep2["stage3_spark_apps"]["m8_app_numerator"] = 30
        rep2["stage3_spark_apps"]["apps"]["auto-musk"] = copy.deepcopy(
            rep2["stage3_spark_apps"]["apps"]["counter"]
        )
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("m8_app_numerator" in e for e in errs2), errs2)
        self.assertTrue(any("non-first-wave" in e for e in errs2), errs2)

    def test_07_neg_inprocess_invariants_and_ui295_delta_rejected(self) -> None:
        rep1 = _make_valid_report()
        rep1["stage1_lang_suites"]["m6_inprocess_service"]["invariants"]["live_instances"] = 1
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("live_instances" in e for e in errs1), errs1)

        rep2 = _make_valid_report()
        rep2["stage2_ui_suites"]["suites"]["ui295_legacy_m4ce"]["strictly_hardened_legacy_assertion_delta"] = None
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("PLAN-1482 hardening delta" in e for e in errs2), errs2)

    def test_08_neg_default_race_preservation_and_aav_leak_rejected(self) -> None:
        rep1 = _make_valid_report()
        rep1["default_race_preservation"]["cli_default_sdk_probed"] = True
        errs1 = b2.validate_b2_report(rep1)
        self.assertTrue(any("cli_default_sdk_probed" in e for e in errs1), errs1)

        rep2 = _make_valid_report()
        rep2["stage3_spark_apps"]["apps"]["counter"]["run"]["aav_live_allocs"] = 2
        errs2 = b2.validate_b2_report(rep2)
        self.assertTrue(any("aav_live_allocs" in e for e in errs2), errs2)

    def test_09_guide_live_and_negative_controls(self) -> None:
        guide_path = REPO_ROOT / "docs/guides/m8-ui-host-and-apps-candidate.md"
        self.assertTrue(guide_path.is_file(), f"missing guide at {guide_path}")
        text = guide_path.read_text(encoding="utf-8")
        errs = b2.validate_b2_guide(text)
        self.assertEqual(errs, [], f"live guide validation failed: {errs}")

        bad_nfw = text + "\n非首发 89 行已纳入 M8 必过分子。\n"
        self.assertTrue(b2.validate_b2_guide(bad_nfw))

        bad_win = text + "\nWayland 已在本案真窗签收。\n"
        self.assertTrue(b2.validate_b2_guide(bad_win))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM8B2AppsHostVerify)
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    if elapsed > 10.0:
        print(f"ERROR: unit tests exceeded 10.000s budget ({elapsed:.3f}s)", file=sys.stderr)
        sys.exit(1)
    sys.exit(0 if result.wasSuccessful() else 1)
