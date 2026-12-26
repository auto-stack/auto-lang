#!/usr/bin/env python3
"""Fast self-tests (<= 10.000s) for PLAN-1494 `scripts/m6_c2_bootstrap_rehearsal.py`.

Validates:
  1. Relocated directory isolation audit (rejects in-repo path, symlinks, and .wt path leaks).
  2. Strict Stage B result assertions (A2R 1093/bulk, writable rollback/commit, RAII live==0, M5PS/1 UTF-16 & zero stats).
  3. Strict Stage C named negative-control assertions (rejects loose rc != 0 without exact error code/message/0-dispatch/last_good preservation).
  4. Cargo test summary parser (multi-suite aggregation, failure/empty rejection).
  5. Pure-std c2-driver template invariants (zero external crate deps, explicit named error codes).
  6. Optional live `$AUTO_PLAN_ARTIFACTS/run/c2-report.json` schema & invariants verification when present.
"""

import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

import m6_c2_bootstrap_rehearsal as c2  # noqa: E402


SAMPLE_DIRECT = {
    "text_nonempty": 904697,
    "text_empty": 0,
    "bytes_nonempty": 401759,
    "bytes_empty": 0,
    "recs_sum_a": 208565,
    "recs_sum_b": 599599,
    "recs_weighted_a": 24415,
    "recs_empty": 7,
    "recs_single_batch_calls": 1,
    "mode_sum": 15,
    "mode_weighted": 15,
}


def sample_stage_b():
    return {
        "status": "ok",
        "verified_artifacts": 8,
        "a2r": {
            "bulk_value": 1474,
            "bulk_stdout": [
                "904697", "0", "401759", "0",
                "208565", "599599", "24415", "7",
                "1", "15", "15",
            ],
            "writable_value": 1474,
            "writable_stdout": ["45", "4", "6", "9", "7", "65799"],
            "resource_value": 1474,
            "resource_stdout": ["6", "6", "0"],
            "session_created": 6,
            "session_drops": 6,
            "session_live": 0,
        },
        "m5ps": {
            "token": 1,
            "good_diags": 0,
            "bad_code": "bind.unresolved",
            "bad_file": "util.at",
            "bad_slice": "nosuch",
            "bad_utf16": [0, 28, 0, 34],
            "repaired_diags": 0,
            "final_stats": "sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0",
            "server_exit": 0,
        },
    }


