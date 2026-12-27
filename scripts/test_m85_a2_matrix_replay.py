#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO Cargo invocations) for PLAN-1518 (M8.5-A2):
  - `m85.dual-track-parity/1` + M8.5-A2 matrix schema positive validation;
  - Negative controls:
      * Unresolved diff rejected (`M85_A2_UNRESOLVED_DIFF`)
      * False accept on negative controls rejected (`M85_A2_FALSE_ACCEPT`)
      * Silent fallback / cross-track leak rejected (`M85_ISO_SILENT_FALLBACK`)
      * Dropped case rejected (`M85_ISO_DROPPED_CASE`)
      * Cache collision & poison tamper rejected (`M85_ISO_CACHE_COLLISION`)
      * Merged expectation rejected (`M85_ISO_MERGED_EXPECTATION`)
      * Default not RACE rejected (`M85_ISO_DEFAULT_NOT_RACE`)
      * Nonzero `aav_live_allocs` rejected (`M85_ISO_HANDLE_OR_ALLOC_LEAK`)
      * Symlinks & CL/core reconciliation failures rejected (`M85_A2_SYMLINK_FOUND`, `M85_A2_RECONCILIATION_FAILED`)
      * Live temp-disk 1-byte handwritten syntax tamper rejected (`M85_ISO_HANDWRITTEN_TAMPERED`)
  - Live 5/5 on-disk handwritten syntax SHA-256 integrity check;
  - Optional live verification of `$HOME/autostack/plan-artifacts/plan-1518/m85-a2/a2-matrix-parity.json`;
  - Guide doc (`docs/guides/m85-a2-matrix-parity-ledger.md`) token/hash verification + tamper refusal.
