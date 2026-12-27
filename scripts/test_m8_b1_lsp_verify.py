#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, zero implicit builds) for PLAN-1511 (M8 B1):
`scripts/m8_b1_lsp_verify.py` and `docs/guides/m8-ide-lsp-candidate.md`.

Validates:
  1. `m8.b1-lsp-verify/1` positive schema & full completeness check.
  2. Negative controls:
     - Missing required language or read-only `auto-ui` suite MUST fail.
     - Suite failure or below-minimum pass count MUST fail.
     - Resource leak (`sessions > 0`, `holds > 0`, `bytes > 0`) MUST fail.
     - Leftover detached worktree (`leftover_worktrees > 0`), lingering process,
       or non-zero symlink count MUST fail.
     - Default RACE isolation violation (`zero_aace_invocations = False`) MUST fail.
     - Missing `ui290_v01_audit` record or loose/unrelated failure MUST fail.
     - `auto_ui_workspace_guard.untouched = False` or missing M8 isolation check MUST fail.
  3. Pure parsers (`parse_cargo_test_counts`, `parse_resource_stats`,
     `verify_ui290_plan1482_hardening_delta`).
  4. Live `docs/guides/m8-ide-lsp-candidate.md` consistency check + negative controls.
  5. Optional live `$AUTO_PLAN_ARTIFACTS/m8-b1/b1-lsp-report.json` check when present.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_b1_lsp_verify as b1  # noqa: E402


def make_valid_report() -> dict:
    repos = {
        "auto-lang": {
            "ref": "plan-1511-dev",
            "sha": "f7943b9dbbb60bcf47f73c7def52770080bc91b3",
            "path": "/home/zpm/.codex/worktrees/plan-1511",
        }
    }
    for name, spec in b1.READONLY_CROSS_REPOS.items():
        repos[name] = {
            "ref": spec["ref"],
            "sha": spec["expected_sha"],
            "ref_tip_sha": spec["expected_sha"],
            "exact_tip_match": True,
            "is_ancestor_of_ref": True,
        }
    return {
        "schema": b1.REPORT_SCHEMA,
        "generated_at_utc": "2026-12-27T13:00:00Z",
        "target": b1.TARGET,
        "all_passed": True,
        "total_seconds": 85.4,
        "baseline": {
            "repos": repos,
            "locked_auto_parser_commit": b1.M8_AUTO_PARSER_COMMIT,
            "cargo_lock_sha256": "5cc066a37f65ab6fbdbeec9fc568a649df8c050a5d3e0a2843f5928a95e9aaaa",
            "rustc_version": "rustc 1.100.1 (20ddd0171 2026-11-25)",
            "uname": "Linux spark-805f 6.11.0-1014-nvidia #14-Ubuntu SMP aarch64 GNU/Linux",
            "aace_module_dependencies_check": {
                "passed": True,
                "m8_isolation": True,
                "seconds": 2.1,
            },
            "auto_ui_workspace_guard": {
                "path": "/home/zpm/autostack/auto-ui",
                "branch": "spark-desktop-parity",
                "head_before": "8909a68b721e85bf21a348e9486b166a57be5c3b",
                "branch_after": "spark-desktop-parity",
                "head_after": "8909a68b721e85bf21a348e9486b166a57be5c3b",
                "head_unchanged": True,
                "untouched": True,
            },
        },
        "preparation": {
            "prepare_seconds": 18.2,
            "profile_aac_auto_parser_commit": b1.M8_AUTO_PARSER_COMMIT,
            "gen1_frontend_mode": "generated-auto-av",
            "gen1_handwritten_syntax_files": 0,
        },
        "lang_suites": {
            name: {
                "passed": True,
                "passed_count": min_p,
                "failed_count": 0,
                "ignored_count": 0,
                "seconds": 1.0,
            }
            for name, min_p in b1.REQUIRED_LANG_SUITES.items()
        },
        "resource_final_stats": {
            "sessions": 0,
            "results": 0,
            "holds": 0,
            "refs": 0,
            "rows": 0,
            "bytes": 0,
            "raw": "STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0",
        },
        "ui_suites": {
            name: {
                "passed": True,
                "passed_count": min_p,
                "failed_count": 0,
                "ignored_count": 0,
                "seconds": 2.0,
            }
            for name, min_p in b1.REQUIRED_UI_SUITES.items()
        },
        "ui290_v01_audit": {
            "executed": True,
            "auto_ui_commit": b1.READONLY_CROSS_REPOS["auto-ui"]["expected_sha"],
            "auto_ui_untouched": True,
            "gen1_release_dir": "/home/zpm/autostack/plan-artifacts/plan-1509/gen1-release",
            "gen1_frontend_mode": "generated-auto-av",
            "gen1_handwritten_syntax_files": 0,
            "sibling_tests_passed": 9,
            "sibling_tests_failed": 0,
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
            "followup_owner": "auto-ui age-ace-session (post-spark-desktop-parity / M8.5)",
        },
        "default_race_isolation": {
            "zero_aace_invocations": True,
            "verified_targets": ["default_race_m5_ace_impl", "ui294_default_race"],
        },
        "ro_ui_mount_hygiene": {
            "mount_dir": "/home/zpm/autostack/plan-artifacts/plan-1511/ro-ui-b1",
            "symlink_count": 0,
            "worktrees_created": 5,
            "worktrees_removed": 5,
        },
        "leftover_worktrees": [],
        "lingering_processes": [],
    }


