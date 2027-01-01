#!/usr/bin/env python3
"""Unit tests for PLAN-1489 bounded parallel measurement helpers."""
from pathlib import Path
import sys
import unittest

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_parallel_measure as pm


class ParallelMeasureTests(unittest.TestCase):
    def test_evaluate_parallel_tier_pass_and_reject(self):
        good = pm.evaluate_parallel_tier(
            threads=4,
            serial_bridge_ms=[65700.0, 65900.0],
            par_bridge_ms=[19500.0, 19800.0],
            serial_rss_kib=[96338, 96500],
            par_rss_kib=[128000, 129000],
            observed_concurrency=[4, 4],
            serial_total_ms=379500.0,
            par_total_ms=333000.0,
        )
        self.assertTrue(good["passes_bridge_50pct_gate"])
        self.assertTrue(good["passes_b_total_10pct_gate"])
        self.assertTrue(good["proven_parallel_ge_2"])
        self.assertTrue(good["within_plan1488_bound"])
        self.assertTrue(good["within_worker_cap"])
        self.assertGreater(good["bridge_speedup_x"], 3.0)

        no_par = pm.evaluate_parallel_tier(
            threads=4,
            serial_bridge_ms=[65000.0, 65200.0],
            par_bridge_ms=[64000.0, 64500.0],
            serial_rss_kib=[96000, 96200],
            par_rss_kib=[200000, 201000],
            observed_concurrency=[1, 1],
            serial_total_ms=379000.0,
            par_total_ms=378000.0,
        )
        self.assertFalse(no_par["passes_bridge_50pct_gate"])
        self.assertFalse(no_par["passes_b_total_10pct_gate"])
        self.assertFalse(no_par["proven_parallel_ge_2"])
        self.assertFalse(no_par["within_plan1488_bound"])


if __name__ == "__main__":
    unittest.main()