class TestM6C2BootstrapRehearsal(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="c2-selftest-"))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_01_relocated_isolation_audit(self):
        good = self.tmp / "relocated"
        good.mkdir()
        (good / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/c2-driver"]\n', encoding="utf8")
        (good / "deps-lock.json").write_text('{"schema":"m6.c2-relocated-deps-lock/1"}\n', encoding="utf8")
        res = c2.audit_relocated_isolation(good, c2.REPO_ROOT)
        self.assertTrue(res["outside_repo"])
        self.assertEqual(res["symlinks"], 0)
        self.assertEqual(res["scanned_text_files"], 2)

        # Reject path inside REPO_ROOT
        with self.assertRaises(AssertionError):
            c2.audit_relocated_isolation(c2.REPO_ROOT / "target", c2.REPO_ROOT)

        # Reject leaked repo/.wt path inside manifest
        leaked = self.tmp / "leaked"
        leaked.mkdir()
        (leaked / "Cargo.toml").write_text(f'# path = "{c2.REPO_ROOT}"\n', encoding="utf8")
        with self.assertRaises(AssertionError):
            c2.audit_relocated_isolation(leaked, c2.REPO_ROOT)

        leaked_wt = self.tmp / "leaked-wt"
        leaked_wt.mkdir()
        (leaked_wt / "build.rs").write_text('// /home/zpm/autostack/.wt/lang-1494/auto-lang\n', encoding="utf8")
        with self.assertRaises(AssertionError):
            c2.audit_relocated_isolation(leaked_wt, c2.REPO_ROOT)

        # Reject symlink inside relocated dir
        sym = self.tmp / "with-symlink"
        sym.mkdir()
        (sym / "link.rs").symlink_to(good / "Cargo.toml")
        with self.assertRaises(AssertionError):
            c2.audit_relocated_isolation(sym, c2.REPO_ROOT)

    def test_02_stage_b_assertions_strict(self):
        ok_data = sample_stage_b()
        c2.assert_stage_b_result(ok_data, SAMPLE_DIRECT)

        # Wrong RAII live count must fail
        bad_raii = sample_stage_b()
        bad_raii["a2r"]["session_live"] = 1
        with self.assertRaises(AssertionError):
            c2.assert_stage_b_result(bad_raii, SAMPLE_DIRECT)

        # Wrong writable slice rollback/commit must fail
        bad_wr = sample_stage_b()
        bad_wr["a2r"]["writable_stdout"] = ["45", "3", "5", "8", "7", "65799"]
        with self.assertRaises(AssertionError):
            c2.assert_stage_b_result(bad_wr, SAMPLE_DIRECT)

        # Wrong UTF-16 range must fail
        bad_u16 = sample_stage_b()
        bad_u16["m5ps"]["bad_utf16"] = [0, 27, 0, 34]
        with self.assertRaises(AssertionError):
            c2.assert_stage_b_result(bad_u16, SAMPLE_DIRECT)

        # Residual server stats must fail
        bad_stats = sample_stage_b()
        bad_stats["m5ps"]["final_stats"] = "sessions=1 results=0 holds=0 refs=0 rows=0 bytes=0"
        with self.assertRaises(AssertionError):
            c2.assert_stage_b_result(bad_stats, SAMPLE_DIRECT)

    def test_03_stage_c_delete_dep_requires_named_linker_error(self):
        good_ld = {
            "rc": 101,
            "stdout": "",
            "stderr": "/usr/bin/ld: cannot find -lm6_bulk_a2r: No such file or directory\n",
        }
        self.assertEqual(c2.assert_stage_c_delete_dep(good_ld, "m6_bulk_a2r"), "cannot find -lm6_bulk_a2r")

        good_rustc = {
            "rc": 101,
            "stdout": "",
            "stderr": "error: could not find native static library `m6_bulk_a2r`, perhaps an -L flag is missing?\n",
        }
        self.assertEqual(
            c2.assert_stage_c_delete_dep(good_rustc, "m6_bulk_a2r"),
            "could not find native static library `m6_bulk_a2r`",
        )

        # Loose rc != 0 with unrelated error MUST be rejected
        loose_fail = {"rc": 101, "stdout": "", "stderr": "error: some unrelated syntax error\n"}
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_delete_dep(loose_fail, "m6_bulk_a2r")

        # Wrong library name MUST be rejected
        wrong_lib = {"rc": 101, "stdout": "", "stderr": "/usr/bin/ld: cannot find -lother_lib\n"}
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_delete_dep(wrong_lib, "m6_bulk_a2r")

        # rc == 0 MUST be rejected
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_delete_dep({"rc": 0, "stdout": "", "stderr": ""}, "m6_bulk_a2r")

    def test_04_stage_c_swap_requires_zero_dispatch(self):
        good_swap = {
            "rc": 12,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_IDENTITY_MISMATCH",
                "stage": "pre_dispatch_verify",
                "artifact": "native-libs/libm6_bulk_a2r.a",
                "expected_sha256": "a" * 64,
                "actual_sha256": "b" * 64,
                "provider_calls_dispatched": 0,
            }) + "\n",
            "stderr": "",
        }
        parsed = c2.assert_stage_c_swap(good_swap, "C2_IDENTITY_MISMATCH", "native-libs/libm6_bulk_a2r.a")
        self.assertEqual(parsed["provider_calls_dispatched"], 0)

        # Non-zero provider_calls_dispatched MUST fail
        dispatched = {
            "rc": 12,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_IDENTITY_MISMATCH",
                "stage": "pre_dispatch_verify",
                "artifact": "native-libs/libm6_bulk_a2r.a",
                "provider_calls_dispatched": 1,
            }) + "\n",
        }
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_swap(dispatched, "C2_IDENTITY_MISMATCH", "native-libs/libm6_bulk_a2r.a")

        # Wrong error code MUST fail
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_swap(good_swap, "C2_VERSION_MISMATCH", "native-libs/libm6_bulk_a2r.a")

    def test_05_stage_c_disconnect_requires_last_good_and_reap(self):
        good_disc = {
            "rc": 13,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_SERVICE_DISCONNECTED",
                "stage": "m5ps_session_check",
                "last_good_preserved": True,
                "last_good_seq": 1,
                "reaped_child": True,
                "child_pid": 12345,
                "exit_signal": 9,
                "transport_error": "transport-write: Broken pipe (os error 32)",
            }) + "\n",
            "stderr": "",
        }
        parsed = c2.assert_stage_c_disconnect(good_disc)
        self.assertTrue(parsed["last_good_preserved"])
        self.assertTrue(parsed["reaped_child"])

        # Fake non-transport error MUST fail
        fake_err = {
            "rc": 13,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_SERVICE_DISCONNECTED",
                "stage": "m5ps_session_check",
                "last_good_preserved": True,
                "last_good_seq": 1,
                "reaped_child": True,
                "transport_error": "stdin closed",
            }) + "\n",
        }
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_disconnect(fake_err)

        # Missing reap or lost last_good MUST fail
        no_reap = {
            "rc": 13,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_SERVICE_DISCONNECTED",
                "stage": "m5ps_session_check",
                "last_good_preserved": True,
                "last_good_seq": 1,
                "reaped_child": False,
                "transport_error": "transport-eof: service closed stdout",
            }) + "\n",
        }
        with self.assertRaises(AssertionError):
            c2.assert_stage_c_disconnect(no_reap)

        good_unavail = {
            "rc": 14,
            "stdout": json.dumps({
                "status": "rejected",
                "error_code": "C2_SERVICE_UNAVAILABLE",
                "stage": "m5ps_spawn",
            }) + "\n",
        }
        c2.assert_stage_c_service_unavailable(good_unavail)

    def test_06_cargo_test_count_parser(self):
        multi = (
            "running 8 tests\n"
            "test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.40s\n"
            "running 1 test\n"
            "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s\n"
        )
        res = c2.parse_cargo_test_counts(multi)
        self.assertEqual(res["passed"], 9)
        self.assertEqual(res["failed"], 0)
        self.assertEqual(len(res["suites"]), 2)

        with self.assertRaises(AssertionError):
            c2.parse_cargo_test_counts("no summary here\n")

    def test_07_c2_driver_template_invariants(self):
        # Ensure pure-std c2_driver has all named error codes and zero external crate imports
        for code in (
            "C2_PRE_DISPATCH_MISSING_DEP",
            "C2_VERSION_MISMATCH",
            "C2_IDENTITY_MISMATCH",
            "C2_SERVICE_DISCONNECTED",
            "C2_SERVICE_UNAVAILABLE",
        ):
            self.assertIn(code, c2.C2_DRIVER_RS)
        self.assertNotIn("extern crate", c2.C2_DRIVER_RS)
        self.assertNotIn("serde", c2.C2_DRIVER_RS)
        self.assertNotIn("blake3::", c2.C2_DRIVER_RS)

    def test_08_validate_live_report_if_present(self):
        art = os.environ.get("AUTO_PLAN_ARTIFACTS")
        if not art:
            return
        report_path = Path(art) / "run/c2-report.json"
        if not report_path.is_file():
            return
        rep = json.loads(report_path.read_text(encoding="utf8"))
        self.assertEqual(rep["schema"], c2.REPORT_SCHEMA)
        self.assertEqual(rep["status"], "PASS")
        self.assertEqual(rep["target"], c2.TARGET)
        self.assertTrue(rep["stage_b"]["assembly"]["isolation"]["outside_repo"])
        self.assertEqual(rep["stage_b"]["assembly"]["isolation"]["symlinks"], 0)
        self.assertTrue(rep["stage_c"]["control1_delete_dependency"]["recovery_matches_stage_b"])
        self.assertTrue(rep["stage_c"]["control2_swap_library_and_version"]["recovery_matches_stage_b"])
        self.assertTrue(rep["stage_c"]["control3_disconnect_service"]["recovery_matches_stage_b"])
        self.assertEqual(
            rep["stage_c"]["control2_swap_library_and_version"]["swapped_library_rejection"]["provider_calls_dispatched"],
            0,
        )
        self.assertEqual(
            rep["stage_c"]["control2_swap_library_and_version"]["swapped_version_rejection"]["provider_calls_dispatched"],
            0,
        )
        self.assertTrue(
            rep["stage_c"]["control3_disconnect_service"]["mid_session_disconnect_rejection"]["last_good_preserved"]
        )
        self.assertEqual(rep["stage_d"]["age_component"]["verify_joint"]["status"], "ok")
        self.assertGreaterEqual(rep["stage_d"]["age_component"]["m6_inprocess_service"]["passed"], 6)
        self.assertGreaterEqual(rep["stage_d"]["av_scheduler_async"]["callbacks_and_linux_async"]["passed"], 9)
        self.assertGreaterEqual(rep["stage_d"]["av_scheduler_async"]["sched_968"]["passed"], 18)
        self.assertGreaterEqual(rep["stage_d"]["ros2_existing_views"]["p1007_foreign_views"]["passed"], 7)
        self.assertGreaterEqual(rep["stage_d"]["dialect_plugin_rebuild"]["test_suite"]["passed"], 8)
        self.assertEqual(rep["lingering_processes"], [])


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM6C2BootstrapRehearsal)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - t0
    print(f"test_m6_c2_bootstrap_rehearsal elapsed: {elapsed:.3f}s (gate <= 10.000s)")
    if not result.wasSuccessful() or elapsed > 10.0:
        sys.exit(1)