class TestM8B1LspVerify(unittest.TestCase):
    def test_01_valid_report_passes(self):
        rep = make_valid_report()
        self.assertEqual(b1.validate_b1_lsp_report(rep), [])

    def test_02_missing_suite_must_fail(self):
        rep1 = make_valid_report()
        del rep1["lang_suites"]["auto_ape_lsp"]
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("auto_ape_lsp" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        del rep2["ui_suites"]["ui294_m6_lsp_session"]
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("ui294_m6_lsp_session" in e for e in errs2), errs2)

    def test_03_suite_failure_or_short_count_must_fail(self):
        rep1 = make_valid_report()
        rep1["lang_suites"]["m5_host_session"]["failed_count"] = 1
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("m5_host_session" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        rep2["lang_suites"]["aac_syntax_incremental"]["passed_count"] = 10
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("aac_syntax_incremental" in e for e in errs2), errs2)

        rep3 = make_valid_report()
        rep3["ui_suites"]["ui294_legacy_m4pc_component"]["passed"] = False
        errs3 = b1.validate_b1_lsp_report(rep3)
        self.assertTrue(any("ui294_legacy_m4pc_component" in e for e in errs3), errs3)

    def test_04_resource_leak_sessions_gt_zero_must_fail(self):
        rep1 = make_valid_report()
        rep1["resource_final_stats"]["sessions"] = 1
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("resource_final_stats.sessions" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        rep2["resource_final_stats"]["holds"] = 2
        rep2["resource_final_stats"]["bytes"] = 64
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("resource_final_stats.holds" in e for e in errs2), errs2)
        self.assertTrue(any("resource_final_stats.bytes" in e for e in errs2), errs2)

    def test_05_leftover_worktree_lingering_proc_and_symlink_must_fail(self):
        rep1 = make_valid_report()
        rep1["leftover_worktrees"] = [{"repo": "auto-ui", "worktree": "/tmp/ro-ui-b1/auto-ui"}]
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("leftover_worktrees" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        rep2["lingering_processes"] = [{"pid": 4242, "cmdline": "m5-project-session"}]
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("lingering_processes" in e for e in errs2), errs2)

        rep3 = make_valid_report()
        rep3["ro_ui_mount_hygiene"]["symlink_count"] = 1
        errs3 = b1.validate_b1_lsp_report(rep3)
        self.assertTrue(any("symlink_count" in e for e in errs3), errs3)

    def test_06_zero_aace_invocations_false_must_fail(self):
        rep = make_valid_report()
        rep["default_race_isolation"]["zero_aace_invocations"] = False
        errs = b1.validate_b1_lsp_report(rep)
        self.assertTrue(any("zero_aace_invocations" in e for e in errs), errs)

        rep2 = make_valid_report()
        rep2["default_race_isolation"]["verified_targets"] = ["default_race_m5_ace_impl"]
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("ui294_default_race" in e for e in errs2), errs2)

    def test_07_missing_or_loose_ui290_v01_record_must_fail(self):
        rep1 = make_valid_report()
        del rep1["ui290_v01_audit"]
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("ui290_v01_audit" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        rep2["ui290_v01_audit"]["observed_refusal"] = "some unrelated error"
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("PLAN-1482" in e for e in errs2), errs2)

        rep3 = make_valid_report()
        rep3["ui290_v01_audit"]["gen1_handwritten_syntax_files"] = 5
        errs3 = b1.validate_b1_lsp_report(rep3)
        self.assertTrue(any("gen1_handwritten_syntax_files" in e for e in errs3), errs3)

    def test_08_workspace_guard_and_m8_isolation_must_hold(self):
        rep1 = make_valid_report()
        rep1["baseline"]["auto_ui_workspace_guard"]["untouched"] = False
        errs1 = b1.validate_b1_lsp_report(rep1)
        self.assertTrue(any("auto_ui_workspace_guard" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        rep2["baseline"]["aace_module_dependencies_check"]["m8_isolation"] = False
        errs2 = b1.validate_b1_lsp_report(rep2)
        self.assertTrue(any("aace_module_dependencies_check" in e for e in errs2), errs2)

    def test_09_parsers_and_ui290_strict_delta(self):
        stats = b1.parse_resource_stats("prefix STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0 suffix")
        self.assertEqual(stats["sessions"], 0)
        self.assertEqual(stats["bytes"], 0)
        with self.assertRaises(AssertionError):
            b1.parse_resource_stats("no stats line here")

        parsed = b1.parse_cargo_test_counts(
            "test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n"
        )
        self.assertEqual(parsed["passed"], 21)
        self.assertEqual(parsed["failed"], 0)
        with self.assertRaises(AssertionError):
            b1.parse_cargo_test_counts("empty output")

        good_delta = {
            "rc": 101,
            "stdout": (
                "thread 'ui290_v01_wrong_producer_identity_or_tampered_package_is_refused' panicked at "
                "crates/age-ace-session/tests/m4_aace_checked_events.rs:206:13:\n"
                "source.session.checked-failed: producer-manifest-refused producer (unlocated): "
                "stripped or conflicting event preparation identity\n"
            ),
            "stderr": "",
        }
        dres = b1.verify_ui290_plan1482_hardening_delta(good_delta)
        self.assertEqual(dres["outcome"], "plan1482_hardened_refusal_delta")
        self.assertTrue(dres["first_half_swapped_identity_passed"])

        bad_line189 = {
            "rc": 101,
            "stdout": (
                "panicked at crates/age-ace-session/tests/m4_aace_checked_events.rs:189:13:\n"
                "source.session.checked-failed: producer-manifest-refused: stripped or conflicting event preparation identity\n"
            ),
            "stderr": "",
        }
        with self.assertRaises(AssertionError):
            b1.verify_ui290_plan1482_hardening_delta(bad_line189)

    def test_10_live_guide_consistency_and_negative_controls(self):
        guide_path = REPO_ROOT / "docs/guides/m8-ide-lsp-candidate.md"
        self.assertTrue(guide_path.is_file(), f"missing guide: {guide_path}")
        text = guide_path.read_text(encoding="utf8")
        errs = b1.validate_ide_lsp_guide(text)
        self.assertEqual(errs, [], f"m8-ide-lsp-candidate.md validation errors:\n" + "\n".join(errs))

        # Negative control: stripping ui290_v01 or M8 commit MUST fail
        no_v01 = text.replace("ui290_v01", "REDACTED")
        self.assertTrue(any("ui290_v01" in e for e in b1.validate_ide_lsp_guide(no_v01)))
        no_ap = text.replace("58dfaa8437", "0000000000")
        self.assertTrue(any("58dfaa8437" in e for e in b1.validate_ide_lsp_guide(no_ap)))

    def test_11_validate_live_b1_report_if_present(self):
        art = os.environ.get("AUTO_PLAN_ARTIFACTS")
        if not art:
            return
        report_path = Path(art) / "m8-b1" / b1.REPORT_FILENAME
        if not report_path.is_file():
            return
        rep = json.loads(report_path.read_text(encoding="utf8"))
        errs = b1.validate_b1_lsp_report(rep)
        self.assertEqual(errs, [], "live b1-lsp-report.json failed validation:\n" + "\n".join(errs))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM8B1LspVerify)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - t0
    print(f"test_m8_b1_lsp_verify elapsed: {elapsed:.3f}s (gate <= 10.000s)")
    if not result.wasSuccessful() or elapsed > 10.0:
        sys.exit(1)
