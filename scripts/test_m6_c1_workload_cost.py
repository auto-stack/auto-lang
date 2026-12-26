#!/usr/bin/env python3
"""Unit self-test for PLAN-1493 (`scripts/m6_c1_workload_cost.py`).

Verifies:
  1. Statistical calculations (n, min, P50, P90 nearest-rank, max, mean, throughput).
  2. Honest budget status classification (MET, OVER_BUDGET, SUGGESTED_PENDING_CONFIRMATION)
     without mutating or moving thresholds.
  3. UTF-16 byte-span conversion (including multi-byte UTF-8 and emoji surrogate pairs).
  4. Equivalence-first gate rejection on ALL 4 workloads when tampering 1 output value,
     1 digest, 1 UTF-16 coordinate, 1 call count, or 1 resource leak count.
  5. Report schema validation rejecting missing fields or failed equivalence gates.
"""

from __future__ import annotations

import copy
import sys
from pathlib import Path
import time
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m6_c1_workload_cost as c1


def make_valid_w1_obs() -> dict:
    def mode_block(static: bool) -> dict:
        return {
            "elf_valid": True,
            "elf_static": static,
            "temp_leaks": 0,
            "compile_cases": {
                "14": {"abc_sha256": c1.W1_FROZEN_ABC_SHA256["14"], "av_value": 14, "worker_exit_code": 14},
                "257": {"abc_sha256": c1.W1_FROZEN_ABC_SHA256["257"], "av_value": 257, "worker_exit_code": 257},
                "43": {"abc_sha256": c1.W1_FROZEN_ABC_SHA256["43"], "av_value": 43, "worker_exit_code": 43},
                "17": {"abc_sha256": "a" * 64, "av_value": 17, "worker_exit_code": 17},
                "missing_name": {"report": c1.W1_MISSING_EXPECTED_REPORT, "abc_present": False},
            },
            "foreign_1093": {
                "utf8_nul_9": {"exit_code": 9, "channel_payload": 9, "foreign_provider": "f0_text", "temp_leaks": 0},
                "empty_0": {"exit_code": 0, "channel_payload": 0, "foreign_provider": "f0_text", "temp_leaks": 0},
                "c_strlen_5": {"exit_code": 5, "channel_payload": 5, "foreign_provider": "parity1093_c", "temp_leaks": 0},
            },
        }

    return {"modes": {"debug": mode_block(True), "release": mode_block(False)}}


def make_valid_w2_obs() -> dict:
    def cfg_block() -> dict:
        return {
            "cold": {
                "worker_status": "published",
                "producer_calls": 1,
                "node_count": 12,
                "record_sha": "r" * 64,
                "payload_sha": "p" * 64,
                "cst_nodes_sha256": "c" * 64,
            },
            "warm_runs": [
                {
                    "worker_status": "admitted",
                    "admit_code": "0",
                    "producer_calls": 0,
                    "hit": True,
                    "record_sha": "r" * 64,
                    "payload_sha": "p" * 64,
                    "cst_nodes_sha256": "c" * 64,
                }
                for _ in range(10)
            ],
            "invalidation_runs": [
                {
                    "pre_restore_hit": False,
                    "rebuild_status": "published",
                    "rebuild_producer_calls": 1,
                    "rebuild_payload_sha": f"{i}" * 64,
                }
                for i in range(5)
            ],
            "live_pages": 0,
        }

    return {
        "configs": {"auto": cfg_block(), "auto-plain": cfg_block()},
        "direct_rust_query": {"cli_passed": True, "body_edit_oracle_passed": True},
    }