"""

from __future__ import annotations

from collections import OrderedDict
import json
from pathlib import Path
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_a2_matrix_replay as a2  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _codes(violations: list[dict[str, str]]) -> set[str]:
    return {v["code"] for v in violations}


def _make_valid_handwritten() -> dict:
    return OrderedDict([
        ("files_count", 5),
        ("expected_count", 5),
        ("all_present", True),
        ("all_unchanged", True),
        ("missing", []),
        ("mismatches", []),
        ("files", [
            OrderedDict([
                ("path", rel),
                ("present", True),
                ("unchanged", True),
                ("expected_sha256", sha),
                ("actual_sha256", sha),
                ("bytes", 1024),
            ])
            for rel, sha in gate.EXPECTED_HANDWRITTEN_SHA256.items()
        ]),
    ])


def _make_valid_a2_report() -> dict:
    cases = []
    exact_cnt = 0
    boundary_cnt = 0
    for idx, spec in enumerate(a2.MATRIX_SPECS):
        cid = spec["case_id"]
        src_sha = _hex(f"{idx % 16:x}")
        is_neg = cid in a2.NEGATIVE_CASE_IDS
        if spec["kind"] in ("positive_aggregate", "negative_unresolved", "negative_amp_foreign"):
            pclass = "APPROVED_BOUNDARY"
            boundary_cnt += 1
        else:
            pclass = "EXACT_MATCH"
            exact_cnt += 1
        outcome = "reject" if spec["kind"] == "negative_amp_foreign" else ("diagnostics" if is_neg else "clean_and_value")
        cases.append(OrderedDict([
            ("case_id", cid),
            ("domain", spec["domain"]),
            ("backends_tested", list(spec["backends_tested"])),
            ("same_source_sha256", src_sha),
            ("budget_profile", a2.BUDGET_PROFILE),
            ("independent_expected", OrderedDict([
                ("outcome", spec["independent_expected"]["outcome"]),
                ("value_or_code", spec["independent_expected"]["value_or_code"]),
                ("derivation", spec["independent_expected"]["derivation"]),
            ])),
            ("race_observed", OrderedDict([
                ("ace_impl", "rust"),
                ("origin", "cli_flag"),
                ("outcome", outcome),
                ("value_or_code", spec["independent_expected"]["value_or_code"]),
                ("sdk_probed", False),
                ("race_invocations", 4),
                ("aace_invocations", 0),
                ("source_sha256", src_sha),
                ("budget_profile", a2.BUDGET_PROFILE),
                ("backends", OrderedDict([
                    ("av", {"outcome": "diag" if is_neg else "success", "wall_ms": 10.0}),
                    ("direct_ac", {"outcome": "diag" if is_neg else "success", "wall_ms": 50.0, "artifact_bytes": 0 if is_neg else 2856}),
                    ("a2r", {"outcome": "diag" if is_neg else "success", "wall_ms": 120.0, "artifact_bytes": 0 if is_neg else 400000}),
                ])),
            ])),
            ("aace_observed", OrderedDict([
                ("ace_impl", "auto"),
                ("origin", "cli_flag"),
                ("outcome", outcome),
                ("value_or_code", spec["independent_expected"]["value_or_code"]),
                ("race_invocations", 0),
                ("project_rs_invocations", 0),
                ("aace_invocations", 5),
                ("aav_live_allocs", 0),
                ("source_sha256", src_sha),
                ("budget_profile", a2.BUDGET_PROFILE),
                ("backends", OrderedDict([
                    ("aav", {"outcome": "diag" if is_neg else "success", "wall_ms": 20.0, "live_allocs": 0}),
                    ("aac", {"outcome": "diag" if is_neg else "success", "wall_ms": 80.0, "artifact_bytes": 0 if is_neg else 4712, "elf_static_aarch64": not is_neg}),
                    ("aa2r", {"outcome": "diag" if is_neg else "success", "wall_ms": 200.0, "artifact_bytes": 0 if is_neg else 410000}),
                ])),
            ])),
            ("parity_class", pclass),
            ("diff_note", "synthetic test fixture"),
        ]))

    return OrderedDict([
        ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
        ("generated_at_utc", "2026-12-27T20:10:00Z"),
        ("plan_id", a2.PLAN_ID),
        ("spec_delta", a2.SPEC_DELTA),
        ("station", a2.STATION),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", "RACE"),
        ("policy", OrderedDict([("default_product_impl", "RACE")])),
        ("baseline", OrderedDict([
            ("freeze_manifest_schema", gate.FREEZE_MANIFEST_SCHEMA),
            ("freeze_manifest_sha256", _hex("a")),
            ("sdk_manifest_schema", gate.SDK_MANIFEST_SCHEMA),
            ("sdk_digest", _hex("b")),
        ])),
        ("cache_isolation", OrderedDict([
            ("shared_with_race", False),
            ("race_cache_namespace", "cache/race/aarch64-unknown-linux-gnu/race-default"),
            ("aace_cache_namespace", "cache/aace/aarch64-unknown-linux-gnu/bbbbbbbbbbbb"),
            ("race_cache_dir", "/tmp/m85-a2-cache/race"),
            ("aace_cache_dir", "/tmp/m85-a2-cache/aace/aarch64-unknown-linux-gnu/bbbbbbbbbbbb"),
            ("race_poison_untouched", True),
        ])),
        ("cases_expected", len(a2.EXPECTED_CASE_IDS)),
        ("cases_dropped", 0),
        ("cases", cases),
        ("summary", OrderedDict([
            ("total_cases", len(cases)),
            ("exact_match", exact_cnt),
            ("approved_boundary", boundary_cnt),
            ("aace_improvement", 0),
            ("unresolved_diff", 0),
            ("fail", 0),
            ("cases_dropped", 0),
            ("false_accepts", 0),
            ("symlinks_found", 0),
            ("max_aav_live_allocs", 0),
            ("total_race_invocations_on_aace", 0),
            ("total_project_rs_invocations_on_aace", 0),
            ("total_aace_invocations_on_race", 0),
        ])),
        ("perf_comparison", OrderedDict([
            ("AV_vs_AAV", {"samples_count": 14, "race_median_ms": 10.0, "race_total_ms": 140.0, "aace_median_ms": 20.0, "aace_total_ms": 280.0}),
            ("DirectAC_vs_AAC", {"samples_count": 14, "race_median_ms": 50.0, "race_total_ms": 700.0, "aace_median_ms": 80.0, "aace_total_ms": 1120.0}),
            ("A2R_vs_AA2R", {"samples_count": 14, "race_median_ms": 120.0, "race_total_ms": 1680.0, "aace_median_ms": 200.0, "aace_total_ms": 2800.0}),
        ])),
        ("core_suites_reconciliation", OrderedDict([
            ("passed", True),
            ("unresolved_diff_count", 0),
            ("b4_clean_replay", {"executed_live": True, "passed": True}),
            ("workspace_core_suites", {"executed_live": True, "passed": True}),
            ("cl_752_reconciliation", {
                "denominator": 752,
                "adapter_error": 0,
                "unresolved_diff": 0,
                "passed": True,
            }),
        ])),
        ("handwritten_syntax_on_disk", _make_valid_handwritten()),
        ("passed", True),
    ])


class TestA2MatrixParityValidation(unittest.TestCase):
    def test_valid_a2_report_passes_both_a1_gate_and_a2_validator(self):
        report = _make_valid_a2_report()
        self.assertEqual(a2.validate_a2_matrix_report(report, repo_root=REPO_ROOT), [])
        self.assertEqual(
            gate.validate_dual_track_report(
                report, expected_case_ids=set(a2.EXPECTED_CASE_IDS), repo_root=REPO_ROOT
            ),
            [],
        )

    def test_neg_unresolved_diff_rejected(self):
        r1 = _make_valid_a2_report()
        r1["cases"][0]["parity_class"] = "UNRESOLVED_DIFF"
        self.assertIn(a2.ERR_A2_UNRESOLVED_DIFF, _codes(a2.validate_a2_matrix_report(r1)))

        r2 = _make_valid_a2_report()
        r2["summary"]["unresolved_diff"] = 1
        self.assertIn(a2.ERR_A2_UNRESOLVED_DIFF, _codes(a2.validate_a2_matrix_report(r2)))

        r3 = _make_valid_a2_report()
        r3["core_suites_reconciliation"]["unresolved_diff_count"] = 1
        self.assertIn(a2.ERR_A2_UNRESOLVED_DIFF, _codes(a2.validate_a2_matrix_report(r3)))

    def test_neg_false_accept_rejected(self):
        # Negative control falsely accepted on AACE track
        r1 = _make_valid_a2_report()
        neg = next(c for c in r1["cases"] if c["case_id"] == "neg_1338_use_after_move")
        neg["aace_observed"]["outcome"] = "clean_and_value"
        self.assertIn(a2.ERR_A2_FALSE_ACCEPT, _codes(a2.validate_a2_matrix_report(r1)))

        # Negative control falsely accepted on RACE track
        r2 = _make_valid_a2_report()
        neg2 = next(c for c in r2["cases"] if c["case_id"] == "neg_amp_cte_foreign_forbidden")
        neg2["race_observed"]["outcome"] = "success"
        self.assertIn(a2.ERR_A2_FALSE_ACCEPT, _codes(a2.validate_a2_matrix_report(r2)))

        # Summary false_accepts > 0
        r3 = _make_valid_a2_report()
        r3["summary"]["false_accepts"] = 1
        self.assertIn(a2.ERR_A2_FALSE_ACCEPT, _codes(a2.validate_a2_matrix_report(r3)))

    def test_neg_silent_fallback_rejected(self):
        r1 = _make_valid_a2_report()
        r1["cases"][0]["aace_observed"]["race_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(a2.validate_a2_matrix_report(r1)))

        r2 = _make_valid_a2_report()
        r2["cases"][0]["aace_observed"]["project_rs_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(a2.validate_a2_matrix_report(r2)))

        r3 = _make_valid_a2_report()
        r3["cases"][0]["race_observed"]["sdk_probed"] = True
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(a2.validate_a2_matrix_report(r3)))

        r4 = _make_valid_a2_report()
        r4["cases"][0]["race_observed"]["aace_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(a2.validate_a2_matrix_report(r4)))

    def test_neg_dropped_case_rejected(self):
        r1 = _make_valid_a2_report()
        r1["cases"].pop()
        self.assertIn(gate.ERR_DROPPED_CASE, _codes(a2.validate_a2_matrix_report(r1)))

        r2 = _make_valid_a2_report()
        r2["cases_dropped"] = 1
        self.assertIn(gate.ERR_DROPPED_CASE, _codes(a2.validate_a2_matrix_report(r2)))

    def test_neg_cache_collision_and_poison_tamper_rejected(self):
        r1 = _make_valid_a2_report()
        r1["cache_isolation"]["shared_with_race"] = True
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(a2.validate_a2_matrix_report(r1)))

        r2 = _make_valid_a2_report()
        r2["cache_isolation"]["aace_cache_dir"] = "/tmp/m85-a2-cache/race/overlap"
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(a2.validate_a2_matrix_report(r2)))

        r3 = _make_valid_a2_report()
        r3["cache_isolation"]["race_poison_untouched"] = False
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(a2.validate_a2_matrix_report(r3)))

    def test_neg_merged_expectation_default_leak_symlink_and_reconciliation(self):
        r1 = _make_valid_a2_report()
        r1["cases"][0]["independent_expected"]["value_or_code"] = "same_as_race"
        self.assertIn(gate.ERR_MERGED_EXPECTATION, _codes(a2.validate_a2_matrix_report(r1)))

        r2 = _make_valid_a2_report()
        r2["default_product_impl"] = "AACE"
        self.assertIn(gate.ERR_DEFAULT_NOT_RACE, _codes(a2.validate_a2_matrix_report(r2)))

        r3 = _make_valid_a2_report()
        r3["cases"][0]["aace_observed"]["aav_live_allocs"] = 2
        self.assertIn(gate.ERR_HANDLE_OR_ALLOC_LEAK, _codes(a2.validate_a2_matrix_report(r3)))

        r4 = _make_valid_a2_report()
        r4["summary"]["symlinks_found"] = 1
        self.assertIn(a2.ERR_A2_SYMLINK_FOUND, _codes(a2.validate_a2_matrix_report(r4)))

        r5 = _make_valid_a2_report()
        r5["core_suites_reconciliation"]["cl_752_reconciliation"]["adapter_error"] = 1
        self.assertIn(a2.ERR_A2_RECONCILIATION, _codes(a2.validate_a2_matrix_report(r5)))

    def test_neg_handwritten_syntax_1byte_disk_tamper(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake_repo = Path(tmp)
            for rel in gate.EXPECTED_HANDWRITTEN_SHA256:
                src = REPO_ROOT / rel
                dst = fake_repo / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_bytes(src.read_bytes())

            rep = _make_valid_a2_report()
            self.assertEqual(a2.validate_a2_matrix_report(rep, repo_root=fake_repo), [])

            target = fake_repo / "aac/syntax/syntax_frontend.at"
            raw = bytearray(target.read_bytes())
            raw[-1] ^= 0x01
            target.write_bytes(bytes(raw))
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(a2.validate_a2_matrix_report(rep, repo_root=fake_repo)))


class TestLiveA2ArtifactAndLedgerDoc(unittest.TestCase):
    def test_five_handwritten_syntax_files_unchanged_on_disk(self):
        hw = gate.verify_handwritten_syntax_on_disk(REPO_ROOT)
        self.assertEqual(hw["files_count"], 5)
        self.assertTrue(hw["all_present"], hw["missing"])
        self.assertTrue(hw["all_unchanged"], hw["mismatches"])

    def test_optional_live_a2_matrix_parity_json(self):
        parity_path = Path.home() / "autostack/plan-artifacts/plan-1518/m85-a2" / a2.PARITY_FILENAME
        if not parity_path.is_file():
            self.skipTest(f"live parity report not present at {parity_path}")
        report = json.loads(parity_path.read_text(encoding="utf-8"))
        v_a2 = a2.validate_a2_matrix_report(report, repo_root=REPO_ROOT)
        self.assertEqual(v_a2, [], f"live A2 violations: {v_a2}")
        v_gate = gate.validate_dual_track_report(
            report, expected_case_ids=set(a2.EXPECTED_CASE_IDS), repo_root=REPO_ROOT
        )
        self.assertEqual(v_gate, [], f"live A1 gate violations: {v_gate}")
        self.assertTrue(report["passed"])
        self.assertEqual(report["summary"]["unresolved_diff"], 0)
        self.assertEqual(report["summary"]["fail"], 0)
        self.assertEqual(report["summary"]["false_accepts"], 0)
        self.assertEqual(report["summary"]["symlinks_found"], 0)
        self.assertGreaterEqual(report["summary"]["total_cases"], 12)

    def test_ledger_doc_consistency_and_tamper_refusal(self):
        doc_path = REPO_ROOT / "docs/guides/m85-a2-matrix-parity-ledger.md"
        self.assertTrue(doc_path.is_file(), f"missing {doc_path}")

        parity_path = Path.home() / "autostack/plan-artifacts/plan-1518/m85-a2" / a2.PARITY_FILENAME
        live_rep = json.loads(parity_path.read_text(encoding="utf-8")) if parity_path.is_file() else None
        violations = a2.validate_ledger_doc(doc_path, report=live_rep)
        self.assertEqual(violations, [], f"ledger doc violations: {violations}")

        # Negative controls: remove a case_id and tamper a frozen handwritten SHA-256
        original = doc_path.read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as tmp:
            t1 = Path(tmp) / "tampered-case.md"
            t1.write_text(original.replace("s1338_move_reinit", "REDACTED_CASE"), encoding="utf-8")
            self.assertIn("M85_DOC_MISSING_TOKEN", _codes(a2.validate_ledger_doc(t1)))

            first_sha = next(iter(gate.EXPECTED_HANDWRITTEN_SHA256.values()))
            t2 = Path(tmp) / "tampered-sha.md"
            t2.write_text(original.replace(first_sha, _hex("0")), encoding="utf-8")
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(a2.validate_ledger_doc(t2)))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\ntest_m85_a2_matrix_replay.py wall_seconds={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if not result.wasSuccessful():
        raise SystemExit(1)
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"FAIL: unit test wall time {elapsed:.3f}s exceeded {WALL_LIMIT_SECONDS:.3f}s limit")
        raise SystemExit(1)
    raise SystemExit(0)
