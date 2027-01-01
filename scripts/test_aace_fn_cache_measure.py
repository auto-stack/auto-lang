#!/usr/bin/env python3
"""Unit tests and negative controls for PLAN-1486 L3 fn_cache gain evaluation."""
import sys
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_fn_cache_measure as mod


class TestFnCacheMeasure(unittest.TestCase):
    def test_compiler_gain_passes_gates(self):
        g = mod.evaluate_fn_cache_gain(
            cold_bridge_ms=66500.0,
            warm_bridge_ms=3800.0,
            cold_total_ms=353500.0,
            warm_total_ms=290800.0,
            cold_emitted=4137,
            warm_hits=4137,
            warm_emitted=0,
        )
        self.assertTrue(g["pass_b_bridge_gate"])
        self.assertTrue(g["pass_b_total_gate"])
        self.assertGreater(g["bridge_drop_pct"], 90.0)
        self.assertEqual(g["hit_ratio_pct"], 100.0)

    def test_negative_control_rejects_zero_denominator(self):
        with self.assertRaises(ValueError):
            mod.evaluate_fn_cache_gain(0.0, 1.0, 100.0, 90.0, 10, 10, 0)

    def test_partial_miss_fails_zero_emit_gate(self):
        g = mod.evaluate_fn_cache_gain(
            cold_bridge_ms=66500.0,
            warm_bridge_ms=4000.0,
            cold_total_ms=353500.0,
            warm_total_ms=291000.0,
            cold_emitted=4137,
            warm_hits=4136,
            warm_emitted=1,
        )
        self.assertFalse(g["pass_b_bridge_gate"])
        self.assertTrue(g["pass_b_total_gate"])


if __name__ == "__main__":
    unittest.main()