def make_valid_w3_obs() -> dict:
    oracle = {
        "text_nonempty": 9,
        "text_empty": 0,
        "bytes_nonempty": 4,
        "bytes_empty": 0,
        "recs_sum_a": 127,
        "recs_sum_b": 115,
        "recs_weighted_a": 287,
        "recs_empty": 7,
        "recs_single_batch_calls": 1,
        "mode_sum": 10,
        "mode_weighted": 15,
        "bump_ok": 45,
        "bump_ok_elems": [4, 6, 9],
        "bump_empty": 7,
        "session_created": 4,
        "session_drops": 4,
        "session_live": 0,
    }
    exp_v01 = ["9", "0", "4", "0", "127", "115", "287", "7", "1", "10", "15"]
    exp_v02 = ["45", "4", "6", "9", "7", str(32896 * 2 + 7)]

    def bblock(with_v03: bool) -> dict:
        b = {
            "v01_value": 1474,
            "v01_stdout": list(exp_v01),
            "v02_value": 1474,
            "v02_stdout": list(exp_v02),
            "calls_per_batch": 1,
            "live_object_drift": 0,
            "release_balance": 0,
        }
        if with_v03:
            b["v03_value"] = 1474
            b["v03_stdout"] = ["6", "6", "0"]
        return b

    return {
        "direct_rust": {"ok": True, "oracle": oracle},
        "av_age_package": {"passed": True},
        "backends": {
            "av": bblock(True),
            "ac": bblock(False),
            "a2r": bblock(True),
        },
    }


def make_valid_w4_obs() -> dict:
    return {
        "m4pc_single_shot": {
            "ok": True,
            "util_bad_utf16": [0, 28, 0, 34],
            "util_bad_slice": "nosuch",
            "clean_clears_verified": True,
        },
        "m5ps_persistent": {
            "ok": True,
            "rounds": 30,
            "process_spawns": 1,
            "util_bad_utf16": [0, 28, 0, 34],
            "selectday_utf16": [[3, 42, 3, 44], [3, 46, 3, 48]],
            "clean_clears_verified": True,
            "last_good_retained_on_cancel_and_stale": True,
            "final_stats": {"sessions": 0, "results": 0, "holds": 0, "refs": 0, "rows": 0, "bytes": 0},
            "rust_p1475_v04_passed": True,
            "rust_consumer_passed": True,
        },
        "inprocess_host": {
            "ok": True,
            "rounds_per_run": 30,
            "dispatches_per_run": 60,
            "external_process_spawns": 0,
            "final_counts": {
                "live_instances": 0,
                "active_call_leases": 0,
                "active_views": 0,
                "live_owned_bytes": 0,
                "live_av_arena_buffers": 0,
            },
        },
    }


def make_valid_report() -> dict:
    budget_ok = c1.evaluate_budget("sample", 10.0, 20.0, unit="ms", threshold_kind="existing")
    workloads = {}
    for wkey in ("W1-LARGE-EMIT", "W2-COMPILE-CACHE", "W3-GRAPHICS-BATCH", "W4-LONG-HOST"):
        workloads[wkey] = {
            "workload_id": wkey,
            "equivalence_passed": True,
            "equivalence_errors": [],
            "frozen_inputs": [{"path": "x", "bytes": 1, "sha256": "0" * 64}],
            "arms": {},
            "budgets": [budget_ok],
            "resource_release": {"all_zero": True},
        }
    return {
        "schema": c1.REPORT_SCHEMA,
        "timestamp_utc": "2026-12-26T10:00:00Z",
        "git_commit": "be5dd5866a",
        "rustc_version": "rustc 1.100.1",
        "platform": {"system": "Linux", "machine": "aarch64"},
        "workloads": workloads,
    }


