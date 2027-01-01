#!/usr/bin/env python3
"""Unit tests for PLAN-1488 residency measurement helpers."""
import json
from pathlib import Path
import sys
import unittest

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_residency_measure as rm


class ResidencyMeasureTests(unittest.TestCase):
    def test_parse_time_v_extracts_rss_and_cpu(self):
        sample = """\tCommand being timed: "/bin/true"
\tUser time (seconds): 61.42
\tSystem time (seconds): 1.18
\tMaximum resident set size (kbytes): 85956
\tExit status: 0
"""
        parsed = rm.parse_time_v(sample)
        self.assertEqual(parsed["max_rss_kib"], 85956)
        self.assertEqual(parsed["max_rss_mib"], 83.94)
        self.assertAlmostEqual(parsed["user_s"], 61.42)
        self.assertAlmostEqual(parsed["sys_s"], 1.18)

    def test_compute_residency_and_parallel_headroom_pass_and_reject(self):
        good = rm.compute_residency_and_parallel_headroom(
            aa_rss_kib=[120336, 120400],
            base_rss_kib=[120336, 120400, 120360],
            opt_rss_kib=[85956, 86012],
            base_wall_ms=[65478.0, 65510.0, 65490.0],
            opt_wall_ms=[65292.0, 65310.0],
            payload_bytes=21_700_000,
            abc_bytes=8_211_363,
        )
        self.assertTrue(good["meets_15pct_peak_gate"])
        self.assertTrue(good["exceeds_aa_noise"])
        self.assertTrue(good["wall_no_regression_le_5pct"])
        self.assertTrue(good["plan_1489_safe_bound"]["approved_for_parallel"])
        self.assertGreater(good["plan_1489_safe_bound"]["worker_headroom_n4_mib"], 300.0)
        self.assertGreater(good["plan_1489_safe_bound"]["tree_headroom_n4_mib"], 200.0)

        flat = rm.compute_residency_and_parallel_headroom(
            aa_rss_kib=[120000, 121000],
            base_rss_kib=[120000, 121000],
            opt_rss_kib=[118000, 118500],
            base_wall_ms=[65000.0, 65000.0],
            opt_wall_ms=[69000.0, 69000.0],
            payload_bytes=21_700_000,
            abc_bytes=8_211_363,
        )
        self.assertFalse(flat["meets_15pct_peak_gate"])
        self.assertFalse(flat["wall_no_regression_le_5pct"])

    def test_parse_ar01_rejects_tampered_object(self):
        import m8_c1_three_path_recovery as rec

        obj_bytes = b"\x7fELFtestobj"
        h = list(rec.b4_verify.blake3_hash(obj_bytes))
        resp = {
            "id": [1] * 16,
            "request_hash": [2] * 32,
            "outcome": {
                "status": "objects",
                "entry": "main",
                "units": [{"symbol": "u0", "imports": [], "len": len(obj_bytes), "hash": h}],
                "wrapper": {"symbol": "_start", "imports": [], "len": len(obj_bytes), "hash": h},
                "runtime": "collections",
            },
        }
        meta = json.dumps(resp).encode("utf-8")
        pay = obj_bytes + obj_bytes
        bh = rec.b4_verify._aq01_body_hash(meta, pay)
        raw = b"AR01" + len(meta).to_bytes(4, "little") + len(pay).to_bytes(4, "little") + bh + meta + pay
        parsed_resp, parsed_pay, entries = rm.parse_ar01_objects(raw)
        self.assertEqual(len(entries), 2)
        self.assertEqual(parsed_pay, pay)

        # Tamper 1 object byte AND recompute valid AR01 frame checksum -> must fail per-object hash!
        bad_pay = bytearray(pay)
        bad_pay[4] ^= 0xFF
        bad_bh = rec.b4_verify._aq01_body_hash(meta, bytes(bad_pay))
        bad_raw = b"AR01" + len(meta).to_bytes(4, "little") + len(bad_pay).to_bytes(4, "little") + bad_bh + meta + bytes(bad_pay)
        with self.assertRaises(ValueError):
            rm.parse_ar01_objects(bad_raw)


if __name__ == "__main__":
    unittest.main()
