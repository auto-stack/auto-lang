#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, zero implicit builds) for PLAN-1495
`scripts/m6_c3_joint_verify.py` and `docs/guides/m6-service-signoff-checklist.md`.

Validates:
  1. C3 JSON report schema & required-suite completeness:
     - Full valid report passes cleanly.
     - Tampering 1 failure or omitting 1 required lang/ui suite MUST fail.
     - Lingering processes, leftover worktrees, bad baseline SHA, or broken RACE isolation MUST fail.
  2. Unified M6 service signoff checklist parser/validator:
     - Rejects missing service (`SVC-01`..`SVC-14`), missing component (`AAC`/`AAV`/`AA2R`),
       empty/placeholder cell in any of the 11 required columns, malformed 4-axis key,
       missing mandatory honest boundary (`L-04`, `L-06`, `M8.5`, `OVER_BUDGET`, etc.),
       or falsely closing `L-04`.
  3. Live `docs/guides/m6-service-signoff-checklist.md` passes full validation (all `SVC-01`–`SVC-14`,
     all 3 components, all 11 columns non-empty, all mandatory honest boundaries present).
  4. Optional live `$AUTO_PLAN_ARTIFACTS/run/c3-joint-report.json` passes full validation when present.
"""

from __future__ import annotations

import copy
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

import m6_c3_joint_verify as c3  # noqa: E402


def make_valid_report() -> dict:
    repos = {
        "auto-lang": {"ref": "plan-1495-dev", "sha": "f660cce03c70d5fcf70ece4e33060ac92d739e34"},
    }
    for name, spec in c3.FROZEN_CROSS_REPOS.items():
        repos[name] = {
            "ref": spec["ref"],
            "sha": spec["expected_sha"],
            "expected_sha": spec["expected_sha"],
            "matches_frozen": True,
        }
    return {
        "schema": c3.REPORT_SCHEMA,
        "generated_at_utc": "2026-12-26T11:30:00Z",
        "target": c3.TARGET,
        "all_passed": True,
        "partial_mode": False,
        "total_seconds": 120.5,
        "baseline": {
            "repos": repos,
            "cargo_lock_sha256": "bc95528dd5016c3ac8e8f6f448b34fdd688511bf1d9de48a4f1932917b22e784",
            "rustc_version": "rustc 1.100.1 (20ddd0171 2026-11-25)",
            "uname": "Linux spark-805f 6.11.0-1014-nvidia #14-Ubuntu SMP aarch64 GNU/Linux",
            "aace_module_dependencies_check": {"passed": True, "seconds": 12.1},
        },
        "lang_suites": {
            name: {
                "passed": True,
                "passed_count": min_p,
                "failed_count": 0,
                "ignored_count": 0,
                "seconds": 1.0,
            }
            for name, min_p in c3.REQUIRED_LANG_SUITES.items()
        },
        "ui_suites": {
            name: {
                "passed": True,
                "passed_count": min_p,
                "failed_count": 0,
                "ignored_count": 0,
                "seconds": 2.0,
                **(
                    {
                        "total_count": 10,
                        "strictly_hardened_legacy_assertion_delta": {
                            "delta_observed": True,
                            "test": "ui290_v01_wrong_producer_identity_or_tampered_package_is_refused",
                            "first_half_swapped_identity_passed": True,
                            "second_half_panic_location": "crates/age-ace-session/tests/m4_aace_checked_events.rs:206",
                            "observed_refusal": (
                                "source.session.checked-failed: producer-manifest-refused producer (unlocated): "
                                "stripped or conflicting event preparation identity"
                            ),
                            "cause_commit": "auto-lang@04a8cebe6d (PLAN-1482)",
                            "followup_owner": "auto-ui age-ace-session (post-spark-desktop-parity)",
                        },
                    }
                    if name == "ui295_legacy_m4ce"
                    else {}
                ),
            }
            for name, min_p in c3.REQUIRED_UI_SUITES.items()
        },
        "default_race_isolation": {
            "zero_aace_invocations": True,
            "verified_targets": [
                "default_race_m5_ace_impl",
                "ui294_default_race",
                "ui295_default_race",
                "ui296_default_race",
            ],
        },
        "lingering_processes": [],
        "leftover_worktrees": [],
    }


def make_synthetic_checklist() -> str:
    cols = " | ".join(c3.REQUIRED_SIGNOFF_COLUMNS)
    sep = " | ".join("---" for _ in c3.REQUIRED_SIGNOFF_COLUMNS)

    def row(svc_id: str, comp: str) -> str:
        vals = [
            f"`{svc_id}` × Auto→Rust × {comp} × Spark ARM64",
            "`auto-lang@f660cce0` v1",
            "独立预期通过",
            "首次结果记录",
            "拒绝阶段具名",
            "C3 全绿",
            "终态归 0",
            "C1 实测达标/超预算如实登记",
            "`0c1a11c8fb`",
            "Spark 闭环；Windows/Aunix 归 M8.5",
            "`python3 -B scripts/m6_c3_joint_verify.py --run --out \"$P/run\"`",
        ]
        return "| " + " | ".join(vals) + " |"

    parts = [
        "# Synthetic Checklist",
        "",
        "### AAC（原生编译器）",
        f"| {cols} |",
        f"| {sep} |",
        *[row(f"SVC-{i:02d}", "AAC") for i in (1, 3, 4, 5, 6, 8, 10, 12)],
        "",
        "### AAV（字节码执行器与 UI 宿主）",
        f"| {cols} |",
        f"| {sep} |",
        *[row(f"SVC-{i:02d}", "AAV") for i in (2, 7, 9, 14)],
        "",
        "### AA2R（Rust 转译与产品运行钩子）",
        f"| {cols} |",
        f"| {sep} |",
        *[row(f"SVC-{i:02d}", "AA2R") for i in (11, 13)],
        "",
        "## Honest Boundaries",
        "- `D-1405-01`: CLOSED",
        "- `L-04`: OPEN (0 AA2R consumers)",
        "- `L-05`: A2R sync closed; A2C boundary open",
        "- `L-06`: Spark AV/Direct AC/A2R CancelScope closed; A2C and select OPEN",
        "- `M8.5`: Windows, Aunix, real IDE, CLI default switch, `CS-34..37`",
        "- `auto-parser`: offline codegen only (N/A for runtime FFI)",
        "- `ROS2`: real hardware excluded (existing ForeignView replayed)",
        "- C1 honest `OVER_BUDGET` items disclosed",
        "- Retained M5/mainline debts: `D-M4-1454-LOCKED-PROFILE-SUBSET`, "
        "`D-M4-1455-AUTOPARSER-1436-EOF`, `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`, "
        "`Parser-022`, `age-h0`.",
    ]
    return "\n".join(parts) + "\n"


class TestM6C3JointVerify(unittest.TestCase):
    def test_01_valid_report_passes(self):
        rep = make_valid_report()
        self.assertEqual(c3.validate_joint_report(rep, require_ui=True), [])

    def test_02_tampering_one_failure_must_fail(self):
        # Tamper a lang suite failure
        rep1 = make_valid_report()
        rep1["lang_suites"]["p1476_m6_inprocess_service"]["failed_count"] = 1
        errs1 = c3.validate_joint_report(rep1, require_ui=True)
        self.assertTrue(any("p1476_m6_inprocess_service" in e for e in errs1), errs1)

        # Tamper a UI suite failure
        rep2 = make_valid_report()
        rep2["ui_suites"]["ui296_m6_component_session"]["passed"] = False
        errs2 = c3.validate_joint_report(rep2, require_ui=True)
        self.assertTrue(any("ui296_m6_component_session" in e for e in errs2), errs2)

        # Drop pass count below minimum
        rep3 = make_valid_report()
        rep3["ui_suites"]["ui294_m6_lsp_session"]["passed_count"] = 7
        errs3 = c3.validate_joint_report(rep3, require_ui=True)
        self.assertTrue(any("ui294_m6_lsp_session" in e for e in errs3), errs3)

    def test_03_omitting_one_required_suite_must_fail(self):
        rep1 = make_valid_report()
        del rep1["lang_suites"]["p1472_gen1_foreign_exec_release"]
        errs1 = c3.validate_joint_report(rep1, require_ui=True)
        self.assertTrue(any("p1472_gen1_foreign_exec_release" in e for e in errs1), errs1)

        rep2 = make_valid_report()
        del rep2["ui_suites"]["ui295_legacy_m4ce"]
        errs2 = c3.validate_joint_report(rep2, require_ui=True)
        self.assertTrue(any("ui295_legacy_m4ce" in e for e in errs2), errs2)

    def test_04_hygiene_and_baseline_violations_must_fail(self):
        rep1 = make_valid_report()
        rep1["lingering_processes"] = [{"pid": 99999, "cmdline": "m5-project-session"}]
        self.assertTrue(any("lingering_processes" in e for e in c3.validate_joint_report(rep1)))

        rep2 = make_valid_report()
        rep2["leftover_worktrees"] = [{"repo": "auto-ui", "worktree": "/tmp/c3-ui-group/auto-ui"}]
        self.assertTrue(any("leftover_worktrees" in e for e in c3.validate_joint_report(rep2)))

        rep3 = make_valid_report()
        rep3["default_race_isolation"]["zero_aace_invocations"] = False
        self.assertTrue(any("zero_aace_invocations" in e for e in c3.validate_joint_report(rep3)))

        rep4 = make_valid_report()
        rep4["baseline"]["repos"]["auto-ui"]["sha"] = "not-a-sha"
        self.assertTrue(any("auto-ui" in e for e in c3.validate_joint_report(rep4)))

    def test_05_signoff_checklist_validator_catches_omissions_and_false_claims(self):
        good_md = make_synthetic_checklist()
        res = c3.parse_and_validate_signoff_checklist(good_md)
        self.assertTrue(res["valid"], res["errors"])
        self.assertEqual(res["row_count"], 14)
        self.assertEqual(len(res["services_seen"]), 14)

        # Missing one service (SVC-11) MUST fail
        no_svc11 = "\n".join(line for line in good_md.splitlines() if "`SVC-11`" not in line)
        res_no11 = c3.parse_and_validate_signoff_checklist(no_svc11)
        self.assertFalse(res_no11["valid"])
        self.assertTrue(any("SVC-11" in e for e in res_no11["errors"]), res_no11["errors"])

        # Empty/placeholder cell in one row MUST fail
        empty_cell = good_md.replace("`0c1a11c8fb`", "—", 1)
        res_empty = c3.parse_and_validate_signoff_checklist(empty_cell)
        self.assertFalse(res_empty["valid"])
        self.assertTrue(any("复审提交" in e for e in res_empty["errors"]), res_empty["errors"])

        # Omitting honest boundary (e.g. L-04) MUST fail
        no_l04 = good_md.replace("L-04", "REDACTED")
        res_l04 = c3.parse_and_validate_signoff_checklist(no_l04)
        self.assertFalse(res_l04["valid"])
        self.assertTrue(any("L-04" in e for e in res_l04["errors"]), res_l04["errors"])

        # Falsely closing L-04 MUST fail
        fake_close_l04 = good_md.replace("`L-04`: OPEN", "`L-04`: CLOSED")
        res_fake = c3.parse_and_validate_signoff_checklist(fake_close_l04)
        self.assertFalse(res_fake["valid"])
        self.assertTrue(any("L-04" in e for e in res_fake["errors"]), res_fake["errors"])

    def test_06_parsers_reject_empty_output(self):
        parsed = c3.parse_cargo_test_counts(
            "test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n"
        )
        self.assertEqual(parsed["passed"], 8)
        self.assertEqual(parsed["failed"], 0)
        with self.assertRaises(AssertionError):
            c3.parse_cargo_test_counts("no summary here")

        up = c3.parse_unittest_counts("Ran 10 tests in 0.003s\n\nOK\n")
        self.assertTrue(up["ok"])
        self.assertEqual(up["passed"], 10)
        with self.assertRaises(AssertionError):
            c3.parse_unittest_counts("not unittest output")

    def test_06b_ui290_plan1482_hardening_delta_is_strict(self):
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
        res = c3.verify_ui290_plan1482_hardening_delta(good_delta)
        self.assertTrue(res["delta_observed"])
        self.assertTrue(res["first_half_swapped_identity_passed"])

        # Failure at line 189 (first half swapped() failed!) MUST be rejected
        bad_line189 = {
            "rc": 101,
            "stdout": (
                "panicked at crates/age-ace-session/tests/m4_aace_checked_events.rs:189:13:\n"
                "source.session.checked-failed: producer-manifest-refused: stripped or conflicting event preparation identity\n"
            ),
            "stderr": "",
        }
        with self.assertRaises(AssertionError):
            c3.verify_ui290_plan1482_hardening_delta(bad_line189)

        # Unrelated failure at line 206 MUST be rejected
        bad_msg = {
            "rc": 101,
            "stdout": "panicked at crates/age-ace-session/tests/m4_aace_checked_events.rs:206:13:\nsome other error\n",
            "stderr": "",
        }
        with self.assertRaises(AssertionError):
            c3.verify_ui290_plan1482_hardening_delta(bad_msg)

        # Report with 9/10 ui295_legacy_m4ce WITHOUT verified delta MUST fail validation
        rep = make_valid_report()
        del rep["ui_suites"]["ui295_legacy_m4ce"]["strictly_hardened_legacy_assertion_delta"]
        errs = c3.validate_joint_report(rep, require_ui=True)
        self.assertTrue(any("ui295_legacy_m4ce" in e for e in errs), errs)

    def test_07_live_signoff_checklist_document_is_complete_and_honest(self):
        checklist_path = REPO_ROOT / "docs/guides/m6-service-signoff-checklist.md"
        self.assertTrue(checklist_path.is_file(), f"missing checklist: {checklist_path}")
        text = checklist_path.read_text(encoding="utf8")
        res = c3.parse_and_validate_signoff_checklist(text)
        self.assertTrue(res["valid"], f"checklist validation errors:\n" + "\n".join(res["errors"]))
        self.assertEqual(set(res["services_seen"]), set(c3.REQUIRED_SERVICE_IDS))
        self.assertEqual(set(res["components_seen"]), set(c3.REQUIRED_COMPONENTS))

    def test_08_validate_live_c3_report_if_present(self):
        art = os.environ.get("AUTO_PLAN_ARTIFACTS")
        if not art:
            return
        report_path = Path(art) / "run/c3-joint-report.json"
        if not report_path.is_file():
            return
        rep = json.loads(report_path.read_text(encoding="utf8"))
        errs = c3.validate_joint_report(rep, require_ui=not rep.get("partial_mode", False))
        self.assertEqual(errs, [], f"live c3-joint-report.json failed validation:\n" + "\n".join(errs))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM6C3JointVerify)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - t0
    print(f"test_m6_c3_joint_verify elapsed: {elapsed:.3f}s (gate <= 10.000s)")
    if not result.wasSuccessful() or elapsed > 10.0:
        sys.exit(1)