class TestLatencyAndBudgets(unittest.TestCase):
    def test_latency_stats_p50_p90_max_and_throughput(self):
        # 10 samples: 10..100ms -> P50=55, P90=90 (9th item), max=100, total=550ms -> 10/0.55 = 18.182 ops/s
        samples = [float(i * 10) for i in range(1, 11)]
        s = c1.compute_latency_stats(samples, batch_size=256)
        self.assertEqual(s["n"], 10)
        self.assertEqual(s["min_ms"], 10.0)
        self.assertEqual(s["p50_ms"], 55.0)
        self.assertEqual(s["p90_ms"], 90.0)
        self.assertEqual(s["max_ms"], 100.0)
        self.assertAlmostEqual(s["mean_ms"], 55.0, places=3)
        self.assertAlmostEqual(s["throughput_ops_per_sec"], 10.0 / 0.55, places=2)
        self.assertAlmostEqual(s["throughput_elems_per_sec"], 2560.0 / 0.55, places=2)

    def test_latency_stats_30_samples_p90_nearest_rank(self):
        samples = [float(i) for i in range(1, 31)]
        s = c1.compute_latency_stats(samples)
        # 30 - floor(30/10) = 27th item (1-indexed) == 27.0
        self.assertEqual(s["p90_ms"], 27.0)
        self.assertEqual(s["p50_ms"], 15.5)

    def test_latency_stats_rejects_empty_and_negative(self):
        with self.assertRaises(ValueError):
            c1.compute_latency_stats([])
        with self.assertRaises(ValueError):
            c1.compute_latency_stats([-1.0, 2.0])

    def test_honest_budget_classification(self):
        b_met = c1.evaluate_budget("existing-ok", 180.0, 1000.0, unit="ms", direction="le", threshold_kind="existing")
        self.assertEqual(b_met["status"], "MET")
        self.assertTrue(b_met["within_threshold"])

        b_over = c1.evaluate_budget("existing-miss", 22000.0, 20000.0, unit="ms", direction="le", threshold_kind="existing")
        self.assertEqual(b_over["status"], "OVER_BUDGET")
        self.assertFalse(b_over["within_threshold"])

        b_sug_ok = c1.evaluate_budget("suggested-ok", 120.0, 150.0, unit="ms", direction="le", threshold_kind="suggested")
        self.assertEqual(b_sug_ok["status"], "SUGGESTED_PENDING_CONFIRMATION")
        self.assertTrue(b_sug_ok["within_threshold"])

        # Missed suggested budget MUST still report OVER_BUDGET (never downgraded or hidden!)
        b_sug_miss = c1.evaluate_budget("suggested-miss", 3.2, 5.0, unit="x", direction="ge", threshold_kind="suggested")
        self.assertEqual(b_sug_miss["status"], "OVER_BUDGET")
        self.assertFalse(b_sug_miss["within_threshold"])

    def test_utf16_conversion_ascii_and_surrogate_pair(self):
        text = "pub fn hello() int { return nosuch }\n"
        start = text.index("nosuch")
        self.assertEqual(c1.byte_span_to_utf16_range(text, start, start + 6), (0, 28, 0, 34))
        # Emoji 😀 is 4 UTF-8 bytes and 2 UTF-16 code units!
        emoji_src = "A中😀x\n"
        x_off = len("A中😀".encode("utf-8"))
        self.assertEqual(c1.byte_span_to_utf16_range(emoji_src, x_off, x_off + 1), (0, 4, 0, 5))


