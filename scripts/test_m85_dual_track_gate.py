#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO Cargo invocations) for PLAN-1517 (M8.5-A1):
  - `m85.dual-track-parity/1` positive validation & all 6 named fail-closed negative controls:
      * M85_ISO_CACHE_COLLISION
      * M85_ISO_SILENT_FALLBACK
      * M85_ISO_DROPPED_CASE
      * M85_ISO_MERGED_EXPECTATION
      * M85_ISO_HANDWRITTEN_TAMPERED (both report-level & live temp-disk 1-byte tamper)
      * M85_ISO_DEFAULT_NOT_RACE
  - `m85.a1-isolation-receipt/1` positive validation & negative controls
    (tampered step, leaked fallback, nonzero `aav_live_allocs`, cache collision, symlinks);
  - Live 5/5 on-disk handwritten syntax SHA-256 integrity check;
  - Optional live verification of `$HOME/autostack/plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json`;
  - Guide doc cross-check (`docs/guides/m85-dual-track-contract.md`) + tamper refusal.
"""

from __future__ import annotations

from collections import OrderedDict
import copy
import json
import os
from pathlib import Path
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_dual_track_gate as gate  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_valid_handwritten_record() -> dict:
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


def _make_valid_parity_report() -> dict:
    src_sha_1 = _hex("1")
    src_sha_2 = _hex("2")
    return OrderedDict([
        ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
        ("generated_at_utc", "2026-12-27T20:00:00Z"),
        ("plan_id", "PLAN-1517"),
        ("station", "M8.5-A"),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", "RACE"),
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
            ("race_cache_dir", "/tmp/shared-cache/race"),
            ("aace_cache_dir", "/tmp/shared-cache/aace/aarch64-unknown-linux-gnu/bbbbbbbbbbbb"),
        ])),
        ("cases_expected", 2),
        ("cases_dropped", 0),
        ("cases", [
            OrderedDict([
                ("case_id", "case_valid_42"),
                ("same_source_sha256", src_sha_1),
                ("budget_profile", "m85-a1-default-fuel-1000000"),
                ("independent_expected", OrderedDict([
                    ("outcome", "clean_and_value"),
                    ("value_or_code", 42),
                    ("derivation", "10 * 4 + 2 = 42 from mathematical spec"),
                ])),
                ("race_observed", OrderedDict([
                    ("ace_impl", "rust"),
                    ("origin", "cli_flag"),
                    ("outcome", "clean"),
                    ("sdk_probed", False),
                    ("race_invocations", 1),
                    ("aace_invocations", 0),
                    ("source_sha256", src_sha_1),
                    ("budget_profile", "m85-a1-default-fuel-1000000"),
                ])),
                ("aace_observed", OrderedDict([
                    ("ace_impl", "auto"),
                    ("origin", "cli_flag"),
                    ("outcome", "clean_and_value"),
                    ("aav_result", "i32:42"),
                    ("aav_live_allocs", 0),
                    ("race_invocations", 0),
                    ("project_rs_invocations", 0),
                    ("aace_invocations", 2),
                    ("source_sha256", src_sha_1),
                    ("budget_profile", "m85-a1-default-fuel-1000000"),
                ])),
                ("parity_class", "EXACT_MATCH"),
            ]),
            OrderedDict([
                ("case_id", "case_sem_error"),
                ("same_source_sha256", src_sha_2),
                ("budget_profile", "m85-a1-default-fuel-1000000"),
                ("independent_expected", OrderedDict([
                    ("outcome", "diagnostics"),
                    ("value_or_code", "unresolved_identifier"),
                    ("derivation", "unbound symbol must be rejected"),
                ])),
                ("race_observed", OrderedDict([
                    ("ace_impl", "rust"),
                    ("origin", "cli_flag"),
                    ("outcome", "diagnostics"),
                    ("sdk_probed", False),
                    ("race_invocations", 1),
                    ("aace_invocations", 0),
                    ("source_sha256", src_sha_2),
                    ("budget_profile", "m85-a1-default-fuel-1000000"),
                ])),
                ("aace_observed", OrderedDict([
                    ("ace_impl", "auto"),
                    ("origin", "cli_flag"),
                    ("outcome", "diagnostics"),
                    ("race_invocations", 0),
                    ("project_rs_invocations", 0),
                    ("aace_invocations", 1),
                    ("source_sha256", src_sha_2),
                    ("budget_profile", "m85-a1-default-fuel-1000000"),
                ])),
                ("parity_class", "EXACT_MATCH"),
            ]),
        ]),
        ("handwritten_syntax_on_disk", _make_valid_handwritten_record()),
    ])


def _make_valid_isolation_receipt() -> dict:
    return OrderedDict([
        ("schema", gate.A1_ISOLATION_RECEIPT_SCHEMA),
        ("generated_at_utc", "2026-12-27T20:00:00Z"),
        ("plan_id", "PLAN-1517"),
        ("spec_delta", "SD-1517-01"),
        ("station", "M8.5-A"),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", "RACE"),
        ("passed", True),
        ("symlinks_found", 0),
        ("total_wall_seconds", 1.234),
        ("baseline", OrderedDict([
            ("freeze_manifest_schema", gate.FREEZE_MANIFEST_SCHEMA),
            ("freeze_manifest_sha256", _hex("a")),
            ("freeze_manifest_valid", True),
            ("sdk_manifest_schema", gate.SDK_MANIFEST_SCHEMA),
            ("sdk_digest", _hex("b")),
            ("sdk_valid", True),
        ])),
        ("cache_isolation", OrderedDict([
            ("shared_with_race", False),
            ("race_cache_namespace", "cache/race/aarch64-unknown-linux-gnu/race-default"),
            ("aace_cache_namespace", "cache/aace/aarch64-unknown-linux-gnu/bbbbbbbbbbbb"),
            ("race_cache_dir", "/tmp/shared-cache/race"),
            ("aace_cache_dir", "/tmp/shared-cache/aace/aarch64-unknown-linux-gnu/bbbbbbbbbbbb"),
            ("race_poison_ignored_by_aace", True),
        ])),
        ("steps", [
            OrderedDict([
                ("step", 1),
                ("name", "default_omitted_race_check"),
                ("passed", True),
                ("exit_code", 0),
                ("ok", True),
                ("verdict", "clean"),
                ("ace_impl", "rust"),
                ("origin", "default_omitted"),
                ("sdk_probed", False),
                ("race_invocations", 1),
                ("aace_invocations", 0),
            ]),
            OrderedDict([
                ("step", 2),
                ("name", "explicit_race_check_and_cache_poison"),
                ("passed", True),
                ("exit_code", 0),
                ("ok", True),
                ("verdict", "clean"),
                ("ace_impl", "rust"),
                ("origin", "cli_flag"),
                ("sdk_probed", False),
                ("race_invocations", 1),
                ("aace_invocations", 0),
                ("poison_written", True),
                ("poison_sha256", _hex("c")),
            ]),
            OrderedDict([
                ("step", 3),
                ("name", "explicit_aace_check_run_build_same_source_and_cache_root"),
                ("passed", True),
                ("independent_expected_value", 42),
                ("cache_disjoint_from_race", True),
                ("race_poison_untouched", True),
                ("ops", OrderedDict([
                    ("check", OrderedDict([
                        ("ok", True), ("ace_impl", "auto"),
                        ("race_invocations", 0), ("project_rs_invocations", 0), ("aace_invocations", 1),
                    ])),
                    ("run", OrderedDict([
                        ("ok", True), ("ace_impl", "auto"), ("aav_result", "i32:42"), ("aav_live_allocs", 0),
                        ("race_invocations", 0), ("project_rs_invocations", 0), ("aace_invocations", 2),
                    ])),
                    ("build", OrderedDict([
                        ("ok", True), ("ace_impl", "auto"), ("elf_static_aarch64", True),
                        ("verify_run_exit_code", 42),
                        ("race_invocations", 0), ("project_rs_invocations", 0), ("aace_invocations", 2),
                    ])),
                ])),
            ]),
            OrderedDict([
                ("step", 4),
                ("name", "invalid_and_conflicting_selector_fail_closed"),
                ("passed", True),
                ("bogus_selector", OrderedDict([
                    ("exit_code", 2), ("ok", False), ("error_code", "ace.impl/unknown"),
                    ("race_invocations", 0), ("aace_invocations", 0), ("sdk_probed", False),
                ])),
                ("conflicting_selector", OrderedDict([
                    ("exit_code", 2), ("ok", False), ("error_code", "ace.impl/conflict"),
                    ("race_invocations", 0), ("aace_invocations", 0), ("sdk_probed", False),
                ])),
            ]),
            OrderedDict([
                ("step", 5),
                ("name", "tampered_sdk_1byte_fail_closed_zero_fallback"),
                ("passed", True),
                ("exit_code", 2),
                ("ok", False),
                ("error_code", "aace.sdk/digest-mismatch"),
                ("race_invocations", 0),
                ("project_rs_invocations", 0),
                ("aace_invocations", 0),
            ]),
            OrderedDict([
                ("step", 6),
                ("name", "immediate_race_recovery_after_aace_tamper_failure"),
                ("passed", True),
                ("exit_code", 0),
                ("ok", True),
                ("verdict", "clean"),
                ("ace_impl", "rust"),
                ("origin", "cli_flag"),
                ("sdk_probed", False),
                ("race_invocations", 1),
                ("aace_invocations", 0),
            ]),
            OrderedDict([
                ("step", 7),
                ("name", "dual_track_semantic_error_isolation_and_clean_recovery"),
                ("passed", True),
                ("race_semantic_error", OrderedDict([
                    ("exit_code", 1), ("ok", False), ("verdict", "diagnostics"),
                    ("ace_impl", "rust"), ("sdk_probed", False), ("race_invocations", 1), ("aace_invocations", 0),
                ])),
                ("aace_semantic_error", OrderedDict([
                    ("exit_code", 1), ("ok", False), ("verdict", "diagnostics"),
                    ("ace_impl", "auto"), ("race_invocations", 0), ("project_rs_invocations", 0), ("aace_invocations", 1),
                ])),
                ("restored_aace_run", OrderedDict([
                    ("exit_code", 0), ("ok", True), ("aav_result", "i32:42"), ("aav_live_allocs", 0),
                    ("race_invocations", 0), ("project_rs_invocations", 0), ("aace_invocations", 2),
                ])),
            ]),
            OrderedDict([
                ("step", 8),
                ("name", "auto_host_runtime_tests_handwritten_integrity_and_symlink_audit"),
                ("passed", True),
                ("ace_impl_tests", OrderedDict([("exit_code", 0), ("passed", 6), ("failed", 0), ("ignored", 0)])),
                ("aace_cli_tests", OrderedDict([("exit_code", 0), ("passed", 5), ("failed", 0), ("ignored", 0)])),
                ("handwritten_all_unchanged", True),
                ("symlinks_found", 0),
            ]),
        ]),
        ("parity_report", _make_valid_parity_report()),
        ("handwritten_syntax_on_disk", _make_valid_handwritten_record()),
    ])


def _codes(violations: list[dict[str, str]]) -> set[str]:
    return {v["code"] for v in violations}


class TestDualTrackParitySchema(unittest.TestCase):
    def test_valid_parity_report_passes_including_live_repo_root(self):
        report = _make_valid_parity_report()
        violations = gate.validate_dual_track_report(
            report,
            expected_case_ids={"case_valid_42", "case_sem_error"},
            repo_root=REPO_ROOT,
        )
        self.assertEqual(violations, [])

    def test_all_valid_parity_classes_accepted(self):
        for pclass in gate.VALID_PARITY_CLASSES:
            report = _make_valid_parity_report()
            report["cases"][0]["parity_class"] = pclass
            self.assertEqual(gate.validate_dual_track_report(report), [], pclass)

        bad = _make_valid_parity_report()
        bad["cases"][0]["parity_class"] = "SILENT_IGNORE"
        self.assertIn("M85_PARITY_BAD_CLASS", _codes(gate.validate_dual_track_report(bad)))

    def test_neg_1_cache_collision(self):
        # 1a. shared_with_race=True
        r1 = _make_valid_parity_report()
        r1["cache_isolation"]["shared_with_race"] = True
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(gate.validate_dual_track_report(r1)))

        # 1b. identical namespaces
        r2 = _make_valid_parity_report()
        r2["cache_isolation"]["aace_cache_namespace"] = r2["cache_isolation"]["race_cache_namespace"]
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(gate.validate_dual_track_report(r2)))

        # 1c. prefix-overlapping namespaces
        r3 = _make_valid_parity_report()
        r3["cache_isolation"]["aace_cache_namespace"] = (
            r3["cache_isolation"]["race_cache_namespace"] + "/sub-aace"
        )
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(gate.validate_dual_track_report(r3)))

        # 1d. overlapping physical cache dirs
        r4 = _make_valid_parity_report()
        r4["cache_isolation"]["aace_cache_dir"] = "/tmp/shared-cache/race/nested"
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(gate.validate_dual_track_report(r4)))

    def test_neg_2_silent_fallback(self):
        # 2a. AACE silently invoked RACE
        r1 = _make_valid_parity_report()
        r1["cases"][0]["aace_observed"]["race_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_dual_track_report(r1)))

        # 2b. AACE invoked Rust project.rs
        r2 = _make_valid_parity_report()
        r2["cases"][0]["aace_observed"]["project_rs_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_dual_track_report(r2)))

        # 2c. RACE leaked into AACE
        r3 = _make_valid_parity_report()
        r3["cases"][0]["race_observed"]["aace_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_dual_track_report(r3)))

        # 2d. RACE probed AACE SDK
        r4 = _make_valid_parity_report()
        r4["cases"][0]["race_observed"]["sdk_probed"] = True
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_dual_track_report(r4)))

        # 2e. AACE recorded 0 aace_invocations
        r5 = _make_valid_parity_report()
        r5["cases"][0]["aace_observed"]["aace_invocations"] = 0
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_dual_track_report(r5)))

    def test_neg_3_dropped_case(self):
        # 3a. Missing expected_case_id
        r1 = _make_valid_parity_report()
        r1["cases"].pop()
        v1 = gate.validate_dual_track_report(r1, expected_case_ids={"case_valid_42", "case_sem_error"})
        self.assertIn(gate.ERR_DROPPED_CASE, _codes(v1))

        # 3b. Explicit cases_dropped > 0
        r2 = _make_valid_parity_report()
        r2["cases_dropped"] = 1
        self.assertIn(gate.ERR_DROPPED_CASE, _codes(gate.validate_dual_track_report(r2)))

        # 3c. cases_expected exceeds len(cases)
        r3 = _make_valid_parity_report()
        r3["cases_expected"] = 5
        self.assertIn(gate.ERR_DROPPED_CASE, _codes(gate.validate_dual_track_report(r3)))

    def test_neg_4_merged_expectation(self):
        # 4a. Missing independent_expected
        r1 = _make_valid_parity_report()
        del r1["cases"][0]["independent_expected"]
        self.assertIn(gate.ERR_MERGED_EXPECTATION, _codes(gate.validate_dual_track_report(r1)))

        # 4b. Referencing same_as_race
        r2 = _make_valid_parity_report()
        r2["cases"][0]["independent_expected"]["value_or_code"] = "same_as_race"
        self.assertIn(gate.ERR_MERGED_EXPECTATION, _codes(gate.validate_dual_track_report(r2)))

        # 4c. Referencing matches_race in outcome
        r3 = _make_valid_parity_report()
        r3["cases"][0]["independent_expected"]["outcome"] = "matches_race"
        self.assertIn(gate.ERR_MERGED_EXPECTATION, _codes(gate.validate_dual_track_report(r3)))

        # 4d. Derivation pointing to race
        r4 = _make_valid_parity_report()
        r4["cases"][0]["independent_expected"]["source"] = "race"
        self.assertIn(gate.ERR_MERGED_EXPECTATION, _codes(gate.validate_dual_track_report(r4)))

    def test_neg_5_handwritten_tampered_report_and_disk(self):
        # 5a. Tampered SHA-256 inside report metadata
        r1 = _make_valid_parity_report()
        r1["handwritten_syntax_on_disk"]["files"][0]["actual_sha256"] = _hex("f")
        self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(gate.validate_dual_track_report(r1)))

        # 5b. Live on-disk 1-byte tamper in temporary repo_root
        with tempfile.TemporaryDirectory() as tmp:
            fake_repo = Path(tmp)
            for rel in gate.EXPECTED_HANDWRITTEN_SHA256:
                src = REPO_ROOT / rel
                dst = fake_repo / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_bytes(src.read_bytes())

            # Clean copy passes
            r_ok = _make_valid_parity_report()
            self.assertEqual(gate.validate_dual_track_report(r_ok, repo_root=fake_repo), [])

            # Flip 1 byte of syntax_lexer.at
            lexer = fake_repo / "aac/syntax/syntax_lexer.at"
            raw = bytearray(lexer.read_bytes())
            raw[-1] ^= 0x01
            lexer.write_bytes(bytes(raw))
            v_tamper = gate.validate_dual_track_report(r_ok, repo_root=fake_repo)
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(v_tamper))

    def test_neg_6_default_not_race(self):
        r1 = _make_valid_parity_report()
        r1["default_product_impl"] = "AACE"
        self.assertIn(gate.ERR_DEFAULT_NOT_RACE, _codes(gate.validate_dual_track_report(r1)))

        r2 = _make_valid_parity_report()
        r2["policy"] = {"default_product_impl": "auto"}
        self.assertIn(gate.ERR_DEFAULT_NOT_RACE, _codes(gate.validate_dual_track_report(r2)))

    def test_neg_source_and_budget_mismatch(self):
        r1 = _make_valid_parity_report()
        r1["cases"][0]["aace_observed"]["source_sha256"] = _hex("9")
        self.assertIn("M85_PARITY_SOURCE_MISMATCH", _codes(gate.validate_dual_track_report(r1)))

        r2 = _make_valid_parity_report()
        r2["cases"][0]["aace_observed"]["budget_profile"] = "different-budget"
        self.assertIn("M85_PARITY_BUDGET_MISMATCH", _codes(gate.validate_dual_track_report(r2)))


class TestIsolationReceiptSchema(unittest.TestCase):
    def test_valid_isolation_receipt_passes(self):
        rec = _make_valid_isolation_receipt()
        self.assertEqual(gate.validate_isolation_receipt(rec, repo_root=REPO_ROOT), [])

    def test_neg_tampered_step_and_missing_step(self):
        r1 = _make_valid_isolation_receipt()
        r1["steps"][3]["passed"] = False
        self.assertIn("M85_RECEIPT_STEP_FAILED", _codes(gate.validate_isolation_receipt(r1)))

        r2 = _make_valid_isolation_receipt()
        r2["steps"].pop()
        self.assertIn("M85_RECEIPT_STEPS_INCOMPLETE", _codes(gate.validate_isolation_receipt(r2)))

    def test_neg_leaked_fallback_in_steps(self):
        # Step 3 AACE leaked into RACE
        r1 = _make_valid_isolation_receipt()
        r1["steps"][2]["ops"]["run"]["race_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_isolation_receipt(r1)))

        # Step 5 tampered SDK silently fell back to RACE
        r2 = _make_valid_isolation_receipt()
        r2["steps"][4]["race_invocations"] = 1
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_isolation_receipt(r2)))

        # Step 6 RACE recovery probed SDK
        r3 = _make_valid_isolation_receipt()
        r3["steps"][5]["sdk_probed"] = True
        self.assertIn(gate.ERR_SILENT_FALLBACK, _codes(gate.validate_isolation_receipt(r3)))

    def test_neg_nonzero_aav_live_allocs(self):
        r1 = _make_valid_isolation_receipt()
        r1["steps"][2]["ops"]["run"]["aav_live_allocs"] = 3
        self.assertIn(gate.ERR_HANDLE_OR_ALLOC_LEAK, _codes(gate.validate_isolation_receipt(r1)))

        r2 = _make_valid_isolation_receipt()
        r2["steps"][6]["restored_aace_run"]["aav_live_allocs"] = 1
        self.assertIn(gate.ERR_HANDLE_OR_ALLOC_LEAK, _codes(gate.validate_isolation_receipt(r2)))

    def test_neg_poison_touched_and_symlinks(self):
        r1 = _make_valid_isolation_receipt()
        r1["cache_isolation"]["race_poison_ignored_by_aace"] = False
        self.assertIn(gate.ERR_CACHE_COLLISION, _codes(gate.validate_isolation_receipt(r1)))

        r2 = _make_valid_isolation_receipt()
        r2["symlinks_found"] = 1
        self.assertIn("M85_RECEIPT_SYMLINK_FOUND", _codes(gate.validate_isolation_receipt(r2)))


class TestLiveArtifactsAndContractDoc(unittest.TestCase):
    def test_five_handwritten_syntax_files_unchanged_on_disk(self):
        hw = gate.verify_handwritten_syntax_on_disk(REPO_ROOT)
        self.assertEqual(hw["files_count"], 5)
        self.assertTrue(hw["all_present"], hw["missing"])
        self.assertTrue(hw["all_unchanged"], hw["mismatches"])

    def test_optional_live_a1_isolation_receipt(self):
        receipt_path = Path.home() / "autostack/plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json"
        if not receipt_path.is_file():
            self.skipTest(f"live receipt not present at {receipt_path}")
        receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
        violations = gate.validate_isolation_receipt(receipt, repo_root=REPO_ROOT)
        self.assertEqual(violations, [], f"live receipt violations: {violations}")
        self.assertTrue(receipt["passed"])
        self.assertEqual(receipt["symlinks_found"], 0)
        self.assertEqual(len(receipt["steps"]), 8)

    def test_contract_doc_tokens_hashes_and_tamper_refusal(self):
        doc_path = REPO_ROOT / "docs/guides/m85-dual-track-contract.md"
        self.assertTrue(doc_path.is_file(), f"missing {doc_path}")

        receipt_path = Path.home() / "autostack/plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json"
        live_receipt = json.loads(receipt_path.read_text(encoding="utf-8")) if receipt_path.is_file() else None
        violations = gate.validate_contract_doc(doc_path, receipt=live_receipt)
        self.assertEqual(violations, [], f"contract doc violations: {violations}")

        # Negative control: tamper a required error code and a frozen handwritten SHA-256
        original = doc_path.read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as tmp:
            t1 = Path(tmp) / "tampered-token.md"
            t1.write_text(original.replace(gate.ERR_SILENT_FALLBACK, "REDACTED"), encoding="utf-8")
            self.assertIn("M85_DOC_MISSING_TOKEN", _codes(gate.validate_contract_doc(t1)))

            first_sha = next(iter(gate.EXPECTED_HANDWRITTEN_SHA256.values()))
            t2 = Path(tmp) / "tampered-sha.md"
            t2.write_text(original.replace(first_sha, _hex("0")), encoding="utf-8")
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(gate.validate_contract_doc(t2)))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\ntest_m85_dual_track_gate.py wall_seconds={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if not result.wasSuccessful():
        raise SystemExit(1)
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"FAIL: unit test wall time {elapsed:.3f}s exceeded {WALL_LIMIT_SECONDS:.3f}s limit")
        raise SystemExit(1)
    raise SystemExit(0)