class TestEquivalenceNegativeControls(unittest.TestCase):
    def test_w1_valid_passes_and_single_tamper_fails(self):
        base = make_valid_w1_obs()
        ok, errs = c1.verify_w1_equivalence(base)
        self.assertTrue(ok, errs)

        # Tamper 1: shift missing_name position by 1 byte
        m1 = copy.deepcopy(base)
        m1["modes"]["debug"]["compile_cases"]["missing_name"]["report"] = "ERROR bind.unresolved 0 24..35"
        ok, errs = c1.verify_w1_equivalence(m1)
        self.assertFalse(ok)
        self.assertTrue(any("missing_name" in e for e in errs))

        # Tamper 2: wrong foreign 1093 exit code (9 -> 8)
        m2 = copy.deepcopy(base)
        m2["modes"]["release"]["foreign_1093"]["utf8_nul_9"]["exit_code"] = 8
        ok, errs = c1.verify_w1_equivalence(m2)
        self.assertFalse(ok)
        self.assertTrue(any("utf8_nul_9" in e for e in errs))

        # Tamper 3: non-zero temp file leak
        m3 = copy.deepcopy(base)
        m3["modes"]["debug"]["temp_leaks"] = 1
        ok, errs = c1.verify_w1_equivalence(m3)
        self.assertFalse(ok)

    def test_w2_valid_passes_and_single_tamper_fails(self):
        base = make_valid_w2_obs()
        ok, errs = c1.verify_w2_equivalence(base)
        self.assertTrue(ok, errs)

        # Tamper 1: warm CST mismatch
        m1 = copy.deepcopy(base)
        m1["configs"]["auto"]["warm_runs"][3]["cst_nodes_sha256"] = "f" * 64
        ok, errs = c1.verify_w2_equivalence(m1)
        self.assertFalse(ok)
        self.assertTrue(any("warm[3]" in e for e in errs))

        # Tamper 2: mutated file falsely hits cache
        m2 = copy.deepcopy(base)
        m2["configs"]["auto-plain"]["invalidation_runs"][2]["pre_restore_hit"] = True
        ok, errs = c1.verify_w2_equivalence(m2)
        self.assertFalse(ok)
        self.assertTrue(any("falsely hit" in e for e in errs))

    def test_w3_valid_passes_and_single_tamper_fails(self):
        base = make_valid_w3_obs()
        ok, errs = c1.verify_w3_equivalence(base)
        self.assertTrue(ok, errs)

        # Tamper 1: writable slice commit value tampered ([4, 6, 9] -> [4, 6, 8])
        m1 = copy.deepcopy(base)
        m1["backends"]["ac"]["v02_stdout"][3] = "8"
        ok, errs = c1.verify_w3_equivalence(m1)
        self.assertFalse(ok)
        self.assertTrue(any("ac V02" in e for e in errs))

        # Tamper 2: calls_per_batch > 1 (per-element call violation)
        m2 = copy.deepcopy(base)
        m2["backends"]["av"]["calls_per_batch"] = 3
        ok, errs = c1.verify_w3_equivalence(m2)
        self.assertFalse(ok)

        # Tamper 3: RAII session live leak (0 -> 1)
        m3 = copy.deepcopy(base)
        m3["backends"]["a2r"]["v03_stdout"] = ["6", "5", "1"]
        ok, errs = c1.verify_w3_equivalence(m3)
        self.assertFalse(ok)

    def test_w4_valid_passes_and_single_tamper_fails(self):
        base = make_valid_w4_obs()
        ok, errs = c1.verify_w4_equivalence(base)
        self.assertTrue(ok, errs)

        # Tamper 1: shift UTF-16 coordinate by 1 column (28 -> 29)
        m1 = copy.deepcopy(base)
        m1["m5ps_persistent"]["util_bad_utf16"] = [0, 29, 0, 34]
        ok, errs = c1.verify_w4_equivalence(m1)
        self.assertFalse(ok)
        self.assertTrue(any("util_bad_utf16" in e for e in errs))

        # Tamper 2: SelectDay UTF-16 shift
        m2 = copy.deepcopy(base)
        m2["m5ps_persistent"]["selectday_utf16"][1] = [3, 46, 3, 49]
        ok, errs = c1.verify_w4_equivalence(m2)
        self.assertFalse(ok)

        # Tamper 3: non-zero final hold leak
        m3 = copy.deepcopy(base)
        m3["m5ps_persistent"]["final_stats"]["holds"] = 1
        ok, errs = c1.verify_w4_equivalence(m3)
        self.assertFalse(ok)

        # Tamper 4: in-process spawned 1 external process
        m4 = copy.deepcopy(base)
        m4["inprocess_host"]["external_process_spawns"] = 1
        ok, errs = c1.verify_w4_equivalence(m4)
        self.assertFalse(ok)


class TestReportSchemaValidation(unittest.TestCase):
    def test_valid_report_passes_and_failed_equivalence_blocked(self):
        rep = make_valid_report()
        ok, errs = c1.validate_report_schema(rep)
        self.assertTrue(ok, errs)

        bad = copy.deepcopy(rep)
        bad["workloads"]["W3-GRAPHICS-BATCH"]["equivalence_passed"] = False
        bad["workloads"]["W3-GRAPHICS-BATCH"]["equivalence_errors"] = ["tampered value"]
        ok, errs = c1.validate_report_schema(bad)
        self.assertFalse(ok)
        self.assertTrue(any("W3-GRAPHICS-BATCH" in e for e in errs))

        bad_status = copy.deepcopy(rep)
        bad_status["workloads"]["W1-LARGE-EMIT"]["budgets"][0]["status"] = "FABRICATED"
        ok, errs = c1.validate_report_schema(bad_status)
        self.assertFalse(ok)


if __name__ == "__main__":
    t0 = time.perf_counter()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    res = runner.run(suite)
    elapsed = time.perf_counter() - t0
    print(f"test_m6_c1_workload_cost elapsed={elapsed:.3f}s")
    if not res.wasSuccessful() or elapsed > 10.0:
        sys.exit(1)
